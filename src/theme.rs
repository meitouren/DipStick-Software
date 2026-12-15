//! DipStick colour themes.

use crate::storage::ThemeKind;
use iced::Color;

#[derive(Debug, Clone, Copy)]
pub struct Colors {
    pub bg: Color,
    pub panel: Color,
    pub text: Color,
    pub muted: Color,
    pub accent: Color,
    pub on_accent: Color,
    pub good: Color,
    pub warn: Color,
    pub bad: Color,
    pub trace: Color,
    pub trace2: Color,
    pub grid: Color,
    pub band_fill: Color,
}

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color {
        r: r as f32 / 255.0,
        g: g as f32 / 255.0,
        b: b as f32 / 255.0,
        a: 1.0,
    }
}

const fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color {
    Color {
        r: r as f32 / 255.0,
        g: g as f32 / 255.0,
        b: b as f32 / 255.0,
        a,
    }
}

pub fn colors(k: ThemeKind) -> Colors {
    match k {
        ThemeKind::Dt => Colors {
            bg: rgb(10, 10, 10),
            panel: rgb(26, 26, 24),
            text: rgb(240, 240, 232),
            muted: rgb(140, 140, 130),
            accent: rgb(255, 204, 0),
            on_accent: rgb(0, 0, 0),
            good: rgb(60, 220, 110),
            warn: rgb(255, 140, 40),
            bad: rgb(255, 70, 70),
            trace: rgb(255, 204, 0),
            trace2: rgb(90, 190, 255),
            grid: rgb(55, 55, 50),
            band_fill: rgba(255, 204, 0, 0.10),
        },
        ThemeKind::Night => Colors {
            bg: rgb(8, 0, 0),
            panel: rgb(28, 6, 6),
            text: rgb(230, 90, 80),
            muted: rgb(130, 50, 45),
            accent: rgb(255, 50, 40),
            on_accent: rgb(0, 0, 0),
            good: rgb(255, 120, 90),
            warn: rgb(255, 80, 40),
            bad: rgb(255, 30, 30),
            trace: rgb(255, 60, 50),
            trace2: rgb(190, 80, 60),
            grid: rgb(60, 15, 12),
            band_fill: rgba(255, 50, 40, 0.10),
        },
        ThemeKind::Day => Colors {
            bg: rgb(246, 247, 250),
            panel: rgb(255, 255, 255),
            text: rgb(20, 24, 32),
            muted: rgb(110, 118, 130),
            accent: rgb(20, 90, 220),
            on_accent: rgb(255, 255, 255),
            good: rgb(20, 150, 70),
            warn: rgb(210, 110, 0),
            bad: rgb(200, 30, 30),
            trace: rgb(20, 90, 220),
            trace2: rgb(200, 60, 140),
            grid: rgb(215, 220, 228),
            band_fill: rgba(20, 90, 220, 0.08),
        },
        ThemeKind::Phosphor => Colors {
            bg: rgb(0, 10, 2),
            panel: rgb(4, 24, 8),
            text: rgb(120, 255, 140),
            muted: rgb(50, 130, 60),
            accent: rgb(60, 255, 90),
            on_accent: rgb(0, 0, 0),
            good: rgb(140, 255, 160),
            warn: rgb(220, 255, 80),
            bad: rgb(255, 120, 80),
            trace: rgb(60, 255, 90),
            trace2: rgb(160, 255, 200),
            grid: rgb(10, 60, 20),
            band_fill: rgba(60, 255, 90, 0.08),
        },
        ThemeKind::CbSafe => Colors {
            bg: rgb(14, 16, 24),
            panel: rgb(26, 30, 42),
            text: rgb(235, 238, 245),
            muted: rgb(130, 138, 155),
            accent: rgb(80, 160, 255),
            on_accent: rgb(0, 0, 0),
            good: rgb(80, 160, 255),
            warn: rgb(255, 176, 0),
            bad: rgb(240, 90, 40),
            trace: rgb(80, 160, 255),
            trace2: rgb(255, 176, 0),
            grid: rgb(50, 56, 72),
            band_fill: rgba(80, 160, 255, 0.10),
        },
    }
}

pub fn iced_theme(k: ThemeKind) -> iced::Theme {
    let c = colors(k);
    iced::Theme::custom(
        format!("{k}"),
        iced::theme::Palette {
            background: c.bg,
            text: c.text,
            primary: c.accent,
            success: c.good,
            warning: c.warn,
            danger: c.bad,
        },
    )
}

/// Colour for an SWR value: green ≤ 1.5, accent ≤ 2, warn above.
pub fn swr_color(c: &Colors, s: f64) -> Color {
    if s <= 1.5 {
        c.good
    } else if s <= 2.0 {
        c.accent
    } else {
        c.warn
    }
}
