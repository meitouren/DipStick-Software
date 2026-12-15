//! Views for every screen.

use crate::analysis::{self, DipPos, Trim};
use crate::bands::{self, BandChoice, Group, Mode, Region};
use crate::cal::Standard;
use crate::charts::{Chart, ChartKind, Meter};
use crate::storage::ThemeKind;
use crate::theme::{swr_color, Colors};
use crate::vna::DemoLoad;
use crate::{fmt, App, CalChoice, CalPick, CalPreset, CoaxChoice, Message, MultiState, Screen};
use iced::widget::{
    button, canvas, checkbox, column, container, pick_list, row, rule, scrollable, space, text,
    text_input, Column,
};
use iced::{Alignment, Border, Color, Element, Fill, Font, Length, Theme};

type El<'a> = Element<'a, Message>;

fn bold() -> Font {
    Font {
        weight: iced::font::Weight::Bold,
        ..Font::DEFAULT
    }
}

fn lbl<'a>(s: impl text::IntoFragment<'a>, c: &Colors) -> text::Text<'a> {
    text(s).size(12).color(c.muted).font(bold())
}

fn val<'a>(s: impl text::IntoFragment<'a>, col: Color) -> text::Text<'a> {
    text(s).size(18).color(col).font(bold())
}

fn card<'a>(content: impl Into<El<'a>>, c: &Colors) -> container::Container<'a, Message> {
    let (bg, grid) = (c.panel, c.grid);
    container(content)
        .padding(14)
        .style(move |_t: &Theme| container::Style {
            background: Some(bg.into()),
            border: Border {
                color: grid,
                width: 1.0,
                radius: 6.0.into(),
            },
            ..Default::default()
        })
}

fn chip<'a>(s: impl text::IntoFragment<'a>, fg: Color, bg: Color) -> El<'a> {
    container(text(s).size(12).color(fg).font(bold()))
        .padding([3, 8])
        .style(move |_t: &Theme| container::Style {
            background: Some(bg.into()),
            border: Border {
                radius: 4.0.into(),
                ..Default::default()
            },
            ..Default::default()
        })
        .into()
}

fn kv<'a>(label: &'a str, value: El<'a>, c: &Colors) -> El<'a> {
    column![lbl(label, c), value].spacing(2).into()
}

fn btn<'a>(s: impl text::IntoFragment<'a>) -> button::Button<'a, Message> {
    button(text(s).size(14).font(bold()))
        .padding([7, 14])
        .style(button::secondary)
}

fn act<'a>(s: impl text::IntoFragment<'a>) -> button::Button<'a, Message> {
    button(text(s).size(14).font(bold()))
        .padding([7, 16])
        .style(button::primary)
}

fn warn_box<'a>(title: &'a str, body: &'a str, c: &Colors) -> El<'a> {
    let w = c.warn;
    container(
        column![
            text(title).size(20).color(w).font(bold()),
            text(body).size(14).color(c.text)
        ]
        .spacing(4),
    )
    .padding(12)
    .width(Fill)
    .style(move |_t: &Theme| container::Style {
        border: Border {
            color: w,
            width: 1.5,
            radius: 6.0.into(),
        },
        ..Default::default()
    })
    .into()
}

pub fn help(screen: Screen) -> &'static str {
    match screen {
        Screen::Antenna => "Connect the antenna coax to PORT 1 (CH0, S11). The big number is the SWR at your TARGET frequency. \
Stars rate it (5 = under 1.2). MODE picks a target inside the band (CW, DIGITAL, SSB, AM, FM); type a TARGET or click on the graph. \
SHORTEN / LENGTHEN tells you which way to trim: if the dip is below the target the antenna is too long. SAVE keeps the result so you can COMPARE later. \
Keys: ←/→ move target, ↑/↓ change band, M cycles mode, S saves, Space pauses.",
        Screen::Multi => "Sweeps every band in a group (51 points each) and shows the best SWR and where it is. Bands with no calibration show NO CAL. \
Press OPEN to look at a band in Antenna Check.",
        Screen::Tune => "Watch one frequency live while you adjust a tuner or trim an antenna. The white line on the meter is the best SWR seen since you arrived. \
SERIES L / C tells you what the load looks like: a positive reactance is an inductor in series, a negative one a capacitor. Keys: ←/→ step.",
        Screen::Charts => "SWR, Smith chart and R + jX of the live sweep. Click or drag on a chart to move the marker; it follows the dip until you move it. \
The green dashed circle on the Smith chart is SWR 2:1. Use Custom range for any sweep within a calibration.",
        Screen::Cable => "Connect the coax to PORT 1 with the far end open (nothing on it). Pick the cable type (or CUSTOM VF), pick a calibration range, then press MEASURE. \
Length comes from the round-trip delay; loss is one-way, from the return loss (half of it). A shorted far end is detected too.",
        Screen::CoaxTest => "Finds the characteristic impedance (Z0) of an unknown coax: measure it with the far end OPEN, then SHORTED. Z_open × Z_short = Z0² at any length. \
If you type the real length first, the velocity factor is worked out too; USE VF copies it to Cable Check.",
        Screen::Calibrate => "Pick a range, then connect OPEN, SHORT and LOAD to PORT 1 at the end of the cable you will use, and press MEASURE for each. \
SAVE stores the calibration on this PC. Any sweep inside a saved range uses it (error terms are interpolated). The narrowest calibration covering the view wins.",
        Screen::Saved => "COMPARE lays the saved curve under a live sweep of the same band. The newest 10 are kept.",
        Screen::Settings => "Reference 75 Ω re-references SWR and the Smith 2:1 circle (calibration stays 50 Ω). ITU region changes band edges and mode targets.",
    }
}

impl App {
    pub fn view(&self) -> El<'_> {
        let c = self.colors();
        let body: El = match self.screen {
            Screen::Antenna => self.view_antenna(&c),
            Screen::Multi => self.view_multi(&c),
            Screen::Tune => self.view_tune(&c),
            Screen::Charts => self.view_charts(&c),
            Screen::Cable => self.view_cable(&c),
            Screen::CoaxTest => self.view_coax(&c),
            Screen::Calibrate => self.view_cal(&c),
            Screen::Saved => self.view_saved(&c),
            Screen::Settings => self.view_settings(&c),
        };
        let mut main = Column::new().spacing(12).padding(16);
        if self.show_help {
            main = main.push(card(text(help(self.screen)).size(14).color(c.text), &c).width(Fill));
        }
        main = main.push(body);
        let content = column![
            self.view_header(&c),
            self.view_connection(&c),
            rule::horizontal(1),
            row![
                self.view_nav(&c),
                rule::vertical(1),
                scrollable(main).width(Fill).height(Fill)
            ]
            .height(Fill),
            rule::horizontal(1),
            self.view_status(&c),
        ];
        let bg = c.bg;
        container(content)
            .width(Fill)
            .height(Fill)
            .style(move |_t: &Theme| container::Style {
                background: Some(bg.into()),
                ..Default::default()
            })
            .into()
    }

    fn view_header(&self, c: &Colors) -> El<'_> {
        let logo = chip("DT", c.on_accent, c.accent);
        let meas_screen = matches!(self.screen, Screen::Cable | Screen::CoaxTest);
        let cal = match self.screen {
            Screen::Tune => self.tune_cal,
            Screen::Cable | Screen::CoaxTest => self.meas_cal.filter(|i| {
                self.cals
                    .get(*i)
                    .is_some_and(|s| s.demo == self.demo_mode())
            }),
            _ => self.live_plan().1,
        };
        let cal_chip = if cal.is_some() {
            chip("CAL OK", c.on_accent, c.good)
        } else if self.cal_pick == CalPick::Off && !meas_screen {
            chip("CAL OFF", c.on_accent, c.warn)
        } else if matches!(self.cal_pick, CalPick::Slot(_)) && !meas_screen {
            chip("CAL NOT HERE", c.on_accent, c.warn)
        } else if !self.cals.iter().any(|s| s.demo == self.demo_mode()) {
            chip("NO CAL", c.on_accent, c.bad)
        } else {
            chip("NO CAL HERE", c.on_accent, c.warn)
        };
        let in_use = match cal.and_then(|i| self.cals.get(i)) {
            Some(s) => format!(
                "{} · {} – {} MHz",
                s.name,
                fmt::mhz(s.start),
                fmt::mhz(s.stop)
            ),
            None => "VNA's own calibration only".to_string(),
        };
        let mut r = row![
            logo,
            text(self.screen.title())
                .size(20)
                .font(bold())
                .color(c.text),
            space().width(Fill),
            text(bands::BANDS[self.band].name)
                .size(14)
                .color(c.accent)
                .font(bold()),
        ]
        .spacing(12)
        .align_y(Alignment::Center)
        .padding([8, 16]);
        if self.settings.z75 {
            r = r.push(chip("75 Ω", c.on_accent, c.accent));
        }
        r = r.push(cal_chip);
        r = r.push(
            text(in_use)
                .size(13)
                .color(if cal.is_some() { c.text } else { c.muted }),
        );
        if !meas_screen {
            r = r.push(
                pick_list(
                    self.cal_pick_options(),
                    Some(self.cal_pick.clone()),
                    Message::SetCalPick,
                )
                .text_size(13)
                .width(210),
            );
        }
        r = r.push(
            button(text("?").size(16).font(bold()))
                .padding([4, 12])
                .style(if self.show_help {
                    button::primary
                } else {
                    button::secondary
                })
                .on_press(Message::ToggleHelp),
        );
        r.into()
    }

    fn view_connection(&self, c: &Colors) -> El<'_> {
        let mut r = row![]
            .spacing(8)
            .align_y(Alignment::Center)
            .padding([4, 16]);
        if let Some(d) = &self.device {
            r = r.push(chip(
                if d.demo { "DEMO" } else { "CONNECTED" },
                c.on_accent,
                if d.demo { c.warn } else { c.good },
            ));
            r = r.push(text(d.describe()).size(13).color(c.muted));
            if d.demo {
                r = r.push(lbl("ON PORT 1:", c));
                r = r.push(
                    pick_list(
                        DemoLoad::ALL.to_vec(),
                        Some(self.demo_load),
                        Message::SetDemoLoad,
                    )
                    .text_size(13),
                );
            }
            r = r.push(space().width(Fill));
            r = r.push(btn("DISCONNECT").on_press(Message::Disconnect));
        } else if let Some(p) = &self.reconnecting {
            r = r.push(chip(format!("WAITING FOR {p}"), c.on_accent, c.warn));
            r = r.push(
                text("The VNA stopped answering. Switch it on (or plug it back in): it reconnects by itself.")
                    .size(13)
                    .color(c.text),
            );
            r = r.push(space().width(Fill));
            r = r.push(btn("STOP WAITING").on_press(Message::Disconnect));
        } else {
            r = r.push(lbl("PORT", c));
            r = r.push(
                pick_list(self.ports.clone(), self.port.clone(), Message::PortSelected)
                    .placeholder("no serial ports")
                    .text_size(13)
                    .width(170),
            );
            r = r.push(btn("⟳").on_press(Message::RefreshPorts));
            r = r.push(if self.connecting {
                act("CONNECTING…")
            } else {
                act("CONNECT").on_press(Message::Connect)
            });
            r = r.push(btn("DEMO").on_press(Message::ConnectDemo));
            r = r.push(
                text("SAA2 / NanoVNA V2_2 with DiSlord firmware, USB")
                    .size(13)
                    .color(c.muted),
            );
            r = r.push(space().width(Fill));
        }
        r.into()
    }

    fn view_nav(&self, _c: &Colors) -> El<'_> {
        let mut col = Column::new().spacing(4).padding(10).width(170);
        for s in Screen::ALL {
            let b = button(text(s.title()).size(13).font(bold()))
                .width(Fill)
                .padding([9, 10])
                .style(if s == self.screen {
                    button::primary
                } else {
                    button::text
                })
                .on_press(Message::Nav(s));
            col = col.push(b);
        }
        col.into()
    }

    fn view_status(&self, c: &Colors) -> El<'_> {
        let col = if self.error { c.warn } else { c.muted };
        let mut r = row![text(&self.status).size(13).color(col)]
            .spacing(10)
            .padding([6, 16])
            .align_y(Alignment::Center);
        r = r.push(space().width(Fill));
        if self.busy() {
            r = r.push(text("● sweeping").size(12).color(c.accent));
        }
        if self.screen.live() {
            r = r.push(lbl(
                if self.running {
                    "RUNNING (Space to pause)"
                } else {
                    "PAUSED (Space to run)"
                },
                c,
            ));
        }
        r.into()
    }

    fn run_buttons(&self) -> El<'_> {
        row![
            if self.running {
                btn("❚❚ PAUSE")
            } else {
                act("▶ RUN")
            }
            .on_press(Message::ToggleRun),
            btn("SINGLE").on_press_maybe(
                (!self.running && self.connected()).then_some(Message::SingleSweep)
            ),
        ]
        .spacing(8)
        .into()
    }

    fn band_controls(&self, c: &Colors) -> El<'_> {
        let modes: Vec<Mode> = Mode::ALL
            .into_iter()
            .filter(|m| bands::target(self.band, self.settings.region, *m).is_some())
            .collect();
        row![
            lbl("BAND", c),
            btn("◀").on_press(Message::BandStep(-1)),
            pick_list(
                bands::choices(),
                Some(BandChoice(self.band)),
                Message::BandSelected
            )
            .width(120),
            btn("▶").on_press(Message::BandStep(1)),
            space().width(16),
            lbl("MODE", c),
            pick_list(modes, Some(self.mode), Message::ModeSelected).width(110),
            btn("⟳ MODE").on_press(Message::CycleMode),
        ]
        .spacing(6)
        .align_y(Alignment::Center)
        .into()
    }

    // ------------------------------------------------------------- antenna check

    fn view_antenna(&self, c: &Colors) -> El<'_> {
        let mut col = Column::new().spacing(12);
        col = col.push(self.band_controls(c));
        let result = self.live.as_ref().and_then(|l| l.result.as_ref());
        let calibrated = self.live.as_ref().is_some_and(|l| l.calibrated);
        if !self.connected() {
            col = col.push(warn_box(
                "NOT CONNECTED",
                "Plug in the SAA2 and press CONNECT, or press DEMO to try the app.",
                c,
            ));
        } else if let Some(l) = &self.live {
            if !l.calibrated {
                col = col.push(warn_box("NOT CALIBRATED", "Readings are rough (the VNA's own calibration only). Press CALIBRATE and measure OPEN, SHORT, LOAD at the end of your cable.", c));
            }
        }
        // big SWR
        let (big, big_col, tag, sub) = match result {
            Some(r) if r.no_load => ("—".to_string(), c.muted, None, "No load".to_string()),
            Some(r) => {
                let s = r.target_swr;
                let (tag, tcol, sub) = if r.flat {
                    ("FLAT", c.muted, "flat response")
                } else if s <= 1.5 {
                    ("GOOD", c.good, "under 1.5 : 1")
                } else if s <= 2.0 {
                    ("OK", c.accent, "under 2 : 1")
                } else {
                    ("HIGH", c.warn, "over 2 : 1")
                };
                (
                    fmt::swr(s),
                    swr_color(c, s),
                    Some((tag, tcol)),
                    sub.to_string(),
                )
            }
            None => (
                "…".to_string(),
                c.muted,
                None,
                if self.connected() {
                    "Sweeping…".into()
                } else {
                    String::new()
                },
            ),
        };
        let mut big_col_el = column![
            lbl("SWR AT TARGET", c),
            text(big).size(88).color(big_col).font(bold())
        ]
        .spacing(0);
        let mut tagrow = row![].spacing(8).align_y(Alignment::Center);
        if let Some((t, tc)) = tag {
            tagrow = tagrow.push(chip(t, c.on_accent, tc));
        }
        tagrow = tagrow.push(text(sub).size(14).color(c.muted));
        big_col_el = big_col_el.push(tagrow);
        if let Some(r) = result.filter(|r| r.stars > 0 && calibrated) {
            big_col_el = big_col_el.push(text(fmt::stars(r.stars)).size(28).color(c.accent));
        }
        big_col_el = big_col_el.push(
            text(format!("at {}", fmt::freq(self.target)))
                .size(14)
                .color(c.text),
        );

        // trim hint
        let hint: El = match result {
            Some(r) if r.no_load => warn_box("No load", "Check coax and connector.", c),
            Some(r) if r.flat => {
                warn_box("NO DIP", "Broadband antenna, dummy load or lossy coax.", c)
            }
            Some(r) => match r.trim {
                Some(Trim::OnTarget) => column![
                    text("✓ ON TARGET").size(40).color(c.good).font(bold()),
                    text(format!("dip is {}", fmt::freq(r.dip_freq)))
                        .size(16)
                        .color(c.text),
                ]
                .spacing(6)
                .into(),
                Some(Trim::Shorten { pct }) | Some(Trim::Lengthen { pct }) => {
                    let short = matches!(r.trim, Some(Trim::Shorten { .. }));
                    column![
                        lbl("TRIM HINT", c),
                        row![
                            text(if short { "SHORTEN" } else { "LENGTHEN" })
                                .size(40)
                                .color(c.accent)
                                .font(bold()),
                            text(format!("{pct:.1}%"))
                                .size(32)
                                .color(c.text)
                                .font(bold()),
                        ]
                        .spacing(14)
                        .align_y(Alignment::Center),
                        text(format!(
                            "dip is {}  {}",
                            fmt::freq(r.dip_freq),
                            if short {
                                "below target"
                            } else {
                                "above target"
                            }
                        ))
                        .size(16)
                        .color(c.text),
                        text(if short {
                            "Antenna is long: resonance is too low."
                        } else {
                            "Antenna is short: resonance is too high."
                        })
                        .size(13)
                        .color(c.muted),
                    ]
                    .spacing(6)
                    .into()
                }
                Some(Trim::Outside) => column![
                    lbl("TRIM HINT", c),
                    text("dip is outside the sweep")
                        .size(24)
                        .color(c.warn)
                        .font(bold()),
                    text(if r.dip_pos == DipPos::BelowSweep {
                        "Lowest SWR at the low edge: antenna is probably too long."
                    } else {
                        "Lowest SWR at the high edge: antenna is probably too short."
                    })
                    .size(14)
                    .color(c.text),
                ]
                .spacing(6)
                .into(),
                None => space().into(),
            },
            None => space().into(),
        };

        col = col.push(
            row![
                card(big_col_el, c).width(330),
                card(hint, c).width(Fill).height(Length::Shrink)
            ]
            .spacing(12),
        );

        // rows
        let best: El = match result {
            Some(r) if !r.no_load => {
                let at = match r.dip_pos {
                    DipPos::Inside => format!("at {}", fmt::freq(r.dip_freq)),
                    DipPos::BelowSweep => "at low edge".into(),
                    DipPos::AboveSweep => "at high edge".into(),
                };
                let col = if r.dip_pos == DipPos::Inside {
                    c.text
                } else {
                    c.warn
                };
                row![
                    val(fmt::swr(r.dip_swr), swr_color(c, r.dip_swr)),
                    text(at).size(14).color(col)
                ]
                .spacing(8)
                .align_y(Alignment::Center)
                .into()
            }
            _ => val("—", c.muted).into(),
        };
        let z: El = match result {
            Some(r) if !r.no_load => {
                val(fmt::impedance(r.target_z.re, r.target_z.im), c.text).into()
            }
            _ => val("—", c.muted).into(),
        };
        let bw: El = match result.and_then(|r| r.bw) {
            Some((lo, hi, clo, chi)) => {
                let w = fmt::freq(hi - lo);
                let s = if clo || chi { format!(">{w}") } else { w };
                row![
                    val(s, c.text),
                    text(format!("{} – {}", fmt::mhz(lo), fmt::mhz(hi)))
                        .size(13)
                        .color(c.muted)
                ]
                .spacing(8)
                .align_y(Alignment::Center)
                .into()
            }
            None => val("none", c.muted).into(),
        };
        let edges: El = match result.and_then(|r| r.edge_swr) {
            Some((a, b)) if !result.unwrap().no_load => row![
                text("lo").size(13).color(c.muted),
                val(fmt::swr(a), swr_color(c, a)),
                text("hi").size(13).color(c.muted),
                val(fmt::swr(b), swr_color(c, b)),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
            .into(),
            _ => val("—", c.muted).into(),
        };
        let target_row = row![
            text_input("MHz", &self.target_input)
                .on_input(Message::TargetInput)
                .on_submit(Message::TargetSubmit)
                .width(110),
            btn("SET").on_press(Message::TargetSubmit),
            btn("−").on_press(Message::TargetNudge(-1)),
            btn("+").on_press(Message::TargetNudge(1)),
            btn("RESET").on_press(Message::TargetReset),
        ]
        .spacing(6)
        .align_y(Alignment::Center);
        col = col.push(
            card(
                column![
                    row![
                        kv("BEST SWR", best, c),
                        space().width(Fill),
                        kv("Z AT TARGET", z, c),
                        space().width(Fill),
                        kv("2:1 WIDTH", bw, c),
                        space().width(Fill),
                        kv("BAND EDGES", edges, c),
                    ]
                    .spacing(16),
                    rule::horizontal(1),
                    row![kv(
                        "TARGET (TYPE, CLICK GRAPH OR ←/→)",
                        target_row.into(),
                        c
                    )],
                ]
                .spacing(10),
                c,
            )
            .width(Fill),
        );
        if let Some(s) = self
            .compare
            .and_then(|seq| self.saved.iter().find(|s| s.seq == seq))
        {
            col = col.push(
                row![
                    chip("COMPARE", c.on_accent, c.muted),
                    text(format!(
                        "#{} was {} · {}",
                        s.seq,
                        fmt::swr(s.swr),
                        fmt::mhz(s.dip_freq)
                    ))
                    .size(14)
                    .color(c.text),
                    btn("CLEAR").on_press(Message::ClearCompare),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
        }
        col = col.push(
            canvas(Chart {
                kind: ChartKind::Swr,
                data: &self.ant_chart,
                colors: *c,
                on_click: Some(Message::TargetClick),
            })
            .width(Fill)
            .height(300),
        );
        col = col.push(
            row![
                self.run_buttons(),
                space().width(Fill),
                act("SAVE")
                    .on_press_maybe(result.filter(|r| !r.no_load).map(|_| Message::SaveResult)),
                btn("EXPORT S1P").on_press_maybe(self.live.as_ref().map(|_| Message::ExportS1p)),
                btn("EXPORT CSV").on_press_maybe(self.live.as_ref().map(|_| Message::ExportCsv)),
            ]
            .spacing(8),
        );
        col.into()
    }

    // ---------------------------------------------------------------- multi-band

    fn view_multi(&self, c: &Colors) -> El<'_> {
        let mut col = Column::new().spacing(12);
        col = col.push(
            row![
                lbl("GROUP", c),
                pick_list(
                    Group::ALL.to_vec(),
                    Some(self.multi_group),
                    Message::MultiGroup
                )
                .width(260),
                act(if self.multi_pos.is_some() {
                    "SCANNING…"
                } else {
                    "SCAN"
                })
                .on_press_maybe(
                    (self.multi_pos.is_none() && self.connected()).then_some(Message::MultiScan)
                ),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );
        if !self.connected() {
            col = col.push(warn_box(
                "NOT CONNECTED",
                "Connect the SAA2 (or DEMO) to scan.",
                c,
            ));
        }
        let mut t = Column::new().spacing(6);
        t = t.push(
            row![
                lbl("BAND", c).width(110),
                lbl("RANGE (MHz)", c).width(180),
                lbl("BEST SWR", c).width(100),
                lbl("AT", c).width(140),
                lbl("RATING", c).width(140),
            ]
            .spacing(8),
        );
        for (i, (b, st)) in self.multi_rows.iter().enumerate() {
            let (lo, hi) = bands::edges(*b, self.settings.region);
            let scanning = self.multi_pos == Some(i);
            let (s, at, rating): (El, El, El) = match st {
                MultiState::Pending => (
                    val(if scanning { "…" } else { "—" }, c.muted).into(),
                    space().into(),
                    space().into(),
                ),
                MultiState::NoCal => (
                    val("—", c.muted).into(),
                    space().into(),
                    chip("NO CAL", c.on_accent, c.warn),
                ),
                MultiState::Failed => (val("ERR", c.bad).into(), space().into(), space().into()),
                MultiState::Done { swr, freq, rough } => {
                    let rating: El = if *rough {
                        chip("NO CAL · ROUGH", c.on_accent, c.warn)
                    } else if *swr >= 5.0 {
                        chip("HIGH", c.on_accent, c.warn)
                    } else {
                        text(fmt::stars(analysis::stars(*swr)))
                            .size(18)
                            .color(swr_color(c, *swr))
                            .into()
                    };
                    (
                        val(fmt::swr(*swr), swr_color(c, *swr)).into(),
                        text(format!("{} MHz", fmt::mhz(*freq)))
                            .size(15)
                            .color(c.text)
                            .into(),
                        rating,
                    )
                }
            };
            t = t.push(
                row![
                    text(bands::BANDS[*b].name)
                        .size(16)
                        .font(bold())
                        .color(c.accent)
                        .width(110),
                    text(format!("{} – {}", fmt::mhz(lo), fmt::mhz(hi)))
                        .size(14)
                        .color(c.muted)
                        .width(180),
                    container(s).width(100),
                    container(at).width(140),
                    container(rating).width(140),
                    btn("OPEN").on_press(Message::MultiOpen(*b)),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
        }
        col = col.push(card(t, c).width(Fill));
        col.into()
    }

    // --------------------------------------------------------------------- tune

    fn view_tune(&self, c: &Colors) -> El<'_> {
        let mut col = Column::new().spacing(12);
        let steps: Vec<StepChoice> = [100u64, 1_000, 10_000, 100_000, 1_000_000]
            .into_iter()
            .map(StepChoice)
            .collect();
        col = col.push(
            row![
                lbl("FREQUENCY", c),
                text_input("MHz", &self.tune_input)
                    .on_input(Message::TuneInput)
                    .on_submit(Message::TuneSubmit)
                    .width(130),
                btn("SET").on_press(Message::TuneSubmit),
                btn("−").on_press(Message::TuneNudge(-1)),
                btn("+").on_press(Message::TuneNudge(1)),
                lbl("STEP", c),
                pick_list(steps, Some(StepChoice(self.tune_step)), |s: StepChoice| {
                    Message::TuneStep(s.0)
                })
                .width(110),
                btn("FROM BAND / DIP").on_press(Message::TuneFromBand),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        );
        if !self.connected() {
            col = col.push(warn_box("NOT CONNECTED", "Connect the SAA2 (or DEMO).", c));
        } else if self.tune_cal.is_none() {
            col = col.push(warn_box("NOT CALIBRATED HERE", "No calibration covers this frequency. Readings are rough (the VNA's own calibration only).", c));
        }
        let t = self.tune.as_ref();
        let s = t.map(|t| t.swr).unwrap_or(f64::NAN);
        let (tag, tcol) = if !s.is_finite() {
            ("", c.muted)
        } else if s <= 1.5 {
            ("GOOD", c.good)
        } else if s <= 2.0 {
            ("OK", c.accent)
        } else {
            ("HIGH", c.warn)
        };
        let mut big = column![
            lbl(format!("SWR AT {}", fmt::freq(self.tune_freq)), c),
            text(if t.is_some() {
                fmt::swr(s)
            } else {
                "…".into()
            })
            .size(96)
            .font(bold())
            .color(if t.is_some() {
                swr_color(c, s)
            } else {
                c.muted
            }),
        ];
        let mut r2 = row![].spacing(10).align_y(Alignment::Center);
        if !tag.is_empty() {
            r2 = r2.push(chip(tag, c.on_accent, tcol));
        }
        r2 = r2.push(
            text(format!(
                "best {}",
                if self.tune_best.is_finite() {
                    fmt::swr(self.tune_best)
                } else {
                    "—".into()
                }
            ))
            .size(16)
            .color(c.text),
        );
        r2 = r2.push(btn("RESET BEST").on_press(Message::TuneResetBest));
        big = big.push(r2);
        if s.is_finite() && self.tune_cal.is_some() {
            big = big.push(
                text(fmt::stars(analysis::stars(s)))
                    .size(28)
                    .color(c.accent),
            );
        }
        let rows: El = match t {
            Some(t) => {
                let (lc_label, lc) = t.series_lc(self.tune_freq);
                let (mag, ph, q) = t.mag_phase_q();
                let rl = t
                    .rl_db
                    .map(|v| format!("{v:.1} dB"))
                    .unwrap_or("> 80 dB".into());
                column![
                    kv(
                        "IMPEDANCE",
                        val(fmt::impedance(t.z.re, t.z.im), c.text).into(),
                        c
                    ),
                    kv(lc_label, val(lc, c.text).into(), c),
                    kv("RETURN LOSS", val(rl, c.text).into(), c),
                    kv(
                        "|Z|   PHASE   Q",
                        val(
                            format!(
                                "{} Ω   {:.1}°   {}",
                                if mag >= 100.0 {
                                    format!("{mag:.0}")
                                } else {
                                    format!("{mag:.1}")
                                },
                                ph,
                                if q < 10.0 {
                                    format!("{q:.2}")
                                } else {
                                    format!("{q:.1}")
                                }
                            ),
                            c.text
                        )
                        .into(),
                        c
                    ),
                ]
                .spacing(12)
                .into()
            }
            None => text("Waiting for a reading…").color(c.muted).into(),
        };
        col = col.push(row![card(big, c).width(420), card(rows, c).width(Fill)].spacing(12));
        col = col.push(
            card(
                column![
                    lbl("SWR METER", c),
                    canvas(Meter {
                        swr: if s.is_finite() { s } else { 1.0 },
                        best: self.tune_best,
                        colors: *c
                    })
                    .width(Fill)
                    .height(56)
                ]
                .spacing(6),
                c,
            )
            .width(Fill),
        );
        col = col.push(self.run_buttons());
        col.into()
    }

    // ------------------------------------------------------------------- charts

    fn view_charts(&self, c: &Colors) -> El<'_> {
        let mut col = Column::new().spacing(12);
        let kb = |k: ChartKind, s: &'static str| {
            button(text(s).size(14).font(bold()))
                .padding([7, 16])
                .style(if self.chart_kind == k {
                    button::primary
                } else {
                    button::secondary
                })
                .on_press(Message::SetChart(k))
        };
        col = col.push(
            row![
                kb(ChartKind::Swr, "SWR"),
                kb(ChartKind::Smith, "SMITH"),
                kb(ChartKind::Rx, "R + jX"),
                space().width(20),
                checkbox(self.chart_custom)
                    .label("Custom range")
                    .on_toggle(Message::ChartCustom),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );
        if self.chart_custom {
            col = col.push(
                row![
                    lbl("START", c),
                    text_input("MHz", &self.chart_start)
                        .on_input(Message::ChartStart)
                        .on_submit(Message::ChartApply)
                        .width(110),
                    lbl("STOP", c),
                    text_input("MHz", &self.chart_stop)
                        .on_input(Message::ChartStop)
                        .on_submit(Message::ChartApply)
                        .width(110),
                    act("APPLY").on_press(Message::ChartApply),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
        } else {
            col = col.push(self.band_controls(c));
        }
        let h = if self.chart_kind == ChartKind::Smith {
            560
        } else {
            440
        };
        let chart = canvas(Chart {
            kind: self.chart_kind,
            data: &self.chart,
            colors: *c,
            on_click: Some(Message::Marker),
        })
        .width(Fill)
        .height(h);
        // readout
        let readout: El = match (&self.live, self.chart.marker) {
            (Some(l), Some(m)) if !l.freqs.is_empty() => {
                let i = analysis::nearest_index(&l.freqs, m);
                let g = l.gref[i];
                let s = analysis::swr(g);
                let z = analysis::g2z(l.g50[i]);
                let tv = analysis::TuneValues {
                    swr: s,
                    z,
                    rl_db: analysis::return_loss_db(s),
                };
                let (lcl, lc) = tv.series_lc(l.freqs[i]);
                let (mag, ph, q) = tv.mag_phase_q();
                column![
                    kv("MARKER", val(fmt::freq(l.freqs[i]), c.trace2).into(), c),
                    kv("SWR", val(fmt::swr(s), swr_color(c, s)).into(), c),
                    kv(
                        "RL",
                        val(
                            tv.rl_db
                                .map(|v| format!("{v:.1} dB"))
                                .unwrap_or("> 80 dB".into()),
                            c.text
                        )
                        .into(),
                        c
                    ),
                    kv("Z", val(fmt::impedance(z.re, z.im), c.text).into(), c),
                    kv(
                        "|Z| / PHASE / Q",
                        val(format!("{mag:.1} Ω / {ph:.1}° / {q:.2}"), c.text).into(),
                        c
                    ),
                    kv(lcl, val(lc, c.text).into(), c),
                    kv(
                        "Γ",
                        val(
                            format!(
                                "{:.3} ∠ {:.1}°",
                                l.g50[i].norm(),
                                l.g50[i].arg().to_degrees()
                            ),
                            c.text
                        )
                        .into(),
                        c
                    ),
                    btn("MARKER → DIP").on_press(Message::MarkerToDip),
                ]
                .spacing(10)
                .into()
            }
            _ => text(if self.connected() {
                "Sweeping…"
            } else {
                "Not connected."
            })
            .color(c.muted)
            .into(),
        };
        col = col.push(
            row![
                card(chart, c).width(Fill).padding(4),
                card(readout, c).width(260)
            ]
            .spacing(12),
        );
        col = col.push(
            row![
                self.run_buttons(),
                space().width(Fill),
                btn("EXPORT S1P").on_press_maybe(self.live.as_ref().map(|_| Message::ExportS1p)),
                btn("EXPORT CSV").on_press_maybe(self.live.as_ref().map(|_| Message::ExportCsv)),
            ]
            .spacing(8),
        );
        col.into()
    }

    fn cal_choices(&self) -> Vec<CalChoice> {
        let demo = self.demo_mode();
        self.cals
            .iter()
            .enumerate()
            .filter(|(_, s)| s.demo == demo)
            .map(|(i, s)| CalChoice(i, s.describe()))
            .collect()
    }

    fn meas_cal_row(&self, c: &Colors) -> El<'_> {
        let demo = self.demo_mode();
        let sel = self.meas_cal.and_then(|i| {
            self.cals
                .get(i)
                .filter(|s| s.demo == demo)
                .map(|s| CalChoice(i, s.describe()))
        });
        row![
            lbl("SWEEP USING CAL", c),
            pick_list(self.cal_choices(), sel, Message::MeasCal)
                .placeholder("no calibration yet")
                .width(Fill),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .into()
    }

    // -------------------------------------------------------------- cable check

    fn view_cable(&self, c: &Colors) -> El<'_> {
        let mut col = Column::new().spacing(12);
        let mut choices: Vec<CoaxChoice> = (0..analysis::COAX.len())
            .map(|i| CoaxChoice(Some(i)))
            .collect();
        choices.push(CoaxChoice(None));
        let sel = CoaxChoice(if self.settings.custom_vf.is_some() {
            None
        } else {
            Some(self.settings.coax_index)
        });
        let mut coax_row = row![
            lbl("COAX", c),
            pick_list(choices, Some(sel), Message::CoaxSelected).width(220)
        ]
        .spacing(8)
        .align_y(Alignment::Center);
        if self.settings.custom_vf.is_some() {
            coax_row = coax_row.push(lbl("VF", c));
            coax_row = coax_row.push(
                text_input("0.66", &self.custom_vf_input)
                    .on_input(Message::CustomVf)
                    .width(80),
            );
        }
        coax_row = coax_row.push(
            text(format!("VF in use: {:.2}", self.current_vf()))
                .size(13)
                .color(c.muted),
        );
        col = col.push(
            card(
                column![
                    text("Connect the coax to PORT 1 with the far end OPEN (nothing on it).")
                        .size(14)
                        .color(c.text),
                    coax_row,
                    self.meas_cal_row(c),
                    row![act("MEASURE").on_press_maybe(
                        (self.connected() && self.meas_cal.is_some() && !self.busy())
                            .then_some(Message::CableMeasure)
                    )],
                ]
                .spacing(10),
                c,
            )
            .width(Fill),
        );
        if let Some(e) = &self.cable_err {
            col = col.push(warn_box("CHECK", e, c));
        }
        if let Some(r) = &self.cable {
            let metres = self.settings.metres;
            col = col.push(
                card(
                    row![
                        kv(
                            "LENGTH",
                            text(fmt::length(r.length_m, metres))
                                .size(48)
                                .font(bold())
                                .color(c.accent)
                                .into(),
                            c
                        ),
                        space().width(Fill),
                        kv(
                            "FAR END",
                            val(
                                if r.shorted { "SHORT" } else { "OPEN END" },
                                if r.shorted { c.warn } else { c.good }
                            )
                            .into(),
                            c
                        ),
                        space().width(Fill),
                        kv(
                            "DELAY (ONE WAY)",
                            val(format!("{:.2} ns", r.delay / 2.0 * 1e9), c.text).into(),
                            c
                        ),
                    ]
                    .align_y(Alignment::Center),
                    c,
                )
                .width(Fill),
            );
            let unit = if metres { "100 m" } else { "100 ft" };
            let mut t = Column::new().spacing(6);
            t = t.push(
                row![
                    lbl("BAND", c).width(110),
                    lbl("FREQ", c).width(140),
                    lbl("LOSS (ONE WAY)", c).width(160),
                    lbl(format!("PER {unit}"), c).width(140)
                ]
                .spacing(8),
            );
            let mut any = false;
            for (name, f) in analysis::LOSS_TABLE {
                if let Some(l) = r.loss_at(*f) {
                    any = true;
                    let per = (r.length_m > 0.5)
                        .then(|| l / r.length_m * if metres { 100.0 } else { 30.48 });
                    let hi = l > 3.0;
                    t = t.push(
                        row![
                            text(*name).size(15).font(bold()).color(c.accent).width(110),
                            text(fmt::freq(*f)).size(14).color(c.text).width(140),
                            text(format!(
                                "{l:.2} dB{}",
                                if hi { "  (half the power gone)" } else { "" }
                            ))
                            .size(14)
                            .color(if hi { c.warn } else { c.text })
                            .width(160),
                            text(per.map(|p| format!("{p:.1} dB")).unwrap_or("—".into()))
                                .size(14)
                                .color(c.muted)
                                .width(140),
                        ]
                        .spacing(8),
                    );
                }
            }
            if !any {
                t = t
                    .push(text("No loss-table band inside this calibration range.").color(c.muted));
            }
            col = col.push(
                card(
                    column![lbl("LOSS TABLE (from return loss / 2)", c), t].spacing(8),
                    c,
                )
                .width(Fill),
            );
        }
        col.into()
    }

    // ---------------------------------------------------------------- coax test

    fn view_coax(&self, c: &Colors) -> El<'_> {
        let mut col = Column::new().spacing(12);
        let unit = if self.settings.metres { "m" } else { "ft" };
        let done = |b: bool| if b { "✓ " } else { "" };
        col = col.push(
            card(
                column![
                    self.meas_cal_row(c),
                    rule::horizontal(1),
                    row![
                        lbl("STEP 0 · REAL LENGTH (OPTIONAL)", c),
                        text_input("e.g. 12.5", &self.coax_len)
                            .on_input(Message::CoaxLen)
                            .width(110),
                        text(unit).color(c.muted),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    row![
                        lbl("STEP 1 · FAR END OPEN", c),
                        act(format!("{}MEASURE OPEN", done(self.coax_open.is_some())))
                            .on_press_maybe(
                                (self.connected() && self.meas_cal.is_some() && !self.busy())
                                    .then_some(Message::CoaxMeasureOpen)
                            ),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    row![
                        lbl("STEP 2 · FAR END SHORTED", c),
                        act(format!("{}MEASURE SHORT", done(self.coax_short.is_some())))
                            .on_press_maybe(
                                (self.connected() && self.coax_open.is_some() && !self.busy())
                                    .then_some(Message::CoaxMeasureShort)
                            ),
                        btn("RESET").on_press(Message::CoaxReset),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                ]
                .spacing(12),
                c,
            )
            .width(Fill),
        );
        if let Some(r) = &self.coax_result {
            let z0: El = match r.z0 {
                Some(z) => text(format!("{z:.1} Ω"))
                    .size(48)
                    .font(bold())
                    .color(c.accent)
                    .into(),
                None => val("Couldn't tell", c.warn).into(),
            };
            let mut rr = row![kv("IMPEDANCE (Z0)", z0, c), space().width(Fill)]
                .align_y(Alignment::Center)
                .spacing(16);
            rr = rr.push(kv(
                "DELAY (ONE WAY)",
                val(format!("{:.2} ns", r.delay / 2.0 * 1e9), c.text).into(),
                c,
            ));
            if let Some(l) = r.length_m {
                rr = rr.push(kv(
                    "LENGTH (YOURS)",
                    val(fmt::length(l, self.settings.metres), c.text).into(),
                    c,
                ));
            }
            rr = rr.push(match r.vf {
                Some(v) => kv(
                    "VELOCITY FACTOR",
                    val(
                        format!("{v:.3}"),
                        if (0.3..=0.99).contains(&v) {
                            c.text
                        } else {
                            c.warn
                        },
                    )
                    .into(),
                    c,
                ),
                None => kv(
                    "VELOCITY FACTOR",
                    text("type the length").size(14).color(c.muted).into(),
                    c,
                ),
            });
            let mut colr = column![rr].spacing(10);
            if r.vf.is_some() {
                colr = colr.push(btn("USE VF IN CABLE CHECK").on_press(Message::CoaxUseVf));
            }
            col = col.push(card(colr, c).width(Fill));
        }
        col.into()
    }

    // --------------------------------------------------------------- calibrate

    fn view_cal(&self, c: &Colors) -> El<'_> {
        let mut left = Column::new().spacing(12);
        let points: Vec<usize> = vec![101, 201, 401, 801, 1024];
        let avgs: Vec<usize> = vec![1, 2, 4, 8, 16];
        let mut range_row = row![
            lbl("RANGE", c),
            pick_list(
                CalPreset::ALL.to_vec(),
                Some(self.cal_preset),
                Message::CalPresetSel
            )
            .width(280)
        ]
        .spacing(8)
        .align_y(Alignment::Center);
        if self.cal_preset == CalPreset::BandOnly {
            range_row = range_row.push(
                pick_list(
                    bands::choices(),
                    Some(BandChoice(self.band)),
                    Message::BandSelected,
                )
                .width(110),
            );
        }
        left = left.push(range_row);
        if self.cal_preset == CalPreset::Custom {
            left = left.push(
                row![
                    lbl("START", c),
                    text_input("MHz", &self.cal_start)
                        .on_input(Message::CalStart)
                        .width(100),
                    lbl("STOP", c),
                    text_input("MHz", &self.cal_stop)
                        .on_input(Message::CalStop)
                        .width(100),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
        }
        left = left.push(
            row![
                lbl("POINTS", c),
                pick_list(points, Some(self.cal_points), Message::CalPoints).width(90),
                lbl("AVERAGE", c),
                pick_list(avgs, Some(self.cal_avg), Message::CalAvg).width(70),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );
        let range_txt = match self.cal_range() {
            Some((a, b)) => format!(
                "{} – {}  →  saved as \"{}\"",
                fmt::freq(a),
                fmt::freq(b),
                self.cal_name()
            ),
            None => "Range not valid (0.05 – 3000 MHz)".into(),
        };
        left = left.push(text(range_txt).size(14).color(c.text));
        left = left.push(text("Connect each part to PORT 1 (CH0 · S11) at the end of the cable you use for measuring. PORT 2 is not used.").size(13).color(c.muted));
        for (k, st) in Standard::ALL.iter().enumerate() {
            let have = self.cal_meas.get(*st).is_some();
            let busy = self.cal_busy == Some(*st);
            let label = format!(
                "{}STEP {} OF 3 · {}",
                if have { "✓ " } else { "" },
                k + 1,
                st.name()
            );
            let b = button(
                text(if busy {
                    format!("MEASURING {}…", st.name())
                } else {
                    label
                })
                .size(15)
                .font(bold()),
            )
            .padding([10, 16])
            .width(Fill)
            .style(if have {
                button::success
            } else {
                button::secondary
            })
            .on_press_maybe(
                (self.connected() && self.cal_busy.is_none()).then_some(Message::CalMeasure(*st)),
            );
            left = left.push(b);
        }
        if let Some(w) = &self.cal_warning {
            left = left.push(warn_box("CHECK THE PARTS", w, c));
        }
        left = left.push(
            row![
                act(if self.cal_armed {
                    "SAVE (CONFIRM)"
                } else {
                    "SAVE CALIBRATION"
                })
                .on_press_maybe(self.cal_meas.complete().then_some(Message::CalSave)),
                btn("REDO").on_press(Message::CalRedo),
                checkbox(self.settings.spike_repair)
                    .label("Spike repair")
                    .on_toggle(Message::SetSpikeRepair),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );
        if let Some(name) = &self.cal_done {
            if let Some(s) = self.cals.iter().find(|s| &s.name == name) {
                let mut chips = row![].spacing(4);
                for (i, b) in bands::BANDS.iter().enumerate() {
                    let (lo, hi) = bands::edges(i, self.settings.region);
                    if s.covers(lo, hi) {
                        chips = chips.push(chip(b.name, c.on_accent, c.good));
                    }
                }
                left = left.push(
                    card(
                        column![
                            text("✓ CALIBRATED").size(24).font(bold()).color(c.good),
                            kv(
                                "RANGE",
                                val(
                                    format!("{} – {}", fmt::freq(s.start), fmt::freq(s.stop)),
                                    c.text
                                )
                                .into(),
                                c
                            ),
                            kv("POINTS", val(s.freqs.len().to_string(), c.text).into(), c),
                            kv("SAVED AS", val(s.name.clone(), c.text).into(), c),
                            lbl("READY BANDS", c),
                            chips.wrap(),
                            row![
                                btn("REDO").on_press(Message::CalRedo),
                                act("ANTENNA CHECK").on_press(Message::Nav(Screen::Antenna))
                            ]
                            .spacing(8),
                        ]
                        .spacing(8),
                        c,
                    )
                    .width(Fill),
                );
            }
        }
        // saved slots
        let mut right = Column::new().spacing(8);
        right = right.push(lbl("SAVED CALIBRATIONS", c));
        if self.cals.is_empty() {
            right = right.push(text("None yet.").color(c.muted));
        }
        for (i, s) in self.cals.iter().enumerate() {
            let nb = bands::BANDS
                .iter()
                .enumerate()
                .filter(|(k, _)| {
                    let (lo, hi) = bands::edges(*k, self.settings.region);
                    s.covers(lo, hi)
                })
                .count();
            right = right.push(
                card(
                    row![
                        column![
                            text(if s.demo {
                                format!("{} (DEMO)", s.name)
                            } else {
                                s.name.clone()
                            })
                            .size(15)
                            .font(bold())
                            .color(if s.demo {
                                c.muted
                            } else {
                                c.accent
                            }),
                            text(format!(
                                "{} – {} · {} pts · {} bands",
                                fmt::freq(s.start),
                                fmt::freq(s.stop),
                                s.freqs.len(),
                                nb
                            ))
                            .size(12)
                            .color(c.muted),
                        ]
                        .spacing(2)
                        .width(Fill),
                        button(
                            text(if self.cal_delete_armed == Some(i) {
                                "CONFIRM"
                            } else {
                                "DELETE"
                            })
                            .size(12)
                            .font(bold())
                        )
                        .style(button::danger)
                        .on_press(Message::CalDelete(i)),
                    ]
                    .align_y(Alignment::Center)
                    .spacing(8),
                    c,
                )
                .padding(8)
                .width(Fill),
            );
        }
        right = right.push(
            row![
                btn("BACK UP…").on_press(Message::CalExport),
                btn("RESTORE / IMPORT .cal…").on_press(Message::CalImport)
            ]
            .spacing(8),
        );
        row![
            card(left, c).width(Length::FillPortion(3)),
            container(right).width(Length::FillPortion(2))
        ]
        .spacing(12)
        .into()
    }

    // ------------------------------------------------------------------ saved

    fn view_saved(&self, c: &Colors) -> El<'_> {
        let mut col = Column::new().spacing(8);
        if self.saved.is_empty() {
            col = col.push(text("Nothing saved yet. In Antenna Check, press SAVE to keep a result to compare against later.").color(c.muted));
        }
        let mut v: Vec<_> = self.saved.iter().collect();
        v.sort_by_key(|s| std::cmp::Reverse(s.seq));
        for s in v {
            col = col.push(
                card(
                    row![
                        text(format!("#{}", s.seq))
                            .size(16)
                            .font(bold())
                            .color(c.muted)
                            .width(50),
                        text(&s.band)
                            .size(16)
                            .font(bold())
                            .color(c.accent)
                            .width(110),
                        text(fmt::swr(s.swr))
                            .size(18)
                            .font(bold())
                            .color(swr_color(c, s.swr))
                            .width(70),
                        text(fmt::stars(analysis::stars(s.swr)))
                            .size(16)
                            .color(c.accent)
                            .width(110),
                        text(format!("{} MHz", fmt::mhz(s.dip_freq)))
                            .size(15)
                            .color(c.text)
                            .width(Fill),
                        act("COMPARE").on_press(Message::SavedCompare(s.seq)),
                        button(
                            text(if self.saved_delete_armed == Some(s.seq) {
                                "CONFIRM"
                            } else {
                                "DELETE"
                            })
                            .size(12)
                            .font(bold())
                        )
                        .style(button::danger)
                        .on_press(Message::SavedDelete(s.seq)),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    c,
                )
                .padding(8)
                .width(Fill),
            );
        }
        col = col.push(text("COMPARE lays the saved curve under a live sweep of the same band. The newest 10 are kept.").size(13).color(c.muted));
        col.into()
    }

    // ---------------------------------------------------------------- settings

    fn view_settings(&self, c: &Colors) -> El<'_> {
        let tc = c.text;
        let line = move |label: &'static str, w: El<'static>| -> El<'static> {
            row![text(label).size(14).color(tc).width(220), w]
                .spacing(8)
                .align_y(Alignment::Center)
                .into()
        };
        let pts: Vec<usize> = vec![51, 101, 201, 401, 801, 1024];
        let avgs: Vec<usize> = vec![1, 2, 4, 8, 16];
        let mpts: Vec<usize> = vec![21, 51, 101];
        let settings = column![
            lbl("DISPLAY", c),
            line(
                "Theme",
                pick_list(
                    ThemeKind::ALL.to_vec(),
                    Some(self.settings.theme),
                    Message::SetTheme
                )
                .width(280)
                .into()
            ),
            line(
                "Units",
                pick_list(
                    vec![UnitChoice(true), UnitChoice(false)],
                    Some(UnitChoice(self.settings.metres)),
                    |u: UnitChoice| Message::SetMetres(u.0)
                )
                .width(160)
                .into()
            ),
            rule::horizontal(1),
            lbl("MEASUREMENT", c),
            line(
                "Reference impedance",
                pick_list(
                    vec![RefChoice(false), RefChoice(true)],
                    Some(RefChoice(self.settings.z75)),
                    |r: RefChoice| Message::SetZ75(r.0)
                )
                .width(160)
                .into()
            ),
            line(
                "ITU region",
                pick_list(
                    Region::ALL.to_vec(),
                    Some(self.settings.region),
                    Message::SetRegion
                )
                .width(280)
                .into()
            ),
            line(
                "Sweep points",
                pick_list(pts, Some(self.settings.points), Message::SetPoints)
                    .width(100)
                    .into()
            ),
            line(
                "Averaging (sweeps)",
                pick_list(avgs, Some(self.settings.average), Message::SetAverage)
                    .width(100)
                    .into()
            ),
            line(
                "Multi-band points / band",
                pick_list(
                    mpts,
                    Some(self.settings.multi_points),
                    Message::SetMultiPoints
                )
                .width(100)
                .into()
            ),
            line(
                "Cal spike repair",
                checkbox(self.settings.spike_repair)
                    .label("7-point median fix of cal spikes")
                    .on_toggle(Message::SetSpikeRepair)
                    .into()
            ),
        ]
        .spacing(10);
        let dev = self
            .device
            .as_ref()
            .map(|d| d.describe())
            .unwrap_or("not connected".into());
        let about = column![
            lbl("ABOUT", c),
            text("DipStick-Software — antenna analyzer screens after HamRadioDude's NanoVNA DipStick, for the S-A-A-2 / NanoVNA V2_2.").size(14).color(c.text),
            text(format!("Device: {dev}")).size(13).color(c.muted),
            text("Protocol: V2 USB binary registers (DiSlord SAA2 firmware has no text console). The VNA shows USB MODE while the app sweeps; S11 = rev0 / fwd0 from CH0.").size(13).color(c.muted),
            text("Calibration and analysis run on this PC. DISCONNECT or closing the app returns the VNA to its own screen.").size(13).color(c.muted),
            text(format!("Data folder: {}", crate::storage::data_dir().display())).size(13).color(c.muted),
            text("Keys: ←/→ target or tune step · ↑/↓ band · M mode · S save · Space run/pause").size(13).color(c.muted),
        ]
        .spacing(6);
        column![card(settings, c).width(Fill), card(about, c).width(Fill)]
            .spacing(12)
            .into()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct StepChoice(u64);
impl std::fmt::Display for StepChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.0 {
            s if s >= 1_000_000 => write!(f, "{} MHz", s / 1_000_000),
            s if s >= 1_000 => write!(f, "{} kHz", s / 1_000),
            s => write!(f, "{s} Hz"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct UnitChoice(bool);
impl std::fmt::Display for UnitChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.0 { "Metres" } else { "Feet" })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct RefChoice(bool);
impl std::fmt::Display for RefChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.0 { "75 Ω" } else { "50 Ω" })
    }
}

impl std::fmt::Display for crate::charts::ChartKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            ChartKind::Swr => "SWR",
            ChartKind::Smith => "Smith",
            ChartKind::Rx => "R + jX",
        })
    }
}
