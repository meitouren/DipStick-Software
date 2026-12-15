//! DipStick analysis: dip finding, 2:1 bandwidth, ratings, trim hints, tune values,
//! cable length / loss and coax Z0 (ports of dt_analyzer.c logic).

use num_complex::Complex64 as C64;
use std::f64::consts::PI;

pub const C0: f64 = 299_792_458.0;
pub const SWR_OK: f64 = 2.0;
pub const FLAT_DELTA: f64 = 0.05;
/// SWR above this at the dip means nothing useful is connected (open / short).
pub const NO_LOAD_SWR: f64 = 50.0;

/// Re-reference a 50 Ω reflection coefficient to another port impedance.
pub fn rereference(g: C64, z: f64) -> C64 {
    if (z - 50.0).abs() < 1e-9 {
        return g;
    }
    let zl = g2z(g);
    (zl - z) / (zl + z)
}

/// Γ (50 Ω) → Z in ohms.
pub fn g2z(g: C64) -> C64 {
    let one = C64::new(1.0, 0.0);
    let d = one - g;
    if d.norm() < 1e-12 {
        return C64::new(1e9, 0.0);
    }
    50.0 * (one + g) / d
}

pub fn swr(g: C64) -> f64 {
    let m = g.norm();
    if m >= 0.999_999 {
        f64::INFINITY
    } else {
        (1.0 + m) / (1.0 - m)
    }
}

pub fn return_loss_db(swr: f64) -> Option<f64> {
    let g = (swr - 1.0) / (swr + 1.0);
    (g > 0.0001).then(|| -20.0 * g.log10())
}

pub fn stars(s: f64) -> u8 {
    if !(s < 3.005) {
        0
    } else if s < 1.205 {
        5
    } else if s < 1.505 {
        4
    } else if s < 2.005 {
        3
    } else if s < 2.505 {
        2
    } else {
        1
    }
}

pub fn nearest_index(freqs: &[f64], f: f64) -> usize {
    let n = freqs.len();
    if n < 2 {
        return 0;
    }
    let (f0, f1) = (freqs[0], freqs[n - 1]);
    let i = ((f - f0) * (n - 1) as f64 / (f1 - f0)).round();
    i.clamp(0.0, (n - 1) as f64) as usize
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DipPos {
    Inside,
    BelowSweep,
    AboveSweep,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Trim {
    OnTarget,
    Shorten { pct: f64 },
    Lengthen { pct: f64 },
    Outside,
}

#[derive(Debug, Clone)]
pub struct AntennaResult {
    pub no_load: bool,
    pub flat: bool,
    pub swr: Vec<f64>,
    pub dip_swr: f64,
    pub dip_freq: f64,
    pub dip_pos: DipPos,
    pub dip_index: usize,
    pub bw: Option<(f64, f64, bool, bool)>, // lo, hi, clipped lo, clipped hi
    pub edge_swr: Option<(f64, f64)>,
    pub target_swr: f64,
    pub target_z: C64,
    pub stars: u8,
    pub trim: Option<Trim>,
}

/// Linear interpolation of where SWR crosses `level` between points i (inside) and j (outside).
fn cross(freqs: &[f64], s: &[f64], i: usize, j: usize, level: f64) -> f64 {
    let (si, sj) = (s[i], s[j]);
    let t = if (sj - si).abs() > 1e-12 && sj.is_finite() {
        ((level - si) / (sj - si)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    freqs[i] + t * (freqs[j] - freqs[i])
}

pub fn analyze_antenna(
    freqs: &[f64],
    g_ref: &[C64],
    g50: &[C64],
    band: Option<(f64, f64)>,
    target: f64,
) -> Option<AntennaResult> {
    let n = freqs.len();
    if n < 3 {
        return None;
    }
    let s: Vec<f64> = g_ref.iter().map(|g| swr(*g)).collect();
    let (mut imin, mut smin, mut smax) = (0, f64::INFINITY, 0.0f64);
    for (i, &v) in s.iter().enumerate() {
        if v < smin {
            smin = v;
            imin = i;
        }
        if v.is_finite() {
            smax = smax.max(v);
        }
    }
    let no_load = !(smin < NO_LOAD_SWR);
    let flat = !no_load && (smax - smin) < FLAT_DELTA;
    let step = (freqs[n - 1] - freqs[0]) / (n - 1) as f64;
    let mut dip_freq = freqs[imin];
    let dip_pos = if imin == 0 {
        DipPos::BelowSweep
    } else if imin == n - 1 {
        DipPos::AboveSweep
    } else {
        let (y0, y1, y2) = (s[imin - 1], smin, s[imin + 1]);
        let den = y0 - 2.0 * y1 + y2;
        if den > 0.0 && den.is_finite() {
            let d = 0.5 * (y0 - y2) / den;
            if d > -0.5 && d < 0.5 {
                dip_freq += d * step;
            }
        }
        DipPos::Inside
    };
    let bw = (smin <= SWR_OK).then(|| {
        let mut lo = imin;
        while lo > 0 && s[lo - 1] <= SWR_OK {
            lo -= 1;
        }
        let mut hi = imin;
        while hi < n - 1 && s[hi + 1] <= SWR_OK {
            hi += 1;
        }
        let flo = if lo == 0 {
            freqs[0]
        } else {
            cross(freqs, &s, lo, lo - 1, SWR_OK)
        };
        let fhi = if hi == n - 1 {
            freqs[n - 1]
        } else {
            cross(freqs, &s, hi, hi + 1, SWR_OK)
        };
        (flo, fhi, lo == 0, hi == n - 1)
    });
    let edge_swr = band.map(|(lo, hi)| (s[nearest_index(freqs, lo)], s[nearest_index(freqs, hi)]));
    let ti = nearest_index(freqs, target);
    let target_swr = s[ti];
    let ok = !no_load && !flat;
    let trim = ok.then(|| {
        if dip_pos != DipPos::Inside {
            Trim::Outside
        } else {
            let pct = (dip_freq / target - 1.0).abs() * 100.0;
            if pct < 0.3 {
                Trim::OnTarget
            } else if dip_freq < target {
                Trim::Shorten { pct }
            } else {
                Trim::Lengthen { pct }
            }
        }
    });
    Some(AntennaResult {
        no_load,
        flat,
        dip_swr: smin,
        dip_freq,
        dip_pos,
        dip_index: imin,
        bw,
        edge_swr,
        target_swr,
        target_z: g2z(g50[ti]),
        stars: if ok { stars(target_swr) } else { 0 },
        trim,
        swr: s,
    })
}

// ------------------------------------------------------------------ tune mode

#[derive(Debug, Clone, Copy)]
pub struct TuneValues {
    pub swr: f64,
    pub z: C64,
    pub rl_db: Option<f64>,
}

impl TuneValues {
    pub fn from_gammas(g_ref: &[C64], g50: &[C64]) -> Option<Self> {
        if g_ref.is_empty() {
            return None;
        }
        let k = g_ref.len() as f64;
        let gr: C64 = g_ref.iter().sum::<C64>() / k;
        let g5: C64 = g50.iter().sum::<C64>() / k;
        let s = swr(gr);
        Some(TuneValues {
            swr: s,
            z: g2z(g5),
            rl_db: return_loss_db(s),
        })
    }

    /// ("SERIES L", "1.234 µH") or ("SERIES C", "56.7 pF") or ("SERIES L/C", "resonant")
    pub fn series_lc(&self, f: f64) -> (&'static str, String) {
        let x = self.z.im;
        let w = 2.0 * PI * f;
        if x.abs() < 0.5 {
            ("SERIES L / C", "resonant".into())
        } else if x > 0.0 {
            let nh = x / w * 1e9;
            (
                "SERIES L",
                if nh >= 1000.0 {
                    format!("{:.3} µH", nh / 1000.0)
                } else {
                    format!("{nh:.1} nH")
                },
            )
        } else {
            let pf = 1e12 / (w * x.abs());
            (
                "SERIES C",
                if pf >= 1000.0 {
                    format!("{:.3} nF", pf / 1000.0)
                } else {
                    format!("{pf:.1} pF")
                },
            )
        }
    }

    pub fn mag_phase_q(&self) -> (f64, f64, f64) {
        let (r, x) = (self.z.re, self.z.im);
        let mag = (r * r + x * x).sqrt();
        let ph = x.atan2(r).to_degrees();
        let q = if r > 0.01 { x.abs() / r } else { 999.0 };
        (mag, ph, q)
    }
}

/// DipStick meter position 0..1 for an SWR (1 → 0, 3+ → 1).
pub fn meter_x(s: f64) -> f64 {
    if s <= 1.0 {
        0.0
    } else if !(s < 3.0) {
        1.0
    } else {
        (s - 1.0) / (s + 1.0) * 2.0
    }
}

// ----------------------------------------------------------------- cable check

#[derive(Debug, Clone)]
pub struct CableResult {
    /// Round trip delay, seconds.
    pub delay: f64,
    pub length_m: f64,
    pub shorted: bool,
    pub loaded: bool,
    pub alias: bool,
    pub freqs: Vec<f64>,
    pub mags: Vec<f64>,
}

impl CableResult {
    /// One-way loss in dB at f: −10·log10(|Γ|) averaged over 5 points.
    pub fn loss_at(&self, f: f64) -> Option<f64> {
        let n = self.freqs.len();
        if n == 0 || f < self.freqs[0] || f > self.freqs[n - 1] {
            return None;
        }
        let i = nearest_index(&self.freqs, f);
        let lo = i.saturating_sub(2);
        let hi = (i + 2).min(n - 1);
        let m = self.mags[lo..=hi].iter().sum::<f64>() / (hi - lo + 1) as f64;
        Some(-10.0 * m.clamp(1e-4, 1.0).log10())
    }
}

pub fn analyze_cable(freqs: &[f64], g50: &[C64], vf: f64) -> Option<CableResult> {
    let n = freqs.len();
    if n < 5 {
        return None;
    }
    let mut ph = Vec::with_capacity(n);
    let mut alias = false;
    let mut prev = g50[0].arg();
    let mut off = 0.0;
    ph.push(prev);
    for g in &g50[1..] {
        let a = g.arg();
        let mut d = a - prev;
        while d > PI {
            d -= 2.0 * PI;
            off -= 2.0 * PI;
        }
        while d < -PI {
            d += 2.0 * PI;
            off += 2.0 * PI;
        }
        if d.abs() > 0.75 * PI {
            alias = true;
        }
        prev = a;
        ph.push(a + off);
    }
    // least squares: phase = slope * fMHz + intercept
    let xs: Vec<f64> = freqs.iter().map(|f| f / 1e6).collect();
    let mx = xs.iter().sum::<f64>() / n as f64;
    let my = ph.iter().sum::<f64>() / n as f64;
    let (mut sxy, mut sxx) = (0.0, 0.0);
    for i in 0..n {
        sxy += (xs[i] - mx) * (ph[i] - my);
        sxx += (xs[i] - mx) * (xs[i] - mx);
    }
    let slope = sxy / sxx;
    let mut icpt = my - slope * mx;
    icpt = (icpt + PI).rem_euclid(2.0 * PI) - PI;
    let delay = (-slope / (2.0 * PI) * 1e-6).max(0.0);
    let mags: Vec<f64> = g50.iter().map(|g| g.norm()).collect();
    let mean = mags.iter().sum::<f64>() / n as f64;
    Some(CableResult {
        delay,
        length_m: C0 * vf * delay / 2.0,
        shorted: !(-PI / 2.0..=PI / 2.0).contains(&icpt),
        loaded: mean < 0.3,
        alias,
        freqs: freqs.to_vec(),
        mags,
    })
}

/// Coax types and velocity factors (DipStick list).
pub static COAX: &[(&str, f64)] = &[
    ("RG-58", 0.66),
    ("RG-8X", 0.78),
    ("RG-213", 0.66),
    ("LMR-240", 0.84),
    ("LMR-400", 0.85),
    ("RG-174", 0.66),
    ("RG-316", 0.69),
    ("RG-6", 0.85),
    ("RG-59", 0.66),
];

/// Loss table bands (name, Hz).
pub static LOSS_TABLE: &[(&str, f64)] = &[
    ("160m", 1.85e6),
    ("80m", 3.65e6),
    ("40m", 7.15e6),
    ("20m", 14.175e6),
    ("15m", 21.225e6),
    ("10m", 28.5e6),
    ("6m", 50.3e6),
    ("2m", 146e6),
    ("1.25m", 223.5e6),
    ("70cm", 440e6),
    ("LoRa 868", 868e6),
    ("LoRa 915", 915e6),
];

/// Characteristic impedance from open and short readings: Zo·Zs = Z0².
pub fn coax_z0(g_open: &[C64], g_short: &[C64]) -> Option<f64> {
    let pairs: Vec<(f64, f64)> = g_open
        .iter()
        .zip(g_short)
        .map(|(o, s)| (g2z(*o).norm(), g2z(*s).norm()))
        .collect();
    for ratio in [10.0, 100.0] {
        let vals: Vec<f64> = pairs
            .iter()
            .filter(|(mo, ms)| *mo >= 1e-3 && *ms >= mo / ratio && *ms <= mo * ratio)
            .map(|(mo, ms)| (mo * ms).sqrt())
            .collect();
        if vals.len() >= 5 {
            return Some(vals.iter().sum::<f64>() / vals.len() as f64);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dip_and_bw() {
        let freqs: Vec<f64> = (0..101).map(|i| 13.8e6 + i as f64 * 8e3).collect();
        // series RLC resonant at 14.2 MHz, R = 50
        let g: Vec<C64> = freqs
            .iter()
            .map(|&f| {
                let w = 2.0 * PI * f;
                let w0 = 2.0 * PI * 14.2e6;
                let l = 10.0 * 50.0 / w0;
                let c = 1.0 / (w0 * w0 * l);
                let z = C64::new(50.0, w * l - 1.0 / (w * c));
                (z - 50.0) / (z + 50.0)
            })
            .collect();
        let r = analyze_antenna(&freqs, &g, &g, Some((14.0e6, 14.35e6)), 14.25e6).unwrap();
        assert!((r.dip_freq - 14.2e6).abs() < 10e3, "{}", r.dip_freq);
        assert!(r.dip_swr < 1.05);
        assert!(r.bw.is_some());
        assert!(matches!(r.trim, Some(Trim::Shorten { .. })));
    }

    #[test]
    fn cable_length() {
        let vf = 0.66;
        let len = 10.0;
        let freqs: Vec<f64> = (0..201).map(|i| 1e6 + i as f64 * 0.15e6).collect();
        let g: Vec<C64> = freqs
            .iter()
            .map(|&f| {
                let beta = 2.0 * PI * f / (vf * C0);
                C64::from_polar(0.9, -2.0 * beta * len)
            })
            .collect();
        let r = analyze_cable(&freqs, &g, vf).unwrap();
        assert!((r.length_m - len).abs() < 0.05, "{}", r.length_m);
        assert!(!r.shorted);
    }
}
