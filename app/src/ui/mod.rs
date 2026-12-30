//! Shared drawing helpers, icons and small custom widgets.
//!
//! Facet paints its chrome by hand so that light/dark palettes and Arabic
//! right-to-left layouts stay pixel-consistent.

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Id, Layout, Painter, Pos2, Rect, Response,
    Sense, Shape, Stroke, StrokeKind, Ui, Vec2,
};
use std::f32::consts::{PI, TAU};

use crate::model::FileKind;
use crate::theme::{self, Palette};

pub mod views;

/// Corner radius for every button-like control (chips, tabs, segmented
/// controls, primary and popup buttons, small icon-backed buttons). A moderate
/// 6px corner keeps the interface flat and serious, in the manner of GNOME apps.
pub const BUTTON_RADIUS: CornerRadius = CornerRadius::same(6);

/// Corner radius for cards, rows and panels.
pub const CARD_RADIUS: CornerRadius = CornerRadius::same(6);

/// Corner radius for sheets and dialogs.
pub const SHEET_RADIUS: CornerRadius = CornerRadius::same(8);

pub fn stack(rtl: bool) -> Layout {
    Layout::top_down(if rtl { Align::Max } else { Align::Min })
}

pub fn dir_top(rtl: bool) -> Layout {
    if rtl {
        Layout::right_to_left(Align::Min)
    } else {
        Layout::left_to_right(Align::Min)
    }
}

pub fn dir_center(rtl: bool) -> Layout {
    if rtl {
        Layout::right_to_left(Align::Center)
    } else {
        Layout::left_to_right(Align::Center)
    }
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_unmultiplied(
        l(a.r(), b.r()),
        l(a.g(), b.g()),
        l(a.b(), b.b()),
        l(a.a(), b.a()),
    )
}

pub fn kind_color(kind: FileKind, p: &Palette) -> Color32 {
    match kind {
        FileKind::Image => p.accent,
        FileKind::Video => p.rose,
        FileKind::Audio => p.mint,
        FileKind::Pdf => p.sky,
        FileKind::Archive => p.amber,
        FileKind::Text => p.mint,
        FileKind::Other => p.muted,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Studio,
    Print,
    Tools,
    Activity,
    Settings,
    Download,
    Close,
    Check,
    Sun,
    Moon,
    Merge,
    Split,
    Zip,
    Arrow,
    ArrowLeft,
    Folder,
    Image,
    Video,
    Audio,
    Convert,
    Compress,
    Resize,
    ToPdf,
    Extract,
    Rotate,
    Plus,
    ChevronUp,
    ChevronDown,
    Grip,
    Spark,
    NoTag,
    Bell,
}

pub fn paint_icon(painter: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let s = rect.width().min(rect.height());
    let w = (s * 0.085).clamp(1.25, 2.1);
    let stroke = Stroke::new(w, color);
    let p = |x: f32, y: f32| rect.min + Vec2::new(rect.width() * x, rect.height() * y);
    let line = |a: Pos2, b: Pos2| painter.line_segment([a, b], stroke);
    let arrow = |tip: Pos2, from: Pos2| {
        let dir = (tip - from).normalized();
        let side = Vec2::new(-dir.y, dir.x);
        painter.line_segment(
            [tip, tip - dir * (s * 0.18) + side * (s * 0.1)],
            stroke,
        );
        painter.line_segment(
            [tip, tip - dir * (s * 0.18) - side * (s * 0.1)],
            stroke,
        );
    };

    match icon {
        Icon::Studio => {
            let cell = s * 0.28;
            let r = CornerRadius::same((s * 0.08) as u8);
            for (x, y) in [(0.14, 0.14), (0.58, 0.14), (0.14, 0.58), (0.58, 0.58)] {
                painter.rect_filled(
                    Rect::from_min_size(p(x, y), Vec2::splat(cell)),
                    r,
                    if (x + y) > 1.0 { color } else { mix(color, Color32::TRANSPARENT, 0.35) },
                );
            }
        }
        Icon::Print => {
            // Paper feed on top, printer body, and the printed sheet below.
            painter.add(Shape::line(
                vec![p(0.3, 0.34), p(0.3, 0.14), p(0.7, 0.14), p(0.7, 0.34)],
                stroke,
            ));
            painter.rect_stroke(
                Rect::from_min_max(p(0.1, 0.34), p(0.9, 0.7)),
                CornerRadius::same((s * 0.08) as u8),
                stroke,
                StrokeKind::Inside,
            );
            painter.rect_filled(
                Rect::from_min_max(p(0.26, 0.56), p(0.74, 0.88)),
                CornerRadius::same((s * 0.04) as u8),
                color,
            );
            for y in [0.68, 0.77] {
                line(p(0.36, y), p(0.64, y));
            }
            painter.circle_filled(p(0.76, 0.46), s * 0.045, color);
        }
        Icon::Tools => {
            for (y, knob) in [(0.26, 0.34), (0.5, 0.66), (0.74, 0.44)] {
                line(p(0.14, y), p(0.86, y));
                painter.circle_filled(p(knob, y), s * 0.065, color);
            }
        }
        Icon::Activity => {
            painter.add(Shape::line(
                vec![
                    p(0.1, 0.56),
                    p(0.3, 0.56),
                    p(0.42, 0.26),
                    p(0.56, 0.78),
                    p(0.68, 0.46),
                    p(0.9, 0.46),
                ],
                stroke,
            ));
        }
        Icon::Settings => {
            painter.circle_stroke(rect.center(), s * 0.17, stroke);
            for i in 0..8 {
                let a = i as f32 * TAU / 8.0;
                let d = Vec2::new(a.cos(), a.sin());
                line(rect.center() + d * (s * 0.28), rect.center() + d * (s * 0.4));
            }
        }
        Icon::Download => {
            line(p(0.5, 0.14), p(0.5, 0.62));
            arrow(p(0.5, 0.64), p(0.5, 0.3));
            line(p(0.16, 0.72), p(0.16, 0.84));
            line(p(0.16, 0.84), p(0.84, 0.84));
            line(p(0.84, 0.84), p(0.84, 0.72));
        }
        Icon::Close => {
            line(p(0.28, 0.28), p(0.72, 0.72));
            line(p(0.72, 0.28), p(0.28, 0.72));
        }
        Icon::Check => {
            painter.add(Shape::line(
                vec![p(0.22, 0.54), p(0.42, 0.72), p(0.78, 0.3)],
                stroke,
            ));
        }
        Icon::Sun => {
            painter.circle_stroke(rect.center(), s * 0.17, stroke);
            for i in 0..8 {
                let a = i as f32 * TAU / 8.0;
                let d = Vec2::new(a.cos(), a.sin());
                line(rect.center() + d * (s * 0.27), rect.center() + d * (s * 0.4));
            }
        }
        Icon::Moon => {
            let center = p(0.5, 0.5);
            let mut points = Vec::new();
            for i in 0..=22 {
                let a = 0.9 + (TAU - 1.8) * i as f32 / 22.0;
                points.push(center + Vec2::new(a.cos(), a.sin()) * (s * 0.33));
            }
            painter.add(Shape::line(points, stroke));
            let mut inner = Vec::new();
            for i in 0..=22 {
                let a = 0.9 + (TAU - 1.8) * i as f32 / 22.0;
                inner.push(p(0.62, 0.42) + Vec2::new(a.cos(), a.sin()) * (s * 0.27));
            }
            painter.add(Shape::line(inner, stroke));
        }
        Icon::Merge => {
            line(p(0.12, 0.28), p(0.4, 0.28));
            line(p(0.12, 0.72), p(0.4, 0.72));
            painter.add(Shape::line(
                vec![p(0.4, 0.28), p(0.62, 0.5), p(0.4, 0.72)],
                stroke,
            ));
            line(p(0.58, 0.5), p(0.84, 0.5));
            arrow(p(0.86, 0.5), p(0.62, 0.5));
        }
        Icon::Split => {
            line(p(0.12, 0.5), p(0.4, 0.5));
            painter.add(Shape::line(
                vec![p(0.4, 0.5), p(0.6, 0.28), p(0.8, 0.28)],
                stroke,
            ));
            painter.add(Shape::line(
                vec![p(0.4, 0.5), p(0.6, 0.72), p(0.8, 0.72)],
                stroke,
            ));
            arrow(p(0.86, 0.28), p(0.68, 0.28));
            arrow(p(0.86, 0.72), p(0.68, 0.72));
        }
        Icon::Zip => {
            painter.rect_stroke(
                Rect::from_min_max(p(0.18, 0.3), p(0.82, 0.86)),
                CornerRadius::same((s * 0.07) as u8),
                stroke,
                StrokeKind::Inside,
            );
            line(p(0.18, 0.42), p(0.82, 0.42));
            for y in [0.5, 0.6, 0.7] {
                line(p(0.46, y), p(0.54, y));
            }
            line(p(0.5, 0.3), p(0.5, 0.42));
        }
        Icon::Arrow => {
            line(p(0.14, 0.5), p(0.82, 0.5));
            arrow(p(0.86, 0.5), p(0.6, 0.5));
        }
        Icon::ArrowLeft => {
            line(p(0.86, 0.5), p(0.18, 0.5));
            arrow(p(0.14, 0.5), p(0.4, 0.5));
        }
        Icon::Folder => {
            painter.add(Shape::line(
                vec![
                    p(0.12, 0.34),
                    p(0.12, 0.82),
                    p(0.88, 0.82),
                    p(0.88, 0.34),
                    p(0.52, 0.34),
                    p(0.44, 0.22),
                    p(0.2, 0.22),
                    p(0.12, 0.34),
                ],
                stroke,
            ));
        }
        Icon::Image => {
            painter.rect_stroke(
                Rect::from_min_max(p(0.12, 0.18), p(0.88, 0.82)),
                CornerRadius::same((s * 0.08) as u8),
                stroke,
                StrokeKind::Inside,
            );
            painter.circle_filled(p(0.34, 0.36), s * 0.06, color);
            painter.add(Shape::line(
                vec![p(0.18, 0.74), p(0.42, 0.5), p(0.58, 0.64), p(0.7, 0.54), p(0.84, 0.7)],
                stroke,
            ));
        }
        Icon::Video => {
            painter.rect_stroke(
                Rect::from_min_max(p(0.1, 0.2), p(0.9, 0.8)),
                CornerRadius::same((s * 0.1) as u8),
                stroke,
                StrokeKind::Inside,
            );
            painter.add(Shape::convex_polygon(
                vec![p(0.42, 0.36), p(0.42, 0.64), p(0.66, 0.5)],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Audio => {
            for (x, top, bottom) in [
                (0.22, 0.4, 0.6),
                (0.36, 0.26, 0.74),
                (0.5, 0.16, 0.84),
                (0.64, 0.3, 0.7),
                (0.78, 0.42, 0.58),
            ] {
                painter.line_segment(
                    [p(x, top), p(x, bottom)],
                    Stroke::new(w * 2.0, color),
                );
            }
        }
        Icon::Convert => {
            painter.add(Shape::line(
                vec![p(0.18, 0.38), p(0.5, 0.2), p(0.82, 0.38)],
                stroke,
            ));
            painter.add(Shape::line(
                vec![p(0.82, 0.62), p(0.5, 0.8), p(0.18, 0.62)],
                stroke,
            ));
            arrow(p(0.82, 0.38), p(0.64, 0.22));
            arrow(p(0.18, 0.62), p(0.36, 0.78));
        }
        Icon::Compress => {
            line(p(0.2, 0.2), p(0.42, 0.42));
            arrow(p(0.44, 0.44), p(0.28, 0.28));
            line(p(0.8, 0.2), p(0.58, 0.42));
            arrow(p(0.56, 0.44), p(0.72, 0.28));
            line(p(0.2, 0.8), p(0.42, 0.58));
            arrow(p(0.44, 0.56), p(0.28, 0.72));
            line(p(0.8, 0.8), p(0.58, 0.58));
            arrow(p(0.56, 0.56), p(0.72, 0.72));
        }
        Icon::Resize => {
            line(p(0.16, 0.28), p(0.16, 0.16));
            line(p(0.16, 0.16), p(0.28, 0.16));
            line(p(0.72, 0.84), p(0.84, 0.84));
            line(p(0.84, 0.84), p(0.84, 0.72));
            line(p(0.3, 0.3), p(0.7, 0.7));
            arrow(p(0.72, 0.72), p(0.56, 0.56));
            arrow(p(0.28, 0.28), p(0.44, 0.44));
        }
        Icon::ToPdf => {
            painter.add(Shape::line(
                vec![p(0.22, 0.12), p(0.62, 0.12), p(0.78, 0.28), p(0.78, 0.88), p(0.22, 0.88), p(0.22, 0.12)],
                stroke,
            ));
            line(p(0.62, 0.12), p(0.62, 0.31));
            line(p(0.62, 0.31), p(0.78, 0.31));
            line(p(0.34, 0.52), p(0.66, 0.52));
            line(p(0.34, 0.66), p(0.58, 0.66));
        }
        Icon::Extract => {
            painter.rect_stroke(
                Rect::from_min_max(p(0.14, 0.16), p(0.66, 0.84)),
                CornerRadius::same((s * 0.05) as u8),
                stroke,
                StrokeKind::Inside,
            );
            for y in [0.32, 0.46, 0.6] {
                line(p(0.25, y), p(0.55, y));
            }
            line(p(0.56, 0.7), p(0.86, 0.7));
            arrow(p(0.88, 0.7), p(0.7, 0.7));
        }
        Icon::Rotate => {
            let c = p(0.5, 0.5);
            let r = s * 0.29;
            let start = -0.95_f32;
            let end = start + TAU * 0.78;
            let mut pts = Vec::new();
            for i in 0..=26 {
                let a = start + (end - start) * i as f32 / 26.0;
                pts.push(c + Vec2::new(a.cos(), a.sin()) * r);
            }
            painter.add(Shape::line(pts, stroke));
            let tip = c + Vec2::new(end.cos(), end.sin()) * r;
            let dir = Vec2::new(-end.sin(), end.cos());
            let side = Vec2::new(dir.y, -dir.x);
            painter.line_segment(
                [tip, tip - dir * (s * 0.2) + side * (s * 0.12)],
                stroke,
            );
            painter.line_segment(
                [tip, tip - dir * (s * 0.2) - side * (s * 0.12)],
                stroke,
            );
        }
        Icon::Plus => {
            line(p(0.5, 0.24), p(0.5, 0.76));
            line(p(0.24, 0.5), p(0.76, 0.5));
        }
        Icon::ChevronUp => {
            painter.add(Shape::line(vec![p(0.28, 0.62), p(0.5, 0.38), p(0.72, 0.62)], stroke));
        }
        Icon::ChevronDown => {
            painter.add(Shape::line(vec![p(0.28, 0.38), p(0.5, 0.62), p(0.72, 0.38)], stroke));
        }
        Icon::Grip => {
            for y in [0.36, 0.5, 0.64] {
                painter.circle_filled(p(0.38, y), s * 0.035, color);
                painter.circle_filled(p(0.62, y), s * 0.035, color);
            }
        }
        Icon::Spark => {
            for i in 0..4 {
                let a = i as f32 * TAU / 4.0 + TAU / 8.0;
                let d = Vec2::new(a.cos(), a.sin());
                line(p(0.5, 0.5) + d * (s * 0.16), p(0.5, 0.5) + d * (s * 0.36));
            }
            painter.circle_filled(rect.center(), s * 0.08, color);
        }
        Icon::NoTag => {
            // A price tag with its hole, crossed out: metadata removed.
            painter.add(Shape::line(
                vec![
                    p(0.3, 0.22),
                    p(0.16, 0.5),
                    p(0.3, 0.78),
                    p(0.88, 0.78),
                    p(0.88, 0.22),
                    p(0.3, 0.22),
                ],
                stroke,
            ));
            painter.circle_filled(p(0.34, 0.5), s * 0.05, color);
            painter.line_segment([p(0.14, 0.88), p(0.86, 0.12)], Stroke::new(w * 1.3, color));
        }
        Icon::Bell => {
            // Dome, flared skirt and clapper of a notification bell.
            let mut pts = vec![p(0.18, 0.7), p(0.28, 0.6), p(0.3, 0.44)];
            for i in 1..12 {
                let a = PI + PI * i as f32 / 12.0;
                pts.push(p(0.5 + 0.2 * a.cos(), 0.44 + 0.2 * a.sin()));
            }
            pts.push(p(0.7, 0.44));
            pts.push(p(0.72, 0.6));
            pts.push(p(0.82, 0.7));
            pts.push(p(0.18, 0.7));
            painter.add(Shape::line(pts, stroke));
            painter.circle_filled(p(0.5, 0.12), s * 0.05, color);
            painter.circle_filled(p(0.5, 0.82), s * 0.07, color);
        }
    }
}

/// The Ktool mark: a small glass orb with an orbit ring, drawn from shapes only.
pub fn paint_logo(painter: &Painter, rect: Rect, accent: Color32, spark: Color32) {
    let center = rect.center();
    let s = rect.width().min(rect.height());
    let r = s * 0.34;
    painter.circle_filled(center, r * 1.55, Palette::tint(accent, 20));
    painter.circle_filled(center, r, Palette::tint(accent, 210));
    painter.circle_filled(
        center + Vec2::new(-r * 0.2, -r * 0.24),
        r * 0.62,
        Palette::tint(Color32::WHITE, 58),
    );
    painter.circle_stroke(center, r, Stroke::new((s * 0.03).max(1.2), mix(accent, Color32::WHITE, 0.35)));
    // Orbit ring with a gap at the upper right.
    let mut points = Vec::new();
    for i in 0..=44 {
        let a = 0.55 + (TAU - 1.1) * i as f32 / 44.0;
        points.push(center + Vec2::new(a.cos(), a.sin()) * (s * 0.46));
    }
    painter.add(Shape::line(points, Stroke::new((s * 0.035).max(1.3), accent)));
    let dot = center + Vec2::new(0.55f32.cos(), 0.55f32.sin()) * (s * 0.46);
    painter.circle_filled(dot, (s * 0.075).max(2.0), spark);
}

/// Soft radial glow, built from concentric translucent circles.
pub fn glow(painter: &Painter, center: Pos2, radius: f32, color: Color32, peak: u8) {
    for i in (0..=22).rev() {
        let t = i as f32 / 22.0;
        let r = radius * (0.12 + 0.88 * t);
        let alpha = (peak as f32 * (1.0 - t).powf(2.1)) as u8;
        if alpha > 0 {
            painter.circle_filled(center, r, Palette::tint(color, alpha));
        }
    }
}

pub fn arc_points(center: Pos2, radius: f32, start: f32, end: f32, segments: usize) -> Vec<Pos2> {
    let mut points = Vec::with_capacity(segments + 1);
    for i in 0..=segments {
        let a = start + (end - start) * i as f32 / segments as f32;
        points.push(center + Vec2::new(a.cos(), a.sin()) * radius);
    }
    points
}

pub fn dashed_circle(
    painter: &Painter,
    center: Pos2,
    radius: f32,
    color: Color32,
    dash: f32,
    gap: f32,
    width: f32,
) {
    let circumference = TAU * radius;
    let period = dash + gap;
    let count = (circumference / period).round().max(6.0) as usize;
    let step = TAU / count as f32;
    let dash_angle = step * (dash / period);
    for i in 0..count {
        let a0 = i as f32 * step;
        let points = arc_points(center, radius, a0, a0 + dash_angle, 4);
        painter.add(Shape::line(points, Stroke::new(width, color)));
    }
}

/// A glassy orb, used at the centre of the wheel and inside empty states.
pub fn paint_orb(painter: &Painter, center: Pos2, radius: f32, p: &Palette, hot: bool) {
    let boost = if hot { 30 } else { 0 };
    for i in (0..=18).rev() {
        let t = i as f32 / 18.0;
        let r = radius * (1.05 + 1.35 * t);
        let alpha = ((26 + boost) as f32 * (1.0 - t).powf(2.3)) as u8;
        if alpha > 0 {
            painter.circle_filled(center, r, Palette::tint(p.accent, alpha));
        }
    }

    let deep = p.accent_deep;
    let bright = mix(p.accent, Color32::WHITE, 0.28);
    painter.circle_filled(center, radius, deep);
    for i in (0..=26).rev() {
        let t = i as f32 / 26.0;
        let r = radius * (0.18 + 0.82 * t);
        let shade = if t > 0.35 {
            mix(bright, deep, (t - 0.35) / 0.65)
        } else {
            bright
        };
        painter.circle_filled(center, r, shade);
    }
    // Upper-left glass highlight.
    painter.circle_filled(
        center + Vec2::new(-radius * 0.24, -radius * 0.3),
        radius * 0.58,
        Palette::tint(Color32::WHITE, if hot { 34 } else { 24 }),
    );
    painter.circle_filled(
        center + Vec2::new(-radius * 0.3, -radius * 0.38),
        radius * 0.2,
        Palette::tint(Color32::WHITE, 46),
    );
    painter.circle_stroke(
        center,
        radius,
        Stroke::new(1.4, Palette::tint(Color32::WHITE, 55)),
    );
    painter.circle_stroke(
        center,
        radius * 0.84,
        Stroke::new(1.0, Palette::tint(p.on_accent, 24)),
    );
}

pub fn elide(painter: &Painter, text: &str, font: FontId, max_width: f32) -> String {
    let width = painter
        .layout_no_wrap(text.to_owned(), font.clone(), Color32::WHITE)
        .size()
        .x;
    if width <= max_width {
        return text.to_owned();
    }
    let mut cut: String = text.to_owned();
    while !cut.is_empty() {
        cut.pop();
        let candidate = format!("{cut}…");
        if painter
            .layout_no_wrap(candidate.clone(), font.clone(), Color32::WHITE)
            .size()
            .x
            <= max_width
        {
            return candidate;
        }
    }
    "…".to_owned()
}

pub fn text_pos(rect: Rect, rtl: bool, pad: f32, y: f32) -> Pos2 {
    Pos2::new(if rtl { rect.right() - pad } else { rect.left() + pad }, y)
}

/// Position for text aligned to the far edge (right in LTR, left in RTL).
pub fn text_pos_end(rect: Rect, rtl: bool, pad: f32, y: f32) -> Pos2 {
    Pos2::new(if rtl { rect.left() + pad } else { rect.right() - pad }, y)
}

pub fn top_align(rtl: bool) -> Align2 {
    if rtl {
        Align2::RIGHT_TOP
    } else {
        Align2::LEFT_TOP
    }
}

pub fn hairline(ui: &mut Ui, p: &Palette) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0, p.border_soft);
}

pub fn chip(ui: &mut Ui, p: &Palette, label: &str, selected: bool) -> Response {
    let font = theme::semibold(11.5);
    let fg = if selected { p.accent } else { p.muted };
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font, fg);
    let size = Vec2::new(galley.size().x + 18.0, 22.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let fill = if selected { p.accent_soft } else { p.card_alt };
    let stroke = if selected {
        Stroke::new(1.0, Palette::tint(p.accent, 120))
    } else if response.hovered() {
        Stroke::new(1.0, p.border)
    } else {
        Stroke::new(1.0, p.border_soft)
    };
    let painter = ui.painter();
    painter.rect_filled(rect, BUTTON_RADIUS, fill);
    painter.rect_stroke(rect, BUTTON_RADIUS, stroke, StrokeKind::Inside);
    painter.galley(
        rect.center() - galley.size() / 2.0,
        galley,
        fg,
    );
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

pub fn ghost(ui: &mut Ui, p: &Palette, rtl: bool, label: &str) -> bool {
    let font = theme::semibold(12.0);
    let measure = ui.painter().layout_no_wrap(label.to_owned(), font.clone(), p.muted);
    let size = Vec2::new(measure.size().x + 18.0, 28.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    if response.hovered() {
        ui.painter().rect_filled(rect, BUTTON_RADIUS, p.card_alt);
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let color = if response.hovered() { p.text } else { p.muted };
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font, color);
    let x = if rtl {
        rect.right() - 9.0 - galley.size().x
    } else {
        rect.left() + 9.0
    };
    ui.painter()
        .galley(Pos2::new(x, rect.center().y - galley.size().y / 2.0), galley, color);
    response.clicked()
}

pub fn switch(
    ui: &mut Ui,
    p: &Palette,
    rect: Rect,
    rtl: bool,
    on: bool,
    id: Id,
) -> Response {
    let response = ui.interact(rect, id, Sense::click());
    let t = ui.ctx().animate_bool_responsive(response.id, on);
    let track = mix(p.card_alt, p.accent, t);
    ui.painter().rect_filled(rect, BUTTON_RADIUS, track);
    ui.painter().rect_stroke(
        rect,
        BUTTON_RADIUS,
        Stroke::new(1.0, if on { p.accent } else { p.border }),
        StrokeKind::Inside,
    );
    let knob_r = 8.0;
    let left = rect.left() + 12.0;
    let right = rect.right() - 12.0;
    let x = if rtl {
        right + (left - right) * t
    } else {
        left + (right - left) * t
    };
    ui.painter().circle_filled(
        Pos2::new(x, rect.center().y),
        knob_r,
        if on { p.on_accent } else { p.muted },
    );
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

pub fn slider_u32(
    ui: &mut Ui,
    p: &Palette,
    value: &mut u32,
    min: u32,
    max: u32,
    step: u32,
    enabled: bool,
) -> bool {
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), 16.0),
        if enabled { Sense::click_and_drag() } else { Sense::hover() },
    );
    let track = Rect::from_center_size(
        Pos2::new(rect.center().x, rect.center().y),
        Vec2::new(rect.width(), 4.0),
    );
    let track_color = if enabled { p.card_alt } else { p.card };
    ui.painter().rect_filled(track, CornerRadius::same(2), track_color);
    let span = (max - min).max(1) as f32;
    let t = ((*value).saturating_sub(min) as f32 / span).clamp(0.0, 1.0);
    let accent = if enabled { p.accent } else { p.faint };
    let fill = Rect::from_min_size(track.min, Vec2::new(track.width() * t, track.height()));
    ui.painter().rect_filled(fill, CornerRadius::same(2), accent);
    let knob = Pos2::new(track.left() + track.width() * t, track.center().y);
    if enabled {
        ui.painter()
            .circle_filled(knob, 7.0, p.card);
        ui.painter().circle_stroke(knob, 7.0, Stroke::new(2.0, accent));
        if response.hovered() || response.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
    } else {
        ui.painter().circle_filled(knob, 5.0, p.faint);
    }

    if enabled
        && let Some(pointer) = response.interact_pointer_pos()
        && (response.dragged() || response.clicked())
    {
        let x = ((pointer.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
        let raw = min + (x * span).round() as u32;
        let snapped = ((raw + step / 2) / step).max(1) * step;
        let snapped = snapped.clamp(min, max);
        if snapped != *value {
            *value = snapped;
            return true;
        }
    }
    false
}

pub fn segmented(
    ui: &mut Ui,
    p: &Palette,
    rtl: bool,
    salt: &str,
    labels: &[&str],
    selected: usize,
) -> Option<usize> {
    let full = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(full, 34.0), Sense::hover());
    ui.painter().rect_filled(rect, BUTTON_RADIUS, p.card_alt);
    ui.painter().rect_stroke(
        rect,
        BUTTON_RADIUS,
        Stroke::new(1.0, p.border_soft),
        StrokeKind::Inside,
    );
    let n = labels.len().max(1);
    let seg_w = rect.width() / n as f32;
    let mut clicked = None;
    for (index, label) in labels.iter().enumerate() {
        let min_x = if rtl {
            rect.right() - seg_w * (index + 1) as f32
        } else {
            rect.left() + seg_w * index as f32
        };
        let seg = Rect::from_min_size(
            Pos2::new(min_x + 3.0, rect.top() + 3.0),
            Vec2::new(seg_w - 6.0, rect.height() - 6.0),
        );
        let response = ui.interact(
            seg,
            ui.scope_id().with((salt, index)),
            Sense::click(),
        );
        if index == selected {
            ui.painter().rect_filled(seg, BUTTON_RADIUS, p.card);
            ui.painter().rect_stroke(
                seg,
                BUTTON_RADIUS,
                Stroke::new(1.0, p.border),
                StrokeKind::Inside,
            );
        }
        let color = if index == selected {
            p.text
        } else if response.hovered() {
            p.text
        } else {
            p.muted
        };
        let font = theme::semibold(12.5);
        let galley = ui.painter().layout_no_wrap(label.to_string(), font, color);
        ui.painter().galley(
            seg.center() - galley.size() / 2.0,
            galley,
            color,
        );
        if response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if response.clicked() {
            clicked = Some(index);
        }
    }
    clicked
}

pub fn primary_button(
    ui: &mut Ui,
    p: &Palette,
    rtl: bool,
    label: &str,
    enabled: bool,
) -> bool {
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), 40.0),
        if enabled { Sense::click() } else { Sense::hover() },
    );
    let fill = if !enabled {
        p.card_alt
    } else if response.hovered() {
        p.accent_hover
    } else {
        p.accent
    };
    ui.painter().rect_filled(rect, BUTTON_RADIUS, fill);
    let fg = if enabled { p.on_accent } else { p.faint };
    let font = theme::semibold(13.5);
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font, fg);
    let icon_space = 18.0;
    let total = galley.size().x + icon_space;
    let start = rect.center().x - total / 2.0;
    ui.painter().galley(
        Pos2::new(start, rect.center().y - galley.size().y / 2.0),
        galley,
        fg,
    );
    let icon_rect = Rect::from_center_size(
        Pos2::new(
            if rtl { start - 12.0 } else { start + total - 9.0 },
            rect.center().y,
        ),
        Vec2::splat(14.0),
    );
    paint_icon(
        ui.painter(),
        icon_rect,
        if rtl { Icon::ArrowLeft } else { Icon::Arrow },
        fg,
    );
    if enabled && response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    enabled && response.clicked()
}

pub fn status_dot(painter: &Painter, center: Pos2, color: Color32) {
    painter.circle_filled(center, 3.2, color);
    painter.circle_filled(center, 6.5, Palette::tint(color, 40));
}

/// Draw wrapped text, honouring right-to-left alignment.
pub fn wrapped_text(
    ui: &mut Ui,
    rtl: bool,
    value: &str,
    font: FontId,
    color: Color32,
    width: f32,
    line_factor: f32,
) {
    let mut job = egui::text::LayoutJob::default();
    job.halign = if rtl { Align::Max } else { Align::Min };
    job.wrap.max_width = width;
    job.append(
        value,
        0.0,
        egui::text::TextFormat {
            font_id: font,
            color,
            line_height: Some(16.0 * line_factor),
            ..Default::default()
        },
    );
    let galley = ui.painter().layout_job(job);
    let size = Vec2::new(width, galley.size().y);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let pos = if rtl {
        Pos2::new(rect.right(), rect.top())
    } else {
        rect.left_top()
    };
    ui.painter().galley(pos, galley, color);
}
