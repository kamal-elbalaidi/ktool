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
        Self::TealInk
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
            (Self::TealInk, ThemeMode::Dark) => (61, 226, 197),
            (Self::TealInk, ThemeMode::Light) => (10, 122, 109),
            (Self::Ultramarine, ThemeMode::Dark) => (124, 137, 255),
            (Self::Ultramarine, ThemeMode::Light) => (71, 84, 224),
            (Self::Green, ThemeMode::Dark) => (126, 222, 119),
            (Self::Green, ThemeMode::Light) => (49, 137, 66),
            (Self::Magenta, ThemeMode::Dark) => (244, 115, 199),
            (Self::Magenta, ThemeMode::Light) => (190, 49, 142),
            (Self::Yellow, ThemeMode::Dark) => (243, 202, 84),
            (Self::Yellow, ThemeMode::Light) => (166, 119, 4),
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
        match mode {
            ThemeMode::Dark => Self {
                bg: Color32::from_rgb(6, 10, 12),
                sidebar: Color32::from_rgb(9, 14, 16),
                card: Color32::from_rgb(13, 20, 22),
                card_alt: Color32::from_rgb(17, 26, 29),
                card_hover: Color32::from_rgb(22, 33, 36),
                border: Color32::from_rgb(31, 45, 47),
                border_soft: Color32::from_rgb(22, 33, 36),
                text: Color32::from_rgb(236, 246, 243),
                muted: Color32::from_rgb(137, 156, 153),
                faint: Color32::from_rgb(88, 106, 104),
                accent: accent_color,
                accent_hover: mix(accent_color, Color32::WHITE, 0.14),
                accent_soft: Color32::from_rgba_unmultiplied(r, g, b, 30),
                accent_deep: mix(accent_color, Color32::BLACK, 0.66),
                on_accent: Color32::from_rgb(4, 15, 13),
                mint: Color32::from_rgb(83, 230, 192),
                amber: Color32::from_rgb(245, 201, 107),
                rose: Color32::from_rgb(251, 122, 142),
                sky: Color32::from_rgb(121, 184, 255),
            },
            ThemeMode::Light => Self {
                bg: Color32::from_rgb(242, 246, 244),
                sidebar: Color32::from_rgb(250, 252, 251),
                card: Color32::from_rgb(255, 255, 255),
                card_alt: Color32::from_rgb(237, 243, 241),
                card_hover: Color32::from_rgb(230, 242, 238),
                border: Color32::from_rgb(219, 230, 227),
                border_soft: Color32::from_rgb(233, 240, 238),
                text: Color32::from_rgb(15, 32, 29),
                muted: Color32::from_rgb(101, 121, 117),
                faint: Color32::from_rgb(122, 142, 138),
                accent: accent_color,
                accent_hover: mix(accent_color, Color32::BLACK, 0.16),
                accent_soft: Color32::from_rgba_unmultiplied(r, g, b, 24),
                accent_deep: mix(accent_color, Color32::BLACK, 0.45),
                on_accent: Color32::WHITE,
                mint: Color32::from_rgb(18, 150, 124),
                amber: Color32::from_rgb(178, 121, 24),
                rose: Color32::from_rgb(211, 64, 90),
                sky: Color32::from_rgb(41, 105, 210),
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
    visuals.window_corner_radius = CornerRadius::same(16);
    visuals.menu_corner_radius = CornerRadius::same(12);
    visuals.selection.bg_fill = p.accent_soft;
    visuals.selection.stroke = Stroke::new(1.0, p.accent);

    let w = &mut visuals.widgets;
    w.noninteractive.bg_fill = p.card;
    w.noninteractive.weak_bg_fill = p.card;
    w.noninteractive.bg_stroke = Stroke::new(1.0, p.border_soft);
    w.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
    w.noninteractive.corner_radius = CornerRadius::same(12);

    w.inactive.bg_fill = p.card;
    w.inactive.weak_bg_fill = p.card;
    w.inactive.bg_stroke = Stroke::new(1.0, p.border);
    w.inactive.fg_stroke = Stroke::new(1.0, p.text);
    // Standard egui widgets that act as buttons (text buttons, combo boxes,
    // selectable labels, popup buttons) share the crisp 2px corner with the
    // hand-painted buttons; non-interactive surfaces keep their softer radius.
    w.inactive.corner_radius = CornerRadius::same(2);

    w.hovered.bg_fill = p.card_hover;
    w.hovered.weak_bg_fill = p.card_hover;
    w.hovered.bg_stroke = Stroke::new(1.0, p.accent);
    w.hovered.fg_stroke = Stroke::new(1.0, p.text);
    w.hovered.corner_radius = CornerRadius::same(2);

    w.active.bg_fill = p.accent_soft;
    w.active.weak_bg_fill = p.accent_soft;
    w.active.bg_stroke = Stroke::new(1.0, p.accent);
    w.active.fg_stroke = Stroke::new(1.0, p.text);
    w.active.corner_radius = CornerRadius::same(2);

    w.open.bg_fill = p.card_hover;
    w.open.weak_bg_fill = p.card_hover;
    w.open.bg_stroke = Stroke::new(1.0, p.border);
    w.open.corner_radius = CornerRadius::same(2);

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
