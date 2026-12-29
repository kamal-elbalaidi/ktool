//! The visible application: the drop wheel, tools, history and settings.
//!
//! Ktool paints its chrome by hand so the ring, the orb and the tray panel
//! stay consistent across light/dark palettes and right-to-left layouts.
//! Button-like controls use crisp 2px corners through [`ui::BUTTON_RADIUS`];
//! larger rounded corners are kept for cards, sheets and the stage.

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, StrokeKind,
    Vec2,
};
use std::f32::consts::{PI, TAU};

use crate::app::{CornerFill, KtoolApp, Preview};
use crate::i18n::{self, t, Lang};
use crate::model::{
    human_size, Operation, OutputFormat, ResizeMode, ResizeSettings, Tab, TextFormat, View,
};
use crate::theme::{self, Accent, Palette, ThemeMode};
use crate::ui::{self, Icon};

#[derive(Clone, Copy)]
struct MoveInfo {
    op: Operation,
    title: &'static str,
    sub: &'static str,
    icon: Icon,
}

const STRIP_MOVE: MoveInfo = MoveInfo {
    op: Operation::StripMetadata,
    title: "action.strip_meta",
    sub: "action.strip_meta_sub",
    icon: Icon::NoTag,
};

const IMAGE_MOVES: [MoveInfo; 5] = [
    MoveInfo {
        op: Operation::Convert,
        title: "action.convert",
        sub: "action.convert_sub",
        icon: Icon::Convert,
    },
    MoveInfo {
        op: Operation::Compress,
        title: "action.compress",
        sub: "action.compress_sub",
        icon: Icon::Compress,
    },
    MoveInfo {
        op: Operation::Resize,
        title: "action.resize",
        sub: "action.resize_sub",
        icon: Icon::Resize,
    },
    MoveInfo {
        op: Operation::ToPdf,
        title: "action.topdf",
        sub: "action.topdf_sub",
        icon: Icon::ToPdf,
    },
    STRIP_MOVE,
];

const VIDEO_MOVES: [MoveInfo; 5] = [
    MoveInfo {
        op: Operation::Convert,
        title: "action.convert",
        sub: "action.convert_sub",
        icon: Icon::Convert,
    },
    MoveInfo {
        op: Operation::Resize,
        title: "action.resize",
        sub: "action.resize_sub",
        icon: Icon::Resize,
    },
    MoveInfo {
        op: Operation::MergeMedia,
        title: "action.merge_media",
        sub: "action.merge_media_sub",
        icon: Icon::Merge,
    },
    MoveInfo {
        op: Operation::ExtractAudio,
        title: "action.extract_audio",
        sub: "action.extract_audio_sub",
        icon: Icon::Audio,
    },
    STRIP_MOVE,
];

const AUDIO_MOVES: [MoveInfo; 3] = [
    MoveInfo {
        op: Operation::Convert,
        title: "action.convert",
        sub: "action.convert_sub",
        icon: Icon::Convert,
    },
    MoveInfo {
        op: Operation::MergeMedia,
        title: "action.merge_media",
        sub: "action.merge_media_sub",
        icon: Icon::Merge,
    },
    STRIP_MOVE,
];

const DOC_MOVES: [MoveInfo; 8] = [
    MoveInfo {
        op: Operation::MergePdf,
        title: "action.merge_pdf",
        sub: "action.merge_pdf_sub",
        icon: Icon::Merge,
    },
    MoveInfo {
        op: Operation::SplitPdf,
        title: "action.split",
        sub: "action.split_sub",
        icon: Icon::Split,
    },
    MoveInfo {
        op: Operation::Compress,
        title: "action.compress",
        sub: "action.compress_sub",
        icon: Icon::Compress,
    },
    MoveInfo {
        op: Operation::PdfToImages,
        title: "action.pdf_images",
        sub: "action.pdf_images_sub",
        icon: Icon::Image,
    },
    MoveInfo {
        op: Operation::RotatePdf,
        title: "action.rotate",
        sub: "action.rotate_sub",
        icon: Icon::Rotate,
    },
    MoveInfo {
        op: Operation::ExtractText,
        title: "action.extract",
        sub: "action.extract_sub",
        icon: Icon::Extract,
    },
    MoveInfo {
        op: Operation::Zip,
        title: "action.zip",
        sub: "action.zip_sub",
        icon: Icon::Zip,
    },
    STRIP_MOVE,
];

fn moves_for(tab: Tab) -> &'static [MoveInfo] {
    match tab {
        Tab::Images => &IMAGE_MOVES,
        Tab::Video => &VIDEO_MOVES,
        Tab::Audio => &AUDIO_MOVES,
        Tab::Documents => &DOC_MOVES,
    }
}

fn move_for(tab: Tab, op: Operation) -> Option<&'static MoveInfo> {
    moves_for(tab).iter().find(|item| item.op == op)
}

impl KtoolApp {
    pub fn draw_shell(&mut self, ui: &mut egui::Ui) {
        let p = self.palette;
        let full = ui.max_rect();
        let painter = ui.painter();
        painter.rect_filled(full, 0, p.bg);

        // A quiet ambient wash behind the wheel.
        let g1 = Pos2::new(full.left() + full.width() * 0.24, full.top() + full.height() * 0.22);
        let g2 = Pos2::new(full.right() - full.width() * 0.16, full.bottom() - full.height() * 0.12);
        let peak = if self.theme == ThemeMode::Dark { 13 } else { 7 };
        ui::glow(painter, g1, full.width() * 0.58, p.accent, peak);
        ui::glow(painter, g2, full.width() * 0.36, p.accent, peak / 2);

        let (top, _) = ui.allocate_exact_size(Vec2::new(full.width(), 64.0), Sense::hover());
        self.topbar(ui, top);
        ui.painter().line_segment(
            [
                Pos2::new(full.left(), top.bottom()),
                Pos2::new(full.right(), top.bottom()),
            ],
            Stroke::new(1.0, p.border_soft),
        );

        let body = Rect::from_min_max(
            Pos2::new(full.left() + 22.0, top.bottom() + 14.0),
            Pos2::new(full.right() - 22.0, full.bottom() - 16.0),
        );
        if body.height() < 120.0 {
            return;
        }

        match self.view {
            View::Studio => self.wheel_view(ui, body),
            View::Tools => self.tools(ui, body),
            View::Activity => self.activity(ui, body),
            View::Settings => self.settings(ui, body),
        }
    }

    fn topbar(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let p = self.palette;
        let rtl = self.rtl();
        let lang = self.lang;

        // Brand mark.
        let mark_center = Pos2::new(
            if rtl { rect.right() - 42.0 } else { rect.left() + 42.0 },
            rect.center().y,
        );
        ui::paint_logo(
            ui.painter(),
            Rect::from_center_size(mark_center, Vec2::splat(38.0)),
            p.accent,
            p.mint,
        );
        let name_x = if rtl { mark_center.x - 26.0 } else { mark_center.x + 26.0 };
        let align = if rtl { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER };
        ui.painter().text(
            Pos2::new(name_x, rect.center().y - 7.0),
            align,
            "Ktool",
            theme::bold(18.0),
            p.text,
        );
        ui.painter().text(
            Pos2::new(name_x, rect.center().y + 9.0),
            align,
            t(lang, "brand.tagline"),
            theme::semibold(7.5),
            p.faint,
        );

        // Centre navigation capsule.
        let nav_items = [
            (View::Studio, "nav.wheel"),
            (View::Tools, "nav.tools"),
            (View::Activity, "nav.activity"),
            (View::Settings, "nav.settings"),
        ];
        let nav_w = 344.0;
        let nav = Rect::from_center_size(
            Pos2::new(rect.center().x, rect.center().y),
            Vec2::new(nav_w, 38.0),
        );
        ui.painter().rect_filled(nav, ui::BUTTON_RADIUS, p.card_alt);
        ui.painter().rect_stroke(
            nav,
            ui::BUTTON_RADIUS,
            Stroke::new(1.0, p.border_soft),
            StrokeKind::Inside,
        );
        let seg_w = nav.width() / nav_items.len() as f32;
        for (index, (view, key)) in nav_items.iter().enumerate() {
            let x = if rtl {
                nav.right() - seg_w * (index + 1) as f32
            } else {
                nav.left() + seg_w * index as f32
            };
            let seg = Rect::from_min_size(
                Pos2::new(x + 3.0, nav.top() + 3.0),
                Vec2::new(seg_w - 6.0, nav.height() - 6.0),
            );
            let resp = ui.interact(seg, ui.id().with(("topnav", index)), Sense::click());
            let active = self.view == *view;
            if active {
                ui.painter().rect_filled(seg, ui::BUTTON_RADIUS, p.card);
                ui.painter().rect_stroke(
                    seg,
                    ui::BUTTON_RADIUS,
                    Stroke::new(1.0, p.border),
                    StrokeKind::Inside,
                );
            } else if resp.hovered() {
                ui.painter().rect_filled(
                    seg,
                    ui::BUTTON_RADIUS,
                    Palette::tint(p.card, 150),
                );
            }
            let color = if active {
                p.text
            } else if resp.hovered() {
                p.text
            } else {
                p.muted
            };
            ui.painter().text(
                seg.center(),
                Align2::CENTER_CENTER,
                t(lang, key),
                if active {
                    theme::semibold(12.0)
                } else {
                    FontId::proportional(12.0)
                },
                color,
            );
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp.clicked() {
                self.view = *view;
            }
        }

        // Right side: privacy pill, language, theme.
        let edge = |offset: f32| if rtl { rect.left() + offset } else { rect.right() - offset };

        let theme_center = Pos2::new(edge(31.0), rect.center().y);
        let theme_rect = Rect::from_center_size(theme_center, Vec2::splat(36.0));
        let theme_resp = ui.interact(theme_rect, ui.id().with("theme_toggle"), Sense::click());
        if theme_resp.hovered() {
            ui.painter()
                .circle_filled(theme_center, 18.0, p.card_hover);
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        ui::paint_icon(
            ui.painter(),
            Rect::from_center_size(theme_center, Vec2::splat(15.0)),
            if self.theme == ThemeMode::Dark {
                Icon::Moon
            } else {
                Icon::Sun
            },
            if theme_resp.hovered() { p.text } else { p.muted },
        );
        if theme_resp.clicked() {
            self.set_theme(self.theme.flipped(), ui.ctx());
        }

        let lang_w = 92.0;
        let lang_x = if rtl {
            rect.left() + 58.0
        } else {
            rect.right() - 58.0 - lang_w
        };
        let lang_rect = Rect::from_center_size(
            Pos2::new(lang_x + lang_w / 2.0, rect.center().y),
            Vec2::new(lang_w, 30.0),
        );
        ui.painter().rect_filled(lang_rect, ui::BUTTON_RADIUS, p.card_alt);
        let lang_seg = lang_rect.width() / 3.0;
        for (index, code) in Lang::all().iter().enumerate() {
            let seg_x = if rtl {
                lang_rect.right() - lang_seg * (index + 1) as f32
            } else {
                lang_rect.left() + lang_seg * index as f32
            };
            let seg = Rect::from_min_size(
                Pos2::new(seg_x + 2.0, lang_rect.top() + 2.0),
                Vec2::new(lang_seg - 4.0, lang_rect.height() - 4.0),
            );
            let resp = ui.interact(seg, ui.id().with(("toplang", index)), Sense::click());
            let selected = self.lang == *code;
            if selected {
                ui.painter().rect_filled(seg, ui::BUTTON_RADIUS, p.card);
            } else if resp.hovered() {
                ui.painter().rect_filled(seg, ui::BUTTON_RADIUS, p.card_hover);
            }
            ui.painter().text(
                seg.center(),
                Align2::CENTER_CENTER,
                code.code(),
                theme::semibold(10.0),
                if selected { p.accent } else { p.muted },
            );
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp.clicked() {
                self.set_language(*code);
            }
        }

        let local_w = 104.0;
        let local_x = if rtl {
            rect.left() + 158.0
        } else {
            rect.right() - 158.0 - local_w
        };
        let local = Rect::from_center_size(
            Pos2::new(local_x + local_w / 2.0, rect.center().y),
            Vec2::new(local_w, 26.0),
        );
        ui.painter().rect_filled(local, ui::BUTTON_RADIUS, p.card_alt);
        let dot_x = if rtl { local.right() - 13.0 } else { local.left() + 13.0 };
        ui::status_dot(ui.painter(), Pos2::new(dot_x, local.center().y), p.mint);
        ui.painter().text(
            Pos2::new(
                if rtl { dot_x - 11.0 } else { dot_x + 11.0 },
                local.center().y,
            ),
            if rtl { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER },
            {
                let font = FontId::proportional(9.2);
                let text = t(lang, "misc.local");
                ui::elide(ui.painter(), text, font, 76.0)
            },
            FontId::proportional(9.2),
            p.muted,
        );
    }

    fn wheel_view(&mut self, ui: &mut egui::Ui, body: Rect) {
        let p = self.palette;
        let rtl = self.rtl();
        let gap = 16.0;
        let sheet_w = (body.width() * 0.295).clamp(336.0, 380.0);
        let stage_w = body.width() - sheet_w - gap;
        let stage_rect = if rtl {
            Rect::from_min_size(
                Pos2::new(body.right() - stage_w, body.top()),
                Vec2::new(stage_w, body.height()),
            )
        } else {
            Rect::from_min_size(body.min, Vec2::new(stage_w, body.height()))
        };
        let sheet_rect = if rtl {
            Rect::from_min_size(body.min, Vec2::new(sheet_w, body.height()))
        } else {
            Rect::from_min_size(
                Pos2::new(stage_rect.right() + gap, body.top()),
                Vec2::new(sheet_w, body.height()),
            )
        };

        self.stage(ui, stage_rect);

        let painter = ui.painter();
        painter.rect_filled(sheet_rect, CornerRadius::same(24), p.sidebar);
        painter.rect_stroke(
            sheet_rect,
            CornerRadius::same(24),
            Stroke::new(1.0, p.border_soft),
            StrokeKind::Inside,
        );

        let inner = sheet_rect.shrink2(Vec2::new(16.0, 16.0));
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(inner)
                .layout(egui::Layout::top_down(if rtl { Align::Max } else { Align::Min })),
            |ui| {
                ui.set_width(inner.width());
                if inner.height() < 640.0 {
                    egui::ScrollArea::vertical()
                        .id_salt("tray_panel")
                        .auto_shrink([false, false])
                        .max_height(inner.height())
                        .show(ui, |ui| {
                            ui.set_width((inner.width() - 8.0).max(120.0));
                            self.tray(ui, (inner.width() - 8.0).max(120.0));
                        });
                } else {
                    self.tray(ui, inner.width());
                }
            },
        );
    }

    fn stage(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let p = self.palette;
        let rtl = self.rtl();
        let lang = self.lang;
        let painter = ui.painter().with_clip_rect(rect);
        let dark = self.theme == ThemeMode::Dark;

        painter.rect_filled(rect, CornerRadius::same(24), p.card);
        painter.rect_stroke(
            rect,
            CornerRadius::same(24),
            Stroke::new(1.0, p.border_soft),
            StrokeKind::Inside,
        );

        // A faint dot field gives the stage depth without noise.
        let mut y = rect.top() + 18.0;
        while y < rect.bottom() - 12.0 {
            let mut x = rect.left() + 18.0;
            while x < rect.right() - 12.0 {
                painter.circle_filled(
                    Pos2::new(x, y),
                    0.8,
                    Palette::tint(p.text, if dark { 9 } else { 7 }),
                );
                x += 30.0;
            }
            y += 30.0;
        }

        let pad = 26.0;
        let hovering = ui.input(|input| !input.raw.hovered_files.is_empty());

        let title_x = if rtl { rect.right() - pad } else { rect.left() + pad };
        let title_align = if rtl { Align2::RIGHT_TOP } else { Align2::LEFT_TOP };
        painter.text(
            Pos2::new(title_x, rect.top() + 24.0),
            title_align,
            t(lang, "hero.title"),
            theme::bold(28.0),
            p.text,
        );

        let sub_w = (rect.width() - pad * 2.0).min(560.0);
        let sub_min = if rtl {
            rect.right() - pad - sub_w
        } else {
            rect.left() + pad
        };
        paint_wrapped(
            &painter,
            Rect::from_min_size(Pos2::new(sub_min, rect.top() + 60.0), Vec2::new(sub_w, 44.0)),
            t(lang, "hero.sub"),
            FontId::proportional(11.5),
            p.muted,
            1.25,
            rtl,
        );

        // Category tabs.
        let tabs = [
            (Tab::Images, "tab.images"),
            (Tab::Video, "tab.video"),
            (Tab::Audio, "tab.audio"),
            (Tab::Documents, "tab.documents"),
        ];
        let tabs_w = 324.0;
        let tabs_rect = Rect::from_min_size(
            Pos2::new(
                if rtl {
                    rect.right() - pad - tabs_w
                } else {
                    rect.left() + pad
                },
                rect.top() + 106.0,
            ),
            Vec2::new(tabs_w, 32.0),
        );
        painter.rect_filled(tabs_rect, ui::BUTTON_RADIUS, p.card_alt);
        let seg_w = tabs_rect.width() / tabs.len() as f32;
        for (index, (tab, key)) in tabs.iter().enumerate() {
            let seg_x = if rtl {
                tabs_rect.right() - seg_w * (index + 1) as f32
            } else {
                tabs_rect.left() + seg_w * index as f32
            };
            let seg = Rect::from_min_size(
                Pos2::new(seg_x + 3.0, tabs_rect.top() + 3.0),
                Vec2::new(seg_w - 6.0, tabs_rect.height() - 6.0),
            );
            let resp = ui.interact(seg, ui.id().with(("stage_tab", index)), Sense::click());
            let active = self.tab == *tab;
            if active {
                painter.rect_filled(seg, ui::BUTTON_RADIUS, p.card);
                painter.rect_stroke(
                    seg,
                    ui::BUTTON_RADIUS,
                    Stroke::new(1.0, p.border),
                    StrokeKind::Inside,
                );
            }
            painter.text(
                seg.center(),
                Align2::CENTER_CENTER,
                t(lang, key),
                if active {
                    theme::semibold(11.5)
                } else {
                    FontId::proportional(11.5)
                },
                if active { p.text } else { p.muted },
            );
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp.clicked() {
                self.tab = *tab;
            }
        }

        let center = Pos2::new(
            rect.center().x,
            (rect.top() + rect.height() * 0.575)
                .max(rect.top() + 330.0)
                .min(rect.bottom() - 150.0),
        );
        let radius = (rect.height() * 0.245).clamp(142.0, 176.0);
        let orb_r = 80.0;
        let moves = moves_for(self.tab);
        let n = moves.len();
        let hovered_files = hovering;

        ui::glow(
            &painter,
            center,
            radius * 1.5,
            p.accent,
            if hovering {
                34
            } else if dark {
                20
            } else {
                12
            },
        );

        // Orbit rings.
        ui::dashed_circle(
            &painter,
            center,
            radius,
            Palette::tint(p.text, if dark { 26 } else { 20 }),
            4.0,
            7.0,
            1.0,
        );
        ui::dashed_circle(
            &painter,
            center,
            radius + 54.0,
            Palette::tint(p.text, if dark { 15 } else { 12 }),
            2.0,
            10.0,
            1.0,
        );
        painter.circle_stroke(
            center,
            radius - 58.0,
            Stroke::new(1.0, Palette::tint(p.accent, 26)),
        );

        // Static orbit dots.
        for i in 0..28 {
            let a = i as f32 * TAU / 28.0;
            let d = Vec2::new(a.cos(), a.sin());
            painter.circle_filled(
                center + d * (radius + 26.0),
                if i % 4 == 0 { 1.6 } else { 0.9 },
                Palette::tint(p.accent, if i % 4 == 0 { 80 } else { 34 }),
            );
        }

        // Angles for each move.
        let angle_for = |index: usize| -> f32 {
            let base = if n == 1 {
                -PI / 2.0
            } else if n == 2 {
                if index == 0 { -PI / 2.0 - 0.58 } else { -PI / 2.0 + 0.58 }
            } else {
                -PI / 2.0 + TAU * index as f32 / n as f32
            };
            if rtl { PI - base } else { base }
        };

        let active = self.current_op();
        let active_index = moves.iter().position(|m| m.op == active).unwrap_or(0);
        let active_angle = angle_for(active_index);

        // Active wedge and arc.
        if !moves.is_empty() {
            let wedge_r = radius + 4.0;
            let mut points = vec![center];
            for i in 0..=12 {
                let a = active_angle - 0.2 + 0.4 * i as f32 / 12.0;
                points.push(center + Vec2::new(a.cos(), a.sin()) * wedge_r);
            }
            painter.add(egui::Shape::convex_polygon(
                points,
                Palette::tint(p.accent, if dark { 14 } else { 12 }),
                Stroke::NONE,
            ));
            painter.add(egui::Shape::line(
                ui::arc_points(
                    center,
                    radius,
                    active_angle - 0.24,
                    active_angle + 0.24,
                    28,
                ),
                Stroke::new(2.4, p.accent),
            ));
        }

        // The orb.
        let orb_resp = ui.interact(
            Rect::from_center_size(center, Vec2::splat(orb_r * 2.15)),
            ui.id().with("orb"),
            Sense::click(),
        );
        let hot = orb_resp.hovered() || hovered_files;
        if hot {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if orb_resp.clicked() {
            self.pick_files(ui.ctx());
        }
        ui::paint_orb(&painter, center, orb_r, &p, hot);

        if hovered_files {
            ui::paint_icon(
                &painter,
                Rect::from_center_size(center - Vec2::new(0.0, 18.0), Vec2::splat(22.0)),
                Icon::Download,
                p.on_accent,
            );
            painter.text(
                center + Vec2::new(0.0, 16.0),
                Align2::CENTER_CENTER,
                t(lang, "wheel.let_go"),
                theme::semibold(11.0),
                p.on_accent,
            );
        } else if self.files.is_empty() {
            ui::paint_icon(
                &painter,
                Rect::from_center_size(center - Vec2::new(0.0, 20.0), Vec2::splat(21.0)),
                Icon::Download,
                p.on_accent,
            );
            painter.text(
                center + Vec2::new(0.0, 12.0),
                Align2::CENTER_CENTER,
                t(lang, "wheel.empty"),
                theme::semibold(12.0),
                p.on_accent,
            );
            painter.text(
                center + Vec2::new(0.0, 30.0),
                Align2::CENTER_CENTER,
                t(lang, "wheel.browse"),
                FontId::proportional(8.5),
                Palette::tint(p.on_accent, 168),
            );
        } else {
            let count = self.target_count();
            painter.text(
                center - Vec2::new(0.0, 12.0),
                Align2::CENTER_CENTER,
                count.to_string(),
                theme::bold(34.0),
                p.on_accent,
            );
            painter.text(
                center + Vec2::new(0.0, 22.0),
                Align2::CENTER_CENTER,
                if count == 1 {
                    t(lang, "wheel.one_ready")
                } else {
                    t(lang, "wheel.ready")
                },
                FontId::proportional(9.5),
                Palette::tint(p.on_accent, 180),
            );
        }

        // Action nodes.
        let node_r = 28.0;
        for (index, item) in moves.iter().enumerate() {
            let angle = angle_for(index);
            let dir = Vec2::new(angle.cos(), angle.sin());
            let node_center = center + dir * radius;
            let selected = item.op == active;
            let hit = Rect::from_center_size(
                node_center + Vec2::new(0.0, 13.0),
                Vec2::new(node_r * 2.3, node_r * 2.0 + 34.0),
            );
            let resp = ui.interact(
                hit,
                ui.id().with(("wheel_move", index)),
                Sense::click(),
            );
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }

            let grow = if resp.hovered() { 1.08 } else { 1.0 };
            let r = node_r * grow;
            if selected || resp.hovered() {
                painter.circle_filled(
                    node_center,
                    r + 11.0,
                    Palette::tint(p.accent, if selected { 30 } else { 18 }),
                );
            }
            painter.circle_filled(
                node_center,
                r,
                if selected { p.accent } else { p.card_alt },
            );
            painter.circle_stroke(
                node_center,
                r,
                Stroke::new(
                    if selected { 1.4 } else { 1.0 },
                    if selected {
                        Palette::tint(Color32::WHITE, 70)
                    } else if resp.hovered() {
                        p.accent
                    } else {
                        p.border
                    },
                ),
            );
            ui::paint_icon(
                &painter,
                Rect::from_center_size(node_center, Vec2::splat(20.0)),
                item.icon,
                if selected { p.on_accent } else { p.accent },
            );
            let label = t(lang, item.title);
            let label_font = if selected {
                theme::semibold(11.5)
            } else {
                FontId::proportional(11.5)
            };
            let label_color = if selected { p.accent } else { p.text };
            painter.text(
                Pos2::new(node_center.x, node_center.y + r + 15.0),
                Align2::CENTER_CENTER,
                label,
                label_font,
                label_color,
            );
            if resp.clicked() {
                self.choose_op(item.op);
            }
        }

        // Footer hint.
        let hint = Rect::from_min_max(
            Pos2::new(rect.left() + 16.0, rect.bottom() - 68.0),
            Pos2::new(rect.right() - 16.0, rect.bottom() - 16.0),
        );
        painter.rect_filled(hint, CornerRadius::same(14), p.card_alt);
        painter.rect_stroke(
            hint,
            CornerRadius::same(14),
            Stroke::new(1.0, p.border_soft),
            StrokeKind::Inside,
        );
        let info = move_for(self.tab, active);
        let icon = info.map(|i| i.icon).unwrap_or(Icon::Spark);
        let icon_center = Pos2::new(
            if rtl { hint.right() - 27.0 } else { hint.left() + 27.0 },
            hint.center().y,
        );
        painter.circle_filled(icon_center, 14.0, Palette::tint(p.accent, 26));
        ui::paint_icon(
            &painter,
            Rect::from_center_size(icon_center, Vec2::splat(13.0)),
            icon,
            p.accent,
        );
        let text_x = if rtl {
            icon_center.x - 22.0
        } else {
            icon_center.x + 22.0
        };
        let text_align = if rtl {
            Align2::RIGHT_CENTER
        } else {
            Align2::LEFT_CENTER
        };
        let title = info.map(|i| t(lang, i.title)).unwrap_or(t(lang, "action.move"));
        let sub = info.map(|i| t(lang, i.sub)).unwrap_or(t(lang, "action.drop_hint"));
        painter.text(
            Pos2::new(text_x, hint.center().y - 8.0),
            text_align,
            title,
            theme::semibold(12.5),
            p.text,
        );
        let max_sub = (hint.width() - 190.0).max(120.0);
        painter.text(
            Pos2::new(text_x, hint.center().y + 9.0),
            text_align,
            ui::elide(&painter, sub, FontId::proportional(9.5), max_sub),
            FontId::proportional(9.5),
            p.muted,
        );
        painter.text(
            Pos2::new(
                if rtl { hint.left() + 16.0 } else { hint.right() - 16.0 },
                hint.center().y,
            ),
            if rtl { Align2::LEFT_CENTER } else { Align2::RIGHT_CENTER },
            t(lang, "wheel.steps"),
            FontId::proportional(9.0),
            p.faint,
        );

        if hovering {
            painter.rect_stroke(
                rect.shrink(2.0),
                CornerRadius::same(23),
                Stroke::new(2.0, p.accent),
                StrokeKind::Inside,
            );
        }
    }

    fn tray(&mut self, ui: &mut egui::Ui, width: f32) {
        let p = self.palette;
        let rtl = self.rtl();
        let lang = self.lang;

        if let Some((done, total, name)) = self.progress.clone() {
            let (track, _) = ui.allocate_exact_size(Vec2::new(width, 4.0), Sense::hover());
            let fraction = if total == 0 {
                0.0
            } else {
                (done as f32 / total as f32).clamp(0.0, 1.0)
            };
            ui.painter()
                .rect_filled(track, CornerRadius::same(2), p.card_alt);
            ui.painter().rect_filled(
                Rect::from_min_size(track.min, Vec2::new(track.width() * fraction, 4.0)),
                CornerRadius::same(2),
                p.accent,
            );
            let label = format!(
                "{} {done}/{total}{}",
                t(lang, "status.working"),
                if name.is_empty() {
                    String::new()
                } else {
                    format!(" · {name}")
                }
            );
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(ui::elide(ui.painter(), &label, FontId::proportional(9.5), width))
                    .font(FontId::proportional(9.5))
                    .color(p.muted),
            );
            ui.add_space(4.0);
        }

        let (head, _) = ui.allocate_exact_size(Vec2::new(width, 28.0), Sense::hover());
        ui.painter().text(
            ui::text_pos(head, rtl, 0.0, head.center().y),
            if rtl { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER },
            t(lang, "tray.title"),
            theme::bold(17.0),
            p.text,
        );
        let count_text = i18n::file_count(lang, self.files.len());
        let font = theme::semibold(9.5);
        let galley = ui.painter().layout_no_wrap(count_text, font, p.muted);
        let pill = Rect::from_center_size(
            Pos2::new(
                if rtl {
                    head.left() + galley.size().x / 2.0 + 10.0
                } else {
                    head.right() - galley.size().x / 2.0 - 10.0
                },
                head.center().y,
            ),
            Vec2::new(galley.size().x + 20.0, 21.0),
        );
        ui.painter().rect_filled(pill, ui::BUTTON_RADIUS, p.card_alt);
        ui.painter().galley(pill.center() - galley.size() / 2.0, galley, p.muted);

        let (sub, _) = ui.allocate_exact_size(Vec2::new(width, 18.0), Sense::hover());
        let dot = Pos2::new(
            if rtl { sub.right() - 4.0 } else { sub.left() + 4.0 },
            sub.center().y,
        );
        ui::status_dot(ui.painter(), dot, p.mint);
        let private_font = FontId::proportional(9.0);
        let private = ui::elide(
            ui.painter(),
            t(lang, "tray.private"),
            private_font.clone(),
            width - 22.0,
        );
        ui.painter().text(
            Pos2::new(if rtl { dot.x - 10.0 } else { dot.x + 10.0 }, sub.center().y),
            if rtl { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER },
            private,
            private_font,
            p.faint,
        );

        ui.add_space(8.0);

        if self.files.is_empty() {
            self.empty_tray(ui, width);
        } else {
            let max_h = if self.current_op() == Operation::Resize {
                140.0
            } else if self.current_op().needs_two() {
                196.0
            } else {
                174.0
            };
            egui::ScrollArea::vertical()
                .id_salt("tray_files")
                .max_height(max_h)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_width(width);
                    let mut remove = None;
                    let merge = self.current_op().needs_two();
                    let targets = self.target_indices();
                    let total = self.files.len();
                    for index in 0..total {
                        let position = targets.iter().position(|target| *target == index);
                        let (remove_clicked, up, down) = self.file_row(
                            ui,
                            width,
                            index,
                            merge,
                            position,
                            targets.len(),
                        );
                        if remove_clicked {
                            remove = Some(index);
                        }
                        if up
                            && let Some(pos) = position
                            && pos > 0
                        {
                            self.files.swap(index, targets[pos - 1]);
                            break;
                        }
                        if down
                            && let Some(pos) = position
                            && pos + 1 < targets.len()
                        {
                            self.files.swap(index, targets[pos + 1]);
                            break;
                        }
                        if index + 1 < total {
                            ui.add_space(4.0);
                        }
                    }
                    if let Some(index) = remove {
                        self.files.remove(index);
                    }
                });
        }

        ui.add_space(5.0);
        let (tools_row, _) = ui.allocate_exact_size(Vec2::new(width, 24.0), Sense::hover());
        let add_rect = Rect::from_min_size(
            Pos2::new(
                if rtl { tools_row.right() - 96.0 } else { tools_row.left() },
                tools_row.top(),
            ),
            Vec2::new(96.0, 24.0),
        );
        let add_resp = ui.interact(add_rect, ui.id().with("tray_add"), Sense::click());
        if add_resp.hovered() {
            ui.painter()
                .rect_filled(add_rect, ui::BUTTON_RADIUS, p.card_hover);
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let plus_center = Pos2::new(
            if rtl { add_rect.right() - 14.0 } else { add_rect.left() + 14.0 },
            add_rect.center().y,
        );
        ui::paint_icon(
            ui.painter(),
            Rect::from_center_size(plus_center, Vec2::splat(10.0)),
            Icon::Plus,
            p.accent,
        );
        ui.painter().text(
            Pos2::new(
                if rtl { plus_center.x - 10.0 } else { plus_center.x + 10.0 },
                add_rect.center().y,
            ),
            if rtl { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER },
            t(lang, "tray.add"),
            theme::semibold(10.0),
            p.accent,
        );
        if add_resp.clicked() {
            self.pick_files(ui.ctx());
        }

        if !self.files.is_empty() {
            let clear_rect = Rect::from_min_size(
                Pos2::new(
                    if rtl { tools_row.left() } else { tools_row.right() - 44.0 },
                    tools_row.top(),
                ),
                Vec2::new(44.0, 24.0),
            );
            let clear_resp = ui.interact(clear_rect, ui.id().with("tray_clear"), Sense::click());
            if clear_resp.hovered() {
                ui.painter()
                    .rect_filled(clear_rect, ui::BUTTON_RADIUS, p.card_hover);
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            ui.painter().text(
                clear_rect.center(),
                Align2::CENTER_CENTER,
                t(lang, "queue.clear"),
                FontId::proportional(9.5),
                if clear_resp.hovered() { p.text } else { p.faint },
            );
            if clear_resp.clicked() {
                self.clear_files(ui.ctx());
            }
        }

        ui.add_space(4.0);
        ui::hairline(ui, &p);
        ui.add_space(6.0);
        self.action_detail(ui, width);
    }

    fn empty_tray(&mut self, ui: &mut egui::Ui, width: f32) {
        let p = self.palette;
        let lang = self.lang;
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 156.0), Sense::click());
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        ui.painter()
            .rect_filled(rect, CornerRadius::same(16), p.card_alt);
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(16),
            Stroke::new(
                1.0,
                if resp.hovered() {
                    p.accent
                } else {
                    p.border
                },
            ),
            StrokeKind::Inside,
        );
        let center = Pos2::new(rect.center().x, rect.top() + 42.0);
        ui.painter()
            .circle_filled(center, 21.0, Palette::tint(p.accent, 26));
        ui::paint_icon(
            ui.painter(),
            Rect::from_center_size(center, Vec2::splat(17.0)),
            Icon::Plus,
            p.accent,
        );
        ui.painter().text(
            Pos2::new(rect.center().x, rect.top() + 78.0),
            Align2::CENTER_CENTER,
            t(lang, "tray.empty"),
            theme::semibold(13.0),
            p.text,
        );
        let sub_font = FontId::proportional(10.0);
        let sub = ui::elide(
            ui.painter(),
            t(lang, "tray.empty_sub"),
            sub_font.clone(),
            width - 34.0,
        );
        ui.painter().text(
            Pos2::new(rect.center().x, rect.top() + 97.0),
            Align2::CENTER_CENTER,
            sub,
            sub_font,
            p.muted,
        );
        ui.painter().text(
            Pos2::new(rect.center().x, rect.top() + 126.0),
            Align2::CENTER_CENTER,
            t(lang, "drop.browse"),
            theme::semibold(10.5),
            p.accent,
        );
        if resp.clicked() {
            self.pick_files(ui.ctx());
        }
    }

    fn file_row(
        &mut self,
        ui: &mut egui::Ui,
        width: f32,
        index: usize,
        merge: bool,
        position: Option<usize>,
        merge_len: usize,
    ) -> (bool, bool, bool) {
        let p = self.palette;
        let rtl = self.rtl();
        let file = self.files[index].clone();
        let used = !merge || position.is_some();
        let (rect, resp) =
            ui.allocate_exact_size(Vec2::new(width, 40.0), Sense::hover());
        let hovered = resp.hovered();
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(12),
            if hovered { p.card_hover } else if used { p.card } else { Palette::tint(p.card, 140) },
        );
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(12),
            Stroke::new(1.0, if hovered { p.border } else { p.border_soft }),
            StrokeKind::Inside,
        );

        let color = ui::kind_color(file.kind, &p);
        let badge_center = Pos2::new(
            if rtl { rect.right() - 26.0 } else { rect.left() + 26.0 },
            rect.center().y,
        );
        if merge {
            let (fill, ink, label) = match position {
                Some(pos) => (Palette::tint(p.accent, 24), p.accent, format!("{}", pos + 1)),
                None => (Palette::tint(p.text, 12), p.faint, "—".to_owned()),
            };
            ui.painter().circle_filled(badge_center, 14.0, fill);
            ui.painter().text(
                badge_center,
                Align2::CENTER_CENTER,
                label,
                theme::semibold(10.5),
                ink,
            );
        } else {
            ui.painter()
                .rect_filled(Rect::from_center_size(badge_center, Vec2::splat(30.0)), ui::BUTTON_RADIUS, Palette::tint(color, 24));
            ui.painter().text(
                badge_center,
                Align2::CENTER_CENTER,
                file.kind.tag(),
                theme::semibold(8.0),
                color,
            );
        }

        let remove_center = Pos2::new(
            if rtl { rect.left() + 19.0 } else { rect.right() - 19.0 },
            rect.center().y,
        );
        let remove_rect = Rect::from_center_size(remove_center, Vec2::splat(24.0));
        let remove_resp = ui.interact(
            remove_rect,
            ui.id().with(("tray_remove", index)),
            Sense::click(),
        );
        if remove_resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            ui.painter()
                .rect_filled(remove_rect, ui::BUTTON_RADIUS, p.card_alt);
        }
        ui::paint_icon(
            ui.painter(),
            Rect::from_center_size(remove_center, Vec2::splat(10.0)),
            Icon::Close,
            if remove_resp.hovered() { p.rose } else { p.faint },
        );

        let mut up = false;
        let mut down = false;
        let mut arrow_edge = if rtl {
            rect.left() + 39.0
        } else {
            rect.right() - 39.0
        };
        if merge && merge_len > 1 {
            let can_up = position.is_some_and(|pos| pos > 0);
            let can_down = position.is_some_and(|pos| pos + 1 < merge_len);
            let up_rect = Rect::from_center_size(
                Pos2::new(arrow_edge, rect.center().y - 9.0),
                Vec2::splat(18.0),
            );
            let down_rect = Rect::from_center_size(
                Pos2::new(arrow_edge, rect.center().y + 9.0),
                Vec2::splat(18.0),
            );
            let up_resp = ui.interact(
                up_rect,
                ui.id().with(("tray_up", index)),
                if can_up { Sense::click() } else { Sense::hover() },
            );
            let down_resp = ui.interact(
                down_rect,
                ui.id().with(("tray_down", index)),
                if can_down { Sense::click() } else { Sense::hover() },
            );
            if up_resp.hovered() && can_up {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if down_resp.hovered() && can_down {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            ui::paint_icon(
                ui.painter(),
                Rect::from_center_size(up_rect.center(), Vec2::splat(9.0)),
                Icon::ChevronUp,
                if can_up { p.muted } else { p.faint },
            );
            ui::paint_icon(
                ui.painter(),
                Rect::from_center_size(down_rect.center(), Vec2::splat(9.0)),
                Icon::ChevronDown,
                if can_down { p.muted } else { p.faint },
            );
            up = can_up && up_resp.clicked();
            down = can_down && down_resp.clicked();
            arrow_edge += if rtl { 20.0 } else { -20.0 };
        }

        let text_x = if rtl {
            badge_center.x - 23.0
        } else {
            badge_center.x + 23.0
        };
        let align = if rtl { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER };
        let end_x = if merge { arrow_edge - 9.0 } else { remove_center.x + if rtl { 20.0 } else { -20.0 } };
        let name_max = (text_x - end_x).abs().max(60.0) - 12.0;
        let name = ui::elide(ui.painter(), &file.name, theme::semibold(11.5), name_max);
        ui.painter().text(
            Pos2::new(text_x, rect.center().y - 8.0),
            align,
            name,
            theme::semibold(11.5),
            if used { p.text } else { p.muted },
        );
        let meta = format!("{} · {}", human_size(file.size), file.detail);
        let meta = ui::elide(
            ui.painter(),
            &meta,
            FontId::proportional(9.2),
            name_max,
        );
        ui.painter().text(
            Pos2::new(text_x, rect.center().y + 9.0),
            align,
            meta,
            FontId::proportional(9.2),
            p.muted,
        );

        (remove_resp.clicked(), up, down)
    }

    fn action_detail(&mut self, ui: &mut egui::Ui, width: f32) {
        let p = self.palette;
        let rtl = self.rtl();
        let lang = self.lang;
        let op = self.current_op();
        let info = move_for(self.tab, op);

        let (head, _) = ui.allocate_exact_size(Vec2::new(width, 32.0), Sense::hover());
        let icon_center = Pos2::new(
            if rtl { head.right() - 15.0 } else { head.left() + 15.0 },
            head.center().y,
        );
        ui.painter()
            .circle_filled(icon_center, 15.0, Palette::tint(p.accent, 26));
        ui::paint_icon(
            ui.painter(),
            Rect::from_center_size(icon_center, Vec2::splat(14.0)),
            info.map(|i| i.icon).unwrap_or(Icon::Spark),
            p.accent,
        );
        let text_x = if rtl { icon_center.x - 23.0 } else { icon_center.x + 23.0 };
        let align = if rtl { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER };
        ui.painter().text(
            Pos2::new(text_x, head.center().y - 8.0),
            align,
            info.map(|i| t(lang, i.title)).unwrap_or(t(lang, "action.move")),
            theme::semibold(13.5),
            p.text,
        );
        ui.painter().text(
            Pos2::new(text_x, head.center().y + 9.0),
            align,
            ui::elide(
                ui.painter(),
                info.map(|i| t(lang, i.sub)).unwrap_or(t(lang, "action.drop_hint")),
                FontId::proportional(9.2),
                width - 50.0,
            ),
            FontId::proportional(9.2),
            p.muted,
        );

        if op.needs_two() && self.files.len() >= 2 {
            let (order, _) = ui.allocate_exact_size(Vec2::new(width, 16.0), Sense::hover());
            ui.painter().text(
                ui::text_pos(order, rtl, 0.0, order.center().y),
                if rtl { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER },
                t(lang, "tray.order_hint"),
                FontId::proportional(8.8),
                p.faint,
            );
        }

        ui.add_space(2.0);
        if op == Operation::StripMetadata {
            self.strip_info_section(ui, width);
        } else {
            match self.tab {
            Tab::Images => {
                if op != Operation::ToPdf {
                    self.format_section(ui, width);
                    if op == Operation::Resize {
                        self.resize_section(ui, width);
                    }
                    if self.current_format().is_lossy() {
                        self.quality_section(ui, width);
                    }
                    self.strip_section(ui, width);
                }
            }
            Tab::Video => {
                self.format_section(ui, width);
                if op == Operation::Resize {
                    self.resize_section(ui, width);
                }
                if self.current_format().is_lossy() && op != Operation::MergeMedia {
                    self.quality_section(ui, width);
                }
                // Resize already fills the tray; the engine row is hidden there so
                // the primary button stays fully visible.
                if op != Operation::Resize {
                    self.engine_section(ui, width);
                }
                self.strip_section(ui, width);
            }
            Tab::Audio => {
                self.format_section(ui, width);
                if self.current_format().is_lossy() {
                    self.quality_section(ui, width);
                }
                self.engine_section(ui, width);
                self.strip_section(ui, width);
            }
            Tab::Documents => match op {
                Operation::ExtractText => self.text_format_section(ui, width),
                Operation::PdfToImages => {
                    self.format_section(ui, width);
                    if self.current_format().is_lossy() {
                        self.quality_section(ui, width);
                    }
                }
                Operation::RotatePdf => self.rotate_section(ui, width),
                _ => {}
            },
            }
        }

        ui.add_space(2.0);
        // Keep the save row and the main action together at the bottom of the tray,
        // so short trays (documents, small batches) do not look empty.
        let reserve = 26.0 + 4.0 + 40.0 + 8.0;
        let spare = ui.available_height() - reserve;
        if spare > 4.0 {
            ui.add_space(spare);
        }
        self.output_row(ui, width);
        ui.add_space(4.0);

        let count = self.target_count();
        let label = if self.running {
            t(lang, "status.working").to_owned()
        } else {
            i18n::cta(lang, self.tab, op, count)
        };
        if ui::primary_button(ui, &p, rtl, &label, count > 0 && !self.running) {
            self.start_job(ui.ctx());
        }
    }

    /// Quiet explanation shown in the tray when the metadata-removal move is
    /// active: what disappears and that the format and quality stay untouched.
    fn strip_info_section(&mut self, ui: &mut egui::Ui, width: f32) {
        let p = self.palette;
        let rtl = self.rtl();
        let lang = self.lang;
        let (card, _) = ui.allocate_exact_size(Vec2::new(width, 152.0), Sense::hover());
        let painter = ui.painter();
        painter.rect_filled(card, CornerRadius::same(14), p.card_alt);
        painter.rect_stroke(
            card,
            CornerRadius::same(14),
            Stroke::new(1.0, p.border_soft),
            StrokeKind::Inside,
        );
        let badge = Pos2::new(
            if rtl { card.right() - 24.0 } else { card.left() + 24.0 },
            card.top() + 24.0,
        );
        painter.circle_filled(badge, 15.0, Palette::tint(p.accent, 26));
        ui::paint_icon(
            painter,
            Rect::from_center_size(badge, Vec2::splat(14.0)),
            Icon::NoTag,
            p.accent,
        );
        let align = if rtl { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER };
        let text_x = if rtl { badge.x - 22.0 } else { badge.x + 22.0 };
        painter.text(
            Pos2::new(text_x, badge.y),
            align,
            t(lang, "strip.ready"),
            theme::semibold(12.0),
            p.text,
        );

        let mut job = egui::text::LayoutJob::default();
        job.halign = if rtl { Align::Max } else { Align::Min };
        job.wrap.max_width = width - 30.0;
        job.append(
            t(lang, "strip.note"),
            0.0,
            egui::text::TextFormat {
                font_id: FontId::proportional(10.2),
                color: p.muted,
                line_height: Some(16.0),
                ..Default::default()
            },
        );
        let galley = ui.painter().layout_job(job);
        let edge = if rtl { card.right() - 15.0 } else { card.left() + 15.0 };
        ui.painter().galley(
            Pos2::new(edge, card.top() + 48.0),
            galley,
            p.muted,
        );
        ui.painter().text(
            Pos2::new(edge, card.bottom() - 16.0),
            align,
            t(lang, "strip.formats"),
            FontId::proportional(9.0),
            p.faint,
        );
        ui.add_space(4.0);
    }

    fn format_section(&mut self, ui: &mut egui::Ui, width: f32) {
        let p = self.palette;
        let rtl = self.rtl();
        let lang = self.lang;
        let current = self.current_format();
        let options = self.format_options();
        if options.len() <= 1 {
            return;
        }
        let (label, _) = ui.allocate_exact_size(Vec2::new(width, 13.0), Sense::hover());
        ui.painter().text(
            ui::text_pos(label, rtl, 0.0, label.center().y),
            if rtl { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER },
            t(lang, "action.format"),
            FontId::proportional(9.2),
            p.faint,
        );
        let mut chosen = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(5.0, 5.0);
            for format in options {
                if ui::chip(ui, &p, format.label(), current == *format).clicked() {
                    chosen = Some(*format);
                }
            }
        });
        if let Some(format) = chosen {
            self.set_format(format);
        }
        ui.add_space(2.0);
    }

    fn text_format_section(&mut self, ui: &mut egui::Ui, width: f32) {
        let p = self.palette;
        let rtl = self.rtl();
        let lang = self.lang;
        let (label, _) = ui.allocate_exact_size(Vec2::new(width, 13.0), Sense::hover());
        ui.painter().text(
            ui::text_pos(label, rtl, 0.0, label.center().y),
            if rtl { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER },
            t(lang, "action.text_format"),
            FontId::proportional(9.2),
            p.faint,
        );
        let mut chosen = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(5.0, 5.0);
            for format in TextFormat::all() {
                if ui::chip(ui, &p, format.label(), self.text_format == format).clicked() {
                    chosen = Some(format);
                }
            }
        });
        if let Some(format) = chosen {
            self.text_format = format;
        }
        ui.add_space(2.0);
    }

    fn quality_section(&mut self, ui: &mut egui::Ui, width: f32) {
        let p = self.palette;
        let rtl = self.rtl();
        let lang = self.lang;
        let format = self.current_format();
        let (label, _) = ui.allocate_exact_size(Vec2::new(width, 13.0), Sense::hover());
        ui.painter().text(
            ui::text_pos(label, rtl, 0.0, label.center().y),
            if rtl { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER },
            t(lang, "action.quality"),
            FontId::proportional(9.2),
            p.faint,
        );
        ui.painter().text(
            ui::text_pos_end(label, rtl, 0.0, label.center().y),
            if rtl { Align2::LEFT_CENTER } else { Align2::RIGHT_CENTER },
            if !format.is_lossy() {
                t(lang, "action.lossless").to_owned()
            } else if self.tab == Tab::Audio {
                // Audio quality maps to the encoded bitrate, so show the size knob.
                format!("~{} kbps", 96 + self.quality.clamp(40, 100) as u16 * 2)
            } else {
                format!("{}%", self.quality)
            },
            theme::semibold(9.2),
            if format.is_lossy() { p.text } else { p.faint },
        );
        let mut quality = self.quality as u32;
        if ui::slider_u32(ui, &p, &mut quality, 40, 100, 1, format.is_lossy()) {
            self.quality = quality as u8;
        }
        ui.add_space(1.0);
    }

    fn resize_section(&mut self, ui: &mut egui::Ui, width: f32) {
        let p = self.palette;
        let rtl = self.rtl();
        let lang = self.lang;

        let mut chosen = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(5.0, 5.0);
            for mode in ResizeMode::all() {
                if ui::chip(ui, &p, t(lang, mode.key()), self.resize.mode == mode).clicked() {
                    chosen = Some(mode);
                }
            }
        });
        if let Some(mode) = chosen {
            self.resize.mode = mode;
        }

        if self.resize.mode == ResizeMode::Percent {
            let (row, _) = ui.allocate_exact_size(Vec2::new(width, 15.0), Sense::hover());
            ui.painter().text(
                ui::text_pos(row, rtl, 0.0, row.center().y),
                if rtl { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER },
                t(lang, "action.percent"),
                FontId::proportional(9.2),
                p.muted,
            );
            ui.painter().text(
                ui::text_pos_end(row, rtl, 0.0, row.center().y),
                if rtl { Align2::LEFT_CENTER } else { Align2::RIGHT_CENTER },
                format!("{}%", self.resize.percent),
                theme::semibold(9.2),
                p.text,
            );
            let mut percent = self.resize.percent;
            if ui::slider_u32(ui, &p, &mut percent, 5, 200, 5, true) {
                self.resize.percent = percent;
            }
        } else {
            self.size_fields(ui, width);
        }
        ui.add_space(1.0);
    }

    fn size_fields(&mut self, ui: &mut egui::Ui, width: f32) {
        let p = self.palette;
        let rtl = self.rtl();
        let lang = self.lang;
        let (row, _) = ui.allocate_exact_size(Vec2::new(width, 46.0), Sense::hover());
        let gap = 6.0;
        let col_w = (row.width() - gap) / 2.0;
        let left = Rect::from_min_size(row.min, Vec2::new(col_w, row.height()));
        let right = Rect::from_min_size(
            Pos2::new(row.left() + col_w + gap, row.top()),
            Vec2::new(col_w, row.height()),
        );
        let (w_rect, h_rect) = if rtl {
            (right, left)
        } else {
            (left, right)
        };

        let mut new_w = self.resize.width;
        let mut new_h = self.resize.height;
        let changed_w = self.draw_stepper(
            ui,
            w_rect,
            &mut new_w,
            16,
            16_384,
            16,
            t(lang, "action.width"),
            "size_w",
        );
        let changed_h = self.draw_stepper(
            ui,
            h_rect,
            &mut new_h,
            16,
            16_384,
            16,
            t(lang, "action.height"),
            "size_h",
        );
        if changed_w {
            self.resize.width = new_w;
        }
        if changed_h {
            self.resize.height = new_h;
        }
    }

    fn draw_stepper(
        &self,
        ui: &mut egui::Ui,
        col: Rect,
        value: &mut u32,
        min: u32,
        max: u32,
        step: u32,
        caption: &str,
        salt: &'static str,
    ) -> bool {
        let p = self.palette;
        let rtl = self.rtl();
        let align = if rtl { Align2::RIGHT_TOP } else { Align2::LEFT_TOP };
        ui.painter().text(
            Pos2::new(
                if rtl { col.right() } else { col.left() },
                col.top(),
            ),
            align,
            caption,
            FontId::proportional(9.2),
            p.faint,
        );

        let field = Rect::from_min_size(
            Pos2::new(col.left(), col.top() + 14.0),
            Vec2::new(col.width(), 30.0),
        );
        ui.painter()
            .rect_filled(field, ui::BUTTON_RADIUS, p.card_alt);
        ui.painter().rect_stroke(
            field,
            ui::BUTTON_RADIUS,
            Stroke::new(1.0, p.border_soft),
            StrokeKind::Inside,
        );

        let minus_rect = Rect::from_center_size(
            Pos2::new(
                if rtl { field.right() - 15.0 } else { field.left() + 15.0 },
                field.center().y,
            ),
            Vec2::splat(24.0),
        );
        let plus_rect = Rect::from_center_size(
            Pos2::new(
                if rtl { field.left() + 15.0 } else { field.right() - 15.0 },
                field.center().y,
            ),
            Vec2::splat(24.0),
        );
        let minus = ui.interact(
            minus_rect,
            ui.scope_id().with((salt, "minus")),
            Sense::click(),
        );
        let plus = ui.interact(
            plus_rect,
            ui.scope_id().with((salt, "plus")),
            Sense::click(),
        );
        for (resp, center, sign) in [
            (&minus, minus_rect.center(), -1i64),
            (&plus, plus_rect.center(), 1i64),
        ] {
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                ui.painter().rect_filled(
                    Rect::from_center_size(center, Vec2::splat(22.0)),
                    ui::BUTTON_RADIUS,
                    p.card_hover,
                );
            }
            ui.painter().text(
                center,
                Align2::CENTER_CENTER,
                if sign < 0 { "−" } else { "+" },
                theme::semibold(13.0),
                if resp.hovered() { p.text } else { p.muted },
            );
            if resp.clicked() {
                let next = *value as i64 + sign * step as i64;
                *value = next.clamp(min as i64, max as i64) as u32;
                return true;
            }
        }

        let drag = ui.interact(
            field,
            ui.scope_id().with((salt, "drag")),
            Sense::click_and_drag(),
        );
        if drag.dragged() {
            let delta = drag.drag_delta().x;
            if delta.abs() >= 0.5 {
                let next = *value as i64 + (delta * 2.0).round() as i64;
                let clamped = next.clamp(min as i64, max as i64) as u32;
                if clamped != *value {
                    *value = clamped;
                    return true;
                }
            }
        }
        if drag.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        }

        let label = ui.painter().layout_no_wrap(
            value.to_string(),
            theme::semibold(12.0),
            p.text,
        );
        ui.painter().galley(
            field.center() - label.size() / 2.0,
            label,
            p.text,
        );
        false
    }

    fn strip_section(&mut self, ui: &mut egui::Ui, width: f32) {
        let p = self.palette;
        let rtl = self.rtl();
        let lang = self.lang;
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 24.0), Sense::hover());
        ui.painter().text(
            ui::text_pos(rect, rtl, 0.0, rect.center().y),
            if rtl { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER },
            t(lang, "action.strip"),
            theme::semibold(9.8),
            p.text,
        );
        let switch_rect = Rect::from_center_size(
            Pos2::new(
                if rtl { rect.left() + 21.0 } else { rect.right() - 21.0 },
                rect.center().y,
            ),
            Vec2::new(40.0, 23.0),
        );
        let resp = ui::switch(
            ui,
            &p,
            switch_rect,
            rtl,
            self.strip_metadata,
            ui.id().with(("strip", self.tab.index())),
        );
        if resp.clicked() {
            self.strip_metadata = !self.strip_metadata;
        }
        ui.add_space(2.0);
    }

    fn engine_section(&mut self, ui: &mut egui::Ui, width: f32) {
        let p = self.palette;
        let rtl = self.rtl();
        let lang = self.lang;
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 20.0), Sense::hover());
        let color = if self.media_ready { p.mint } else { p.amber };
        let dot = Pos2::new(
            if rtl { rect.right() - 4.0 } else { rect.left() + 4.0 },
            rect.center().y,
        );
        ui::status_dot(ui.painter(), dot, color);
        let label = format!(
            "{} · {}",
            t(lang, "action.engine"),
            if self.media_ready {
                t(lang, "action.engine_ready")
            } else {
                t(lang, "action.engine_auto")
            }
        );
        ui.painter().text(
            Pos2::new(if rtl { dot.x - 10.0 } else { dot.x + 10.0 }, rect.center().y),
            if rtl { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER },
            ui::elide(ui.painter(), &label, FontId::proportional(8.4), width - 20.0),
            FontId::proportional(8.4),
            if self.media_ready { p.muted } else { p.amber },
        );
        ui.add_space(1.0);
    }

    fn output_row(&mut self, ui: &mut egui::Ui, width: f32) {
        let p = self.palette;
        let rtl = self.rtl();
        let lang = self.lang;
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 26.0), Sense::click());
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            ui.painter()
                .rect_filled(rect, ui::BUTTON_RADIUS, p.card_alt);
        }
        let folder_center = Pos2::new(
            if rtl { rect.right() - 10.0 } else { rect.left() + 10.0 },
            rect.center().y,
        );
        ui::paint_icon(
            ui.painter(),
            Rect::from_center_size(folder_center, Vec2::splat(11.0)),
            Icon::Folder,
            p.faint,
        );
        let text_x = if rtl { folder_center.x - 9.0 } else { folder_center.x + 9.0 };
        let align = if rtl { Align2::RIGHT_TOP } else { Align2::LEFT_TOP };
        ui.painter().text(
            Pos2::new(text_x, rect.top() + 2.0),
            align,
            t(lang, "action.output"),
            FontId::proportional(8.2),
            p.faint,
        );
        let path = ui::elide(
            ui.painter(),
            &self.pretty_output(),
            FontId::proportional(9.4),
            (width - 62.0).max(60.0),
        );
        ui.painter().text(
            Pos2::new(text_x, rect.top() + 13.0),
            align,
            path,
            FontId::proportional(9.4),
            p.text,
        );
        ui.painter().text(
            Pos2::new(
                if rtl { rect.left() + 2.0 } else { rect.right() - 2.0 },
                rect.center().y,
            ),
            if rtl { Align2::LEFT_CENTER } else { Align2::RIGHT_CENTER },
            t(lang, "action.change"),
            theme::semibold(9.0),
            p.accent,
        );
        if resp.clicked() {
            self.pick_output(ui.ctx());
        }
    }

    fn choose_op(&mut self, op: Operation) {
        match self.tab {
            Tab::Images => self.image_op = op,
            Tab::Video => {
                self.video_op = op;
                if op == Operation::MergeMedia && !self.format_video.is_video() {
                    self.format_video = OutputFormat::Mp4;
                }
            }
            Tab::Audio => self.audio_op = op,
            Tab::Documents => self.doc_op = op,
        }
        if op == Operation::Resize && matches!(self.tab, Tab::Images | Tab::Video) {
            self.resize_popup = true;
            self.angle = 0.0;
        }
    }

    /// PDF rotation: a small page preview next to a draggable dial. Turning the
    /// dial (or tapping it) steps through quarter turns and updates the chips.
    fn rotate_section(&mut self, ui: &mut egui::Ui, width: f32) {
        let p = self.palette;
        let rtl = self.rtl();
        let lang = self.lang;
        let (label, _) = ui.allocate_exact_size(Vec2::new(width, 13.0), Sense::hover());
        ui.painter().text(
            ui::text_pos(label, rtl, 0.0, label.center().y),
            if rtl { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER },
            t(lang, "action.rotation"),
            FontId::proportional(9.2),
            p.faint,
        );

        // Render the chosen PDF's first page for the preview (cached until the
        // source file changes). When no PDF can be read the paper drawing below
        // stands in, so an empty tray still shows what the dial will do.
        self.ensure_pdf_preview(ui.ctx());
        let pdf = self
            .pdf_preview
            .as_ref()
            .and_then(|preview| match (&preview.texture, preview.sample) {
                (Some(texture), false) => Some((
                    texture.clone(),
                    preview.tex_w.max(1.0),
                    preview.tex_h.max(1.0),
                    preview.pages,
                )),
                _ => None,
            });

        let (canvas, _) = ui.allocate_exact_size(Vec2::new(width, 176.0), Sense::hover());
        let painter = ui.painter();
        painter.rect_filled(canvas, CornerRadius::same(14), p.card_alt);
        painter.rect_stroke(
            canvas,
            CornerRadius::same(14),
            Stroke::new(1.0, p.border_soft),
            StrokeKind::Inside,
        );

        // The dial sits on the leading side, the page preview on the trailing side.
        let (dial_x, page_x) = if rtl {
            (canvas.left() + width * 0.72, canvas.left() + width * 0.30)
        } else {
            (canvas.left() + width * 0.28, canvas.left() + width * 0.70)
        };
        let dial_center = Pos2::new(dial_x, canvas.center().y - 10.0);
        let dial_r = 46.0;
        let page_center = Pos2::new(page_x, canvas.center().y - 10.0);

        let deg = match self.rotate_deg {
            180 | 270 => self.rotate_deg,
            _ => 90,
        };
        let rad = (deg as f32).to_radians();
        let (sin, cos) = rad.sin_cos();
        let rot = |x: f32, y: f32| -> Vec2 {
            Vec2::new(x * cos - y * sin, x * sin + y * cos)
        };

        // Page preview: the real first page of the chosen PDF, turned clockwise
        // by the chosen angle, fits the preview zone exactly as a PDF viewer
        // would show the rotated document. Without a readable PDF a paper card
        // with a header band and text lines stands in.
        let zone_w = width * 0.42;
        let zone_h = canvas.height() - 60.0;
        if let Some((texture, tex_w, tex_h, pages)) = pdf {
            let aspect = (tex_w / tex_h).clamp(0.2, 5.0);
            let base_h = 98.0_f32;
            let base_w = (base_h * aspect).clamp(30.0, zone_w);
            let base_h = base_w / aspect;
            let turned_w = base_w * cos.abs() + base_h * sin.abs();
            let turned_h = base_w * sin.abs() + base_h * cos.abs();
            let fit = (zone_w / turned_w).min(zone_h / turned_h).max(0.01);
            let (pw, ph) = (base_w * fit, base_h * fit);
            let half = Vec2::new(pw / 2.0, ph / 2.0);
            let local = [
                Vec2::new(-half.x, -half.y),
                Vec2::new(half.x, -half.y),
                Vec2::new(half.x, half.y),
                Vec2::new(-half.x, half.y),
            ];
            let corners: Vec<Pos2> = local
                .iter()
                .map(|v| page_center + rot(v.x, v.y))
                .collect();
            let shadow: Vec<Pos2> = local
                .iter()
                .map(|v| page_center + rot(v.x, v.y) + Vec2::new(0.0, 4.0))
                .collect();
            painter.add(egui::Shape::convex_polygon(
                shadow,
                Color32::from_black_alpha(50),
                Stroke::NONE,
            ));
            let mut mesh = egui::Mesh::with_texture(texture.id());
            let uvs = [
                Pos2::new(0.0, 0.0),
                Pos2::new(1.0, 0.0),
                Pos2::new(1.0, 1.0),
                Pos2::new(0.0, 1.0),
            ];
            for (corner, uv) in corners.iter().zip(uvs.iter()) {
                mesh.vertices.push(egui::epaint::Vertex {
                    pos: *corner,
                    uv: *uv,
                    color: Color32::WHITE,
                });
            }
            mesh.add_triangle(0, 1, 2);
            mesh.add_triangle(0, 2, 3);
            painter.add(egui::Shape::mesh(mesh));
            painter.add(egui::Shape::closed_line(
                corners,
                Stroke::new(1.2, p.border),
            ));
            let caption = if pages > 1 {
                format!("{} · 1/{}", t(lang, "rotate.page"), pages)
            } else {
                t(lang, "rotate.page").to_owned()
            };
            painter.text(
                Pos2::new(
                    if rtl {
                        canvas.right() - 12.0
                    } else {
                        canvas.left() + 12.0
                    },
                    canvas.top() + 16.0,
                ),
                if rtl { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER },
                caption,
                FontId::proportional(8.6),
                p.faint,
            );
        } else {
            let (pw, ph) = (54.0, 72.0);
            let half = Vec2::new(pw / 2.0, ph / 2.0);
            let corners: Vec<Pos2> = [
                Vec2::new(-half.x, -half.y),
                Vec2::new(half.x, -half.y),
                Vec2::new(half.x, half.y),
                Vec2::new(-half.x, half.y),
            ]
            .iter()
            .map(|v| page_center + rot(v.x, v.y))
            .collect();
            painter.add(egui::Shape::convex_polygon(
                corners.clone(),
                p.card,
                Stroke::new(1.2, p.border),
            ));
            let poly = |x0: f32, y0: f32, x1: f32, y1: f32| -> Vec<Pos2> {
                [
                    Vec2::new(x0, y0),
                    Vec2::new(x1, y0),
                    Vec2::new(x1, y1),
                    Vec2::new(x0, y1),
                ]
                .iter()
                .map(|v| page_center + rot(v.x, v.y))
                .collect()
            };
            painter.add(egui::Shape::convex_polygon(
                poly(-half.x + 8.0, -half.y + 9.0, half.x - 8.0, -half.y + 21.0),
                Palette::tint(p.accent, 55),
                Stroke::NONE,
            ));
            for (index, y) in [-half.y + 31.0, -half.y + 40.0, -half.y + 49.0].iter().enumerate() {
                let end = if index == 2 { half.x - 22.0 } else { half.x - 8.0 };
                painter.line_segment(
                    [
                        page_center + rot(-half.x + 8.0, *y),
                        page_center + rot(end, *y),
                    ],
                    Stroke::new(2.0, p.border),
                );
            }
        }

        // The dial: track, ticks, progress arc, needle and knob.
        painter.circle_filled(dial_center, dial_r, p.card);
        painter.circle_stroke(dial_center, dial_r, Stroke::new(1.0, p.border));
        for i in 0..12 {
            let a = i as f32 * TAU / 12.0;
            let dir = Vec2::new(a.sin(), -a.cos());
            let major = i % 3 == 0;
            let inner = if major { dial_r - 10.0 } else { dial_r - 6.0 };
            painter.line_segment(
                [
                    dial_center + dir * inner,
                    dial_center + dir * (dial_r - 2.0),
                ],
                Stroke::new(
                    if major { 1.8 } else { 1.0 },
                    if major { p.muted } else { p.faint },
                ),
            );
        }
        let needle_dir = Vec2::new(sin, -cos);
        let mut arc = Vec::new();
        for i in 0..=20 {
            let a = rad * i as f32 / 20.0;
            arc.push(dial_center + Vec2::new(a.sin(), -a.cos()) * (dial_r - 15.0));
        }
        if arc.len() > 1 {
            painter.add(egui::Shape::line(arc, Stroke::new(2.6, p.accent)));
        }
        painter.line_segment(
            [dial_center, dial_center + needle_dir * (dial_r - 17.0)],
            Stroke::new(2.2, p.accent),
        );
        let knob = dial_center + needle_dir * (dial_r - 17.0);
        painter.circle_filled(knob, 6.5, p.accent);
        painter.circle_filled(knob, 2.4, p.on_accent);
        painter.circle_filled(dial_center, 3.2, p.text);

        let dial_rect = Rect::from_center_size(dial_center, Vec2::splat(dial_r * 2.0));
        let resp = ui.interact(dial_rect, ui.id().with("rotate_dial"), Sense::click_and_drag());
        if resp.hovered() || resp.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
        if (resp.dragged() || resp.clicked())
            && let Some(pos) = resp.interact_pointer_pos()
        {
            let dx = pos.x - dial_center.x;
            let dy = pos.y - dial_center.y;
            if dx.hypot(dy) > 6.0 {
                // Clockwise angle from the top, snapped to quarter turns.
                let raw = dx.atan2(-dy).to_degrees();
                let snapped = (raw / 90.0).round() as i32 * 90;
                let mut next = snapped.rem_euclid(360);
                if next == 0 {
                    next = if raw >= 0.0 { 90 } else { 270 };
                }
                let next = next as u16;
                if next != self.rotate_deg && matches!(next, 90 | 180 | 270) {
                    self.rotate_deg = next;
                    self.save_prefs();
                }
            }
        }

        let hint = Rect::from_min_size(
            Pos2::new(canvas.left() + 12.0, canvas.bottom() - 30.0),
            Vec2::new(width - 24.0, 22.0),
        );
        ui.painter().text(
            hint.center(),
            Align2::CENTER_CENTER,
            ui::elide(
                ui.painter(),
                t(lang, "rotate.dial_hint"),
                FontId::proportional(8.6),
                width - 28.0,
            ),
            FontId::proportional(8.6),
            p.faint,
        );

        ui.add_space(8.0);
        let mut chosen = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(5.0, 5.0);
            for degrees in [90u16, 180, 270] {
                let label = format!("{degrees}°");
                if ui::chip(ui, &p, &label, self.rotate_deg == degrees).clicked() {
                    chosen = Some(degrees);
                }
            }
        });
        if let Some(degrees) = chosen {
            self.rotate_deg = degrees;
            self.save_prefs();
        }
        ui.add_space(2.0);
    }

    /// The visual resize and rotate editor: a live, wysiwyg preview of the file
    /// the job will save. The picture on the stage is the decoded source pushed
    /// through the same resize and free-rotation maths as the real output, so
    /// the crop, the expanded canvas, the corner fill and the pixel size in the
    /// pill and output name are exactly what lands on disk. Four corner handles
    /// change the size and a round knob changes the angle; everything the mouse
    /// changes is written into the same settings the numeric fields use.
    fn visual_editor(&mut self, ui: &mut egui::Ui, preview: &Preview, width: f32) {
        let p = self.palette;
        let rtl = self.rtl();
        let lang = self.lang;
        let dark = self.theme == ThemeMode::Dark;
        let stage_h = 288.0;
        let (stage, _) = ui.allocate_exact_size(Vec2::new(width, stage_h), Sense::hover());
        let painter = ui.painter().clone();
        painter.rect_filled(stage, CornerRadius::same(14), p.card_alt);
        painter.rect_stroke(
            stage,
            CornerRadius::same(14),
            Stroke::new(1.0, p.border_soft),
            StrokeKind::Inside,
        );

        // A quiet dotted field behind the picture.
        let mut gx = stage.left() + 18.0;
        while gx < stage.right() - 10.0 {
            let mut gy = stage.top() + 18.0;
            while gy < stage.bottom() - 10.0 {
                painter.circle_filled(Pos2::new(gx, gy), 0.85, Palette::tint(p.faint, 46));
                gy += 20.0;
            }
            gx += 20.0;
        }

        // Corner fill of the format that will be written: JPEG flattens the
        // gaps onto white, lossless picture formats keep them transparent and
        // video frames sit on black.
        let corner = if self.tab == Tab::Video {
            CornerFill::Black
        } else if self.format_image == OutputFormat::Jpeg {
            CornerFill::White
        } else {
            CornerFill::Keep
        };
        self.ensure_output_preview(ui.ctx(), corner);
        let Some((texture, final_w, final_h, frame_w, frame_h, transparent)) =
            self.output_preview.as_ref().map(|rendered| {
                (
                    rendered.texture.clone(),
                    rendered.final_w.max(1),
                    rendered.final_h.max(1),
                    rendered.frame_w.max(1),
                    rendered.frame_h.max(1),
                    rendered.transparent,
                )
            })
        else {
            return;
        };

        let sw = preview.src_w.max(1) as f32;
        let sh = preview.src_h.max(1) as f32;
        let mut resize = self.resize;
        // Sides of the frame before the free rotation (the handles sit on it).
        let out_w = frame_w as f32;
        let out_h = frame_h as f32;
        let mut angle = self.angle;
        let rad = angle.to_radians();
        let (sin, cos) = rad.sin_cos();
        let center = stage.center() + Vec2::new(0.0, 10.0);
        let avail_w = width - 84.0;
        let avail_h = stage_h - 112.0;
        // The texture already holds the turned picture on its expanded canvas,
        // so the stage only has to fit that final canvas in the available box.
        let scale = (avail_w / final_w as f32)
            .min(avail_h / final_h as f32)
            .max(0.00001);
        let out_rect = Rect::from_center_size(
            center,
            Vec2::new(final_w as f32 * scale, final_h as f32 * scale),
        );
        let hw = out_w * scale / 2.0;
        let hh = out_h * scale / 2.0;
        let place = |v: Vec2| -> Pos2 {
            center + Vec2::new(v.x * cos - v.y * sin, v.x * sin + v.y * cos)
        };
        let corners = [
            place(Vec2::new(-hw, -hh)),
            place(Vec2::new(hw, -hh)),
            place(Vec2::new(hw, hh)),
            place(Vec2::new(-hw, hh)),
        ];

        // Soft shadow and checkerboard: the transparent gaps of lossless
        // formats show the checker, just as an image viewer shows the file.
        painter.rect_filled(
            out_rect.expand(2.0).translate(Vec2::new(0.0, 3.0)),
            CornerRadius::same(3),
            Color32::from_black_alpha(if dark { 60 } else { 28 }),
        );
        if transparent {
            let tile = 8.0_f32;
            let light = if dark {
                Color32::from_rgb(76, 84, 92)
            } else {
                Color32::from_rgb(232, 236, 238)
            };
            let shade = if dark {
                Color32::from_rgb(58, 66, 74)
            } else {
                Color32::from_rgb(208, 214, 218)
            };
            let cols = (out_rect.width() / tile).ceil() as usize;
            let rows = (out_rect.height() / tile).ceil() as usize;
            for row in 0..rows {
                for col in 0..cols {
                    let x0 = out_rect.left() + col as f32 * tile;
                    let y0 = out_rect.top() + row as f32 * tile;
                    let cell = Rect::from_min_max(
                        Pos2::new(x0, y0),
                        Pos2::new(
                            (x0 + tile).min(out_rect.right()),
                            (y0 + tile).min(out_rect.bottom()),
                        ),
                    );
                    painter.rect_filled(
                        cell,
                        0.0,
                        if (row + col) % 2 == 0 { light } else { shade },
                    );
                }
            }
        }

        // The saved result itself: resized, cropped and turned on its final canvas.
        painter.image(
            texture.id(),
            out_rect,
            Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );

        // Rule-of-thirds guides across the output picture.
        for step in [1.0 / 3.0, 2.0 / 3.0] {
            let x = out_rect.left() + out_rect.width() * step;
            let y = out_rect.top() + out_rect.height() * step;
            painter.line_segment(
                [
                    Pos2::new(x, out_rect.top()),
                    Pos2::new(x, out_rect.bottom()),
                ],
                Stroke::new(1.0, Color32::from_white_alpha(34)),
            );
            painter.line_segment(
                [
                    Pos2::new(out_rect.left(), y),
                    Pos2::new(out_rect.right(), y),
                ],
                Stroke::new(1.0, Color32::from_white_alpha(34)),
            );
        }

        // Output canvas outline: the saved file is exactly this rectangle.
        painter.rect_stroke(
            out_rect,
            0.0,
            Stroke::new(4.0, Palette::tint(p.accent, if dark { 36 } else { 28 })),
            StrokeKind::Outside,
        );
        painter.rect_stroke(
            out_rect,
            0.0,
            Stroke::new(1.6, p.accent),
            StrokeKind::Outside,
        );
        // While turned, also trace the pre-rotation frame the handles belong to.
        if angle.abs() >= 0.05 {
            painter.add(egui::Shape::closed_line(
                corners.to_vec(),
                Stroke::new(1.0, Palette::tint(p.accent, 150)),
            ));
        }

        // Corner handles: dragging one resizes the output.
        let shift = ui.input(|input| input.modifiers.shift);
        let mut size_changed = false;
        for (index, corner) in corners.iter().enumerate() {
            let hit = Rect::from_center_size(*corner, Vec2::splat(28.0));
            let resp = ui.interact(hit, ui.scope_id().with(("size_handle", index)), Sense::drag());
            let active = resp.hovered() || resp.dragged();
            if resp.hovered() || resp.dragged() {
                let out_vec = *corner - center;
                let cursor = if out_vec.x * out_vec.y > 0.0 {
                    egui::CursorIcon::ResizeNwSe
                } else {
                    egui::CursorIcon::ResizeNeSw
                };
                ui.ctx().set_cursor_icon(cursor);
            }
            let radius = if active { 7.5 } else { 6.0 };
            painter.circle_filled(
                *corner,
                radius + 4.0,
                Palette::tint(p.accent, if active { 60 } else { 28 }),
            );
            painter.circle_filled(*corner, radius, if active { p.accent } else { p.card });
            painter.circle_stroke(*corner, radius, Stroke::new(2.0, p.accent));
            if resp.dragged()
                && let Some(pos) = resp.interact_pointer_pos()
            {
                // Undo the rotation so the pointer reads as plain width and height.
                let dx = pos.x - center.x;
                let dy = pos.y - center.y;
                let lx = dx * cos + dy * sin;
                let ly = -dx * sin + dy * cos;
                let new_out_w = (2.0 * lx.abs() / scale).max(16.0);
                let mut new_out_h = (2.0 * ly.abs() / scale).max(16.0);
                match resize.mode {
                    ResizeMode::Fit | ResizeMode::Percent => {
                        if shift {
                            new_out_h = new_out_w * (out_h / out_w);
                        }
                        let rx = new_out_w / sw;
                        let ry = new_out_h / sh;
                        let ratio = if (rx - 1.0).abs() >= (ry - 1.0).abs() || shift {
                            rx
                        } else {
                            ry
                        };
                        if resize.mode == ResizeMode::Fit {
                            let next_w = (sw * ratio).round().clamp(16.0, 16_384.0) as u32;
                            let next_h = (sh * ratio).round().clamp(16.0, 16_384.0) as u32;
                            if next_w != resize.width || next_h != resize.height {
                                resize.width = next_w;
                                resize.height = next_h;
                                size_changed = true;
                            }
                        } else {
                            let next = (ratio * 100.0).round().clamp(5.0, 200.0) as u32;
                            if next != resize.percent {
                                resize.percent = next;
                                size_changed = true;
                            }
                        }
                    }
                    ResizeMode::Fill | ResizeMode::Stretch => {
                        if shift {
                            new_out_h = new_out_w * (out_h / out_w);
                        }
                        let next_w = new_out_w.round().clamp(16.0, 16_384.0) as u32;
                        let next_h = new_out_h.round().clamp(16.0, 16_384.0) as u32;
                        if next_w != resize.width || next_h != resize.height {
                            resize.width = next_w;
                            resize.height = next_h;
                            size_changed = true;
                        }
                    }
                }
            }
        }

        // Rotation knob above the frame: drag around the centre to turn.
        let knob = place(Vec2::new(0.0, -hh - 26.0));
        let top_mid = place(Vec2::new(0.0, -hh));
        painter.line_segment(
            [top_mid, knob],
            Stroke::new(1.6, Palette::tint(p.accent, 150)),
        );
        painter.circle_filled(top_mid, 2.6, p.accent);
        let knob_resp = ui.interact(
            Rect::from_center_size(knob, Vec2::splat(32.0)),
            ui.scope_id().with("rotate_knob"),
            Sense::drag(),
        );
        let knob_active = knob_resp.hovered() || knob_resp.dragged();
        if knob_active {
            ui.ctx().set_cursor_icon(if knob_resp.dragged() {
                egui::CursorIcon::Grabbing
            } else {
                egui::CursorIcon::Grab
            });
        }
        painter.circle_filled(
            knob,
            17.0,
            if knob_active {
                p.accent
            } else {
                p.card
            },
        );
        painter.circle_stroke(
            knob,
            15.0,
            Stroke::new(
                2.0,
                if knob_active {
                    p.accent
                } else {
                    Palette::tint(p.accent, 170)
                },
            ),
        );
        ui::paint_icon(
            &painter,
            Rect::from_center_size(knob, Vec2::splat(14.0)),
            Icon::Rotate,
            if knob_active { p.on_accent } else { p.accent },
        );
        let mut angle_changed = false;
        if knob_resp.dragged()
            && let Some(pos) = knob_resp.interact_pointer_pos()
        {
            let dx = pos.x - center.x;
            let dy = pos.y - center.y;
            if dx.hypot(dy) > 6.0 {
                let mut next = dx.atan2(-dy).to_degrees();
                next = if shift {
                    (next / 15.0).round() * 15.0
                } else {
                    (next * 2.0).round() / 2.0
                };
                while next > 180.0 {
                    next -= 360.0;
                }
                while next < -180.0 {
                    next += 360.0;
                }
                if (next - angle).abs() > 0.01 {
                    angle = next;
                    angle_changed = true;
                }
            }
        }

        // Read-outs: result size and angle.
        let draw_pill = |text: &str, anchor: Pos2, right: bool, color: Color32| -> Rect {
            let galley = painter.layout_no_wrap(text.to_owned(), theme::semibold(10.0), color);
            let size = Vec2::new(galley.size().x + 16.0, 22.0);
            let rect = if right {
                Rect::from_min_size(Pos2::new(anchor.x - size.x, anchor.y), size)
            } else {
                Rect::from_min_size(anchor, size)
            };
            painter.rect_filled(rect, ui::BUTTON_RADIUS, p.card);
            painter.rect_stroke(
                rect,
                ui::BUTTON_RADIUS,
                Stroke::new(1.0, p.border),
                StrokeKind::Inside,
            );
            painter.galley(rect.center() - galley.size() / 2.0, galley, color);
            rect
        };
        // The pill shows the pixel size of the saved file: after the resize and
        // after the free rotation has grown the canvas.
        let size_text = format!("{final_w} × {final_h}");
        let angle_text = if angle.abs() < 0.05 {
            "0°".to_owned()
        } else {
            format!("{angle:.1}°")
        };
        if rtl {
            draw_pill(&size_text, Pos2::new(stage.right() - 12.0, stage.top() + 12.0), true, p.text);
            draw_pill(&angle_text, Pos2::new(stage.left() + 12.0, stage.top() + 12.0), false, p.accent);
        } else {
            draw_pill(&size_text, Pos2::new(stage.left() + 12.0, stage.top() + 12.0), false, p.text);
            draw_pill(&angle_text, Pos2::new(stage.right() - 12.0, stage.top() + 12.0), true, p.accent);
        }

        // Small caption: the name of the file that will be saved (with the new
        // pixel size in it), or the built-in sample when there is no file yet.
        let out_name = predicted_output_name(
            preview,
            self.tab,
            &resize,
            final_w,
            final_h,
            if self.tab == Tab::Video {
                if self.format_video.is_video() {
                    self.format_video
                } else {
                    OutputFormat::Mp4
                }
            } else if self.format_image.is_image() {
                self.format_image
            } else {
                OutputFormat::Jpeg
            },
        );
        let caption_text = if out_name.is_empty() {
            t(lang, "resize.sample").to_owned()
        } else if preview.sample {
            format!("{} · {out_name}", t(lang, "resize.sample"))
        } else {
            out_name
        };
        let caption_text =
            ui::elide(&painter, &caption_text, FontId::proportional(9.0), width * 0.5);
        painter.text(
            Pos2::new(stage.left() + 14.0, stage.bottom() - 16.0),
            Align2::LEFT_CENTER,
            caption_text,
            FontId::proportional(9.0),
            p.faint,
        );
        if angle.abs() > 0.05 {
            let galley = painter.layout_no_wrap(
                t(lang, "resize.reset").to_owned(),
                theme::semibold(9.5),
                p.muted,
            );
            let size = Vec2::new(galley.size().x + 18.0, 24.0);
            let rect = Rect::from_min_size(
                Pos2::new(stage.right() - 12.0 - size.x, stage.bottom() - 12.0 - size.y),
                size,
            );
            let resp = ui.interact(rect, ui.scope_id().with("angle_reset"), Sense::click());
            let fill = if resp.hovered() { p.card_hover } else { p.card };
            painter.rect_filled(rect, ui::BUTTON_RADIUS, fill);
            painter.rect_stroke(
                rect,
                ui::BUTTON_RADIUS,
                Stroke::new(1.0, p.border),
                StrokeKind::Inside,
            );
            let color = if resp.hovered() { p.text } else { p.muted };
            painter.text(rect.center(), Align2::CENTER_CENTER, t(lang, "resize.reset"), theme::semibold(9.5), color);
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp.clicked() {
                angle = 0.0;
                angle_changed = true;
            }
        }

        if size_changed {
            self.resize = resize;
        }
        if angle_changed {
            self.angle = angle;
        }
        if size_changed || angle_changed {
            ui.ctx().request_repaint();
        }

        let (caption, _) = ui.allocate_exact_size(Vec2::new(width, 26.0), Sense::hover());
        ui.painter().text(
            caption.center(),
            Align2::CENTER_CENTER,
            ui::elide(
                ui.painter(),
                t(lang, "resize.editor_hint"),
                FontId::proportional(9.4),
                width - 8.0,
            ),
            FontId::proportional(9.4),
            p.muted,
        );
    }

    pub fn resize_dialog(&mut self, ctx: &egui::Context) {
        if !self.resize_popup {
            return;
        }
        if !matches!(self.tab, Tab::Images | Tab::Video)
            || self.current_op() != Operation::Resize
        {
            self.resize_popup = false;
            return;
        }
        let p = self.palette;
        let rtl = self.rtl();
        let lang = self.lang;
        let width = 620.0;
        self.ensure_preview(ctx);
        let Some(preview) = self.preview.clone() else {
            self.resize_popup = false;
            return;
        };

        let screen = ctx.content_rect();
        egui::Area::new(egui::Id::unique("ktool_resize_scrim"))
            .order(egui::Order::Middle)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                ui.painter().rect_filled(
                    screen,
                    0.0,
                    Color32::from_black_alpha(if self.theme == ThemeMode::Dark { 150 } else { 96 }),
                );
            });

        let mut apply = false;
        let mut close = false;
        let frame = egui::Frame::new()
            .fill(p.card)
            .stroke(Stroke::new(1.0, p.border))
            .corner_radius(CornerRadius::same(20))
            .inner_margin(egui::Margin::same(20))
            .shadow(egui::epaint::Shadow {
                offset: [0, 14],
                blur: 44,
                spread: 0,
                color: Color32::from_black_alpha(110),
            });
        egui::Window::new("ktool_resize")
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .movable(false)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .order(egui::Order::Foreground)
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width(width);
                let (head, _) = ui.allocate_exact_size(Vec2::new(width, 44.0), Sense::hover());
                let icon_center = Pos2::new(
                    if rtl { head.right() - 16.0 } else { head.left() + 16.0 },
                    head.center().y,
                );
                ui.painter()
                    .circle_filled(icon_center, 16.0, Palette::tint(p.accent, 26));
                ui::paint_icon(
                    ui.painter(),
                    Rect::from_center_size(icon_center, Vec2::splat(15.0)),
                    Icon::Resize,
                    p.accent,
                );
                let text_x = if rtl { icon_center.x - 26.0 } else { icon_center.x + 26.0 };
                let align = if rtl { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER };
                ui.painter().text(
                    Pos2::new(text_x, head.center().y - 9.0),
                    align,
                    t(lang, "resize.popup_title"),
                    theme::bold(16.0),
                    p.text,
                );
                ui.painter().text(
                    Pos2::new(text_x, head.center().y + 10.0),
                    align,
                    ui::elide(
                        ui.painter(),
                        t(lang, "resize.popup_sub"),
                        FontId::proportional(9.2),
                        width - 60.0,
                    ),
                    FontId::proportional(9.2),
                    p.muted,
                );
                let close_center = Pos2::new(
                    if rtl { head.left() + 14.0 } else { head.right() - 14.0 },
                    head.center().y,
                );
                let close_rect = Rect::from_center_size(close_center, Vec2::splat(26.0));
                let close_resp = ui.interact(
                    close_rect,
                    ui.scope_id().with("resize_close"),
                    Sense::click(),
                );
                if close_resp.hovered() {
                    ui.painter().circle_filled(close_center, 12.0, p.card_hover);
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                ui::paint_icon(
                    ui.painter(),
                    Rect::from_center_size(close_center, Vec2::splat(11.0)),
                    Icon::Close,
                    if close_resp.hovered() { p.text } else { p.muted },
                );
                if close_resp.clicked() {
                    close = true;
                }

                ui.add_space(8.0);
                ui::hairline(ui, &p);
                ui.add_space(10.0);
                self.visual_editor(ui, &preview, width);
                ui.add_space(4.0);
                self.resize_section(ui, width);
                if self.tab == Tab::Images {
                    ui.add_space(2.0);
                    self.quality_section(ui, width);
                }
                ui.add_space(12.0);

                let (row, _) =
                    ui.allocate_exact_size(Vec2::new(width, 38.0), Sense::hover());
                let btn_w = (width - 10.0) / 2.0;
                let (apply_rect, cancel_rect) = if rtl {
                    (
                        Rect::from_min_size(row.min, Vec2::new(btn_w, 38.0)),
                        Rect::from_min_size(
                            Pos2::new(row.left() + btn_w + 10.0, row.top()),
                            Vec2::new(btn_w, 38.0),
                        ),
                    )
                } else {
                    (
                        Rect::from_min_size(
                            Pos2::new(row.left() + btn_w + 10.0, row.top()),
                            Vec2::new(btn_w, 38.0),
                        ),
                        Rect::from_min_size(row.min, Vec2::new(btn_w, 38.0)),
                    )
                };
                if popup_button(ui, &p, cancel_rect, t(lang, "resize.close"), false) {
                    close = true;
                }
                if popup_button(ui, &p, apply_rect, t(lang, "resize.apply"), true) {
                    apply = true;
                }
            });

        if apply || close {
            self.resize_popup = false;
            ctx.request_repaint();
        }
    }

    fn tools(&mut self, ui: &mut egui::Ui, body: Rect) {
        let p = self.palette;
        let rtl = self.rtl();
        let lang = self.lang;
        view_header(
            ui,
            body,
            &p,
            rtl,
            t(lang, "tools.title"),
            t(lang, "tools.sub"),
        );

        let items = [
            (
                Tab::Documents,
                Operation::MergePdf,
                Icon::Merge,
                "action.merge_pdf",
                "tool.merge.desc",
                "PDF",
                p.sky,
            ),
            (
                Tab::Documents,
                Operation::SplitPdf,
                Icon::Split,
                "action.split",
                "tool.split.desc",
                "PDF",
                p.sky,
            ),
            (
                Tab::Images,
                Operation::ToPdf,
                Icon::ToPdf,
                "action.topdf",
                "tool.topdf.desc",
                "IMG",
                p.accent,
            ),
            (
                Tab::Video,
                Operation::MergeMedia,
                Icon::Video,
                "tool.video.title",
                "tool.video.desc",
                "VID",
                p.rose,
            ),
            (
                Tab::Audio,
                Operation::MergeMedia,
                Icon::Audio,
                "tool.audio.title",
                "tool.audio.desc",
                "AUD",
                p.mint,
            ),
            (
                Tab::Documents,
                Operation::Zip,
                Icon::Zip,
                "action.zip",
                "tool.zip.desc",
                "ZIP",
                p.amber,
            ),
        ];

        let top = body.top() + 92.0;
        let gap = 14.0;
        let cols = 3;
        let card_w = (body.width() - gap * (cols as f32 - 1.0)) / cols as f32;
        let card_h = ((body.bottom() - top - gap) / 2.0).clamp(150.0, 198.0);
        for (index, (tab, op, icon, title, desc, tag, color)) in items.iter().enumerate() {
            let row = index / cols;
            let col = index % cols;
            let x = if rtl {
                body.right() - card_w * (col + 1) as f32 - gap * col as f32
            } else {
                body.left() + card_w * col as f32 + gap * col as f32
            };
            let y = top + row as f32 * (card_h + gap);
            let rect = Rect::from_min_size(Pos2::new(x, y), Vec2::new(card_w, card_h));
            let resp = ui.interact(rect, ui.id().with(("tool_card", index)), Sense::click());
            let hovered = resp.hovered();
            ui.painter().rect_filled(
                rect,
                CornerRadius::same(18),
                if hovered { p.card_hover } else { p.card },
            );
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(18),
                Stroke::new(1.0, if hovered { p.accent } else { p.border_soft }),
                StrokeKind::Inside,
            );

            let tag_rect = Rect::from_min_size(
                Pos2::new(
                    if rtl { rect.left() + 14.0 } else { rect.right() - 58.0 },
                    rect.top() + 14.0,
                ),
                Vec2::new(44.0, 20.0),
            );
            ui.painter()
                .rect_filled(tag_rect, ui::BUTTON_RADIUS, Palette::tint(*color, 26));
            ui.painter().text(
                tag_rect.center(),
                Align2::CENTER_CENTER,
                *tag,
                theme::semibold(8.0),
                *color,
            );

            let icon_center = Pos2::new(
                if rtl { rect.right() - 46.0 } else { rect.left() + 46.0 },
                rect.top() + 46.0,
            );
            ui.painter()
                .circle_filled(icon_center, 23.0, Palette::tint(*color, 24));
            ui::paint_icon(
                ui.painter(),
                Rect::from_center_size(icon_center, Vec2::splat(22.0)),
                *icon,
                *color,
            );

            let text_x = if rtl { rect.right() - 18.0 } else { rect.left() + 18.0 };
            let align = if rtl { Align2::RIGHT_TOP } else { Align2::LEFT_TOP };
            ui.painter().text(
                Pos2::new(text_x, rect.top() + 84.0),
                align,
                t(lang, title),
                theme::semibold(14.5),
                p.text,
            );
            let desc_w = rect.width() - 36.0;
            paint_wrapped(
                ui.painter(),
                Rect::from_min_size(Pos2::new(text_x, rect.top() + 106.0), Vec2::new(desc_w, 42.0)),
                t(lang, desc),
                FontId::proportional(10.0),
                p.muted,
                1.25,
                rtl,
            );
            let open = Rect::from_min_size(
                Pos2::new(
                    if rtl { rect.right() - 96.0 } else { rect.left() + 18.0 },
                    rect.bottom() - 34.0,
                ),
                Vec2::new(78.0, 22.0),
            );
            ui.painter().text(
                Pos2::new(
                    if rtl { open.right() } else { open.left() },
                    open.center().y,
                ),
                if rtl { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER },
                format!("{}  →", t(lang, "tools.use")),
                theme::semibold(9.5),
                if hovered { p.accent } else { p.faint },
            );

            if hovered {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp.clicked() {
                self.view = View::Studio;
                self.tab = *tab;
                self.choose_op(*op);
            }
        }
    }

    fn activity(&mut self, ui: &mut egui::Ui, body: Rect) {
        let p = self.palette;
        let rtl = self.rtl();
        let lang = self.lang;
        view_header(
            ui,
            body,
            &p,
            rtl,
            t(lang, "activity.title"),
            t(lang, "activity.sub"),
        );

        let top = body.top() + 92.0;
        if self.log.is_empty() {
            let rect = Rect::from_min_size(
                Pos2::new(body.left(), top),
                Vec2::new(body.width(), (body.bottom() - top).min(300.0)),
            );
            ui.painter()
                .rect_filled(rect, CornerRadius::same(18), p.card);
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(18),
                Stroke::new(1.0, p.border_soft),
                StrokeKind::Inside,
            );
            let center = rect.center();
            ui.painter()
                .circle_filled(center - Vec2::new(0.0, 26.0), 28.0, Palette::tint(p.accent, 22));
            ui::paint_icon(
                ui.painter(),
                Rect::from_center_size(center - Vec2::new(0.0, 26.0), Vec2::splat(24.0)),
                Icon::Activity,
                p.accent,
            );
            ui.painter().text(
                center + Vec2::new(0.0, 22.0),
                Align2::CENTER_CENTER,
                t(lang, "activity.empty"),
                theme::semibold(15.0),
                p.text,
            );
            ui.painter().text(
                center + Vec2::new(0.0, 43.0),
                Align2::CENTER_CENTER,
                t(lang, "activity.empty_sub"),
                FontId::proportional(10.5),
                p.muted,
            );
            return;
        }

        let clear_rect = Rect::from_min_size(
            Pos2::new(
                if rtl { body.left() } else { body.right() - 90.0 },
                body.top() + 58.0,
            ),
            Vec2::new(90.0, 24.0),
        );
        let clear = ui.interact(clear_rect, ui.id().with("activity_clear"), Sense::click());
        if clear.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            ui.painter()
                .rect_filled(clear_rect, ui::BUTTON_RADIUS, p.card_hover);
        }
        ui.painter().text(
            clear_rect.center(),
            Align2::CENTER_CENTER,
            t(lang, "activity.clear"),
            FontId::proportional(9.5),
            if clear.hovered() { p.text } else { p.faint },
        );
        if clear.clicked() {
            self.log.clear();
        }

        let mut y = top;
        for entry in self.log.clone() {
            let rect = Rect::from_min_size(
                Pos2::new(body.left(), y),
                Vec2::new(body.width(), 58.0),
            );
            if y + 58.0 > body.bottom() {
                break;
            }
            let resp = ui.interact(rect, ui.id().with(("log", y as i32)), Sense::hover());
            ui.painter().rect_filled(
                rect,
                CornerRadius::same(14),
                if resp.hovered() { p.card_hover } else { p.card },
            );
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(14),
                Stroke::new(1.0, p.border_soft),
                StrokeKind::Inside,
            );
            let icon_center = Pos2::new(
                if rtl { rect.right() - 34.0 } else { rect.left() + 34.0 },
                rect.center().y,
            );
            ui.painter().circle_filled(
                icon_center,
                15.0,
                Palette::tint(if entry.ok { p.mint } else { p.rose }, 24),
            );
            ui::paint_icon(
                ui.painter(),
                Rect::from_center_size(icon_center, Vec2::splat(12.0)),
                if entry.ok { Icon::Check } else { Icon::Close },
                if entry.ok { p.mint } else { p.rose },
            );
            let text_x = if rtl { icon_center.x - 24.0 } else { icon_center.x + 24.0 };
            let align = if rtl { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER };
            ui.painter().text(
                Pos2::new(text_x, rect.center().y - 8.0),
                align,
                ui::elide(
                    ui.painter(),
                    &entry.title,
                    theme::semibold(11.5),
                    rect.width() - 150.0,
                ),
                theme::semibold(11.5),
                p.text,
            );
            ui.painter().text(
                Pos2::new(text_x, rect.center().y + 9.0),
                align,
                ui::elide(
                    ui.painter(),
                    &entry.detail,
                    FontId::proportional(9.2),
                    rect.width() - 150.0,
                ),
                FontId::proportional(9.2),
                p.muted,
            );
            ui.painter().text(
                Pos2::new(
                    if rtl { rect.left() + 16.0 } else { rect.right() - 16.0 },
                    rect.center().y,
                ),
                if rtl { Align2::LEFT_CENTER } else { Align2::RIGHT_CENTER },
                entry.time,
                FontId::proportional(9.0),
                p.faint,
            );
            y += 64.0;
        }
    }

    fn settings(&mut self, ui: &mut egui::Ui, body: Rect) {
        let p = self.palette;
        let rtl = self.rtl();
        let lang = self.lang;
        view_header(
            ui,
            body,
            &p,
            rtl,
            t(lang, "settings.title"),
            t(lang, "settings.sub"),
        );

        let inner = Rect::from_min_max(
            Pos2::new(body.left(), body.top() + 84.0),
            body.max,
        );
        let total_w = inner.width().min(1060.0);
        let gap = 26.0;
        let left_w = (total_w * 0.41).clamp(330.0, 450.0);
        let right_w = (total_w - left_w - gap).max(300.0);
        let (left_rect, right_rect) = if rtl {
            (
                Rect::from_min_size(
                    Pos2::new(inner.right() - left_w, inner.top()),
                    Vec2::new(left_w, inner.height()),
                ),
                Rect::from_min_size(
                    Pos2::new(inner.right() - left_w - gap - right_w, inner.top()),
                    Vec2::new(right_w, inner.height()),
                ),
            )
        } else {
            (
                Rect::from_min_size(inner.min, Vec2::new(left_w, inner.height())),
                Rect::from_min_size(
                    Pos2::new(inner.left() + left_w + gap, inner.top()),
                    Vec2::new(right_w, inner.height()),
                ),
            )
        };

        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(left_rect)
                .layout(egui::Layout::top_down(if rtl { Align::Max } else { Align::Min })),
            |ui| {
                ui.set_width(left_w);
                section_label(ui, &p, rtl, t(lang, "settings.accent"));
                let (accent_note, _) =
                    ui.allocate_exact_size(Vec2::new(left_w, 15.0), Sense::hover());
                ui.painter().text(
                    ui::text_pos(accent_note, rtl, 0.0, accent_note.center().y),
                    if rtl { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER },
                    t(lang, "settings.accent_note"),
                    FontId::proportional(9.0),
                    p.faint,
                );
                ui.add_space(6.0);
                self.accent_row(ui, left_w);
                ui.add_space(18.0);

                section_label(ui, &p, rtl, t(lang, "settings.appearance"));
                ui.add_space(8.0);
                self.theme_tiles(ui, left_w);
                ui.add_space(18.0);

                section_label(ui, &p, rtl, t(lang, "settings.language"));
                ui.add_space(8.0);
                let names = [Lang::En.name(), Lang::Fr.name(), Lang::Ar.name()];
                let selected = match self.lang {
                    Lang::En => 0,
                    Lang::Fr => 1,
                    Lang::Ar => 2,
                };
                let lang_w = left_w.min(420.0);
                let (lang_bg, _) =
                    ui.allocate_exact_size(Vec2::new(left_w, 34.0), Sense::hover());
                let target = Rect::from_min_size(
                    Pos2::new(
                        if rtl {
                            lang_bg.right() - lang_w
                        } else {
                            lang_bg.left()
                        },
                        lang_bg.top(),
                    ),
                    Vec2::new(lang_w, 34.0),
                );
                ui.scope_builder(egui::UiBuilder::new().max_rect(target), |ui| {
                    if let Some(index) =
                        ui::segmented(ui, &p, rtl, "settings_lang", &names, selected)
                    {
                        self.set_language(Lang::all()[index]);
                    }
                });
            },
        );

        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(right_rect)
                .layout(egui::Layout::top_down(if rtl { Align::Max } else { Align::Min })),
            |ui| {
                ui.set_width(right_w);
                section_label(ui, &p, rtl, t(lang, "settings.output"));
                ui.add_space(8.0);
                self.settings_output(ui, right_w);
                ui.add_space(18.0);

                section_label(ui, &p, rtl, t(lang, "settings.engine"));
                ui.add_space(8.0);
                self.settings_engine(ui, right_w);
                ui.add_space(18.0);

                section_label(ui, &p, rtl, t(lang, "settings.about"));
                ui.add_space(8.0);
                self.settings_about(ui, right_w);
            },
        );
    }

    fn accent_row(&mut self, ui: &mut egui::Ui, width: f32) {
        let p = self.palette;
        let rtl = self.rtl();
        let lang = self.lang;
        let accents = Accent::all();
        let gap = 10.0;
        let cell_w = ((width - gap * 4.0) / 5.0).min(124.0);
        let (row, _) = ui.allocate_exact_size(Vec2::new(width, 74.0), Sense::hover());
        let mut chosen = None;

        for (index, accent) in accents.iter().enumerate() {
            let x = if rtl {
                row.right() - cell_w * (index + 1) as f32 - gap * index as f32
            } else {
                row.left() + cell_w * index as f32 + gap * index as f32
            };
            let cell = Rect::from_min_size(Pos2::new(x, row.top()), Vec2::new(cell_w, 74.0));
            let resp = ui.interact(cell, ui.id().with(("accent", index)), Sense::click());
            let selected = self.accent == *accent;
            let ap = Palette::make(self.theme, *accent);
            let center = Pos2::new(cell.center().x, cell.top() + 22.0);
            ui.painter()
                .circle_filled(center, 20.0, Palette::tint(ap.accent, 22));
            ui.painter().circle_filled(center, 14.0, ap.accent);
            if selected {
                ui.painter()
                    .circle_stroke(center, 19.0, Stroke::new(2.0, p.text));
                ui::paint_icon(
                    ui.painter(),
                    Rect::from_center_size(center, Vec2::splat(11.0)),
                    Icon::Check,
                    ap.on_accent,
                );
            } else if resp.hovered() {
                ui.painter()
                    .circle_stroke(center, 18.0, Stroke::new(1.2, p.muted));
            }
            ui.painter().text(
                Pos2::new(cell.center().x, cell.top() + 50.0),
                Align2::CENTER_CENTER,
                t(lang, accent.key()),
                if selected {
                    theme::semibold(9.8)
                } else {
                    FontId::proportional(9.8)
                },
                if selected { p.text } else { p.muted },
            );
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp.clicked() {
                chosen = Some(*accent);
            }
        }
        if let Some(accent) = chosen {
            self.set_accent(accent, ui.ctx());
        }
    }

    fn theme_tiles(&mut self, ui: &mut egui::Ui, width: f32) {
        let p = self.palette;
        let rtl = self.rtl();
        let lang = self.lang;
        let gap = 12.0;
        let tile_w = ((width - gap) / 2.0).min(280.0);
        let (row, _) = ui.allocate_exact_size(Vec2::new(width, 96.0), Sense::hover());
        let mut chosen = None;

        for (index, mode) in [ThemeMode::Dark, ThemeMode::Light].iter().enumerate() {
            let x = if rtl {
                row.right() - tile_w * (index + 1) as f32 - gap * index as f32
            } else {
                row.left() + tile_w * index as f32 + gap * index as f32
            };
            let tile = Rect::from_min_size(Pos2::new(x, row.top()), Vec2::new(tile_w, 96.0));
            let resp = ui.interact(tile, ui.id().with(("theme_tile2", index)), Sense::click());
            let selected = self.theme == *mode;
            let mp = Palette::make(*mode, self.accent);
            ui.painter().rect_filled(tile, CornerRadius::same(14), mp.bg);
            ui.painter().rect_stroke(
                tile,
                CornerRadius::same(14),
                Stroke::new(
                    if selected { 1.8 } else { 1.0 },
                    if selected { p.accent } else { p.border },
                ),
                StrokeKind::Inside,
            );
            let stage = tile.shrink2(Vec2::new(12.0, 12.0));
            ui.painter()
                .rect_filled(stage, CornerRadius::same(8), mp.card);
            let center = Pos2::new(stage.center().x, stage.center().y);
            ui::paint_orb(ui.painter(), center, 14.0, &mp, false);
            ui::dashed_circle(
                ui.painter(),
                center,
                26.0,
                Palette::tint(mp.text, 40),
                2.0,
                4.0,
                1.0,
            );
            for i in 0..4 {
                let a = -PI / 2.0 + TAU * i as f32 / 4.0;
                let d = Vec2::new(a.cos(), a.sin());
                ui.painter().circle_filled(
                    center + d * 26.0,
                    3.2,
                    if i == 0 { mp.accent } else { mp.card_alt },
                );
            }
            let label = if *mode == ThemeMode::Dark {
                t(lang, "settings.dark")
            } else {
                t(lang, "settings.light")
            };
            ui.painter().text(
                Pos2::new(
                    if rtl { tile.right() - 12.0 } else { tile.left() + 12.0 },
                    tile.bottom() - 12.0,
                ),
                if rtl { Align2::RIGHT_BOTTOM } else { Align2::LEFT_BOTTOM },
                label,
                if selected {
                    theme::semibold(10.0)
                } else {
                    FontId::proportional(10.0)
                },
                if selected { mp.text } else { mp.muted },
            );
            if selected {
                let check = Pos2::new(tile.right() - 16.0, tile.top() + 16.0);
                ui.painter().circle_filled(check, 8.0, p.accent);
                ui::paint_icon(
                    ui.painter(),
                    Rect::from_center_size(check, Vec2::splat(8.0)),
                    Icon::Check,
                    p.on_accent,
                );
            }
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp.clicked() {
                chosen = Some(*mode);
            }
        }
        if let Some(mode) = chosen {
            self.set_theme(mode, ui.ctx());
        }
    }

    fn settings_output(&mut self, ui: &mut egui::Ui, width: f32) {
        let p = self.palette;
        let rtl = self.rtl();
        let lang = self.lang;
        egui::Frame::new()
            .fill(p.card)
            .stroke(Stroke::new(1.0, p.border_soft))
            .corner_radius(CornerRadius::same(14))
            .inner_margin(egui::Margin::same(13))
            .show(ui, |ui| {
                ui.set_width(width - 26.0);
                let (rect, resp) = ui.allocate_exact_size(
                    Vec2::new(ui.available_width(), 38.0),
                    Sense::click(),
                );
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    ui.painter()
                        .rect_filled(rect, ui::BUTTON_RADIUS, p.card_alt);
                }
                let folder = Pos2::new(
                    if rtl { rect.right() - 10.0 } else { rect.left() + 10.0 },
                    rect.center().y,
                );
                ui::paint_icon(
                    ui.painter(),
                    Rect::from_center_size(folder, Vec2::splat(12.0)),
                    Icon::Folder,
                    p.muted,
                );
                let text_x = if rtl { folder.x - 9.0 } else { folder.x + 9.0 };
                let align = if rtl { Align2::RIGHT_TOP } else { Align2::LEFT_TOP };
                ui.painter().text(
                    Pos2::new(text_x, rect.top() + 1.0),
                    align,
                    t(lang, "settings.output"),
                    FontId::proportional(8.5),
                    p.faint,
                );
                ui.painter().text(
                    Pos2::new(text_x, rect.top() + 17.0),
                    align,
                    ui::elide(
                        ui.painter(),
                        &self.pretty_output(),
                        FontId::proportional(10.0),
                        (rect.width() - 70.0).max(60.0),
                    ),
                    FontId::proportional(10.0),
                    p.text,
                );
                ui.painter().text(
                    Pos2::new(
                        if rtl { rect.left() + 2.0 } else { rect.right() - 2.0 },
                        rect.center().y,
                    ),
                    if rtl { Align2::LEFT_CENTER } else { Align2::RIGHT_CENTER },
                    t(lang, "settings.change"),
                    theme::semibold(9.5),
                    p.accent,
                );
                if resp.clicked() {
                    self.pick_output(ui.ctx());
                }
            });
    }

    fn settings_engine(&mut self, ui: &mut egui::Ui, width: f32) {
        let p = self.palette;
        let rtl = self.rtl();
        let lang = self.lang;
        egui::Frame::new()
            .fill(p.card)
            .stroke(Stroke::new(1.0, p.border_soft))
            .corner_radius(CornerRadius::same(14))
            .inner_margin(egui::Margin::same(13))
            .show(ui, |ui| {
                ui.set_width(width - 26.0);
                let (row, _) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 22.0), Sense::hover());
                let color = if self.media_ready { p.mint } else { p.amber };
                let dot = Pos2::new(
                    if rtl { row.right() - 4.0 } else { row.left() + 4.0 },
                    row.center().y,
                );
                ui::status_dot(ui.painter(), dot, color);
                ui.painter().text(
                    Pos2::new(if rtl { dot.x - 10.0 } else { dot.x + 10.0 }, row.center().y),
                    if rtl { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER },
                    if self.media_ready {
                        t(lang, "action.engine_ready")
                    } else {
                        t(lang, "action.engine_auto")
                    },
                    theme::semibold(10.0),
                    p.text,
                );
                ui.add_space(4.0);
                let width_avail = (width - 26.0).min(ui.available_width());
                ui::wrapped_text(
                    ui,
                    rtl,
                    t(lang, "settings.engine_note"),
                    FontId::proportional(9.5),
                    p.muted,
                    width_avail,
                    1.25,
                );
            });
    }

    fn settings_about(&mut self, ui: &mut egui::Ui, width: f32) {
        let p = self.palette;
        let rtl = self.rtl();
        let lang = self.lang;
        egui::Frame::new()
            .fill(p.card)
            .stroke(Stroke::new(1.0, p.border_soft))
            .corner_radius(CornerRadius::same(14))
            .inner_margin(egui::Margin::same(14))
            .show(ui, |ui| {
                ui.set_width(width - 28.0);
                let (head, _) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 36.0), Sense::hover());
                let mark_center = Pos2::new(
                    if rtl { head.right() - 17.0 } else { head.left() + 17.0 },
                    head.center().y,
                );
                ui::paint_logo(
                    ui.painter(),
                    Rect::from_center_size(mark_center, Vec2::splat(34.0)),
                    p.accent,
                    p.mint,
                );
                let text_x = if rtl { mark_center.x - 25.0 } else { mark_center.x + 25.0 };
                let align = if rtl { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER };
                ui.painter().text(
                    Pos2::new(text_x, head.center().y - 6.0),
                    align,
                    "Ktool",
                    theme::semibold(14.0),
                    p.text,
                );
                ui.painter().text(
                    Pos2::new(text_x, head.center().y + 9.0),
                    align,
                    "1.1.0 · Rust",
                    FontId::proportional(8.5),
                    p.faint,
                );
                ui.add_space(7.0);
                let width_avail = (width - 28.0).min(ui.available_width());
                ui::wrapped_text(
                    ui,
                    rtl,
                    t(lang, "settings.about_text"),
                    FontId::proportional(10.0),
                    p.muted,
                    width_avail,
                    1.25,
                );
            });
    }
}

fn view_header(
    ui: &mut egui::Ui,
    body: Rect,
    p: &Palette,
    rtl: bool,
    title: &str,
    sub: &str,
) {
    let pad = 4.0;
    ui.painter().text(
        Pos2::new(
            if rtl { body.right() - pad } else { body.left() + pad },
            body.top() + 14.0,
        ),
        if rtl { Align2::RIGHT_TOP } else { Align2::LEFT_TOP },
        title,
        theme::bold(28.0),
        p.text,
    );
    ui.painter().text(
        Pos2::new(
            if rtl { body.right() - pad } else { body.left() + pad },
            body.top() + 54.0,
        ),
        if rtl { Align2::RIGHT_TOP } else { Align2::LEFT_TOP },
        sub,
        FontId::proportional(11.0),
        p.muted,
    );
}

fn section_label(ui: &mut egui::Ui, p: &Palette, rtl: bool, text: &str) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 18.0), Sense::hover());
    ui.painter().text(
        ui::text_pos(rect, rtl, 0.0, rect.center().y),
        if rtl { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER },
        text,
        theme::semibold(12.0),
        p.text,
    );
}

/// File name the resize job will write for the previewed source, following the
/// same rules as the image and media jobs (including the final size after the
/// free rotation for pictures), so the editor caption matches the saved file.
fn predicted_output_name(
    preview: &Preview,
    tab: Tab,
    resize: &ResizeSettings,
    final_w: u32,
    final_h: u32,
    format: OutputFormat,
) -> String {
    if preview.sample || preview.name.is_empty() {
        return String::new();
    }
    let ext = format.ext();
    let stem = std::path::Path::new(&preview.name)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .filter(|stem| !stem.is_empty())
        .unwrap_or("image");
    match tab {
        Tab::Video => match resize.mode {
            ResizeMode::Percent => {
                format!("{stem}_resized_{}pct.{ext}", resize.percent.clamp(1, 400))
            }
            _ => format!(
                "{stem}_{}x{}.{ext}",
                resize.width.clamp(1, 16_384),
                resize.height.clamp(1, 16_384)
            ),
        },
        _ => format!("{stem}_{final_w}x{final_h}.{ext}"),
    }
}

fn popup_button(ui: &mut egui::Ui, p: &Palette, rect: Rect, label: &str, primary: bool) -> bool {
    let resp = ui.interact(rect, ui.scope_id().with(("popup_btn", label)), Sense::click());
    let fill = if primary {
        if resp.hovered() { p.accent_hover } else { p.accent }
    } else if resp.hovered() {
        p.card_hover
    } else {
        p.card_alt
    };
    ui.painter().rect_filled(rect, ui::BUTTON_RADIUS, fill);
    if !primary {
        ui.painter().rect_stroke(
            rect,
            ui::BUTTON_RADIUS,
            Stroke::new(
                1.0,
                if resp.hovered() { p.border } else { p.border_soft },
            ),
            StrokeKind::Inside,
        );
    }
    let fg = if primary { p.on_accent } else { p.text };
    let font = theme::semibold(13.0);
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font, fg);
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, fg);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

fn paint_wrapped(
    painter: &egui::Painter,
    rect: Rect,
    text: &str,
    font: FontId,
    color: Color32,
    line_height: f32,
    rtl: bool,
) -> f32 {
    let mut job = egui::text::LayoutJob::default();
    job.halign = if rtl { Align::Max } else { Align::Min };
    job.wrap.max_width = rect.width();
    job.append(
        text,
        0.0,
        egui::text::TextFormat {
            font_id: font,
            color,
            line_height: Some(line_height * 16.0),
            ..Default::default()
        },
    );
    let galley = painter.layout_job(job);
    let height = galley.size().y;
    let pos = if rtl {
        Pos2::new(rect.right(), rect.top())
    } else {
        rect.left_top()
    };
    painter.galley(pos, galley, color);
    height
}
