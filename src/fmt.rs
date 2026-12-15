//! Number formatting and parsing helpers.

/// "14.250 MHz" below 100 MHz, "146.52 MHz" above, "475.0 kHz" below 1 MHz.
pub fn freq(hz: f64) -> String {
    if hz < 1e6 {
        format!("{:.1} kHz", hz / 1e3)
    } else if hz < 100e6 {
        format!("{:.3} MHz", hz / 1e6)
    } else if hz < 1e9 {
        format!("{:.2} MHz", hz / 1e6)
    } else {
        format!("{:.4} GHz", hz / 1e9)
    }
}

pub fn mhz(hz: f64) -> String {
    format!("{:.3}", hz / 1e6)
}

pub fn swr(s: f64) -> String {
    if !s.is_finite() || s >= 9.995 {
        "HI".into()
    } else {
        format!("{s:.2}")
    }
}

pub fn impedance(r: f64, x: f64) -> String {
    if !r.is_finite() || !x.is_finite() {
        return "—".into();
    }
    let sign = if x < 0.0 { '−' } else { '+' };
    format!("{r:.1} {sign} j{:.1} Ω", x.abs())
}

/// Parses "14.2", "14.2M", "14200k", "7100 kHz", "1.2G", "14200000" (Hz if > 100000 without unit,
/// MHz otherwise).
pub fn parse_freq(s: &str) -> Option<f64> {
    let t = s.trim().to_lowercase().replace(',', ".").replace(' ', "");
    let t = t.trim_end_matches("hz");
    let (num, mult) = if let Some(n) = t.strip_suffix('g') {
        (n, 1e9)
    } else if let Some(n) = t.strip_suffix('m') {
        (n, 1e6)
    } else if let Some(n) = t.strip_suffix('k') {
        (n, 1e3)
    } else {
        (t, 0.0)
    };
    let v: f64 = num.parse().ok()?;
    if !v.is_finite() || v <= 0.0 {
        return None;
    }
    Some(if mult > 0.0 {
        v * mult
    } else if v > 100_000.0 {
        v
    } else {
        v * 1e6
    })
}

/// Plain positive number ("12.5").
pub fn parse_freq_free(s: &str) -> Option<f64> {
    let v: f64 = s.trim().replace(',', ".").parse().ok()?;
    (v.is_finite() && v > 0.0).then_some(v)
}

/// Velocity factor: "0.66", "66", "66%" → 0.66, limited to 0.30..0.99.
pub fn parse_vf(s: &str) -> Option<f64> {
    let t = s.trim().trim_end_matches('%');
    let mut v: f64 = t.replace(',', ".").parse().ok()?;
    if v > 1.0 {
        v /= 100.0;
    }
    (0.30..=0.99).contains(&v).then_some(v)
}

pub fn length(m: f64, metres: bool) -> String {
    if metres {
        format!("{m:.2} m")
    } else {
        format!("{:.1} ft", m * 3.28084)
    }
}

pub fn stars(n: u8) -> String {
    (0..5).map(|i| if i < n { '★' } else { '☆' }).collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn parse() {
        assert_eq!(super::parse_freq("14.2"), Some(14.2e6));
        assert_eq!(super::parse_freq("7100k"), Some(7.1e6));
        assert_eq!(super::parse_freq("1.2 GHz"), Some(1.2e9));
        assert_eq!(super::parse_freq("14200000"), Some(14.2e6));
    }
}
