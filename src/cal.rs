//! One-port SOL (short / open / load) calibration, stored per frequency range,
//! with linear interpolation of the error terms for any sweep inside the range.

use num_complex::Complex64 as C64;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalSlot {
    pub name: String,
    pub start: f64,
    pub stop: f64,
    pub freqs: Vec<f64>,
    /// Directivity
    pub e00: Vec<C64>,
    /// Source match
    pub e11: Vec<C64>,
    /// Reflection tracking (e10·e01)
    pub er: Vec<C64>,
    /// Unix seconds when it was made.
    pub created: u64,
    /// Band this "band only" calibration was made for.
    #[serde(default)]
    pub band: Option<String>,
    /// Made with the demo simulator: never used on real hardware.
    #[serde(default)]
    pub demo: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standard {
    Open,
    Short,
    Load,
}

impl Standard {
    pub const ALL: [Standard; 3] = [Standard::Open, Standard::Short, Standard::Load];
    pub fn name(self) -> &'static str {
        match self {
            Standard::Open => "OPEN",
            Standard::Short => "SHORT",
            Standard::Load => "LOAD",
        }
    }
}

/// Raw readings for the three standards, all on the same frequency grid.
#[derive(Debug, Clone, Default)]
pub struct CalMeasurements {
    pub freqs: Vec<f64>,
    pub open: Option<Vec<C64>>,
    pub short: Option<Vec<C64>>,
    pub load: Option<Vec<C64>>,
}

impl CalMeasurements {
    pub fn get(&self, s: Standard) -> Option<&Vec<C64>> {
        match s {
            Standard::Open => self.open.as_ref(),
            Standard::Short => self.short.as_ref(),
            Standard::Load => self.load.as_ref(),
        }
    }
    pub fn set(&mut self, s: Standard, v: Vec<C64>) {
        match s {
            Standard::Open => self.open = Some(v),
            Standard::Short => self.short = Some(v),
            Standard::Load => self.load = Some(v),
        }
    }
    pub fn complete(&self) -> bool {
        self.open.is_some() && self.short.is_some() && self.load.is_some()
    }

    /// Sanity check of the three readings against each other. With raw data the
    /// absolute values mean little, but the three standards must be far apart:
    /// for a reflectometer |O−S| ≈ 2|O−L| ≈ 2|S−L|.
    pub fn check(&self) -> Option<String> {
        let med = |a: &Vec<C64>, b: &Vec<C64>| {
            let mut d: Vec<f64> = a.iter().zip(b).map(|(x, y)| (x - y).norm()).collect();
            d.sort_by(|x, y| x.partial_cmp(y).unwrap());
            d[d.len() / 2]
        };
        let (o, s, l) = (self.open.as_ref(), self.short.as_ref(), self.load.as_ref());
        let pairs = [
            (o, s, "OPEN and SHORT match", "REDO OPEN or SHORT"),
            (o, l, "OPEN and LOAD match", "OPEN read like a LOAD"),
            (s, l, "SHORT and LOAD match", "SHORT read like a LOAD"),
        ];
        let mut ds = vec![];
        for (a, b, msg, hint) in pairs {
            if let (Some(a), Some(b)) = (a, b) {
                ds.push((med(a, b), msg, hint));
            }
        }
        let max = ds.iter().map(|d| d.0).fold(0.0, f64::max);
        for (d, msg, hint) in &ds {
            if *d < 0.15 * max.max(1e-12) || *d < 1e-6 {
                return Some(format!(
                    "{msg} — {hint}. Was the same part connected twice?"
                ));
            }
        }
        if let (Some(o), Some(s), Some(l)) = (o, s, l) {
            let os = med(o, s);
            let ol = med(o, l);
            let sl = med(s, l);
            if os < 1.2 * ol.max(sl) {
                return Some(
                    "OPEN/SHORT do not look opposite. Check the order of the parts.".into(),
                );
            }
        }
        None
    }

    pub fn solve(
        &self,
        name: &str,
        band: Option<String>,
        repair: bool,
        demo: bool,
    ) -> Option<CalSlot> {
        let (o, s, l) = (
            self.open.as_ref()?,
            self.short.as_ref()?,
            self.load.as_ref()?,
        );
        let n = self.freqs.len();
        let mut e00 = Vec::with_capacity(n);
        let mut e11 = Vec::with_capacity(n);
        let mut er = Vec::with_capacity(n);
        for i in 0..n {
            let d = l[i];
            let a = o[i] - d;
            let b = s[i] - d;
            let den = a - b;
            let x11 = if den.norm() > 1e-15 {
                (a + b) / den
            } else {
                C64::new(0.0, 0.0)
            };
            e00.push(d);
            e11.push(x11);
            er.push(a * (C64::new(1.0, 0.0) - x11));
        }
        if repair {
            for v in [&mut e00, &mut e11, &mut er] {
                repair_spikes(v);
            }
        }
        Some(CalSlot {
            name: name.to_string(),
            start: *self.freqs.first()?,
            stop: *self.freqs.last()?,
            freqs: self.freqs.clone(),
            e00,
            e11,
            er,
            created: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0),
            band,
            demo,
        })
    }
}

/// Imports a NanoVNA-QT (vna_qt / libxavna) calibration file.
///
/// Format (text): `calFileVersion 1`, the cal type (e.g. `sol_1`), then
/// `<points> <startHz> <stepHz> <att1> <att2>`, then named sections (`load1`, `open1`,
/// `short1`, `load2`, `thru`, …) of `<points>` lines with 8 numbers: a 2x2 complex matrix of raw
/// readings whose first entry is raw S11. Only the port-1 OPEN/SHORT/LOAD sections are used;
/// they are the same raw S11 = rev0/fwd0 this app measures, so the SOL solve here is equivalent.
/// Returns the calibration and, if the standards look suspicious, a warning.
pub fn parse_nanovna_qt(text: &str, name: &str) -> Result<(CalSlot, Option<String>), String> {
    let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
    let ver = lines.next().unwrap_or("");
    if !ver.starts_with("calFileVersion") {
        return Err("not a NanoVNA-QT calibration (no calFileVersion line)".into());
    }
    let kind = lines
        .next()
        .ok_or("file ends after the version line")?
        .to_string();
    let hdr: Vec<f64> = lines
        .next()
        .ok_or("missing the points/start/step line")?
        .split_whitespace()
        .map(|t| t.parse::<f64>())
        .collect::<Result<_, _>>()
        .map_err(|_| "bad points/start/step line")?;
    if hdr.len() < 3 || hdr[0] < 1.0 {
        return Err("bad points/start/step line".into());
    }
    let (n, start, step) = (hdr[0] as usize, hdr[1], hdr[2]);
    let mut sections: Vec<(String, Vec<C64>)> = vec![];
    let mut cur: Option<(String, Vec<C64>)> = None;
    for l in lines {
        let first = l.split_whitespace().next().unwrap_or("");
        if first.parse::<f64>().is_err() {
            if let Some(c) = cur.take() {
                sections.push(c);
            }
            cur = Some((l.to_string(), Vec::with_capacity(n)));
            continue;
        }
        // numbers before the first section name are ignored
        if let Some((_, v)) = cur.as_mut() {
            let nums: Vec<f64> = l
                .split_whitespace()
                .filter_map(|t| t.parse().ok())
                .collect();
            if nums.len() >= 2 {
                v.push(C64::new(nums[0], nums[1]));
            }
        }
    }
    if let Some(c) = cur.take() {
        sections.push(c);
    }
    let get = |key: &str| -> Result<Vec<C64>, String> {
        let (_, v) = sections.iter().find(|(k, _)| k == key).ok_or_else(|| {
            format!("no '{key}' section (cal type '{kind}'): only port-1 SOL is supported")
        })?;
        if v.len() != n {
            return Err(format!("'{key}' has {} points, header says {n}", v.len()));
        }
        if v.iter().all(|c| c.norm() == 0.0) {
            return Err(format!("'{key}' was never measured (all zeros)"));
        }
        Ok(v.clone())
    };
    let m = CalMeasurements {
        freqs: (0..n).map(|i| start + step * i as f64).collect(),
        open: Some(get("open1")?),
        short: Some(get("short1")?),
        load: Some(get("load1")?),
    };
    let warn = m.check();
    let slot = m
        .solve(name, None, false, false)
        .ok_or_else(|| "could not solve the calibration".to_string())?;
    Ok((slot, warn))
}

/// Replaces isolated spikes (|x − median7|² > 1% of |median|²) with a linear
/// interpolation between good neighbours, like DipStick's dt_cal_repair.
pub fn repair_spikes(v: &mut [C64]) {
    let n = v.len();
    if n < 7 {
        return;
    }
    let mut bad = vec![false; n];
    for i in 0..n {
        let lo = i.saturating_sub(3).min(n - 7);
        let win = &v[lo..lo + 7];
        let mut re: Vec<f64> = win.iter().map(|c| c.re).collect();
        let mut im: Vec<f64> = win.iter().map(|c| c.im).collect();
        re.sort_by(|a, b| a.partial_cmp(b).unwrap());
        im.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let m = C64::new(re[3], im[3]);
        bad[i] = (v[i] - m).norm_sqr() > 0.01 * m.norm_sqr().max(1e-30);
    }
    for i in 0..n {
        if !bad[i] {
            continue;
        }
        let left = (0..i).rev().find(|&j| !bad[j]);
        let right = (i + 1..n).find(|&j| !bad[j]);
        v[i] = match (left, right) {
            (Some(a), Some(b)) => {
                let t = (i - a) as f64 / (b - a) as f64;
                v[a] + (v[b] - v[a]) * t
            }
            (Some(a), None) => v[a],
            (None, Some(b)) => v[b],
            _ => v[i],
        };
    }
}

impl CalSlot {
    pub fn covers(&self, lo: f64, hi: f64) -> bool {
        lo >= self.start - 1.0 && hi <= self.stop + 1.0
    }

    pub fn span(&self) -> f64 {
        self.stop - self.start
    }

    fn terms_at(&self, f: f64) -> (C64, C64, C64) {
        let n = self.freqs.len();
        if n == 1 {
            return (self.e00[0], self.e11[0], self.er[0]);
        }
        let i = match self.freqs.binary_search_by(|x| x.partial_cmp(&f).unwrap()) {
            Ok(i) => return (self.e00[i], self.e11[i], self.er[i]),
            Err(i) => i.clamp(1, n - 1),
        };
        let (f0, f1) = (self.freqs[i - 1], self.freqs[i]);
        let t = ((f - f0) / (f1 - f0)).clamp(0.0, 1.0);
        let lerp = |v: &Vec<C64>| v[i - 1] + (v[i] - v[i - 1]) * t;
        (lerp(&self.e00), lerp(&self.e11), lerp(&self.er))
    }

    /// Corrects raw readings into actual reflection coefficients.
    pub fn apply(&self, freqs: &[f64], raw: &[C64]) -> Vec<C64> {
        freqs
            .iter()
            .zip(raw)
            .map(|(&f, &m)| {
                let (e00, e11, er) = self.terms_at(f);
                let d = m - e00;
                let den = er + e11 * d;
                if den.norm() < 1e-30 {
                    C64::new(0.0, 0.0)
                } else {
                    d / den
                }
            })
            .collect()
    }

    pub fn describe(&self) -> String {
        format!(
            "{}{} · {} – {} · {} pts",
            self.name,
            if self.demo { " (DEMO)" } else { "" },
            crate::fmt::freq(self.start),
            crate::fmt::freq(self.stop),
            self.freqs.len()
        )
    }
}

/// Pick the calibration to use for a view: one that covers the whole view wins,
/// narrowest span first; else one that covers the band itself.
pub fn find_slot(
    slots: &[CalSlot],
    view: (f64, f64),
    band: Option<(f64, f64)>,
    demo: bool,
) -> Option<usize> {
    let best = |lo: f64, hi: f64| {
        slots
            .iter()
            .enumerate()
            .filter(|(_, s)| s.demo == demo && s.covers(lo, hi))
            .min_by(|a, b| a.1.span().partial_cmp(&b.1.span()).unwrap())
            .map(|(i, _)| i)
    };
    best(view.0, view.1).or_else(|| band.and_then(|b| best(b.0, b.1)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nanovna_qt_file() {
        let mut t =
            String::from("calFileVersion 1\nsol_1\n3 1000000.0 1000000.0 25 25\n1 2 3 4 5 6 7 8\n");
        for (name, re) in [
            ("load1", 0.01),
            ("open1", 0.9),
            ("short1", -0.95),
            ("load2", 0.0),
        ] {
            t.push_str(name);
            t.push('\n');
            for _ in 0..3 {
                t.push_str(&format!("{re} 0.02 0 0 0 0 0 0 \n"));
            }
        }
        let (s, _) = parse_nanovna_qt(&t, "QT test").unwrap();
        assert_eq!(s.freqs, vec![1e6, 2e6, 3e6]);
        let g = s.apply(&[2e6], &[C64::new(0.9, 0.02)])[0];
        assert!((g - C64::new(1.0, 0.0)).norm() < 1e-9);
        assert!(parse_nanovna_qt("hello", "x").is_err());
    }

    #[test]
    fn sol_round_trip() {
        let e00 = C64::new(0.1, 0.05);
        let e11 = C64::new(-0.08, 0.12);
        let er = C64::from_polar(0.7, 1.1);
        let meas = |g: C64| e00 + er * g / (C64::new(1.0, 0.0) - e11 * g);
        let m = CalMeasurements {
            freqs: vec![1e6],
            open: Some(vec![meas(C64::new(1.0, 0.0))]),
            short: Some(vec![meas(C64::new(-1.0, 0.0))]),
            load: Some(vec![meas(C64::new(0.0, 0.0))]),
        };
        let slot = m.solve("t", None, false, false).unwrap();
        let g = C64::new(0.3, -0.4);
        let back = slot.apply(&[1e6], &[meas(g)])[0];
        assert!((back - g).norm() < 1e-12);
        assert!(m.check().is_none());
    }
}

/// Dev check: `QT_CAL_DIR=<folder> cargo test real_qt_files -- --ignored --nocapture`
#[cfg(test)]
#[test]
#[ignore]
fn real_qt_files() {
    let dir = std::env::var("QT_CAL_DIR").expect("set QT_CAL_DIR");
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.extension().is_some_and(|x| x == "cal") {
            let t = std::fs::read_to_string(&p).unwrap();
            match parse_nanovna_qt(&t, "x") {
                Ok((s, w)) => {
                    if let Some(w) = w {
                        println!("  warning: {w}");
                    }
                    // apply the cal to its own standards: should give 1, -1, 0
                    let m = |k: &str| -> Vec<C64> {
                        let i = t.lines().position(|l| l.trim() == k).unwrap();
                        t.lines()
                            .skip(i + 1)
                            .take(s.freqs.len())
                            .map(|l| {
                                let v: Vec<f64> =
                                    l.split_whitespace().map(|x| x.parse().unwrap()).collect();
                                C64::new(v[0], v[1])
                            })
                            .collect()
                    };
                    let mid = s.freqs.len() / 2;
                    let o = s.apply(&s.freqs, &m("open1"))[mid];
                    let l = s.apply(&s.freqs, &m("load1"))[mid];
                    println!(
                        "{:<28} OK  {} pts {:.1}-{:.1} MHz  open->{:.3} load->{:.3}",
                        p.file_name().unwrap().to_string_lossy(),
                        s.freqs.len(),
                        s.start / 1e6,
                        s.stop / 1e6,
                        o,
                        l
                    );
                }
                Err(e) => println!("{:<28} ERR {e}", p.file_name().unwrap().to_string_lossy()),
            }
        }
    }
}
