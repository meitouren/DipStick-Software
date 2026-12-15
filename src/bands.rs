//! Band presets, ITU region edges and per-mode target frequencies (from DipStick dt_analyzer.c,
//! ITU Region 2 base; Region 1/3 edge overrides, plus a few Region 1/3 mode targets).

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize, Default,
)]
pub enum Region {
    R1,
    #[default]
    R2,
    R3,
}

impl Region {
    pub const ALL: [Region; 3] = [Region::R1, Region::R2, Region::R3];
}

impl std::fmt::Display for Region {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Region::R1 => "Region 1 (Europe / Africa)",
            Region::R2 => "Region 2 (Americas)",
            Region::R3 => "Region 3 (Asia-Pacific)",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Group {
    Hf,
    VhfUhf,
    Lora,
    Services,
    Cellular,
}

impl Group {
    pub const ALL: [Group; 5] = [
        Group::Hf,
        Group::VhfUhf,
        Group::Lora,
        Group::Services,
        Group::Cellular,
    ];
}

impl std::fmt::Display for Group {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Group::Hf => "HF (160 m – 10 m)",
            Group::VhfUhf => "VHF / UHF (6 m – 23 cm)",
            Group::Lora => "LoRa / ISM",
            Group::Services => "Other services",
            Group::Cellular => "Cellular (2G / 4G)",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, Default)]
pub enum Mode {
    #[default]
    Band,
    Cw,
    Digital,
    Ssb,
    Am,
    Fm,
}

impl Mode {
    pub const ALL: [Mode; 6] = [
        Mode::Band,
        Mode::Cw,
        Mode::Digital,
        Mode::Ssb,
        Mode::Am,
        Mode::Fm,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Mode::Band => "BAND",
            Mode::Cw => "CW",
            Mode::Digital => "DIGITAL",
            Mode::Ssb => "SSB",
            Mode::Am => "AM",
            Mode::Fm => "FM",
        }
    }
}

impl std::fmt::Display for Mode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name())
    }
}

pub struct BandDef {
    pub name: &'static str,
    pub lo: f64,
    pub hi: f64,
    pub group: Group,
    /// Region 2 targets: CW, DIGITAL, SSB, AM, FM (0 = not used)
    pub targets: [f64; 5],
}

const fn b(name: &'static str, lo: f64, hi: f64, group: Group, targets: [f64; 5]) -> BandDef {
    BandDef {
        name,
        lo,
        hi,
        group,
        targets,
    }
}

use Group::*;

pub static BANDS: &[BandDef] = &[
    b(
        "160m",
        1.8e6,
        2.0e6,
        Hf,
        [1_821_500.0, 1_805_000.0, 1_921_500.0, 1_885_000.0, 0.0],
    ),
    b(
        "80m",
        3.5e6,
        4.0e6,
        Hf,
        [3_535_000.0, 3_585_000.0, 3_800_000.0, 3_885_000.0, 0.0],
    ),
    b(
        "60m",
        5.3305e6,
        5.4065e6,
        Hf,
        [5_360_500.0, 5_360_500.0, 5_359_000.0, 0.0, 0.0],
    ),
    b(
        "40m",
        7.0e6,
        7.3e6,
        Hf,
        [7_035_000.0, 7_097_500.0, 7_212_500.0, 7_290_000.0, 0.0],
    ),
    b(
        "30m",
        10.1e6,
        10.15e6,
        Hf,
        [10_115_000.0, 10_140_000.0, 0.0, 0.0, 0.0],
    ),
    b(
        "20m",
        14.0e6,
        14.35e6,
        Hf,
        [14_035_000.0, 14_082_500.0, 14_250_000.0, 14_286_000.0, 0.0],
    ),
    b(
        "17m",
        18.068e6,
        18.168e6,
        Hf,
        [18_084_000.0, 18_105_000.0, 18_139_000.0, 0.0, 0.0],
    ),
    b(
        "15m",
        21.0e6,
        21.45e6,
        Hf,
        [21_035_000.0, 21_090_000.0, 21_325_000.0, 0.0, 0.0],
    ),
    b(
        "12m",
        24.89e6,
        24.99e6,
        Hf,
        [24_905_000.0, 24_925_000.0, 24_960_000.0, 0.0, 0.0],
    ),
    b(
        "10m",
        28.0e6,
        29.7e6,
        Hf,
        [
            28_035_000.0,
            28_110_000.0,
            28_650_000.0,
            29_100_000.0,
            29_600_000.0,
        ],
    ),
    b(
        "6m",
        50.0e6,
        54.0e6,
        VhfUhf,
        [50_050_000.0, 50_700_000.0, 50_200_000.0, 0.0, 52_525_000.0],
    ),
    b(
        "2m",
        144.0e6,
        148.0e6,
        VhfUhf,
        [
            144_050_000.0,
            145_000_000.0,
            144_200_000.0,
            0.0,
            146_520_000.0,
        ],
    ),
    b(
        "1.25m",
        222.0e6,
        225.0e6,
        VhfUhf,
        [
            222_075_000.0,
            223_580_000.0,
            222_100_000.0,
            0.0,
            223_500_000.0,
        ],
    ),
    b(
        "70cm",
        420.0e6,
        450.0e6,
        VhfUhf,
        [432_085_000.0, 0.0, 432_100_000.0, 0.0, 446_000_000.0],
    ),
    b(
        "33cm",
        902.0e6,
        928.0e6,
        VhfUhf,
        [902_100_000.0, 0.0, 902_100_000.0, 0.0, 927_500_000.0],
    ),
    b(
        "23cm",
        1240.0e6,
        1300.0e6,
        VhfUhf,
        [1_296_100_000.0, 0.0, 1_296_100_000.0, 0.0, 1_294_500_000.0],
    ),
    b(
        "LoRa 433",
        433.05e6,
        434.79e6,
        Lora,
        [0.0, 433_920_000.0, 0.0, 0.0, 0.0],
    ),
    b(
        "LoRa 868",
        863.0e6,
        870.0e6,
        Lora,
        [0.0, 866_500_000.0, 0.0, 0.0, 0.0],
    ),
    b(
        "LoRa 915",
        902.0e6,
        928.0e6,
        Lora,
        [0.0, 915_000_000.0, 0.0, 0.0, 0.0],
    ),
    b(
        "Airband",
        118.0e6,
        137.0e6,
        Services,
        [0.0, 0.0, 0.0, 127_500_000.0, 0.0],
    ),
    b(
        "MURS",
        151.82e6,
        154.6e6,
        Services,
        [0.0, 0.0, 0.0, 0.0, 153_210_000.0],
    ),
    b(
        "Marine",
        156.0e6,
        162.025e6,
        Services,
        [0.0, 0.0, 0.0, 0.0, 159_012_500.0],
    ),
    b(
        "GMRS/FRS",
        462.55e6,
        467.725e6,
        Services,
        [0.0, 0.0, 0.0, 0.0, 465_137_500.0],
    ),
    b(
        "CB",
        26.965e6,
        27.405e6,
        Services,
        [0.0, 0.0, 27_385_000.0, 27_185_000.0, 0.0],
    ),
    b(
        "ADS-B 978",
        968.0e6,
        988.0e6,
        Services,
        [0.0, 978_000_000.0, 0.0, 0.0, 0.0],
    ),
    b(
        "ADS-B 1090",
        1080.0e6,
        1100.0e6,
        Services,
        [0.0, 1_090_000_000.0, 0.0, 0.0, 0.0],
    ),
    // Cellular bands (FDD uplink low edge to downlink high edge), not in the original DipStick.
    b(
        "LTE 700",
        703.0e6,
        803.0e6,
        Cellular,
        [0.0, 0.0, 0.0, 0.0, 0.0],
    ),
    b(
        "LTE 800",
        791.0e6,
        862.0e6,
        Cellular,
        [0.0, 0.0, 0.0, 0.0, 0.0],
    ),
    b(
        "GSM 900",
        880.0e6,
        960.0e6,
        Cellular,
        [0.0, 0.0, 0.0, 0.0, 0.0],
    ),
    b(
        "LTE 1800",
        1710.0e6,
        1880.0e6,
        Cellular,
        [0.0, 0.0, 0.0, 0.0, 0.0],
    ),
    b(
        "LTE 2100",
        1920.0e6,
        2170.0e6,
        Cellular,
        [0.0, 0.0, 0.0, 0.0, 0.0],
    ),
    b(
        "LTE 2600",
        2500.0e6,
        2690.0e6,
        Cellular,
        [0.0, 0.0, 0.0, 0.0, 0.0],
    ),
];

/// (region, band, lo, hi)
static EDGE_OVERRIDES: &[(Region, &str, f64, f64)] = &[
    (Region::R1, "160m", 1.81e6, 2.0e6),
    (Region::R1, "80m", 3.5e6, 3.8e6),
    (Region::R1, "60m", 5.2585e6, 5.4065e6),
    (Region::R1, "40m", 7.0e6, 7.2e6),
    (Region::R1, "6m", 50.0e6, 52.0e6),
    (Region::R1, "2m", 144.0e6, 146.0e6),
    (Region::R1, "70cm", 430.0e6, 440.0e6),
    (Region::R3, "80m", 3.5e6, 3.9e6),
    (Region::R3, "40m", 7.0e6, 7.2e6),
    (Region::R3, "70cm", 420.0e6, 440.0e6),
];

/// (region, band, mode, hz). 0 removes the mode.
static TARGET_OVERRIDES: &[(Region, &str, Mode, f64)] = &[
    (Region::R1, "160m", Mode::Cw, 1_830_000.0),
    (Region::R1, "160m", Mode::Digital, 1_840_000.0),
    (Region::R1, "160m", Mode::Ssb, 1_900_000.0),
    (Region::R1, "160m", Mode::Am, 0.0),
    (Region::R1, "80m", Mode::Cw, 3_530_000.0),
    (Region::R1, "80m", Mode::Digital, 3_573_000.0),
    (Region::R1, "80m", Mode::Ssb, 3_700_000.0),
    (Region::R1, "80m", Mode::Am, 0.0),
    (Region::R1, "40m", Mode::Cw, 7_030_000.0),
    (Region::R1, "40m", Mode::Digital, 7_074_000.0),
    (Region::R1, "40m", Mode::Ssb, 7_150_000.0),
    (Region::R1, "40m", Mode::Am, 0.0),
    (Region::R1, "20m", Mode::Ssb, 14_231_000.0),
    (Region::R1, "6m", Mode::Fm, 51_510_000.0),
    (Region::R1, "2m", Mode::Digital, 144_800_000.0),
    (Region::R1, "2m", Mode::Fm, 145_500_000.0),
    (Region::R1, "70cm", Mode::Fm, 433_500_000.0),
    (Region::R3, "80m", Mode::Cw, 3_517_500.0),
    (Region::R3, "40m", Mode::Ssb, 7_150_000.0),
    (Region::R3, "40m", Mode::Am, 0.0),
    (Region::R3, "70cm", Mode::Fm, 439_000_000.0),
];

pub fn edges(idx: usize, region: Region) -> (f64, f64) {
    let bd = &BANDS[idx];
    EDGE_OVERRIDES
        .iter()
        .find(|(r, n, _, _)| *r == region && *n == bd.name)
        .map(|(_, _, lo, hi)| (*lo, *hi))
        .unwrap_or((bd.lo, bd.hi))
}

pub fn center(idx: usize, region: Region) -> f64 {
    let (lo, hi) = edges(idx, region);
    lo + (hi - lo) / 2.0
}

/// The target frequency for a band and mode; None if the mode is not used there.
pub fn target(idx: usize, region: Region, mode: Mode) -> Option<f64> {
    if mode == Mode::Band {
        return Some(center(idx, region));
    }
    let k = Mode::ALL.iter().position(|m| *m == mode).unwrap() - 1;
    let bd = &BANDS[idx];
    let hz = TARGET_OVERRIDES
        .iter()
        .find(|(r, n, m, _)| *r == region && *n == bd.name && *m == mode)
        .map(|t| t.3)
        .unwrap_or(bd.targets[k]);
    let (lo, hi) = edges(idx, region);
    (hz > 0.0 && hz >= lo && hz <= hi).then_some(hz)
}

pub fn next_mode(idx: usize, region: Region, mode: Mode) -> Mode {
    let i = Mode::ALL.iter().position(|m| *m == mode).unwrap();
    for k in 1..=Mode::ALL.len() {
        let m = Mode::ALL[(i + k) % Mode::ALL.len()];
        if target(idx, region, m).is_some() {
            return m;
        }
    }
    Mode::Band
}

/// Sweep view for a band: band ± half the band width (DipStick dt_select_band).
pub fn view(idx: usize, region: Region) -> (f64, f64) {
    let (lo, hi) = edges(idx, region);
    let m = (hi - lo) / 2.0;
    (
        (lo - m).max(crate::vna::MIN_HZ),
        (hi + m).min(crate::vna::MAX_HZ),
    )
}

pub fn by_name(name: &str) -> Option<usize> {
    BANDS.iter().position(|b| b.name == name)
}

/// Bands whose name we show in pick lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BandChoice(pub usize);

impl std::fmt::Display for BandChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let b = &BANDS[self.0];
        write!(f, "{}", b.name)
    }
}

pub fn choices() -> Vec<BandChoice> {
    (0..BANDS.len()).map(BandChoice).collect()
}
