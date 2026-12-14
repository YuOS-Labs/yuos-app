// SPDX-License-Identifier: GPL-3.0-only

//! GPU-accelerated macOS Activity Monitor history graphs (Canvas).

use crate::theme as ui;
use cosmic::iced::widget::canvas::{self, Frame, Geometry, Path, Stroke};
use cosmic::iced::{Color, Point, Rectangle, mouse};
use cosmic::{Renderer, Theme};

/// macOS CPU Load stacked area chart (System red + User blue).
pub struct CpuLoadGraph<'a> {
    pub samples: &'a [(f32, f32)], // (system_pct, user_pct)
    pub max_samples: usize,
}

impl<'a, M> canvas::Program<M, Theme, Renderer> for CpuLoadGraph<'a> {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry<Renderer>> {
        let mut frame = Frame::new(renderer, bounds.size());
        let w = bounds.width;
        let h = bounds.height;
        draw_grid(&mut frame, theme, w, h);

        if self.samples.len() < 2 {
            return vec![frame.into_geometry()];
        }

        let n = self.max_samples.max(2);
        let step = w / (n - 1) as f32;
        let start_x = w - (self.samples.len() - 1) as f32 * step;

        // Total (system + user) -> User blue area + top line
        let total_pts: Vec<Point> = self
            .samples
            .iter()
            .enumerate()
            .map(|(i, (sys, usr))| {
                let pct = (sys + usr).clamp(0.0, 100.0);
                Point::new(start_x + i as f32 * step, h - (pct / 100.0) * (h - 2.0) - 1.0)
            })
            .collect();

        // System -> Red area at bottom
        let sys_pts: Vec<Point> = self
            .samples
            .iter()
            .enumerate()
            .map(|(i, (sys, _))| {
                let pct = sys.clamp(0.0, 100.0);
                Point::new(start_x + i as f32 * step, h - (pct / 100.0) * (h - 2.0) - 1.0)
            })
            .collect();

        fill_area(&mut frame, &total_pts, h, Color { a: 0.28, ..ui::APPLE_BLUE });
        stroke_line(&mut frame, &total_pts, ui::APPLE_BLUE, 1.5);

        fill_area(&mut frame, &sys_pts, h, Color { a: 0.42, ..ui::APPLE_RED });
        stroke_line(&mut frame, &sys_pts, ui::APPLE_RED, 1.4);

        vec![frame.into_geometry()]
    }
}

/// macOS Memory Pressure / Energy Impact single-series dynamic area chart.
pub struct PressureGraph<'a> {
    pub samples: &'a [f32], // 0..100
    pub max_samples: usize,
    pub dynamic_pressure_color: bool,
    pub fixed_color: Color,
}

impl<'a, M> canvas::Program<M, Theme, Renderer> for PressureGraph<'a> {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry<Renderer>> {
        let mut frame = Frame::new(renderer, bounds.size());
        let w = bounds.width;
        let h = bounds.height;
        draw_grid(&mut frame, theme, w, h);

        if self.samples.len() < 2 {
            return vec![frame.into_geometry()];
        }

        let current = *self.samples.last().unwrap_or(&0.0);
        let color = if self.dynamic_pressure_color {
            if current >= 80.0 {
                ui::APPLE_RED
            } else if current >= 60.0 {
                ui::APPLE_YELLOW
            } else {
                ui::APPLE_GREEN
            }
        } else {
            self.fixed_color
        };

        let n = self.max_samples.max(2);
        let step = w / (n - 1) as f32;
        let start_x = w - (self.samples.len() - 1) as f32 * step;
        let max_val = if self.dynamic_pressure_color {
            100.0_f32
        } else {
            self.samples
                .iter()
                .copied()
                .fold(20.0_f32, f32::max)
                .max(1.0)
        };

        let pts: Vec<Point> = self
            .samples
            .iter()
            .enumerate()
            .map(|(i, v)| {
                let norm = (*v / max_val).clamp(0.0, 1.0);
                Point::new(start_x + i as f32 * step, h - norm * (h - 4.0) - 1.5)
            })
            .collect();

        fill_area(&mut frame, &pts, h, Color { a: 0.32, ..color });
        stroke_line(&mut frame, &pts, color, 1.6);

        vec![frame.into_geometry()]
    }
}

/// macOS Disk / Network dual-series rate graph (In/Read blue, Out/Write red).
pub struct DualRateGraph<'a> {
    pub samples: &'a [(f32, f32)], // (in_or_read, out_or_write)
    pub max_samples: usize,
}

impl<'a, M> canvas::Program<M, Theme, Renderer> for DualRateGraph<'a> {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry<Renderer>> {
        let mut frame = Frame::new(renderer, bounds.size());
        let w = bounds.width;
        let h = bounds.height;
        draw_grid(&mut frame, theme, w, h);

        if self.samples.len() < 2 {
            return vec![frame.into_geometry()];
        }

        let peak = self
            .samples
            .iter()
            .fold(1024.0_f32, |acc, (a, b)| acc.max(*a).max(*b));
        let n = self.max_samples.max(2);
        let step = w / (n - 1) as f32;
        let start_x = w - (self.samples.len() - 1) as f32 * step;

        let in_pts: Vec<Point> = self
            .samples
            .iter()
            .enumerate()
            .map(|(i, (a, _))| {
                let norm = (*a / peak).clamp(0.0, 1.0);
                Point::new(start_x + i as f32 * step, h - norm * (h - 4.0) - 1.5)
            })
            .collect();

        let out_pts: Vec<Point> = self
            .samples
            .iter()
            .enumerate()
            .map(|(i, (_, b))| {
                let norm = (*b / peak).clamp(0.0, 1.0);
                Point::new(start_x + i as f32 * step, h - norm * (h - 4.0) - 1.5)
            })
            .collect();

        fill_area(&mut frame, &in_pts, h, Color { a: 0.20, ..ui::APPLE_BLUE });
        fill_area(&mut frame, &out_pts, h, Color { a: 0.20, ..ui::APPLE_RED });
        stroke_line(&mut frame, &in_pts, ui::APPLE_BLUE, 1.5);
        stroke_line(&mut frame, &out_pts, ui::APPLE_RED, 1.5);

        vec![frame.into_geometry()]
    }
}

fn draw_grid(frame: &mut Frame, theme: &Theme, w: f32, h: f32) {
    let grid_color = if ui::is_dark(theme) {
        Color::from_rgba(1.0, 1.0, 1.0, 0.06)
    } else {
        Color::from_rgba(0.0, 0.0, 0.0, 0.06)
    };
    let stroke = Stroke::default().with_color(grid_color).with_width(1.0);
    for frac in [0.25_f32, 0.5, 0.75] {
        let y = (h * frac).round() + 0.5;
        let line = Path::line(Point::new(0.0, y), Point::new(w, y));
        frame.stroke(&line, stroke);
    }
}

fn fill_area(frame: &mut Frame, pts: &[Point], height: f32, color: Color) {
    if pts.len() < 2 {
        return;
    }
    let path = Path::new(|b| {
        b.move_to(Point::new(pts[0].x, height));
        for p in pts {
            b.line_to(*p);
        }
        b.line_to(Point::new(pts[pts.len() - 1].x, height));
        b.close();
    });
    frame.fill(&path, color);
}

fn stroke_line(frame: &mut Frame, pts: &[Point], color: Color, width: f32) {
    if pts.len() < 2 {
        return;
    }
    let path = Path::new(|b| {
        b.move_to(pts[0]);
        for p in &pts[1..] {
            b.line_to(*p);
        }
    });
    frame.stroke(
        &path,
        Stroke::default().with_color(color).with_width(width),
    );
}
