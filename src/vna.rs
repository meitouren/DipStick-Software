//! S-A-A-2 (NanoVNA V2 / V2_2) USB binary protocol driver.
//!
//! DiSlord's SAA2 firmware (v1.4.x) exposes no text console over USB; it speaks
//! the V2 register protocol documented in the NanoVNA V2 user manual:
//!
//!   NOP 0x00, INDICATE 0x0D (replies '2'), READ 0x10 AA, READ2 0x11 AA,
//!   READ4 0x12 AA, READFIFO 0x18 AA NN, WRITE 0x20 AA X, WRITE2 0x21,
//!   WRITE4 0x22, WRITE8 0x23 AA X0..X7, WRITEFIFO 0x28.
//!
//! Registers: 0x00 sweepStartHz u64, 0x10 sweepStepHz u64, 0x20 sweepPoints u16,
//! 0x22 valuesPerFrequency u16, 0x30 valuesFIFO (32-byte records, write clears),
//! 0xF0 deviceVariant, 0xF1 protocolVersion, 0xF2 hardwareRevision,
//! 0xF3 firmwareMajor, 0xF4 firmwareMinor.
//!
//! FIFO record: fwd0Re i32, fwd0Im i32, rev0Re i32, rev0Im i32, rev1Re i32,
//! rev1Im i32, freqIndex u16, 6 reserved bytes (little-endian).
//! Raw S11 = rev0 / fwd0, raw S21 = rev1 / fwd0 (uncalibrated).

use num_complex::Complex64 as C64;
use std::io::{Read, Write};
use std::time::{Duration, Instant};

pub const MIN_HZ: f64 = 50_000.0;
pub const MAX_HZ: f64 = 3_000_000_000.0;

#[derive(Debug, Clone, Default)]
pub struct DeviceInfo {
    pub port: String,
    pub variant: u8,
    pub protocol: u8,
    pub hw_rev: u8,
    pub fw_major: u8,
    pub fw_minor: u8,
    pub demo: bool,
}

impl DeviceInfo {
    pub fn describe(&self) -> String {
        if self.demo {
            "DEMO (simulated)".into()
        } else {
            format!(
                "{} · V2 variant {} · HW {} · FW {}.{}",
                self.port, self.variant, self.hw_rev, self.fw_major, self.fw_minor
            )
        }
    }
}

/// What the demo simulator should pretend is on PORT 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, Default)]
pub enum DemoLoad {
    #[default]
    Antenna,
    OpenCoax,
    ShortedCoax,
    Open,
    Short,
    Load,
}

impl DemoLoad {
    pub const ALL: [DemoLoad; 6] = [
        DemoLoad::Antenna,
        DemoLoad::OpenCoax,
        DemoLoad::ShortedCoax,
        DemoLoad::Open,
        DemoLoad::Short,
        DemoLoad::Load,
    ];
}

impl std::fmt::Display for DemoLoad {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            DemoLoad::Antenna => "Multiband antenna",
            DemoLoad::OpenCoax => "12 m RG-58, open end",
            DemoLoad::ShortedCoax => "12 m RG-58, shorted end",
            DemoLoad::Open => "Open",
            DemoLoad::Short => "Short",
            DemoLoad::Load => "50 Ω load",
        })
    }
}

/// One sweep result: frequencies and raw (uncalibrated) S11 / S21.
#[derive(Debug, Clone, Default)]
pub struct RawSweep {
    pub freqs: Vec<f64>,
    pub s11: Vec<C64>,
    pub s21: Vec<C64>,
}

pub fn list_ports() -> Vec<String> {
    serialport::available_ports()
        .map(|v| v.into_iter().map(|p| p.port_name).collect())
        .unwrap_or_default()
}

/// Returns the port whose USB VID:PID matches the V2 (Cypress 04B4:0008), if any.
pub fn guess_port() -> Option<String> {
    serialport::available_ports()
        .ok()?
        .into_iter()
        .find_map(|p| match p.port_type {
            serialport::SerialPortType::UsbPort(u) if u.vid == 0x04b4 && u.pid == 0x0008 => {
                Some(p.port_name)
            }
            _ => None,
        })
}

/// Set by the UI to cut a running sweep short (disconnect / window close).
pub static ABORT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn aborted() -> bool {
    ABORT.load(std::sync::atomic::Ordering::Relaxed)
}

/// True if Windows still lists the port (a powered-off VNA's port disappears).
pub fn port_present(name: &str) -> bool {
    serialport::available_ports()
        .map(|v| v.iter().any(|p| p.port_name.eq_ignore_ascii_case(name)))
        .unwrap_or(true)
}

pub struct Saa2 {
    pub name: String,
    port: Box<dyn serialport::SerialPort>,
    cfg: Option<(u64, u64, u16)>,
    /// True once a sweep register was written: the VNA then shows "USB MODE".
    usb_mode: bool,
}

impl Drop for Saa2 {
    /// Always hand the VNA back to its own UI when the connection goes away.
    fn drop(&mut self) {
        self.exit_usb_mode();
    }
}

impl Saa2 {
    pub fn open(name: &str) -> Result<(Self, DeviceInfo), String> {
        let mut port = serialport::new(name, 115_200)
            .timeout(Duration::from_millis(500))
            .open()
            .map_err(|e| format!("Cannot open {name}: {e}"))?;
        let _ = port.write_data_terminal_ready(true);
        let mut dev = Saa2 {
            name: name.to_string(),
            port,
            cfg: None,
            usb_mode: false,
        };
        dev.write(&[0u8; 8])?; // NOP x8 to resync the command parser
        std::thread::sleep(Duration::from_millis(50));
        let _ = dev.port.clear(serialport::ClearBuffer::Input);
        let variant = dev.read_reg(0xF0)?;
        let protocol = dev.read_reg(0xF1)?;
        let hw_rev = dev.read_reg(0xF2)?;
        let fw_major = dev.read_reg(0xF3)?;
        let fw_minor = dev.read_reg(0xF4)?;
        if fw_major == 0xFF {
            return Err("Device is in bootloader (DFU) mode. Power-cycle it normally.".into());
        }
        if variant != 0x02 {
            return Err(format!(
                "{name} answered with variant 0x{variant:02X}, expected 0x02 (NanoVNA V2 / SAA2)"
            ));
        }
        Ok((
            dev,
            DeviceInfo {
                port: name.to_string(),
                variant,
                protocol,
                hw_rev,
                fw_major,
                fw_minor,
                demo: false,
            },
        ))
    }

    fn write(&mut self, b: &[u8]) -> Result<(), String> {
        self.port
            .write_all(b)
            .map_err(|e| format!("USB write failed: {e}"))?;
        // The Cypress CDC driver (CypressSerial, 04B4:0008) rejects FlushFileBuffers.
        // Writes are already synchronous on Windows, so a failed flush is harmless.
        let _ = self.port.flush();
        Ok(())
    }

    fn read_exact_timeout(&mut self, buf: &mut [u8], timeout: Duration) -> Result<(), String> {
        let t0 = Instant::now();
        let mut got = 0;
        while got < buf.len() {
            match self.port.read(&mut buf[got..]) {
                Ok(0) => {}
                Ok(n) => got += n,
                Err(e) if e.kind() == std::io::ErrorKind::TimedOut => {}
                Err(e) => return Err(format!("USB read failed: {e}")),
            }
            if got < buf.len() && t0.elapsed() > timeout {
                return Err(format!("Timeout: device sent {got} of {} bytes", buf.len()));
            }
        }
        Ok(())
    }

    fn read_reg(&mut self, addr: u8) -> Result<u8, String> {
        self.write(&[0x10, addr])?;
        let mut b = [0u8; 1];
        self.read_exact_timeout(&mut b, Duration::from_secs(2))?;
        Ok(b[0])
    }

    /// Idle check that the VNA is still there. Register reads don't put the VNA into USB mode,
    /// but to leave its own screen alone a read is only sent once the app already owns it.
    pub fn health_check(&mut self) -> Result<(), String> {
        if !port_present(&self.name) {
            return Err(format!("{} disappeared", self.name));
        }
        if self.usb_mode {
            let _ = self.port.clear(serialport::ClearBuffer::Input);
            match self.read_reg(0xF0) {
                Ok(0x02) => {}
                Ok(v) => return Err(format!("unexpected reply 0x{v:02X}")),
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }

    /// Leaves USB data mode: register 0x26 (dataMode) = 2 makes the V2 firmware
    /// redraw its normal screen and resume its own sweep (NanoVNA V2 main2.cpp).
    pub fn exit_usb_mode(&mut self) {
        if self.usb_mode {
            let _ = self.write(&[0u8; 8]);
            let _ = self.write(&[0x20, 0x26, 0x02]);
            std::thread::sleep(Duration::from_millis(30));
            self.usb_mode = false;
            self.cfg = None;
        }
    }

    fn configure(&mut self, start: u64, step: u64, points: u16) -> Result<(), String> {
        if self.cfg == Some((start, step, points)) {
            return Ok(());
        }
        let mut cmd = Vec::with_capacity(32);
        cmd.extend_from_slice(&[0x23, 0x00]);
        cmd.extend_from_slice(&start.to_le_bytes());
        cmd.extend_from_slice(&[0x23, 0x10]);
        cmd.extend_from_slice(&step.to_le_bytes());
        cmd.extend_from_slice(&[0x21, 0x20]);
        cmd.extend_from_slice(&points.to_le_bytes());
        cmd.extend_from_slice(&[0x21, 0x22]);
        cmd.extend_from_slice(&1u16.to_le_bytes());
        self.usb_mode = true;
        self.write(&cmd)?;
        std::thread::sleep(Duration::from_millis(50));
        self.cfg = Some((start, step, points));
        Ok(())
    }

    /// One complete sweep. `step` may be 0 for a CW (single frequency) reading.
    pub fn sweep(&mut self, start: u64, step: u64, points: u16) -> Result<RawSweep, String> {
        let n = points as usize;
        self.configure(start, step, points)?;
        self.write(&[0u8; 8])?;
        self.write(&[0x20, 0x30, 0x00])?; // clear FIFO: discard data from the previous config
        let mut fwd = vec![C64::new(0.0, 0.0); n];
        let mut r0 = fwd.clone();
        let mut r1 = fwd.clone();
        let mut seen = vec![false; n];
        let mut missing = n;
        let mut budget = 3 * n + 16; // never read forever
        let mut buf = vec![0u8; 255 * 32];
        while missing > 0 && budget > 0 {
            if aborted() {
                return Err("Sweep stopped".into());
            }
            let cnt = missing.min(255).min(budget);
            self.write(&[0x18, 0x30, cnt as u8])?;
            let timeout = Duration::from_secs_f64(0.5 + cnt as f64 * 0.04);
            self.read_exact_timeout(&mut buf[..cnt * 32], timeout)?;
            budget -= cnt;
            for rec in buf[..cnt * 32].chunks_exact(32) {
                let i32at = |o: usize| i32::from_le_bytes(rec[o..o + 4].try_into().unwrap()) as f64;
                let idx = u16::from_le_bytes([rec[24], rec[25]]) as usize;
                if idx >= n {
                    continue;
                }
                fwd[idx] = C64::new(i32at(0), i32at(4));
                r0[idx] = C64::new(i32at(8), i32at(12));
                r1[idx] = C64::new(i32at(16), i32at(20));
                if !seen[idx] {
                    seen[idx] = true;
                    missing -= 1;
                }
            }
        }
        if missing > 0 {
            return Err(format!("Sweep incomplete: {missing} of {n} points missing"));
        }
        let mut out = RawSweep::default();
        for i in 0..n {
            out.freqs.push(start as f64 + step as f64 * i as f64);
            let f = if fwd[i].norm_sqr() > 0.0 {
                fwd[i]
            } else {
                C64::new(1.0, 0.0)
            };
            out.s11.push(r0[i] / f);
            out.s21.push(r1[i] / f);
        }
        Ok(out)
    }
}

// ---------------------------------------------------------------- demo device

/// A fake device used when no hardware is plugged in. It returns "raw" data
/// passed through a fixed, non-ideal error box so that calibration is meaningful.
pub struct Demo {
    pub load: DemoLoad,
    seed: u64,
}

impl Demo {
    pub fn new() -> Self {
        Demo {
            load: DemoLoad::Antenna,
            seed: 0x1234_5678,
        }
    }

    fn noise(&mut self) -> f64 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        (self.seed % 10_000) as f64 / 10_000.0 - 0.5
    }

    fn actual(load: DemoLoad, f: f64) -> C64 {
        let z0 = 50.0;
        let gamma = |z: C64| (z - z0) / (z + z0);
        match load {
            DemoLoad::Open => C64::new(1.0, 0.0),
            DemoLoad::Short => C64::new(-1.0, 0.0),
            DemoLoad::Load => C64::new(0.0, 0.0),
            DemoLoad::Antenna => {
                // Fan dipole: three series RLC branches in parallel (40 m, 20 m, 10 m)
                // plus a parallel feed-point shunt. Resonances land slightly off-band
                // so the trim hints have something to say.
                let w = 2.0 * std::f64::consts::PI * f;
                let branch = |f0: f64, r: f64, q: f64| {
                    let w0 = 2.0 * std::f64::consts::PI * f0;
                    let l = q * r / w0;
                    let c = 1.0 / (w0 * w0 * l);
                    C64::new(r, w * l - 1.0 / (w * c))
                };
                let y = branch(7.02e6, 62.0, 9.0).inv()
                    + branch(14.31e6, 44.0, 12.0).inv()
                    + branch(28.9e6, 70.0, 14.0).inv()
                    + C64::new(1.0 / 5000.0, 0.0);
                gamma(y.inv())
            }
            DemoLoad::OpenCoax | DemoLoad::ShortedCoax => {
                // 12 m of RG-58 (VF 0.66), loss ~ 4.5 dB/100 m at 10 MHz scaling with sqrt(f)
                let len = 12.0;
                let vf = 0.66;
                let c = 299_792_458.0;
                let beta = 2.0 * std::f64::consts::PI * f / (vf * c);
                let alpha_db = 4.5 / 100.0 * (f / 10e6).sqrt();
                let alpha = alpha_db / 8.686;
                let end = if load == DemoLoad::OpenCoax {
                    1.0
                } else {
                    -1.0
                };
                let prop = (C64::new(-alpha, -beta) * (2.0 * len)).exp();
                let g_end = C64::new(end, 0.0) * prop;
                // slight Z0 mismatch (52 Ω line in a 50 Ω system)
                let zl = 52.0;
                let zin = zl * (C64::new(1.0, 0.0) + g_end) / (C64::new(1.0, 0.0) - g_end);
                gamma(zin)
            }
        }
    }

    pub fn sweep(
        &mut self,
        start: u64,
        step: u64,
        points: u16,
        standard: Option<DemoLoad>,
    ) -> RawSweep {
        std::thread::sleep(Duration::from_millis(25 + points as u64 / 8));
        let load = standard.unwrap_or(self.load);
        let mut out = RawSweep::default();
        for i in 0..points as usize {
            let f = start as f64 + step as f64 * i as f64;
            let ga = Self::actual(load, f);
            // error box: directivity, source match, tracking that vary with frequency
            let ph = f / 1e9;
            let e00 = C64::from_polar(0.05, 1.0 + 3.0 * ph);
            let e11 = C64::from_polar(0.10, -0.5 - 6.0 * ph);
            let er = C64::from_polar(0.8 - 0.05 * ph, -2.0 * std::f64::consts::PI * f * 1.2e-9);
            let gm = e00 + er * ga / (C64::new(1.0, 0.0) - e11 * ga);
            let n = C64::new(self.noise(), self.noise()) * 0.0015;
            out.freqs.push(f);
            out.s11.push(gm + n);
            out.s21.push(C64::new(0.0, 0.0));
        }
        out
    }
}

// --------------------------------------------------------------- worker thread

#[derive(Debug, Clone)]
pub struct SweepReq {
    pub id: u64,
    pub start: f64,
    pub stop: f64,
    pub points: usize,
    pub average: usize,
    /// In demo mode: what standard the user was asked to connect.
    pub demo_standard: Option<DemoLoad>,
}

#[derive(Debug)]
pub enum Cmd {
    Connect(String),
    ConnectDemo,
    Disconnect,
    /// Release the VNA (exit USB mode, close the port), acknowledge, and end the worker.
    Shutdown(std::sync::mpsc::Sender<()>),
    SetDemoLoad(DemoLoad),
    Sweep(SweepReq),
}

#[derive(Debug, Clone)]
pub enum Event {
    Ready(std::sync::mpsc::Sender<Cmd>),
    Connected(DeviceInfo),
    Disconnected(Option<String>),
    /// The VNA stopped answering (powered off / unplugged); the worker now waits for the port.
    Lost {
        port: String,
        reason: String,
    },
    Swept {
        id: u64,
        data: RawSweep,
    },
    SweepFailed {
        id: u64,
        err: String,
    },
}

enum Dev {
    None,
    Real(Saa2),
    Demo(Demo),
}

pub fn worker_loop(
    rx: std::sync::mpsc::Receiver<Cmd>,
    tx: iced::futures::channel::mpsc::UnboundedSender<Event>,
) {
    let mut dev = Dev::None;
    let mut demo_load = DemoLoad::Antenna;
    // Port to reconnect to when it comes back after a power-off.
    let mut watch: Option<String> = None;
    let mut timeouts = 0u32;
    let send = |ev: Event| tx.unbounded_send(ev).is_ok();
    loop {
        let cmd = match rx.recv_timeout(Duration::from_secs(2)) {
            Ok(c) => c,
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                // Idle: check the VNA is still there, or look for it coming back.
                if let Dev::Real(d) = &mut dev {
                    if let Err(reason) = d.health_check() {
                        let port = d.name.clone();
                        dev = Dev::None;
                        watch = Some(port.clone());
                        if !send(Event::Lost { port, reason }) {
                            break;
                        }
                    }
                } else if let (Dev::None, Some(p)) = (&dev, &watch) {
                    if port_present(p) {
                        std::thread::sleep(Duration::from_millis(1500)); // let the VNA boot
                        if let Ok((d, info)) = Saa2::open(p) {
                            dev = Dev::Real(d);
                            watch = None;
                            timeouts = 0;
                            if !send(Event::Connected(info)) {
                                break;
                            }
                        }
                    }
                }
                continue;
            }
        };
        let ev = match cmd {
            Cmd::Connect(name) => match {
                ABORT.store(false, std::sync::atomic::Ordering::Relaxed);
                watch = None;
                timeouts = 0;
                drop(std::mem::replace(&mut dev, Dev::None)); // release any previous VNA first
                Saa2::open(&name)
            } {
                Ok((d, info)) => {
                    dev = Dev::Real(d);
                    Some(Event::Connected(info))
                }
                Err(e) => {
                    dev = Dev::None;
                    Some(Event::Disconnected(Some(e)))
                }
            },
            Cmd::ConnectDemo => {
                ABORT.store(false, std::sync::atomic::Ordering::Relaxed);
                watch = None;
                let mut d = Demo::new();
                d.load = demo_load;
                dev = Dev::Demo(d);
                Some(Event::Connected(DeviceInfo {
                    demo: true,
                    ..Default::default()
                }))
            }
            Cmd::Disconnect => {
                dev = Dev::None; // Drop exits USB mode and closes the port
                watch = None;
                ABORT.store(false, std::sync::atomic::Ordering::Relaxed);
                Some(Event::Disconnected(None))
            }
            Cmd::Shutdown(ack) => {
                drop(std::mem::replace(&mut dev, Dev::None));
                let _ = ack.send(());
                break;
            }
            Cmd::SetDemoLoad(l) => {
                demo_load = l;
                if let Dev::Demo(d) = &mut dev {
                    d.load = l;
                }
                None
            }
            Cmd::Sweep(req) => {
                let points = req.points.clamp(1, 1024);
                let start = req.start.clamp(MIN_HZ, MAX_HZ).round() as u64;
                let stop = req.stop.clamp(MIN_HZ, MAX_HZ).round() as u64;
                let step = if points > 1 {
                    stop.saturating_sub(start) / (points as u64 - 1)
                } else {
                    0
                };
                let avg = req.average.max(1);
                let mut acc: Option<RawSweep> = None;
                let mut err = None;
                for _ in 0..avg {
                    if aborted() {
                        err = Some("Sweep stopped".to_string());
                        break;
                    }
                    let r = match &mut dev {
                        Dev::None => Err("Not connected".to_string()),
                        Dev::Real(d) => d.sweep(start, step, points as u16),
                        Dev::Demo(d) => Ok(d.sweep(start, step, points as u16, req.demo_standard)),
                    };
                    match r {
                        Ok(s) => match &mut acc {
                            None => acc = Some(s),
                            Some(a) => {
                                for i in 0..a.s11.len() {
                                    a.s11[i] += s.s11[i];
                                    a.s21[i] += s.s21[i];
                                }
                            }
                        },
                        Err(e) => {
                            err = Some(e);
                            break;
                        }
                    }
                }
                match (acc, err) {
                    (Some(mut a), None) => {
                        timeouts = 0;
                        let k = avg as f64;
                        a.s11.iter_mut().for_each(|v| *v /= k);
                        a.s21.iter_mut().for_each(|v| *v /= k);
                        Some(Event::Swept {
                            id: req.id,
                            data: a,
                        })
                    }
                    (_, Some(e)) => {
                        // A broken USB link, a vanished port, or two timeouts in a row mean
                        // the VNA was switched off or unplugged: drop it and wait for it.
                        let real_port = match &dev {
                            Dev::Real(d) => Some(d.name.clone()),
                            _ => None,
                        };
                        let lost = match &real_port {
                            Some(p) if e.starts_with("USB") || !port_present(p) => true,
                            Some(_)
                                if e.starts_with("Timeout")
                                    || e.starts_with("Sweep incomplete") =>
                            {
                                timeouts += 1;
                                timeouts >= 2
                            }
                            _ => false,
                        };
                        if let (true, Some(port)) = (lost, real_port) {
                            dev = Dev::None;
                            timeouts = 0;
                            watch = Some(port.clone());
                            let _ = send(Event::SweepFailed {
                                id: req.id,
                                err: e.clone(),
                            });
                            Some(Event::Lost { port, reason: e })
                        } else {
                            Some(Event::SweepFailed { id: req.id, err: e })
                        }
                    }
                    _ => None,
                }
            }
        };
        if let Some(ev) = ev {
            if !send(ev) {
                break;
            }
        }
    }
}

pub fn subscription_stream() -> impl iced::futures::Stream<Item = Event> {
    use iced::futures::StreamExt;
    let (etx, erx) = iced::futures::channel::mpsc::unbounded();
    let (ctx, crx) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .name("saa2-worker".into())
        .spawn(move || worker_loop(crx, etx))
        .expect("spawn worker");
    iced::futures::stream::once(async move { Event::Ready(ctx) }).chain(erx)
}
