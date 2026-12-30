//! Palette, accent colours and global egui styling for Ktool.

use eframe::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, Stroke, TextStyle, Vec2, Visuals,
};
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum ThemeMode {
    Dark,
    Light,
}

impl ThemeMode {
    pub fn flipped(self) -> Self {
        match self {
            Self::Dark => Self::Light,
            Self::Light => Self::Dark,
        }
    }
}

/// The five accent identities offered by Ktool.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Accent {
    TealInk,
    Ultramarine,
    Green,
    Magenta,
    Yellow,
}

impl Default for Accent {
    fn default() -> Self {
        Self::Ultramarine
    }
}

impl Accent {
    pub fn all() -> [Self; 5] {
        [
            Self::TealInk,
            Self::Ultramarine,
            Self::Green,
            Self::Magenta,
            Self::Yellow,
        ]
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::TealInk => "accent.teal",
            Self::Ultramarine => "accent.ultramarine",
            Self::Green => "accent.green",
            Self::Magenta => "accent.magenta",
            Self::Yellow => "accent.yellow",
        }
    }

    fn rgb(self, mode: ThemeMode) -> (u8, u8, u8) {
        match (self, mode) {
            (Self::TealInk, ThemeMode::Dark) => (52, 194, 172),
            (Self::TealInk, ThemeMode::Light) => (13, 128, 116),
            (Self::Ultramarine, ThemeMode::Dark) => (98, 160, 234),
            (Self::Ultramarine, ThemeMode::Light) => (28, 100, 196),
            (Self::Green, ThemeMode::Dark) => (94, 200, 112),
            (Self::Green, ThemeMode::Light) => (34, 140, 78),
            (Self::Magenta, ThemeMode::Dark) => (226, 110, 176),
            (Self::Magenta, ThemeMode::Light) => (176, 44, 120),
            (Self::Yellow, ThemeMode::Dark) => (236, 196, 84),
            (Self::Yellow, ThemeMode::Light) => (158, 112, 8),
        }
    }
}

#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Color32,
    pub sidebar: Color32,
    pub card: Color32,
    pub card_alt: Color32,
    pub card_hover: Color32,
    pub border: Color32,
    pub border_soft: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub faint: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_soft: Color32,
    pub accent_deep: Color32,
    pub on_accent: Color32,
    pub mint: Color32,
    pub amber: Color32,
    pub rose: Color32,
    pub sky: Color32,
}

impl Palette {
    pub fn of(mode: ThemeMode) -> Self {
        Self::make(mode, Accent::TealInk)
    }

    pub fn make(mode: ThemeMode, accent: Accent) -> Self {
        let (r, g, b) = accent.rgb(mode);
        let accent_color = Color32::from_rgb(r, g, b);
        // Pick the text colour that actually contrasts with the accent fill.
        let luminance = (0.2126 * r as f32 + 0.7152 * g as f32 + 0.0722 * b as f32) / 255.0;
        let on_accent = if luminance > 0.5 {
            Color32::from_rgb(18, 20, 22)
        } else {
            Color32::WHITE
        };
        match mode {
            ThemeMode::Dark => Self {
                bg: Color32::from_rgb(27, 27, 27),
                sidebar: Color32::from_rgb(44, 44, 44),
                card: Color32::from_rgb(37, 37, 37),
                card_alt: Color32::from_rgb(48, 48, 48),
                card_hover: Color32::from_rgb(58, 58, 58),
                border: Color32::from_rgb(76, 76, 76),
                border_soft: Color32::from_rgb(56, 56, 56),
                text: Color32::from_rgb(240, 240, 240),
                muted: Color32::from_rgb(172, 172, 172),
                faint: Color32::from_rgb(124, 124, 124),
                accent: accent_color,
                accent_hover: mix(accent_color, Color32::WHITE, 0.14),
                accent_soft: Color32::from_rgba_unmultiplied(r, g, b, 36),
                accent_deep: mix(accent_color, Color32::BLACK, 0.62),
                on_accent,
                mint: Color32::from_rgb(94, 200, 112),
                amber: Color32::from_rgb(226, 184, 84),
                rose: Color32::from_rgb(230, 104, 118),
                sky: Color32::from_rgb(110, 170, 240),
            },
            ThemeMode::Light => Self {
                bg: Color32::from_rgb(246, 245, 244),
                sidebar: Color32::from_rgb(235, 234, 232),
                card: Color32::from_rgb(255, 255, 255),
                card_alt: Color32::from_rgb(241, 240, 238),
                card_hover: Color32::from_rgb(232, 231, 229),
                border: Color32::from_rgb(203, 202, 199),
                border_soft: Color32::from_rgb(224, 223, 220),
                text: Color32::from_rgb(28, 28, 28),
                muted: Color32::from_rgb(92, 92, 92),
                faint: Color32::from_rgb(128, 128, 128),
                accent: accent_color,
                accent_hover: mix(accent_color, Color32::BLACK, 0.14),
                accent_soft: Color32::from_rgba_unmultiplied(r, g, b, 30),
                accent_deep: mix(accent_color, Color32::BLACK, 0.4),
                on_accent,
                mint: Color32::from_rgb(34, 140, 78),
                amber: Color32::from_rgb(158, 112, 8),
                rose: Color32::from_rgb(186, 52, 68),
                sky: Color32::from_rgb(28, 100, 196),
            },
        }
    }

    /// A colour with a custom alpha, used for tinted badges and glows.
    pub fn tint(color: Color32, alpha: u8) -> Color32 {
        Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
    }
}

pub fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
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

pub fn apply(ctx: &egui::Context, mode: ThemeMode, accent: Accent) {
    let p = Palette::make(mode, accent);
    let theme = match mode {
        ThemeMode::Dark => egui::Theme::Dark,
        ThemeMode::Light => egui::Theme::Light,
    };
    ctx.set_theme(match mode {
        ThemeMode::Dark => egui::ThemePreference::Dark,
        ThemeMode::Light => egui::ThemePreference::Light,
    });

    let mut visuals = match mode {
        ThemeMode::Dark => Visuals::dark(),
        ThemeMode::Light => Visuals::light(),
    };

    visuals.panel_fill = p.bg;
    visuals.window_fill = p.bg;
    visuals.extreme_bg_color = p.card_alt;
    visuals.faint_bg_color = p.card_alt;
    visuals.override_text_color = Some(p.text);
    visuals.hyperlink_color = p.accent;
    visuals.window_stroke = Stroke::new(1.0, p.border);
    visuals.window_corner_radius = CornerRadius::same(8);
    visuals.menu_corner_radius = CornerRadius::same(6);
    visuals.selection.bg_fill = p.accent_soft;
    visuals.selection.stroke = Stroke::new(1.0, p.accent);

    let w = &mut visuals.widgets;
    w.noninteractive.bg_fill = p.card;
    w.noninteractive.weak_bg_fill = p.card;
    w.noninteractive.bg_stroke = Stroke::new(1.0, p.border_soft);
    w.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
    w.noninteractive.corner_radius = CornerRadius::same(6);

    w.inactive.bg_fill = p.card;
    w.inactive.weak_bg_fill = p.card;
    w.inactive.bg_stroke = Stroke::new(1.0, p.border);
    w.inactive.fg_stroke = Stroke::new(1.0, p.text);
    // Standard egui widgets that act as buttons (text buttons, combo boxes,
    // selectable labels, popup buttons) share the same corner as the
    // hand-painted buttons.
    w.inactive.corner_radius = CornerRadius::same(6);

    w.hovered.bg_fill = p.card_hover;
    w.hovered.weak_bg_fill = p.card_hover;
    w.hovered.bg_stroke = Stroke::new(1.0, p.accent);
    w.hovered.fg_stroke = Stroke::new(1.0, p.text);
    w.hovered.corner_radius = CornerRadius::same(6);

    w.active.bg_fill = p.accent_soft;
    w.active.weak_bg_fill = p.accent_soft;
    w.active.bg_stroke = Stroke::new(1.0, p.accent);
    w.active.fg_stroke = Stroke::new(1.0, p.text);
    w.active.corner_radius = CornerRadius::same(6);

    w.open.bg_fill = p.card_hover;
    w.open.weak_bg_fill = p.card_hover;
    w.open.bg_stroke = Stroke::new(1.0, p.border);
    w.open.corner_radius = CornerRadius::same(6);

    let mut style = (*ctx.style_of(theme)).clone();
    style.visuals = visuals;
    style.spacing.item_spacing = Vec2::new(8.0, 8.0);
    style.spacing.button_padding = Vec2::new(12.0, 7.0);
    style.spacing.slider_width = 150.0;
    style.spacing.interact_size.y = 34.0;
    style.spacing.scroll.bar_width = 8.0;
    style.spacing.scroll.floating = true;
    style.text_styles = BTreeMap::from([
        (TextStyle::Small, FontId::proportional(11.0)),
        (TextStyle::Body, FontId::proportional(14.0)),
        (TextStyle::Button, FontId::proportional(14.0)),
        (TextStyle::Heading, bold(30.0)),
        (TextStyle::Monospace, FontId::monospace(12.5)),
    ]);
    style.visuals.text_cursor.stroke = Stroke::new(1.5, p.accent);
    style.animation_time = 0.14;

    ctx.set_style_of(theme, style);
}
