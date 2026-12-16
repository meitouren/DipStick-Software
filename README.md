# DipStick-Software

A Windows desktop antenna analyzer for the **S-A-A-2 / NanoVNA V2_2** running
**DiSlord's firmware**, with the screens and workflow of HamRadioDude's
[NanoVNA-DipStick](https://github.com/HamRadioDude/NanoVNA-DipStick) firmware.
It is written in Rust with [iced](https://iced.rs).

**Why it exists:** DipStick is a great antenna-tuning UI, but it is firmware for the NanoVNA-H / H4 and
NanoVNA-F. There is no DipStick for the 2.8" S-A-A-2 (NanoVNA V2_2) running DiSlord's firmware. So this
project brings DipStick to the PC instead. Plug the SAA2 in over USB and use the same screens on a big
display, with no reflashing.

![Antenna Check on LTE 700 with a 4G antenna](docs/antenna-check.jpg)

The VNA does the sweeping. The PC does the calibration and all the DipStick analysis: SWR at your
target frequency, star rating, SHORTEN / LENGTHEN trim hints, 2:1 bandwidth, cable length and loss,
coax impedance, and more.

## Features

| Screen | What it does |
|---|---|
| **Antenna Check** | Shows the SWR at the target frequency with GOOD / OK / HIGH and a 0–5 star rating. Also shows the best SWR and where it is, the impedance at the target, the 2:1 width, and the SWR at both band edges. The trim hint says SHORTEN or LENGTHEN by x.x %. Mode targets (CW, DIGITAL, SSB, AM, FM) follow ITU region 1, 2 or 3. The SWR graph shades the band and marks the 2:1 line, the target and the dip. Click the graph to move the target. |
| **Multi-band** | Scans a whole group of bands (HF, VHF/UHF, LoRa/ISM, other services, cellular 2G/4G) and shows the best SWR and its frequency on each band. |
| **Tune Mode** | Live readings at one frequency: SWR, best SWR since you arrived, an SWR meter, R ± jX, the series L or C, return loss, \|Z\|, phase and Q. |
| **Charts** | SWR, Smith chart and R + jX, with a marker you can click or drag. Sweep a band or any custom range. |
| **Cable Check** | Cable length from the round-trip delay, whether the far end is open or shorted, warnings for a loaded or too-long cable, a list of coax types with their velocity factors (or a custom one), and a loss table by band. |
| **Coax Test** | Finds the impedance (Z0) of an unknown coax from an open and a shorted reading. If you type the real length, it also finds the velocity factor. |
| **Calibrate** | OPEN / SHORT / LOAD wizard for HF ALL, VHF/UHF, LoRa/33 cm, 1–3 GHz, FULL, this band only, or a custom range. It warns about wrong parts and asks before overwriting. Back up / restore, and import of **NanoVNA-QT `.cal` files**. |
| **Saved Results** | Keeps the newest 10 results. COMPARE lays a saved curve under a live sweep. |
| **Settings** | 5 themes (DT, NIGHT, DAY, PHOSPHOR, CB SAFE), 50 / 75 Ω reference, ITU region, metres / feet, sweep points, averaging. |

Also:
* **Calibration selector in the header.** It shows which calibration is in use and lets you switch it
  while sweeping: AUTO (narrowest covering), OFF, or any saved one.
* **S1P / CSV export.**
* **DEMO mode:** a simulated antenna or coax, so you can try the app without hardware.
* **Keyboard:** ←/→ target or tune step · ↑/↓ band · M mode · S save · Space run/pause · `?` button for help on each screen.

## Hardware and firmware

Tested with an S-A-A-2 V2.2 board running DiSlord's SAA2 firmware (build `SAA2-251029`, v1.4.05).
It shows up on USB as a Cypress serial port, VID:PID `04B4:0008`.

DiSlord's SAA2 firmware has no text console (`scan`, `data`, …) on USB, only the NanoVNA V2 binary
register protocol. The app:

* writes `sweepStartHz` (0x00), `sweepStepHz` (0x10), `sweepPoints` (0x20) and `valuesPerFrequency` (0x22),
* clears the FIFO (0x30) and reads 32-byte records with `READFIFO` (0x18),
* uses S11 = rev0 / fwd0 from port 1 (CH0, the SMA marked **①**).

While the app sweeps, the VNA's own screen shows **USB MODE**. DISCONNECT, or closing the app, writes
register 0x26 = 2 (`20 26 02`), which returns the VNA to its normal screen and releases the COM port.

Measured on real hardware:
* About 10 ms per point: 101 points ≈ 1 s, 201 ≈ 2 s, 1024 ≈ 10.7 s.
* USB data already carries the VNA's own correction, so readings with no app calibration are "rough", not useless.
  Calibrating at the end of your test cable removes the cable and its ripple.
* The Cypress driver rejects the Windows flush call; the app ignores that error.
* Power-off / unplug detection: a USB error, COM31 disappearing, or two sweep timeouts in a row.
  When idle, the app checks every 2 s (port list, plus an ID read once the VNA is in USB mode).
  It then shows **WAITING FOR COM31** and reconnects by itself when the VNA is switched back on.

## Build and run

You need the [Rust toolchain](https://rustup.rs) (1.92 or newer).

```powershell
git clone https://github.com/LanXchester/DipStick-Software.git
cd DipStick-Software
cargo run --release
```

The program is `target\release\DipStick-Software.exe`. Settings, calibrations and saved results are kept
in `dipstick-data\`, next to the exe.

USB check without the GUI (start MHz, stop MHz, points):

```powershell
cargo run --release --bin probe -- COM31 1 30 11
```

## First use

1. Plug in the SAA2, press ⟳, pick its COM port, then press **CONNECT**.
2. **CALIBRATE** → choose a range (HF ALL is a good start) → connect OPEN, SHORT and LOAD at the end of
   your test cable and press MEASURE for each → **SAVE CALIBRATION**.
3. **ANTENNA CHECK** → pick a band, then trim until the hint says **✓ ON TARGET**.

## Using NanoVNA-QT calibrations

CALIBRATE → **RESTORE / IMPORT .cal…** accepts NanoVNA-QT (`vna_qt`) `.cal` files, several at once.
The app reads the raw `open1`, `short1` and `load1` sections (port-1 SOL), solves them with ideal
standards, and saves each one as `QT <file name>`. A file without port-1 SOL sections is refused.
A file whose OPEN and SHORT readings don't sit opposite each other imports with a warning.

## Project layout

```
src/main.rs      app state, sweep scheduling, messages
src/ui.rs        all screens
src/charts.rs    SWR / Smith / R+jX canvases and the SWR meter
src/vna.rs       SAA2 USB protocol, worker thread, demo simulator
src/cal.rs       SOL calibration, interpolation, NanoVNA-QT import
src/analysis.rs  DipStick maths: dip, 2:1 width, ratings, trim, tune, cable, coax Z0
src/bands.rs     band plans, ITU region edges, mode targets
src/storage.rs   settings / calibrations / saved results (JSON), S1P and CSV export
src/theme.rs     the five DipStick colour themes
src/bin/probe.rs console USB probe
```

Tests: `cargo test`. To check real NanoVNA-QT files:
`$env:QT_CAL_DIR="<folder>"; cargo test real_qt_files -- --ignored --nocapture`.

## Credits

* [NanoVNA-DipStick](https://github.com/HamRadioDude/NanoVNA-DipStick) by HamRadioDude
  (GPL-3.0). This app's screen design, band plans, mode targets, ratings and analysis formulas come from it.
* DiSlord's NanoVNA / SAA2 firmware.
* The NanoVNA V2 USB protocol, as documented in the NanoVNA V2 user manual.

## License

[GPL-3.0-or-later](LICENSE).
