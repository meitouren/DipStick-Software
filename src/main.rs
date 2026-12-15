#![windows_subsystem = "windows"]
//! DipStick-Software — a desktop take on HamRadioDude's NanoVNA DipStick firmware UI,
//! driving an S-A-A-2 (NanoVNA V2_2) running DiSlord's firmware over USB.

mod analysis;
mod bands;
mod cal;
mod charts;
mod fmt;
mod storage;
mod theme;
mod ui;
mod vna;

use analysis::{AntennaResult, CableResult, TuneValues};
use bands::{BandChoice, Group, Mode, Region};
use cal::{CalMeasurements, CalSlot, Standard};
use charts::{ChartData, ChartKind};
use iced::{Subscription, Task};
use num_complex::Complex64 as C64;
use std::sync::mpsc::Sender;
use storage::{SavedResult, Settings, ThemeKind};
use vna::{Cmd, DemoLoad, DeviceInfo, RawSweep, SweepReq};

fn main() -> iced::Result {
    iced::application(App::new, App::update, App::view)
        .title(App::title)
        .subscription(App::subscription)
        .theme(|s: &App| theme::iced_theme(s.settings.theme))
        .window(iced::window::Settings {
            size: iced::Size::new(1280.0, 860.0),
            // Closing is handled in `update` so the VNA can leave USB mode first.
            exit_on_close_request: false,
            ..Default::default()
        })
        .antialiasing(true)
        .run()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Antenna,
    Multi,
    Tune,
    Charts,
    Cable,
    CoaxTest,
    Calibrate,
    Saved,
    Settings,
}

impl Screen {
    pub const ALL: [Screen; 9] = [
        Screen::Antenna,
        Screen::Multi,
        Screen::Tune,
        Screen::Charts,
        Screen::Cable,
        Screen::CoaxTest,
        Screen::Calibrate,
        Screen::Saved,
        Screen::Settings,
    ];
    pub fn title(self) -> &'static str {
        match self {
            Screen::Antenna => "ANTENNA CHECK",
            Screen::Multi => "MULTI-BAND",
            Screen::Tune => "TUNE MODE",
            Screen::Charts => "CHARTS",
            Screen::Cable => "CABLE CHECK",
            Screen::CoaxTest => "COAX TEST",
            Screen::Calibrate => "CALIBRATE",
            Screen::Saved => "SAVED RESULTS",
            Screen::Settings => "SETTINGS",
        }
    }
    fn live(self) -> bool {
        matches!(self, Screen::Antenna | Screen::Charts | Screen::Tune)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Purpose {
    Live,
    Multi(usize),
    Tune,
    Cal(Standard),
    Cable,
    CoaxOpen,
    CoaxShort,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalPreset {
    HfAll,
    VhfUhf,
    Lora,
    Ghz,
    Full,
    BandOnly,
    Custom,
}

impl CalPreset {
    pub const ALL: [CalPreset; 7] = [
        CalPreset::HfAll,
        CalPreset::VhfUhf,
        CalPreset::Lora,
        CalPreset::Ghz,
        CalPreset::Full,
        CalPreset::BandOnly,
        CalPreset::Custom,
    ];
}

impl std::fmt::Display for CalPreset {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            CalPreset::HfAll => "HF ALL  (1.5 – 31 MHz)",
            CalPreset::VhfUhf => "VHF / UHF  (45 – 475 MHz)",
            CalPreset::Lora => "LoRa / 33 cm  (800 – 1000 MHz)",
            CalPreset::Ghz => "1 – 3 GHz",
            CalPreset::Full => "FULL  (0.05 – 3000 MHz)",
            CalPreset::BandOnly => "This band only",
            CalPreset::Custom => "Custom range",
        })
    }
}

/// Which calibration the live screens (Antenna Check, Charts, Tune, Multi-band) use.
#[derive(Debug, Clone, PartialEq)]
pub enum CalPick {
    /// The narrowest calibration that covers the sweep.
    Auto,
    /// No app calibration: the VNA's own correction only.
    Off,
    /// A calibration chosen by name; the sweep is clipped to its range.
    Slot(String),
}

impl std::fmt::Display for CalPick {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CalPick::Auto => f.write_str("AUTO (narrowest)"),
            CalPick::Off => f.write_str("OFF (VNA's own)"),
            CalPick::Slot(n) => f.write_str(n),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CalChoice(pub usize, pub String);

impl std::fmt::Display for CalChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.1)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CoaxChoice(pub Option<usize>);

impl std::fmt::Display for CoaxChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.0 {
            Some(i) => write!(
                f,
                "{}  (VF {:.2})",
                analysis::COAX[i].0,
                analysis::COAX[i].1
            ),
            None => f.write_str("CUSTOM VF"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MultiState {
    Pending,
    NoCal,
    Failed,
    Done { swr: f64, freq: f64, rough: bool },
}

#[derive(Debug, Clone)]
pub struct LiveSweep {
    pub freqs: Vec<f64>,
    pub g50: Vec<C64>,
    pub gref: Vec<C64>,
    pub calibrated: bool,
    pub result: Option<AntennaResult>,
}

#[derive(Debug, Clone)]
pub struct CoaxResult {
    pub z0: Option<f64>,
    pub delay: f64,
    pub vf: Option<f64>,
    pub length_m: Option<f64>,
}

#[derive(Debug, Clone, Copy)]
pub enum KeyAction {
    Left,
    Right,
    Up,
    Down,
    Mode,
    Save,
    Run,
}

#[derive(Debug, Clone)]
pub enum Message {
    Worker(vna::Event),
    RefreshPorts,
    PortSelected(String),
    Connect,
    ConnectDemo,
    Disconnect,
    CloseRequested(iced::window::Id),
    Nav(Screen),
    ToggleHelp,
    SetCalPick(CalPick),
    ToggleRun,
    SingleSweep,
    // antenna check
    BandSelected(BandChoice),
    BandStep(i32),
    ModeSelected(Mode),
    CycleMode,
    TargetInput(String),
    TargetSubmit,
    TargetReset,
    TargetNudge(i32),
    TargetClick(f64),
    SaveResult,
    ClearCompare,
    ExportS1p,
    ExportCsv,
    // charts
    SetChart(ChartKind),
    Marker(f64),
    MarkerToDip,
    ChartCustom(bool),
    ChartStart(String),
    ChartStop(String),
    ChartApply,
    // multi-band
    MultiGroup(Group),
    MultiScan,
    MultiOpen(usize),
    // tune
    TuneInput(String),
    TuneSubmit,
    TuneStep(u64),
    TuneNudge(i32),
    TuneResetBest,
    TuneFromBand,
    // cable / coax
    CoaxSelected(CoaxChoice),
    CustomVf(String),
    MeasCal(CalChoice),
    CableMeasure,
    CoaxLen(String),
    CoaxMeasureOpen,
    CoaxMeasureShort,
    CoaxReset,
    CoaxUseVf,
    // calibration
    CalPresetSel(CalPreset),
    CalStart(String),
    CalStop(String),
    CalPoints(usize),
    CalAvg(usize),
    CalMeasure(Standard),
    CalSave,
    CalRedo,
    CalDelete(usize),
    CalExport,
    CalImport,
    ExportTo(Option<std::path::PathBuf>),
    CalExportTo(Option<std::path::PathBuf>),
    CalImportFrom(Vec<std::path::PathBuf>),
    // saved
    SavedCompare(u32),
    SavedDelete(u32),
    // settings
    SetTheme(ThemeKind),
    SetZ75(bool),
    SetRegion(Region),
    SetMetres(bool),
    SetPoints(usize),
    SetAverage(usize),
    SetMultiPoints(usize),
    SetSpikeRepair(bool),
    SetDemoLoad(DemoLoad),
    Key(KeyAction),
}

pub struct App {
    pub settings: Settings,
    pub cals: Vec<CalSlot>,
    pub saved: Vec<SavedResult>,
    pub screen: Screen,
    pub show_help: bool,
    pub status: String,
    pub error: bool,

    cmd: Option<Sender<Cmd>>,
    pub ports: Vec<String>,
    pub port: Option<String>,
    pub device: Option<DeviceInfo>,
    pub connecting: bool,
    /// Port the worker is waiting for after the VNA was switched off or unplugged.
    pub reconnecting: Option<String>,
    pending: Option<(u64, Purpose)>,
    queued: Option<Purpose>,
    next_id: u64,
    pub running: bool,
    pub demo_load: DemoLoad,

    // antenna check
    pub band: usize,
    pub mode: Mode,
    pub target: f64,
    pub target_input: String,
    pub live: Option<LiveSweep>,
    pub live_cal: Option<usize>,
    pub cal_pick: CalPick,
    pub compare: Option<u32>,
    pub ant_chart: ChartData,

    // charts
    pub chart_kind: ChartKind,
    pub marker: Option<f64>,
    pub chart_custom: bool,
    pub chart_start: String,
    pub chart_stop: String,
    pub chart_range: (f64, f64),
    pub chart: ChartData,

    // multi-band
    pub multi_group: Group,
    pub multi_rows: Vec<(usize, MultiState)>,
    pub multi_pos: Option<usize>,

    // tune
    pub tune_freq: f64,
    pub tune_input: String,
    pub tune_step: u64,
    pub tune: Option<TuneValues>,
    pub tune_best: f64,
    pub tune_cal: Option<usize>,

    // cable / coax
    pub meas_cal: Option<usize>,
    pub custom_vf_input: String,
    pub cable: Option<CableResult>,
    pub cable_err: Option<String>,
    pub coax_len: String,
    pub coax_open: Option<(Vec<f64>, Vec<C64>)>,
    pub coax_short: Option<(Vec<f64>, Vec<C64>)>,
    pub coax_result: Option<CoaxResult>,

    // calibration
    pub cal_preset: CalPreset,
    pub cal_start: String,
    pub cal_stop: String,
    pub cal_points: usize,
    pub cal_avg: usize,
    pub cal_meas: CalMeasurements,
    pub cal_busy: Option<Standard>,
    pub cal_warning: Option<String>,
    pub cal_armed: bool,
    pub cal_done: Option<String>,
    pub cal_delete_armed: Option<usize>,

    // saved
    pub saved_delete_armed: Option<u32>,

    // file dialogs (run on their own thread)
    tasks: Vec<Task<Message>>,
    export_body: Option<String>,
    pub dialog_open: bool,
}

impl App {
    fn new() -> (Self, Task<Message>) {
        let settings = storage::load_settings();
        let cals = storage::load_cals();
        let saved = storage::load_saved();
        let band = settings
            .last_band
            .as_deref()
            .and_then(bands::by_name)
            .unwrap_or(5);
        let ports = vna::list_ports();
        let port = vna::guess_port()
            .or_else(|| settings.last_port.clone().filter(|p| ports.contains(p)))
            .or_else(|| ports.first().cloned());
        let target = bands::center(band, settings.region);
        let mut app = App {
            cal_points: settings.cal_points,
            cal_avg: settings.cal_average,
            custom_vf_input: settings
                .custom_vf
                .map(|v| format!("{v:.2}"))
                .unwrap_or_default(),
            settings,
            cals,
            saved,
            screen: Screen::Antenna,
            show_help: false,
            status: "Not connected. Plug in the SAA2 and press CONNECT, or try DEMO.".into(),
            error: false,
            cmd: None,
            ports,
            port,
            device: None,
            connecting: false,
            reconnecting: None,
            pending: None,
            queued: None,
            next_id: 1,
            running: true,
            demo_load: DemoLoad::Antenna,
            band,
            mode: Mode::Band,
            target,
            target_input: fmt::mhz(target),
            live: None,
            live_cal: None,
            cal_pick: CalPick::Auto,
            compare: None,
            ant_chart: ChartData::default(),
            chart_kind: ChartKind::Swr,
            marker: None,
            chart_custom: false,
            chart_start: "1.0".into(),
            chart_stop: "30.0".into(),
            chart_range: (1e6, 30e6),
            chart: ChartData::default(),
            multi_group: Group::Hf,
            multi_rows: vec![],
            multi_pos: None,
            tune_freq: target,
            tune_input: fmt::mhz(target),
            tune_step: if target >= 100e6 { 100_000 } else { 10_000 },
            tune: None,
            tune_best: f64::INFINITY,
            tune_cal: None,
            meas_cal: None,
            cable: None,
            cable_err: None,
            coax_len: String::new(),
            coax_open: None,
            coax_short: None,
            coax_result: None,
            cal_preset: CalPreset::HfAll,
            cal_start: "1.0".into(),
            cal_stop: "30.0".into(),
            cal_meas: CalMeasurements::default(),
            cal_busy: None,
            cal_warning: None,
            cal_armed: false,
            cal_done: None,
            cal_delete_armed: None,
            saved_delete_armed: None,
            tasks: Vec::new(),
            export_body: None,
            dialog_open: false,
        };
        app.meas_cal = app.default_meas_cal();
        app.refresh_charts();
        (app, Task::none())
    }

    fn title(&self) -> String {
        format!("DipStick-Software — {}", self.screen.title())
    }

    fn subscription(&self) -> Subscription<Message> {
        Subscription::batch([
            Subscription::run(vna::subscription_stream).map(Message::Worker),
            iced::event::listen_with(key_map),
            iced::window::close_requests().map(Message::CloseRequested),
        ])
    }

    pub fn colors(&self) -> theme::Colors {
        theme::colors(self.settings.theme)
    }

    pub fn z_ref(&self) -> f64 {
        if self.settings.z75 {
            75.0
        } else {
            50.0
        }
    }

    pub fn band_edges(&self) -> (f64, f64) {
        bands::edges(self.band, self.settings.region)
    }

    fn info(&mut self, s: impl Into<String>) {
        self.status = s.into();
        self.error = false;
    }

    fn fail(&mut self, s: impl Into<String>) {
        self.status = s.into();
        self.error = true;
    }

    fn persist_settings(&mut self) {
        if let Err(e) = storage::save_settings(&self.settings) {
            self.fail(format!("Could not save settings: {e}"));
        }
    }

    fn persist_cals(&mut self) {
        if let Err(e) = storage::save_cals(&self.cals) {
            self.fail(format!("Could not save calibrations: {e}"));
        }
    }

    fn persist_saved(&mut self) {
        if let Err(e) = storage::save_saved(&self.saved) {
            self.fail(format!("Could not save results: {e}"));
        }
    }

    fn send(&self, c: Cmd) {
        if let Some(tx) = &self.cmd {
            let _ = tx.send(c);
        }
    }

    pub fn demo_mode(&self) -> bool {
        self.device.as_ref().is_some_and(|d| d.demo)
    }

    pub fn connected(&self) -> bool {
        self.device.is_some()
    }

    pub fn busy(&self) -> bool {
        self.pending.is_some() || self.queued.is_some()
    }

    // ------------------------------------------------------------ sweep plans

    /// The sweep range for the live screens and the calibration it uses.
    /// The calibration to use for a sweep over `view`, honouring the header's CAL selection.
    pub fn pick_cal(&self, view: (f64, f64), band: Option<(f64, f64)>) -> Option<usize> {
        let demo = self.demo_mode();
        match &self.cal_pick {
            CalPick::Auto => cal::find_slot(&self.cals, view, band, demo),
            CalPick::Off => None,
            CalPick::Slot(n) => self
                .cals
                .iter()
                .position(|s| &s.name == n && s.demo == demo)
                .filter(|&i| self.cals[i].start <= view.1 && self.cals[i].stop >= view.0),
        }
    }

    pub fn cal_pick_options(&self) -> Vec<CalPick> {
        let demo = self.demo_mode();
        let mut v = vec![CalPick::Auto, CalPick::Off];
        v.extend(
            self.cals
                .iter()
                .filter(|s| s.demo == demo)
                .map(|s| CalPick::Slot(s.name.clone())),
        );
        v
    }

    pub fn live_plan(&self) -> ((f64, f64), Option<usize>) {
        let custom = self.screen == Screen::Charts && self.chart_custom;
        let view = if custom {
            self.chart_range
        } else {
            bands::view(self.band, self.settings.region)
        };
        let band = (!custom).then(|| self.band_edges());
        let slot = self.pick_cal(view, band);
        let view = match slot {
            Some(i) if !self.cals[i].covers(view.0, view.1) => {
                let s = &self.cals[i];
                (view.0.max(s.start), view.1.min(s.stop))
            }
            _ => view,
        };
        (view, slot)
    }

    pub fn cal_range(&self) -> Option<(f64, f64)> {
        let r = match self.cal_preset {
            CalPreset::HfAll => (1.5e6, 31e6),
            CalPreset::VhfUhf => (45e6, 475e6),
            CalPreset::Lora => (800e6, 1000e6),
            CalPreset::Ghz => (1e9, 3e9),
            CalPreset::Full => (vna::MIN_HZ, vna::MAX_HZ),
            CalPreset::BandOnly => bands::view(self.band, self.settings.region),
            CalPreset::Custom => (
                fmt::parse_freq(&self.cal_start)?,
                fmt::parse_freq(&self.cal_stop)?,
            ),
        };
        (r.0 >= vna::MIN_HZ && r.1 <= vna::MAX_HZ && r.1 > r.0).then_some(r)
    }

    pub fn cal_name(&self) -> String {
        match self.cal_preset {
            CalPreset::HfAll => "HF ALL".into(),
            CalPreset::VhfUhf => "VHF/UHF".into(),
            CalPreset::Lora => "LoRa/33cm".into(),
            CalPreset::Ghz => "1-3 GHz".into(),
            CalPreset::Full => "FULL".into(),
            CalPreset::BandOnly => format!("Band {}", bands::BANDS[self.band].name),
            CalPreset::Custom => match self.cal_range() {
                Some((a, b)) => format!("Custom {}-{} MHz", fmt::mhz(a), fmt::mhz(b)),
                None => "Custom".into(),
            },
        }
    }

    fn default_meas_cal(&self) -> Option<usize> {
        let demo = self.demo_mode();
        self.cals
            .iter()
            .position(|s| s.demo == demo && s.covers(3e6, 28e6))
            .or_else(|| self.cals.iter().position(|s| s.demo == demo))
    }

    fn request(&mut self, purpose: Purpose) -> bool {
        let s = &self.settings;
        let (start, stop, points, average, std) = match purpose {
            Purpose::Live => {
                let ((a, b), slot) = self.live_plan();
                self.live_cal = slot;
                (a, b, s.points, s.average, None)
            }
            Purpose::Multi(row) => {
                let (a, b) = bands::edges(self.multi_rows[row].0, s.region);
                (a, b, s.multi_points, 1, None)
            }
            Purpose::Tune => {
                self.tune_cal = self.pick_cal((self.tune_freq, self.tune_freq), None);
                (self.tune_freq, self.tune_freq, 10, s.average, None)
            }
            Purpose::Cal(st) => {
                let Some((a, b)) = self.cal_range() else {
                    self.fail("Calibration range is not valid (50 kHz – 3 GHz, start < stop).");
                    return false;
                };
                let d = match st {
                    Standard::Open => DemoLoad::Open,
                    Standard::Short => DemoLoad::Short,
                    Standard::Load => DemoLoad::Load,
                };
                (a, b, self.cal_points, self.cal_avg, Some(d))
            }
            Purpose::Cable | Purpose::CoaxOpen | Purpose::CoaxShort => {
                let demo = self.demo_mode();
                let Some(slot) = self
                    .meas_cal
                    .and_then(|i| self.cals.get(i))
                    .filter(|s| s.demo == demo)
                else {
                    self.fail("Needs a calibration first: run CALIBRATE (HF ALL is a good start).");
                    return false;
                };
                let d = match purpose {
                    Purpose::CoaxShort => Some(DemoLoad::ShortedCoax),
                    _ if self.device.as_ref().is_some_and(|d| d.demo)
                        && matches!(self.demo_load, DemoLoad::Antenna) =>
                    {
                        Some(DemoLoad::OpenCoax)
                    }
                    _ => None,
                };
                (
                    slot.start,
                    slot.stop,
                    slot.freqs.len(),
                    self.cal_avg.max(s.average),
                    d,
                )
            }
        };
        let id = self.next_id;
        self.next_id += 1;
        self.pending = Some((id, purpose));
        self.send(Cmd::Sweep(SweepReq {
            id,
            start,
            stop,
            points,
            average,
            demo_standard: std,
        }));
        true
    }

    /// Decides what to sweep next. Called after every update.
    fn kick(&mut self) {
        if self.pending.is_some() || !self.connected() {
            return;
        }
        if let Some(p) = self.queued.take() {
            self.request(p);
            return;
        }
        match self.screen {
            Screen::Multi => {
                while let Some(pos) = self.multi_pos {
                    if pos >= self.multi_rows.len() {
                        self.multi_pos = None;
                        self.info(
                            "Multi-band scan finished. Select a band to open it in Antenna Check.",
                        );
                        break;
                    }
                    let (lo, hi) = bands::edges(self.multi_rows[pos].0, self.settings.region);
                    // Real hardware sends data corrected by the VNA's own calibration, so an
                    // uncalibrated band is still scanned (shown as rough). Demo data is not.
                    if self.demo_mode() && self.pick_cal((lo, hi), None).is_none() {
                        self.multi_rows[pos].1 = MultiState::NoCal;
                        self.multi_pos = Some(pos + 1);
                        continue;
                    }
                    self.request(Purpose::Multi(pos));
                    break;
                }
            }
            s if s.live() && self.running => {
                let p = if s == Screen::Tune {
                    Purpose::Tune
                } else {
                    Purpose::Live
                };
                self.request(p);
            }
            _ => {}
        }
    }

    fn correct(&self, slot: Option<usize>, raw: &RawSweep) -> Vec<C64> {
        match slot.and_then(|i| self.cals.get(i)) {
            Some(s) => s.apply(&raw.freqs, &raw.s11),
            None => raw.s11.clone(),
        }
    }

    fn on_sweep(&mut self, purpose: Purpose, raw: RawSweep) {
        match purpose {
            Purpose::Live => {
                let slot = self.live_cal.filter(|i| *i < self.cals.len());
                let g50 = self.correct(slot, &raw);
                let z = self.z_ref();
                let gref: Vec<C64> = g50.iter().map(|g| analysis::rereference(*g, z)).collect();
                let band = (!(self.screen == Screen::Charts && self.chart_custom))
                    .then(|| self.band_edges());
                let result = analysis::analyze_antenna(&raw.freqs, &gref, &g50, band, self.target);
                self.live = Some(LiveSweep {
                    freqs: raw.freqs,
                    g50,
                    gref,
                    calibrated: slot.is_some(),
                    result,
                });
                self.refresh_charts();
            }
            Purpose::Multi(row) => {
                let b = self.multi_rows[row].0;
                let (lo, hi) = bands::edges(b, self.settings.region);
                let slot = self.pick_cal((lo, hi), None);
                let g50 = self.correct(slot, &raw);
                let z = self.z_ref();
                let (mut best, mut at) = (f64::INFINITY, raw.freqs.first().copied().unwrap_or(0.0));
                for (i, g) in g50.iter().enumerate() {
                    let s = analysis::swr(analysis::rereference(*g, z));
                    if s < best {
                        best = s;
                        at = raw.freqs[i];
                    }
                }
                self.multi_rows[row].1 = MultiState::Done {
                    swr: best,
                    freq: at,
                    rough: slot.is_none(),
                };
                self.multi_pos = Some(row + 1);
            }
            Purpose::Tune => {
                let g50 = self.correct(self.tune_cal, &raw);
                let z = self.z_ref();
                let gref: Vec<C64> = g50.iter().map(|g| analysis::rereference(*g, z)).collect();
                self.tune = TuneValues::from_gammas(&gref, &g50);
                if let Some(t) = &self.tune {
                    if t.swr < self.tune_best {
                        self.tune_best = t.swr;
                    }
                }
            }
            Purpose::Cal(st) => {
                self.cal_busy = None;
                if self.cal_meas.freqs != raw.freqs {
                    self.cal_meas = CalMeasurements {
                        freqs: raw.freqs.clone(),
                        ..Default::default()
                    };
                }
                self.cal_meas.set(st, raw.s11);
                self.cal_armed = false;
                self.cal_warning = self.cal_meas.check();
                match &self.cal_warning {
                    Some(w) => self.fail(w.clone()),
                    None => self.info(format!("{} measured.", st.name())),
                }
            }
            Purpose::Cable => {
                let g50 = self.correct(self.meas_cal, &raw);
                let vf = self.current_vf();
                self.cable = analysis::analyze_cable(&raw.freqs, &g50, vf);
                self.cable_err = match &self.cable {
                    None => Some("Couldn't tell: too few points.".into()),
                    Some(c) if c.loaded => Some("Far end loaded: disconnect the antenna / load and leave the far end open.".into()),
                    Some(c) if c.alias => Some("Too long for this sweep: phase wraps between points. Use a calibration with more points or a narrower range.".into()),
                    _ => None,
                };
                self.info("Cable measured.");
            }
            Purpose::CoaxOpen | Purpose::CoaxShort => {
                let g50 = self.correct(self.meas_cal, &raw);
                if purpose == Purpose::CoaxOpen {
                    self.coax_open = Some((raw.freqs, g50));
                    self.coax_short = None;
                    self.coax_result = None;
                    self.info("OPEN measured. Now short the far end and press MEASURE SHORT.");
                } else {
                    self.coax_short = Some((raw.freqs, g50));
                    self.compute_coax();
                }
            }
        }
    }

    fn compute_coax(&mut self) {
        let (Some((fo, go)), Some((_, gs))) = (&self.coax_open, &self.coax_short) else {
            return;
        };
        if go.len() != gs.len() {
            self.fail("OPEN and SHORT sweeps differ. Measure both again.");
            return;
        }
        let z0 = analysis::coax_z0(go, gs);
        let delay = analysis::analyze_cable(fo, go, 0.66)
            .map(|c| c.delay)
            .unwrap_or(0.0);
        let len = fmt::parse_freq_free(&self.coax_len).map(|v| {
            if self.settings.metres {
                v
            } else {
                v / 3.28084
            }
        });
        let vf = len.and_then(|l| (delay > 0.0).then(|| l / (analysis::C0 * delay / 2.0)));
        self.coax_result = Some(CoaxResult {
            z0,
            delay,
            vf,
            length_m: len,
        });
        if z0.is_none() {
            self.fail("Couldn't tell the impedance: try a calibration range where the cable is longer than 1/8 wave.");
        } else {
            self.info("Coax test done.");
        }
    }

    pub fn current_vf(&self) -> f64 {
        match self.settings.custom_vf {
            Some(v) => v,
            None => analysis::COAX[self.settings.coax_index.min(analysis::COAX.len() - 1)].1,
        }
    }

    pub fn refresh_charts(&mut self) {
        let (lo, hi) = self.band_edges();
        let name = bands::BANDS[self.band].name.to_string();
        let compare = self
            .compare
            .and_then(|seq| self.saved.iter().find(|s| s.seq == seq))
            .map(|s| (s.f0, s.f1, s.curve.clone()));
        let base = match &self.live {
            Some(l) => ChartData {
                freqs: l.freqs.clone(),
                g50: l.g50.clone(),
                swr: l.result.as_ref().map(|r| r.swr.clone()).unwrap_or_default(),
                dip: l
                    .result
                    .as_ref()
                    .filter(|r| !r.no_load && !r.flat)
                    .map(|r| r.dip_freq),
                ..Default::default()
            },
            None => ChartData::default(),
        };
        let custom = self.chart_custom;
        self.ant_chart = ChartData {
            band: Some((lo, hi, name.clone())),
            target: Some(self.target),
            compare: compare.clone(),
            fixed_top: Some(4.0),
            z_ref: self.z_ref(),
            ..base.clone()
        };
        self.chart = ChartData {
            band: (!custom).then_some((lo, hi, name)),
            target: (!custom).then_some(self.target),
            compare: if custom { None } else { compare },
            marker: Some(
                self.marker
                    .or(base.dip)
                    .unwrap_or_else(|| base.freqs.first().copied().unwrap_or(0.0)),
            ),
            fixed_top: None,
            z_ref: self.z_ref(),
            ..base
        };
    }

    fn set_band(&mut self, b: usize) {
        self.band = b;
        if bands::target(b, self.settings.region, self.mode).is_none() {
            self.mode = Mode::Band;
        }
        self.reset_target();
        self.live = None;
        self.marker = None;
        if let Some(seq) = self.compare {
            if self
                .saved
                .iter()
                .find(|s| s.seq == seq)
                .map(|s| s.band.as_str())
                != Some(bands::BANDS[b].name)
            {
                self.compare = None;
            }
        }
        self.settings.last_band = Some(bands::BANDS[b].name.to_string());
        self.persist_settings();
        self.refresh_charts();
    }

    fn reset_target(&mut self) {
        self.target = bands::target(self.band, self.settings.region, self.mode)
            .unwrap_or_else(|| bands::center(self.band, self.settings.region));
        self.target_input = fmt::mhz(self.target);
        self.reanalyze();
    }

    /// Re-runs the analysis on the last sweep (after a target or reference change).
    fn reanalyze(&mut self) {
        let band =
            (!(self.screen == Screen::Charts && self.chart_custom)).then(|| self.band_edges());
        let z = self.z_ref();
        if let Some(l) = &mut self.live {
            l.gref = l.g50.iter().map(|g| analysis::rereference(*g, z)).collect();
            l.result = analysis::analyze_antenna(&l.freqs, &l.gref, &l.g50, band, self.target);
        }
        self.refresh_charts();
    }

    fn set_tune_freq(&mut self, f: f64) {
        self.tune_freq = f.clamp(vna::MIN_HZ, vna::MAX_HZ);
        self.tune_input = fmt::mhz(self.tune_freq);
        self.tune = None;
        self.tune_best = f64::INFINITY;
    }

    fn export(&mut self, s1p: bool) {
        let Some(l) = &self.live else {
            self.fail("Nothing to export yet.");
            return;
        };
        let (ext, body) = if s1p {
            ("s1p", storage::s1p(&l.freqs, &l.g50))
        } else {
            let swr: Vec<f64> = l
                .result
                .as_ref()
                .map(|r| r.swr.clone())
                .unwrap_or_else(|| l.gref.iter().map(|g| analysis::swr(*g)).collect());
            ("csv", storage::csv(&l.freqs, &l.g50, &swr))
        };
        let name = format!(
            "{}_{}.{ext}",
            bands::BANDS[self.band].name.replace(' ', "_"),
            storage::now()
        );
        self.export_body = Some(body);
        self.open_dialog(true, Some(name), ext, Message::ExportTo);
    }

    /// Shows a file dialog on its own thread. A dialog run on the UI thread blocks the
    /// event loop, and shell extensions in some folders then hang ("Working on it…").
    /// Multi-file open dialog on its own thread (see `open_dialog`).
    fn open_files_dialog(
        &mut self,
        label: &'static str,
        exts: &'static [&'static str],
        done: fn(Vec<std::path::PathBuf>) -> Message,
    ) {
        if self.dialog_open {
            return;
        }
        self.dialog_open = true;
        self.tasks.push(Task::perform(
            async move {
                let (tx, rx) = iced::futures::channel::oneshot::channel();
                std::thread::spawn(move || {
                    let d = rfd::FileDialog::new()
                        .add_filter(label, exts)
                        .add_filter("All files", &["*"]);
                    let _ = tx.send(d.pick_files().unwrap_or_default());
                });
                rx.await.unwrap_or_default()
            },
            done,
        ));
    }

    /// Imports one file; returns how many calibrations it held and an optional warning.
    fn import_cal_file(&mut self, p: &std::path::Path) -> Result<(usize, Option<String>), String> {
        let text = std::fs::read_to_string(p).map_err(|e| e.to_string())?;
        let mut warn = None;
        let v: Vec<CalSlot> = if text.trim_start().starts_with("calFileVersion") {
            let stem = p
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default();
            let (slot, w) = cal::parse_nanovna_qt(&text, &format!("QT {stem}"))?;
            warn = w;
            vec![slot]
        } else {
            serde_json::from_str(&text)
                .map_err(|e| format!("not a calibration backup or NanoVNA-QT .cal ({e})"))?
        };
        let n = v.len();
        for s in v {
            if let Some(i) = self
                .cals
                .iter()
                .position(|c| c.name == s.name && c.demo == s.demo)
            {
                self.cals[i] = s;
            } else {
                self.cals.push(s);
            }
        }
        Ok((n, warn))
    }

    fn open_dialog(
        &mut self,
        save: bool,
        name: Option<String>,
        ext: &'static str,
        done: fn(Option<std::path::PathBuf>) -> Message,
    ) {
        if self.dialog_open {
            return;
        }
        self.dialog_open = true;
        self.tasks.push(Task::perform(
            async move {
                let (tx, rx) = iced::futures::channel::oneshot::channel();
                std::thread::spawn(move || {
                    let mut d = rfd::FileDialog::new()
                        .add_filter(ext, &[ext])
                        .add_filter("All files", &["*"]);
                    if let Some(n) = name {
                        d = d.set_file_name(n);
                    }
                    let _ = tx.send(if save { d.save_file() } else { d.pick_file() });
                });
                rx.await.ok().flatten()
            },
            done,
        ));
    }

    fn update(&mut self, msg: Message) -> Task<Message> {
        self.handle(msg);
        self.kick();
        Task::batch(std::mem::take(&mut self.tasks))
    }

    fn handle(&mut self, msg: Message) {
        use Message::*;
        match msg {
            Worker(ev) => match ev {
                vna::Event::Ready(tx) => {
                    self.cmd = Some(tx);
                    self.send(Cmd::SetDemoLoad(self.demo_load));
                }
                vna::Event::Connected(info) => {
                    self.connecting = false;
                    self.info(format!("Connected: {}", info.describe()));
                    if !info.demo {
                        self.settings.last_port = Some(info.port.clone());
                        self.persist_settings();
                    }
                    if let Some(p) = self.reconnecting.take() {
                        self.info(format!("VNA is back on {p}: reconnected, carrying on."));
                    }
                    self.device = Some(info);
                    self.pending = None;
                    self.live = None;
                    self.meas_cal = self.default_meas_cal();
                }
                vna::Event::Lost { port, reason } => {
                    self.connecting = false;
                    self.device = None;
                    self.pending = None;
                    self.queued = None;
                    self.cal_busy = None;
                    self.multi_pos = None;
                    self.fail(format!(
                        "VNA lost ({reason}). Switched off or unplugged? Waiting for {port}: it reconnects by itself."
                    ));
                    self.reconnecting = Some(port);
                }
                vna::Event::Disconnected(err) => {
                    self.connecting = false;
                    self.device = None;
                    self.pending = None;
                    self.queued = None;
                    self.cal_busy = None;
                    self.multi_pos = None;
                    match err {
                        Some(e) => self.fail(e),
                        None => self.info("Disconnected."),
                    }
                }
                vna::Event::Swept { id, data } => {
                    if let Some((pid, purpose)) = self.pending {
                        if pid == id {
                            self.pending = None;
                            self.on_sweep(purpose, data);
                        }
                    }
                }
                vna::Event::SweepFailed { id, err } => {
                    if let Some((pid, purpose)) = self.pending {
                        if pid == id {
                            self.pending = None;
                            if let Purpose::Cal(_) = purpose {
                                self.cal_busy = None;
                            }
                            if let Purpose::Multi(r) = purpose {
                                self.multi_rows[r].1 = MultiState::Failed;
                                self.multi_pos = Some(r + 1);
                            }
                            self.fail(format!("Sweep failed: {err}"));
                        }
                    }
                }
            },
            RefreshPorts => {
                self.ports = vna::list_ports();
                if self.port.as_ref().is_none_or(|p| !self.ports.contains(p)) {
                    self.port = vna::guess_port().or_else(|| self.ports.first().cloned());
                }
                self.info(format!("{} serial port(s) found.", self.ports.len()));
            }
            PortSelected(p) => self.port = Some(p),
            Connect => match {
                self.reconnecting = None;
                self.port.clone()
            } {
                Some(p) => {
                    self.connecting = true;
                    self.info(format!("Connecting to {p}…"));
                    self.send(Cmd::Connect(p));
                }
                None => self.fail("No serial port selected. Plug in the SAA2 and press ⟳."),
            },
            ConnectDemo => {
                self.send(Cmd::ConnectDemo);
            }
            Disconnect => {
                self.reconnecting = None;
                vna::ABORT.store(true, std::sync::atomic::Ordering::Relaxed);
                self.send(Cmd::Disconnect);
            }
            CloseRequested(_) => {
                // Hand the VNA back to its own screen and close the port before exiting.
                vna::ABORT.store(true, std::sync::atomic::Ordering::Relaxed);
                if let Some(tx) = &self.cmd {
                    let (ack_tx, ack_rx) = std::sync::mpsc::channel();
                    if tx.send(Cmd::Shutdown(ack_tx)).is_ok() {
                        let _ = ack_rx.recv_timeout(std::time::Duration::from_secs(5));
                    }
                }
                self.cmd = None;
                self.device = None;
                self.tasks.push(iced::exit());
            }
            Nav(s) => {
                if s == Screen::Tune && self.screen != Screen::Tune {
                    self.handle(TuneFromBand);
                }
                if s == Screen::Charts || self.screen == Screen::Charts {
                    // view may change between band and custom ranges
                    self.live = None;
                }
                self.screen = s;
                self.cal_delete_armed = None;
                self.saved_delete_armed = None;
                if s == Screen::Multi && self.multi_rows.is_empty() {
                    self.fill_multi_rows();
                }
                self.refresh_charts();
            }
            ToggleHelp => self.show_help = !self.show_help,
            SetCalPick(p) => {
                self.info(match &p {
                    CalPick::Auto => {
                        "Calibration: AUTO (the narrowest one covering each sweep).".to_string()
                    }
                    CalPick::Off => "Calibration: OFF (the VNA's own correction only).".to_string(),
                    CalPick::Slot(n) => {
                        format!("Calibration: {n} (sweeps are limited to its range).")
                    }
                });
                self.cal_pick = p;
                self.live = None;
                self.tune = None;
                self.tune_best = f64::INFINITY;
                self.refresh_charts();
            }
            ToggleRun => self.running = !self.running,
            SingleSweep => {
                self.queued = Some(if self.screen == Screen::Tune {
                    Purpose::Tune
                } else {
                    Purpose::Live
                });
            }
            BandSelected(b) => self.set_band(b.0),
            BandStep(d) => {
                let n = bands::BANDS.len() as i32;
                self.set_band(((self.band as i32 + d).rem_euclid(n)) as usize);
            }
            ModeSelected(m) => {
                if bands::target(self.band, self.settings.region, m).is_some() {
                    self.mode = m;
                    self.reset_target();
                } else {
                    self.fail(format!(
                        "{} is not used on {}.",
                        m.name(),
                        bands::BANDS[self.band].name
                    ));
                }
            }
            CycleMode => {
                self.mode = bands::next_mode(self.band, self.settings.region, self.mode);
                self.reset_target();
            }
            TargetInput(s) => self.target_input = s,
            TargetSubmit => match fmt::parse_freq(&self.target_input) {
                Some(f) if f < 10e3 => self.fail("Too low: 10 kHz or more"),
                Some(f) if f > vna::MAX_HZ => self.fail("Too high for the SAA2 (3 GHz max)"),
                Some(f) => {
                    let (a, b) = self.live_plan().0;
                    if f < a || f > b {
                        self.fail("Outside this band's sweep");
                    } else {
                        self.target = f;
                        self.target_input = fmt::mhz(f);
                        self.info(format!("Target {}", fmt::freq(f)));
                        self.reanalyze();
                    }
                }
                None => self.fail("Type a frequency, e.g. 14.2 or 7100k"),
            },
            TargetReset => self.reset_target(),
            TargetNudge(d) => {
                let (lo, hi) = self.band_edges();
                let (a, b) = self.live_plan().0;
                self.target = (self.target + d as f64 * (hi - lo) / 50.0).clamp(a, b);
                self.target_input = fmt::mhz(self.target);
                self.reanalyze();
            }
            TargetClick(f) => {
                self.target = f;
                self.target_input = fmt::mhz(f);
                self.reanalyze();
            }
            SaveResult => self.save_result(),
            ClearCompare => {
                self.compare = None;
                self.refresh_charts();
            }
            ExportS1p => self.export(true),
            ExportCsv => self.export(false),
            SetChart(k) => self.chart_kind = k,
            Marker(f) => {
                self.marker = Some(f);
                self.refresh_charts();
            }
            MarkerToDip => {
                self.marker = None;
                self.refresh_charts();
            }
            ChartCustom(b) => {
                self.chart_custom = b;
                self.live = None;
                self.marker = None;
                self.refresh_charts();
            }
            ChartStart(s) => self.chart_start = s,
            ChartStop(s) => self.chart_stop = s,
            ChartApply => match (
                fmt::parse_freq(&self.chart_start),
                fmt::parse_freq(&self.chart_stop),
            ) {
                (Some(a), Some(b)) if b > a && a >= vna::MIN_HZ && b <= vna::MAX_HZ => {
                    self.chart_range = (a, b);
                    self.live = None;
                    self.marker = None;
                    self.refresh_charts();
                    if cal::find_slot(&self.cals, (a, b), None, self.demo_mode()).is_none() {
                        self.fail("No calibration covers this whole range: the sweep is clipped to the best one, or shown raw.");
                    }
                }
                _ => self.fail("Range must be 0.05 – 3000 MHz with start < stop."),
            },
            MultiGroup(g) => {
                self.multi_group = g;
                self.fill_multi_rows();
            }
            MultiScan => {
                if !self.connected() {
                    self.fail("Connect first.");
                } else {
                    self.fill_multi_rows();
                    self.multi_pos = Some(0);
                    self.info("Scanning bands…");
                }
            }
            MultiOpen(b) => {
                self.set_band(b);
                self.screen = Screen::Antenna;
            }
            TuneInput(s) => self.tune_input = s,
            TuneSubmit => match fmt::parse_freq(&self.tune_input) {
                Some(f) if (vna::MIN_HZ..=vna::MAX_HZ).contains(&f) => self.set_tune_freq(f),
                _ => self.fail("Type a frequency between 0.05 and 3000 MHz."),
            },
            TuneStep(s) => self.tune_step = s,
            TuneNudge(d) => self.set_tune_freq(self.tune_freq + d as f64 * self.tune_step as f64),
            TuneResetBest => self.tune_best = f64::INFINITY,
            TuneFromBand => {
                let f = self
                    .live
                    .as_ref()
                    .and_then(|l| l.result.as_ref())
                    .filter(|r| !r.no_load && !r.flat && r.dip_pos == analysis::DipPos::Inside)
                    .map(|r| r.dip_freq)
                    .unwrap_or(self.target);
                self.set_tune_freq(f);
                self.tune_step = if f >= 100e6 { 100_000 } else { 10_000 };
            }
            CoaxSelected(c) => {
                match c.0 {
                    Some(i) => {
                        self.settings.coax_index = i;
                        self.settings.custom_vf = None;
                    }
                    None => {
                        self.settings.custom_vf =
                            Some(fmt::parse_vf(&self.custom_vf_input).unwrap_or(0.66));
                        self.custom_vf_input = format!("{:.2}", self.settings.custom_vf.unwrap());
                    }
                }
                self.persist_settings();
                self.recompute_cable_length();
            }
            CustomVf(s) => {
                self.custom_vf_input = s;
                if let Some(v) = fmt::parse_vf(&self.custom_vf_input) {
                    self.settings.custom_vf = Some(v);
                    self.persist_settings();
                    self.recompute_cable_length();
                }
            }
            MeasCal(c) => self.meas_cal = Some(c.0),
            CableMeasure => {
                if !self.connected() {
                    self.fail("Connect first.");
                } else {
                    self.cable = None;
                    self.cable_err = None;
                    self.info("Measuring…");
                    self.queued = Some(Purpose::Cable);
                }
            }
            CoaxLen(s) => {
                self.coax_len = s;
                self.compute_coax();
            }
            CoaxMeasureOpen => {
                if self.connected() {
                    self.info("Measuring OPEN…");
                    self.queued = Some(Purpose::CoaxOpen);
                } else {
                    self.fail("Connect first.");
                }
            }
            CoaxMeasureShort => {
                if self.coax_open.is_none() {
                    self.fail("Measure the OPEN cable first.");
                } else if self.connected() {
                    self.info("Measuring SHORT…");
                    self.queued = Some(Purpose::CoaxShort);
                }
            }
            CoaxReset => {
                self.coax_open = None;
                self.coax_short = None;
                self.coax_result = None;
            }
            CoaxUseVf => {
                if let Some(vf) = self.coax_result.as_ref().and_then(|r| r.vf) {
                    let v = vf.clamp(0.30, 0.99);
                    self.settings.custom_vf = Some(v);
                    self.custom_vf_input = format!("{v:.2}");
                    self.persist_settings();
                    self.info(format!("Cable Check now uses custom VF {v:.2}."));
                }
            }
            CalPresetSel(p) => {
                self.cal_preset = p;
                self.cal_reset();
            }
            CalStart(s) => {
                self.cal_start = s;
                self.cal_reset();
            }
            CalStop(s) => {
                self.cal_stop = s;
                self.cal_reset();
            }
            CalPoints(n) => {
                self.cal_points = n;
                self.settings.cal_points = n;
                self.persist_settings();
                self.cal_reset();
            }
            CalAvg(n) => {
                self.cal_avg = n;
                self.settings.cal_average = n;
                self.persist_settings();
            }
            CalMeasure(st) => {
                if !self.connected() {
                    self.fail("Connect first.");
                } else if self.cal_range().is_none() {
                    self.fail("Calibration range is not valid.");
                } else {
                    self.cal_done = None;
                    self.cal_busy = Some(st);
                    self.info(format!("Measuring {}…", st.name()));
                    self.queued = Some(Purpose::Cal(st));
                }
            }
            CalSave => self.cal_save(),
            CalRedo => {
                self.cal_reset();
                self.cal_done = None;
            }
            CalDelete(i) => {
                if self.cal_delete_armed == Some(i) {
                    if i < self.cals.len() {
                        let s = self.cals.remove(i);
                        if self.cal_pick == CalPick::Slot(s.name.clone()) {
                            self.cal_pick = CalPick::Auto;
                        }
                        self.persist_cals();
                        self.info(format!("Deleted calibration {}.", s.name));
                        self.meas_cal = self.default_meas_cal();
                        self.live = None;
                    }
                    self.cal_delete_armed = None;
                } else {
                    self.cal_delete_armed = Some(i);
                    self.fail("Press DELETE again to remove this calibration.");
                }
            }
            CalExport => self.open_dialog(
                true,
                Some("dipstick-calibrations.json".into()),
                "json",
                Message::CalExportTo,
            ),
            CalImport => self.open_files_dialog(
                "Calibrations (.json backup, NanoVNA-QT .cal)",
                &["json", "cal"],
                Message::CalImportFrom,
            ),
            ExportTo(p) => {
                self.dialog_open = false;
                if let (Some(p), Some(body)) = (p, self.export_body.take()) {
                    match std::fs::write(&p, body) {
                        Ok(_) => self.info(format!("Saved {}", p.display())),
                        Err(e) => self.fail(format!("Export failed: {e}")),
                    }
                }
            }
            CalExportTo(p) => {
                self.dialog_open = false;
                if let Some(p) = p {
                    match serde_json::to_string_pretty(&self.cals)
                        .map_err(|e| e.to_string())
                        .and_then(|s| std::fs::write(&p, s).map_err(|e| e.to_string()))
                    {
                        Ok(_) => self.info(format!(
                            "Backed up {} calibration(s) to {}",
                            self.cals.len(),
                            p.display()
                        )),
                        Err(e) => self.fail(format!("Backup failed: {e}")),
                    }
                }
            }
            CalImportFrom(paths) => {
                self.dialog_open = false;
                let (mut ok, mut errs) = (0, vec![]);
                for p in &paths {
                    let fname = p
                        .file_name()
                        .map(|f| f.to_string_lossy().to_string())
                        .unwrap_or_default();
                    match self.import_cal_file(p) {
                        Ok((n, w)) => {
                            ok += n;
                            if let Some(w) = w {
                                errs.push(format!("{fname} imported but check it: {w}"));
                            }
                        }
                        Err(e) => errs.push(format!("{fname}: {e}")),
                    }
                }
                if ok > 0 {
                    self.persist_cals();
                    self.meas_cal = self.default_meas_cal();
                    self.live = None;
                }
                if errs.is_empty() {
                    if ok > 0 {
                        self.info(format!("Imported {ok} calibration(s)."));
                    }
                } else {
                    self.fail(format!("Imported {ok}. {}", errs.join(" · ")));
                }
            }
            SavedCompare(seq) => {
                if let Some(s) = self.saved.iter().find(|s| s.seq == seq).cloned() {
                    if let Some(b) = bands::by_name(&s.band) {
                        self.set_band(b);
                    }
                    self.compare = Some(seq);
                    self.screen = Screen::Antenna;
                    self.refresh_charts();
                }
            }
            SavedDelete(seq) => {
                if self.saved_delete_armed == Some(seq) {
                    self.saved.retain(|s| s.seq != seq);
                    if self.compare == Some(seq) {
                        self.compare = None;
                    }
                    self.persist_saved();
                    self.saved_delete_armed = None;
                    self.info("Deleted.");
                } else {
                    self.saved_delete_armed = Some(seq);
                    self.fail("Press DELETE again to remove this result.");
                }
            }
            SetTheme(t) => {
                self.settings.theme = t;
                self.persist_settings();
                self.refresh_charts();
            }
            SetZ75(b) => {
                self.settings.z75 = b;
                self.persist_settings();
                self.tune_best = f64::INFINITY;
                self.reanalyze();
            }
            SetRegion(r) => {
                self.settings.region = r;
                self.persist_settings();
                let b = self.band;
                self.set_band(b);
            }
            SetMetres(b) => {
                self.settings.metres = b;
                self.persist_settings();
            }
            SetPoints(n) => {
                self.settings.points = n;
                self.persist_settings();
            }
            SetAverage(n) => {
                self.settings.average = n;
                self.persist_settings();
            }
            SetMultiPoints(n) => {
                self.settings.multi_points = n;
                self.persist_settings();
            }
            SetSpikeRepair(b) => {
                self.settings.spike_repair = b;
                self.persist_settings();
            }
            SetDemoLoad(l) => {
                self.demo_load = l;
                self.send(Cmd::SetDemoLoad(l));
            }
            Key(k) => match (self.screen, k) {
                (Screen::Antenna | Screen::Charts, KeyAction::Left) => self.handle(TargetNudge(-1)),
                (Screen::Antenna | Screen::Charts, KeyAction::Right) => self.handle(TargetNudge(1)),
                (Screen::Antenna | Screen::Charts, KeyAction::Up) => self.handle(BandStep(1)),
                (Screen::Antenna | Screen::Charts, KeyAction::Down) => self.handle(BandStep(-1)),
                (Screen::Antenna, KeyAction::Mode) => self.handle(CycleMode),
                (Screen::Antenna, KeyAction::Save) => self.handle(SaveResult),
                (Screen::Tune, KeyAction::Left | KeyAction::Down) => self.handle(TuneNudge(-1)),
                (Screen::Tune, KeyAction::Right | KeyAction::Up) => self.handle(TuneNudge(1)),
                (_, KeyAction::Run) => self.handle(ToggleRun),
                _ => {}
            },
        }
    }

    fn recompute_cable_length(&mut self) {
        let vf = self.current_vf();
        if let Some(c) = &mut self.cable {
            c.length_m = analysis::C0 * vf * c.delay / 2.0;
        }
    }

    fn fill_multi_rows(&mut self) {
        self.multi_pos = None;
        self.multi_rows = bands::BANDS
            .iter()
            .enumerate()
            .filter(|(_, b)| b.group == self.multi_group)
            .map(|(i, _)| (i, MultiState::Pending))
            .collect();
    }

    fn cal_reset(&mut self) {
        self.cal_meas = CalMeasurements::default();
        self.cal_warning = None;
        self.cal_armed = false;
    }

    fn cal_save(&mut self) {
        if !self.cal_meas.complete() {
            self.fail("Measure OPEN, SHORT and LOAD first.");
            return;
        }
        let name = self.cal_name();
        let demo = self.demo_mode();
        let existing = self
            .cals
            .iter()
            .position(|c| c.name == name && c.demo == demo);
        if existing.is_some() && !self.cal_armed {
            self.cal_armed = true;
            self.fail(format!(
                "Replaces the existing '{name}' calibration. Press SAVE again."
            ));
            return;
        }
        let band = (self.cal_preset == CalPreset::BandOnly)
            .then(|| bands::BANDS[self.band].name.to_string());
        let Some(slot) =
            self.cal_meas
                .solve(&name, band, self.settings.spike_repair, self.demo_mode())
        else {
            self.fail("Calibration could not be computed.");
            return;
        };
        match existing {
            Some(i) => self.cals[i] = slot,
            None => self.cals.push(slot),
        }
        self.persist_cals();
        if !self.error {
            self.info(format!("Calibration '{name}' saved."));
        }
        self.cal_done = Some(name);
        self.cal_armed = false;
        self.cal_meas = CalMeasurements::default();
        self.meas_cal = self
            .meas_cal
            .filter(|i| *i < self.cals.len())
            .or_else(|| self.default_meas_cal());
        self.live = None;
    }

    fn save_result(&mut self) {
        let Some(l) = &self.live else {
            self.fail("Nothing to save yet.");
            return;
        };
        let Some(r) = &l.result else { return };
        if r.no_load {
            self.fail("Nothing connected: cannot save.");
            return;
        }
        let seq = self.saved.iter().map(|s| s.seq).max().unwrap_or(0) + 1;
        let rec = SavedResult {
            seq,
            band: bands::BANDS[self.band].name.to_string(),
            swr: r.dip_swr,
            dip_freq: r.dip_freq,
            f0: *l.freqs.first().unwrap(),
            f1: *l.freqs.last().unwrap(),
            curve: r
                .swr
                .iter()
                .map(|s| if s.is_finite() { s.min(99.0) } else { 99.0 })
                .collect(),
            created: storage::now(),
        };
        self.saved.push(rec);
        while self.saved.len() > storage::SAVED_MAX {
            let oldest = self
                .saved
                .iter()
                .enumerate()
                .min_by_key(|(_, s)| s.seq)
                .map(|(i, _)| i)
                .unwrap();
            self.saved.remove(oldest);
        }
        self.persist_saved();
        self.info(format!(
            "Saved as #{seq}. Use SAVED → COMPARE to lay it under a live sweep."
        ));
    }
}

fn key_map(ev: iced::Event, status: iced::event::Status, _w: iced::window::Id) -> Option<Message> {
    use iced::keyboard::{key::Named, Event as K, Key};
    if status == iced::event::Status::Captured {
        return None;
    }
    let iced::Event::Keyboard(K::KeyPressed { key, modifiers, .. }) = ev else {
        return None;
    };
    if modifiers.control() || modifiers.alt() {
        return None;
    }
    let a = match key.as_ref() {
        Key::Named(Named::ArrowLeft) => KeyAction::Left,
        Key::Named(Named::ArrowRight) => KeyAction::Right,
        Key::Named(Named::ArrowUp) | Key::Named(Named::PageUp) => KeyAction::Up,
        Key::Named(Named::ArrowDown) | Key::Named(Named::PageDown) => KeyAction::Down,
        Key::Named(Named::Space) => KeyAction::Run,
        Key::Character("m") => KeyAction::Mode,
        Key::Character("s") => KeyAction::Save,
        _ => return None,
    };
    Some(Message::Key(a))
}
