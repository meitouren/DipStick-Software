//! Canvas charts: SWR graph, Smith chart, R + jX, SWR meter.

use crate::analysis::{g2z, meter_x};
use crate::theme::Colors;
use iced::mouse;
use iced::widget::canvas::{self, Frame, Geometry, LineDash, Path, Stroke, Text};
use iced::{Color, Pixels, Point, Rectangle, Renderer, Size, Theme};
use num_complex::Complex64 as C64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChartKind {
    Swr,
    Smith,
    Rx,
}

#[derive(Debug, Clone, Default)]
pub struct ChartData {
    pub freqs: Vec<f64>,
    pub g50: Vec<C64>,
    pub swr: Vec<f64>,
    pub band: Option<(f64, f64, String)>,
    pub target: Option<f64>,
    pub dip: Option<f64>,
    pub marker: Option<f64>,
    /// Saved curve: f0, f1, swr values
    pub compare: Option<(f64, f64, Vec<f64>)>,
    /// None = auto
    pub fixed_top: Option<f64>,
    pub z_ref: f64,
}

pub struct Chart<'a, M> {
    pub kind: ChartKind,
    pub data: &'a ChartData,
    pub colors: Colors,
    pub on_click: Option<fn(f64) -> M>,
}

const PAD_L: f32 = 46.0;
const PAD_R: f32 = 14.0;
const PAD_T: f32 = 12.0;
const PAD_B: f32 = 30.0;

fn text(
    frame: &mut Frame,
    s: impl Into<String>,
    p: Point,
    color: Color,
    size: f32,
    ax: iced::alignment::Horizontal,
) {
    frame.fill_text(Text {
        content: s.into(),
        position: p,
        color,
        size: Pixels(size),
        align_x: match ax {
            iced::alignment::Horizontal::Left => iced::widget::text::Alignment::Left,
            iced::alignment::Horizontal::Center => iced::widget::text::Alignment::Center,
            iced::alignment::Horizontal::Right => iced::widget::text::Alignment::Right,
        },
        align_y: iced::alignment::Vertical::Center,
        ..Text::default()
    });
}

fn stroke(color: Color, w: f32) -> Stroke<'static> {
    Stroke::default().with_color(color).with_width(w)
}

fn dashed(color: Color, w: f32) -> Stroke<'static> {
    Stroke {
        line_dash: LineDash {
            segments: &[5.0, 4.0],
            offset: 0,
        },
        ..stroke(color, w)
    }
}

impl<'a, M> Chart<'a, M> {
    fn plot_rect(&self, size: Size) -> Rectangle {
        Rectangle {
            x: PAD_L,
            y: PAD_T,
            width: (size.width - PAD_L - PAD_R).max(10.0),
            height: (size.height - PAD_T - PAD_B).max(10.0),
        }
    }

    fn f_range(&self) -> (f64, f64) {
        let d = self.data;
        match (d.freqs.first(), d.freqs.last()) {
            (Some(a), Some(b)) if b > a => (*a, *b),
            _ => (0.0, 1.0),
        }
    }

    fn x_of(&self, r: &Rectangle, f: f64) -> f32 {
        let (f0, f1) = self.f_range();
        r.x + ((f - f0) / (f1 - f0)) as f32 * r.width
    }

    fn f_of(&self, r: &Rectangle, x: f32) -> f64 {
        let (f0, f1) = self.f_range();
        f0 + ((x - r.x) / r.width).clamp(0.0, 1.0) as f64 * (f1 - f0)
    }

    fn smith_geom(&self, size: Size) -> (Point, f32) {
        let rad = (size.width.min(size.height) / 2.0 - 22.0).max(10.0);
        (Point::new(size.width / 2.0, size.height / 2.0), rad)
    }

    fn draw_freq_axis(&self, frame: &mut Frame, r: &Rectangle) {
        let c = &self.colors;
        let d = self.data;
        let (f0, f1) = self.f_range();
        if let Some((lo, hi, name)) = &d.band {
            let x0 = self.x_of(r, *lo).clamp(r.x, r.x + r.width);
            let x1 = self.x_of(r, *hi).clamp(r.x, r.x + r.width);
            if x1 > x0 {
                frame.fill_rectangle(
                    Point::new(x0, r.y),
                    Size::new(x1 - x0, r.height),
                    c.band_fill,
                );
                for x in [x0, x1] {
                    frame.stroke(
                        &Path::line(Point::new(x, r.y), Point::new(x, r.y + r.height)),
                        stroke(c.accent, 1.0),
                    );
                }
                text(
                    frame,
                    name.clone(),
                    Point::new((x0 + x1) / 2.0, r.y + 10.0),
                    c.accent,
                    13.0,
                    iced::alignment::Horizontal::Center,
                );
            }
        }
        let yb = r.y + r.height + 15.0;
        text(
            frame,
            format!("{:.3}", f0 / 1e6),
            Point::new(r.x, yb),
            c.muted,
            12.0,
            iced::alignment::Horizontal::Left,
        );
        text(
            frame,
            "MHz",
            Point::new(r.x + r.width / 2.0, yb),
            c.muted,
            12.0,
            iced::alignment::Horizontal::Center,
        );
        text(
            frame,
            format!("{:.3}", f1 / 1e6),
            Point::new(r.x + r.width, yb),
            c.muted,
            12.0,
            iced::alignment::Horizontal::Right,
        );
        if let Some(t) = d.target {
            let x = self.x_of(r, t);
            if x >= r.x && x <= r.x + r.width {
                frame.stroke(
                    &Path::line(Point::new(x, r.y), Point::new(x, r.y + r.height)),
                    dashed(c.text, 1.0),
                );
            }
        }
        if let Some(t) = d.dip {
            let x = self.x_of(r, t);
            if x >= r.x && x <= r.x + r.width {
                frame.stroke(
                    &Path::line(Point::new(x, r.y), Point::new(x, r.y + r.height)),
                    stroke(c.good, 1.5),
                );
            }
        }
        if let Some(t) = d.marker {
            let x = self.x_of(r, t);
            if x >= r.x && x <= r.x + r.width {
                frame.stroke(
                    &Path::line(Point::new(x, r.y), Point::new(x, r.y + r.height)),
                    stroke(c.trace2, 1.5),
                );
            }
        }
    }

    fn draw_swr(&self, frame: &mut Frame, size: Size) {
        let c = &self.colors;
        let d = self.data;
        let r = self.plot_rect(size);
        frame.fill_rectangle(Point::new(r.x, r.y), r.size(), c.panel);
        let max = d
            .swr
            .iter()
            .copied()
            .filter(|v| v.is_finite())
            .fold(1.0, f64::max);
        let top = d.fixed_top.unwrap_or_else(|| {
            [2.0, 3.0, 5.0, 10.0]
                .into_iter()
                .find(|t| max <= *t)
                .unwrap_or(10.0)
        });
        let y_of = |s: f64| r.y + r.height - ((s.min(top) - 1.0) / (top - 1.0)) as f32 * r.height;
        let mut k = 1.0;
        let step = if top > 5.0 { 1.0 } else { 0.5 };
        while k <= top + 1e-9 {
            let y = y_of(k);
            frame.stroke(
                &Path::line(Point::new(r.x, y), Point::new(r.x + r.width, y)),
                stroke(c.grid, 1.0),
            );
            text(
                frame,
                format!("{k:.1}"),
                Point::new(r.x - 6.0, y),
                c.muted,
                12.0,
                iced::alignment::Horizontal::Right,
            );
            k += step;
        }
        self.draw_freq_axis(frame, &r);
        let y2 = y_of(2.0);
        frame.stroke(
            &Path::line(Point::new(r.x, y2), Point::new(r.x + r.width, y2)),
            dashed(c.warn, 1.0),
        );
        text(
            frame,
            "2:1",
            Point::new(r.x + r.width - 4.0, y2 - 9.0),
            c.warn,
            12.0,
            iced::alignment::Horizontal::Right,
        );
        if let Some((f0, f1, curve)) = &d.compare {
            if curve.len() > 1 {
                let path = Path::new(|p| {
                    for (i, s) in curve.iter().enumerate() {
                        let f = f0 + (f1 - f0) * i as f64 / (curve.len() - 1) as f64;
                        let pt = Point::new(self.x_of(&r, f).clamp(r.x, r.x + r.width), y_of(*s));
                        if i == 0 {
                            p.move_to(pt)
                        } else {
                            p.line_to(pt)
                        }
                    }
                });
                frame.stroke(&path, stroke(c.muted, 1.5));
            }
        }
        if d.swr.len() > 1 {
            let path = Path::new(|p| {
                for (i, s) in d.swr.iter().enumerate() {
                    let s = if s.is_finite() { *s } else { top };
                    let pt = Point::new(self.x_of(&r, d.freqs[i]), y_of(s));
                    if i == 0 {
                        p.move_to(pt)
                    } else {
                        p.line_to(pt)
                    }
                }
            });
            frame.stroke(&path, stroke(c.trace, 2.0));
        } else {
            text(
                frame,
                "Sweeping…",
                Point::new(r.x + r.width / 2.0, r.y + r.height / 2.0),
                c.muted,
                16.0,
                iced::alignment::Horizontal::Center,
            );
        }
        frame.stroke(
            &Path::rectangle(Point::new(r.x, r.y), r.size()),
            stroke(c.grid, 1.0),
        );
    }

    fn draw_rx(&self, frame: &mut Frame, size: Size) {
        let c = &self.colors;
        let d = self.data;
        let r = self.plot_rect(size);
        frame.fill_rectangle(Point::new(r.x, r.y), r.size(), c.panel);
        let zs: Vec<C64> = d.g50.iter().map(|g| g2z(*g)).collect();
        let m = zs
            .iter()
            .flat_map(|z| [z.re.abs(), z.im.abs()])
            .filter(|v| v.is_finite())
            .fold(10.0, f64::max);
        let s = [25.0, 50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0]
            .into_iter()
            .find(|s| m <= *s)
            .unwrap_or(5000.0);
        let y_of = |v: f64| r.y + r.height / 2.0 - (v.clamp(-s, s) / s) as f32 * r.height / 2.0;
        for k in [-1.0, -0.5, 0.0, 0.5, 1.0] {
            let y = y_of(k * s);
            frame.stroke(
                &Path::line(Point::new(r.x, y), Point::new(r.x + r.width, y)),
                stroke(if k == 0.0 { c.muted } else { c.grid }, 1.0),
            );
            text(
                frame,
                format!("{:.0}", k * s),
                Point::new(r.x - 6.0, y),
                c.muted,
                12.0,
                iced::alignment::Horizontal::Right,
            );
        }
        self.draw_freq_axis(frame, &r);
        if zs.len() > 1 {
            for (sel, col) in [(0, c.trace), (1, c.text)] {
                let path = Path::new(|p| {
                    for (i, z) in zs.iter().enumerate() {
                        let v = if sel == 0 { z.re } else { z.im };
                        let pt = Point::new(
                            self.x_of(&r, d.freqs[i]),
                            y_of(if v.is_finite() { v } else { 0.0 }),
                        );
                        if i == 0 {
                            p.move_to(pt)
                        } else {
                            p.line_to(pt)
                        }
                    }
                });
                frame.stroke(&path, stroke(col, 2.0));
            }
        }
        text(
            frame,
            "R",
            Point::new(r.x + 10.0, r.y + 12.0),
            c.trace,
            14.0,
            iced::alignment::Horizontal::Left,
        );
        text(
            frame,
            "X",
            Point::new(r.x + 28.0, r.y + 12.0),
            c.text,
            14.0,
            iced::alignment::Horizontal::Left,
        );
        frame.stroke(
            &Path::rectangle(Point::new(r.x, r.y), r.size()),
            stroke(c.grid, 1.0),
        );
    }

    fn draw_smith(&self, frame: &mut Frame, size: Size) {
        let c = &self.colors;
        let d = self.data;
        let (ctr, rad) = self.smith_geom(size);
        let to_pt = |g: C64| Point::new(ctr.x + g.re as f32 * rad, ctr.y - g.im as f32 * rad);
        let zg = |r: f64, x: f64| {
            let z = C64::new(r, x);
            (z - 1.0) / (z + 1.0)
        };
        frame.fill(&Path::circle(ctr, rad), c.panel);
        // constant resistance circles: centre r/(r+1), radius 1/(r+1)
        for rr in [0.2f64, 0.5, 1.0, 2.0, 5.0] {
            let cx = rr / (rr + 1.0);
            let rad_r = 1.0 / (rr + 1.0);
            frame.stroke(
                &Path::circle(to_pt(C64::new(cx, 0.0)), rad_r as f32 * rad),
                stroke(c.grid, 1.0),
            );
        }
        // constant reactance arcs
        for xx in [0.2, 0.5, 1.0, 2.0, 5.0, -0.2, -0.5, -1.0, -2.0, -5.0] {
            let path = Path::new(|p| {
                for i in 0..=240 {
                    let phi = i as f64 / 240.0 * (std::f64::consts::FRAC_PI_2 - 1e-3);
                    let rr = phi.tan();
                    let pt = to_pt(zg(rr, xx));
                    if i == 0 {
                        p.move_to(pt)
                    } else {
                        p.line_to(pt)
                    }
                }
            });
            frame.stroke(&path, stroke(c.grid, 1.0));
        }
        frame.stroke(
            &Path::line(
                Point::new(ctr.x - rad, ctr.y),
                Point::new(ctr.x + rad, ctr.y),
            ),
            stroke(c.grid, 1.0),
        );
        frame.stroke(&Path::circle(ctr, rad), stroke(c.muted, 1.5));
        // 2:1 circle, relative to the port reference
        let g2 = 1.0 / 3.0;
        let (rc, rr) = if (d.z_ref - 50.0).abs() < 1e-6 {
            (C64::new(0.0, 0.0), g2)
        } else {
            // circle of |(Z−z)/(Z+z)| = 1/3 drawn in the 50 Ω chart
            let zr = d.z_ref / 50.0;
            let a = zg(zr * 0.5, 0.0);
            let b = zg(zr * 2.0, 0.0);
            (C64::new((a.re + b.re) / 2.0, 0.0), (b.re - a.re) / 2.0)
        };
        frame.stroke(
            &Path::circle(to_pt(rc), rr as f32 * rad),
            dashed(c.good, 1.0),
        );
        text(
            frame,
            "short",
            Point::new(ctr.x - rad - 4.0, ctr.y - 10.0),
            c.muted,
            12.0,
            iced::alignment::Horizontal::Right,
        );
        text(
            frame,
            "open",
            Point::new(ctr.x + rad + 4.0, ctr.y - 10.0),
            c.muted,
            12.0,
            iced::alignment::Horizontal::Left,
        );
        if d.g50.len() > 1 {
            let path = Path::new(|p| {
                for (i, g) in d.g50.iter().enumerate() {
                    let pt = to_pt(if g.norm() > 1.05 {
                        g / g.norm() * 1.05
                    } else {
                        *g
                    });
                    if i == 0 {
                        p.move_to(pt)
                    } else {
                        p.line_to(pt)
                    }
                }
            });
            frame.stroke(&path, stroke(c.trace, 2.0));
        }
        let mark = |frame: &mut Frame, f: f64, col: Color| {
            if d.freqs.len() > 1 {
                let i = crate::analysis::nearest_index(&d.freqs, f);
                frame.fill(&Path::circle(to_pt(d.g50[i]), 5.0), col);
            }
        };
        if let Some(f) = d.dip {
            mark(frame, f, c.good);
        }
        if let Some(f) = d.marker {
            mark(frame, f, c.trace2);
        }
    }
}

impl<'a, M: Clone> canvas::Program<M> for Chart<'a, M> {
    type State = bool; // mouse button held

    fn update(
        &self,
        state: &mut bool,
        event: &canvas::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<M>> {
        let f = self.on_click?;
        let pos = cursor.position_in(bounds);
        match event {
            canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if pos.is_some() {
                    *state = true;
                }
            }
            canvas::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                *state = false;
                return None;
            }
            canvas::Event::Mouse(mouse::Event::CursorMoved { .. }) if *state => {}
            _ => return None,
        }
        if !*state {
            return None;
        }
        let p = pos?;
        let freq = match self.kind {
            ChartKind::Smith => {
                let d = self.data;
                if d.g50.is_empty() {
                    return None;
                }
                let (ctr, rad) = self.smith_geom(bounds.size());
                let g = C64::new(((p.x - ctr.x) / rad) as f64, ((ctr.y - p.y) / rad) as f64);
                let i = d
                    .g50
                    .iter()
                    .enumerate()
                    .min_by(|a, b| (a.1 - g).norm().partial_cmp(&(b.1 - g).norm()).unwrap())?
                    .0;
                d.freqs[i]
            }
            _ => self.f_of(&self.plot_rect(bounds.size()), p.x),
        };
        Some(canvas::Action::publish(f(freq)).and_capture())
    }

    fn draw(
        &self,
        _state: &bool,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        match self.kind {
            ChartKind::Swr => self.draw_swr(&mut frame, bounds.size()),
            ChartKind::Smith => self.draw_smith(&mut frame, bounds.size()),
            ChartKind::Rx => self.draw_rx(&mut frame, bounds.size()),
        }
        vec![frame.into_geometry()]
    }

    fn mouse_interaction(
        &self,
        _s: &bool,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if self.on_click.is_some() && cursor.is_over(bounds) {
            mouse::Interaction::Crosshair
        } else {
            mouse::Interaction::default()
        }
    }
}

/// Horizontal SWR meter for Tune mode.
pub struct Meter {
    pub swr: f64,
    pub best: f64,
    pub colors: Colors,
}

impl<M> canvas::Program<M> for Meter {
    type State = ();
    fn draw(
        &self,
        _s: &(),
        renderer: &Renderer,
        _t: &Theme,
        bounds: Rectangle,
        _c: mouse::Cursor,
    ) -> Vec<Geometry> {
        let c = &self.colors;
        let mut frame = Frame::new(renderer, bounds.size());
        let w = bounds.width - 20.0;
        let (x0, y0, h) = (10.0, 6.0, 26.0);
        frame.fill_rectangle(Point::new(x0, y0), Size::new(w, h), c.panel);
        let v = meter_x(self.swr) as f32;
        let col = crate::theme::swr_color(c, self.swr);
        frame.fill_rectangle(Point::new(x0, y0), Size::new(w * v, h), col);
        if self.best.is_finite() {
            let bx = x0 + w * meter_x(self.best) as f32;
            frame.stroke(
                &Path::line(Point::new(bx, y0 - 3.0), Point::new(bx, y0 + h + 3.0)),
                stroke(Color::WHITE, 2.0),
            );
        }
        for (s, label) in [(1.0, "1"), (1.5, "1.5"), (2.0, "2"), (3.0, "3+")] {
            let x = x0 + w * meter_x(s) as f32;
            frame.stroke(
                &Path::line(Point::new(x, y0 + h), Point::new(x, y0 + h + 6.0)),
                stroke(c.muted, 1.0),
            );
            text(
                &mut frame,
                label,
                Point::new(x, y0 + h + 15.0),
                c.muted,
                12.0,
                iced::alignment::Horizontal::Center,
            );
        }
        frame.stroke(
            &Path::rectangle(Point::new(x0, y0), Size::new(w, h)),
            stroke(c.grid, 1.0),
        );
        vec![frame.into_geometry()]
    }
}
