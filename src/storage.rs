//! Persistence: settings, calibration slots and saved results, as JSON files in a
//! `dipstick-data` folder next to the executable.

use crate::bands::Region;
use crate::cal::CalSlot;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const SAVED_MAX: usize = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ThemeKind {
    #[default]
    Dt,
    Night,
    Day,
    Phosphor,
    CbSafe,
}

impl ThemeKind {
    pub const ALL: [ThemeKind; 5] = [
        ThemeKind::Dt,
        ThemeKind::Night,
        ThemeKind::Day,
        ThemeKind::Phosphor,
        ThemeKind::CbSafe,
    ];
}

impl std::fmt::Display for ThemeKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            ThemeKind::Dt => "DT (black & yellow)",
            ThemeKind::Night => "NIGHT (red)",
            ThemeKind::Day => "DAY (white & blue)",
            ThemeKind::Phosphor => "PHOSPHOR (green)",
            ThemeKind::CbSafe => "CB SAFE (colour-blind safe)",
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: ThemeKind,
    pub z75: bool,
    pub region: Region,
    pub metres: bool,
    pub points: usize,
    pub cal_points: usize,
    pub average: usize,
    pub cal_average: usize,
    pub coax_index: usize,
    pub custom_vf: Option<f64>,
    pub last_band: Option<String>,
    pub last_port: Option<String>,
    pub spike_repair: bool,
    pub multi_points: usize,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            theme: ThemeKind::Dt,
            z75: false,
            region: Region::R2,
            metres: true,
            points: 201,
            cal_points: 401,
            average: 1,
            cal_average: 4,
            coax_index: 0,
            custom_vf: None,
            last_band: Some("20m".into()),
            last_port: None,
            spike_repair: false,
            multi_points: 51,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedResult {
    pub seq: u32,
    pub band: String,
    pub swr: f64,
    pub dip_freq: f64,
    pub f0: f64,
    pub f1: f64,
    pub curve: Vec<f64>,
    pub created: u64,
}

pub fn data_dir() -> PathBuf {
    let base = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."));
    let d = base.join("dipstick-data");
    let _ = std::fs::create_dir_all(&d);
    d
}

fn load<T: for<'de> Deserialize<'de> + Default>(name: &str) -> T {
    std::fs::read_to_string(data_dir().join(name))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn store<T: Serialize>(name: &str, v: &T) -> Result<(), String> {
    let s = serde_json::to_string_pretty(v).map_err(|e| e.to_string())?;
    let p = data_dir().join(name);
    let tmp = p.with_extension("tmp");
    std::fs::write(&tmp, s).map_err(|e| format!("write {}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, &p).map_err(|e| format!("rename {}: {e}", p.display()))
}

pub fn load_settings() -> Settings {
    load("settings.json")
}
pub fn save_settings(s: &Settings) -> Result<(), String> {
    store("settings.json", s)
}
pub fn load_cals() -> Vec<CalSlot> {
    load("calibrations.json")
}
pub fn save_cals(c: &[CalSlot]) -> Result<(), String> {
    store("calibrations.json", &c)
}
pub fn load_saved() -> Vec<SavedResult> {
    load("saved_results.json")
}
pub fn save_saved(c: &[SavedResult]) -> Result<(), String> {
    store("saved_results.json", &c)
}

pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Touchstone S1P (RI format, 50 Ω).
pub fn s1p(freqs: &[f64], g: &[num_complex::Complex64]) -> String {
    let mut s = String::from("! Exported by DipStick-Software\n# HZ S RI R 50\n");
    for (f, v) in freqs.iter().zip(g) {
        s.push_str(&format!("{:.0} {:.9} {:.9}\n", f, v.re, v.im));
    }
    s
}

pub fn csv(freqs: &[f64], g: &[num_complex::Complex64], swr: &[f64]) -> String {
    let mut s = String::from("freq_hz,gamma_re,gamma_im,swr,r_ohm,x_ohm,return_loss_db\n");
    for i in 0..freqs.len() {
        let z = crate::analysis::g2z(g[i]);
        let rl = crate::analysis::return_loss_db(swr[i]).unwrap_or(80.0);
        s.push_str(&format!(
            "{:.0},{:.9},{:.9},{:.4},{:.3},{:.3},{:.2}\n",
            freqs[i], g[i].re, g[i].im, swr[i], z.re, z.im, rl
        ));
    }
    s
}
