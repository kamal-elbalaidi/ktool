#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod i18n;
mod model;
mod ops;
mod theme;
mod ui;

use eframe::egui;
use i18n::Lang;
use model::{Operation, OutputFormat, ResizeMode, Tab, View};
use std::path::PathBuf;
use std::sync::Arc;
use theme::{Accent, ThemeMode};

#[derive(Default, Clone)]
pub struct Launch {
    pub shot: Option<PathBuf>,
    pub lang: Option<Lang>,
    pub theme: Option<ThemeMode>,
    pub accent: Option<Accent>,
    pub view: Option<View>,
    pub tab: Option<Tab>,
    pub op: Option<Operation>,
    pub resize_mode: Option<ResizeMode>,
    pub angle: Option<f32>,
    /// Output picture format override (used to check the preview of JPEG versus
    /// transparent formats in screenshot runs).
    pub format: Option<OutputFormat>,
    /// Files handed to Ktool on the command line, for example when the person
    /// drops files onto the Ktool icon. They land straight in the tray.
    pub files: Vec<PathBuf>,
    pub empty: bool,
    /// Text / UI scale override, used when checking larger font sizes.
    pub font_scale: Option<f32>,
    /// Window size override for screenshot runs, in logical points.
    pub size: Option<[f32; 2]>,
}

fn main() -> eframe::Result {
    let launch = parse_args();
    let screenshot = launch.shot.is_some();

    // Ktool's window is freely resizable; the size chosen on the previous run
    // is restored from settings.json (clamped to the minimum supported size).
    let start_size = if screenshot {
        launch.size.unwrap_or(model::DEFAULT_WINDOW)
    } else {
        app::initial_window_size()
    };
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size(start_size)
        .with_min_inner_size(model::MIN_WINDOW)
        .with_resizable(true)
        .with_maximize_button(true)
        .with_title("Ktool")
        .with_icon(app_icon());

    if screenshot {
        viewport = viewport.with_active(false);
        #[cfg(target_os = "windows")]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }

    // Ktool keeps its settings (including the text size and window size) in
    // settings.json. egui's own memory is not persisted, and the session file
    // is cleared on every launch so a stale zoom factor cannot leak between
    // versions.
    let session_path = dirs::config_dir().map(|dir| {
        let dir = dir.join("Ktool");
        let _ = std::fs::create_dir_all(&dir);
        let session = dir.join("session.ron");
        let _ = std::fs::remove_file(&session);
        // Drop the UI cache written by earlier versions as well.
        let _ = std::fs::remove_file(dir.join("layout.ron"));
        session
    });

    let native_options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Glow,
        centered: true,
        persist_window: false,
        persistence_path: session_path,
        ..Default::default()
    };

    eframe::run_native(
        "Ktool",
        native_options,
        Box::new(move |cc| {
            install_fonts(&cc.egui_ctx);
            let mode = launch.theme.unwrap_or(ThemeMode::Light);
            let accent = launch.accent.unwrap_or(Accent::Ultramarine);
            theme::apply(&cc.egui_ctx, mode, accent);
            Ok(Box::new(app::KtoolApp::new(cc, launch)))
        }),
    )
}

fn parse_args() -> Launch {
    parse_args_from(std::env::args().skip(1))
}

fn parse_args_from<I>(mut args: I) -> Launch
where
    I: Iterator<Item = String>,
{
    let mut launch = Launch::default();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--screenshot" => {
                if let Some(path) = args.next() {
                    launch.shot = Some(PathBuf::from(path));
                }
            }
            "--lang" => {
                launch.lang = match args.next().as_deref() {
                    Some("fr") => Some(Lang::Fr),
                    Some("ar") => Some(Lang::Ar),
                    _ => Some(Lang::En),
                };
            }
            "--theme" => {
                launch.theme = match args.next().as_deref() {
                    Some("light") => Some(ThemeMode::Light),
                    _ => Some(ThemeMode::Dark),
                };
            }
            "--accent" => {
                launch.accent = match args.next().as_deref() {
                    Some("ultramarine") | Some("blue") => Some(Accent::Ultramarine),
                    Some("green") => Some(Accent::Green),
                    Some("magenta") | Some("pink") => Some(Accent::Magenta),
                    Some("yellow") | Some("gold") => Some(Accent::Yellow),
                    _ => Some(Accent::TealInk),
                };
            }
            "--view" => {
                launch.view = match args.next().as_deref() {
                    Some("print") => Some(View::Print),
                    Some("tools") => Some(View::Tools),
                    Some("activity") => Some(View::Activity),
                    Some("notifications") => Some(View::Notifications),
                    Some("settings") => Some(View::Settings),
                    _ => Some(View::Studio),
                };
            }
            "--tab" => {
                launch.tab = match args.next().as_deref() {
                    Some("video") => Some(Tab::Video),
                    Some("audio") => Some(Tab::Audio),
                    Some("docs") | Some("documents") => Some(Tab::Documents),
                    _ => Some(Tab::Images),
                };
            }
            "--empty" => launch.empty = true,
            "--resize-mode" => {
                launch.resize_mode = match args.next().as_deref() {
                    Some("fill") => Some(ResizeMode::Fill),
                    Some("stretch") => Some(ResizeMode::Stretch),
                    Some("percent") => Some(ResizeMode::Percent),
                    _ => Some(ResizeMode::Fit),
                };
            }
            "--op" => {
                launch.op = match args.next().as_deref() {
                    Some("compress") => Some(Operation::Compress),
                    Some("resize") => Some(Operation::Resize),
                    Some("topdf") | Some("pdf") => Some(Operation::ToPdf),
                    Some("merge") => Some(Operation::MergeMedia),
                    Some("extract") | Some("audio") => Some(Operation::ExtractAudio),
                    Some("mergepdf") => Some(Operation::MergePdf),
                    Some("split") => Some(Operation::SplitPdf),
                    Some("text") => Some(Operation::ExtractText),
                    Some("zip") => Some(Operation::Zip),
                    Some("pdfimages") | Some("pdf-to-images") => Some(Operation::PdfToImages),
                    Some("rotate") | Some("rotatepdf") => Some(Operation::RotatePdf),
                    Some("strip") | Some("metadata") | Some("clean") => {
                        Some(Operation::StripMetadata)
                    }
                    _ => Some(Operation::Convert),
                };
            }
            "--angle" => {
                if let Some(value) = args.next() {
                    launch.angle = value.parse::<f32>().ok();
                }
            }
            "--font-scale" => {
                if let Some(value) = args.next() {
                    launch.font_scale = value.parse::<f32>().ok();
                }
            }
            "--size" => {
                if let Some(value) = args.next() {
                    let lower = value.to_lowercase();
                    let mut parts = lower.split(['x', '×']);
                    let w = parts.next().and_then(|v| v.parse::<f32>().ok());
                    let h = parts.next().and_then(|v| v.parse::<f32>().ok());
                    if let (Some(w), Some(h)) = (w, h) {
                        launch.size = Some([
                            w.clamp(model::MIN_WINDOW[0], 7680.0),
                            h.clamp(model::MIN_WINDOW[1], 7680.0),
                        ]);
                    }
                }
            }
            "--format" | "--out-format" => {
                launch.format = match args.next().as_deref() {
                    Some("png") => Some(OutputFormat::Png),
                    Some("webp") => Some(OutputFormat::Webp),
                    Some("bmp") => Some(OutputFormat::Bmp),
                    Some("tiff") => Some(OutputFormat::Tiff),
                    Some("gif") => Some(OutputFormat::Gif),
                    Some("jpg") | Some("jpeg") => Some(OutputFormat::Jpeg),
                    _ => None,
                };
            }
            other if !other.starts_with("--") => {
                let path = PathBuf::from(other);
                if path.is_file() {
                    launch.files.push(path);
                }
            }
            _ => {}
        }
    }
    launch
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dropped_files_and_flags_are_parsed() {
        let dir = std::env::temp_dir().join(format!("ktool-args-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let clip = dir.join("holiday.mp4");
        std::fs::write(&clip, b"not really a clip").unwrap();
        let missing = dir.join("missing.png");
        let args = vec![
            "--lang".to_owned(),
            "ar".to_owned(),
            clip.to_string_lossy().into_owned(),
            "--theme".to_owned(),
            "light".to_owned(),
            missing.to_string_lossy().into_owned(),
        ];
        let launch = parse_args_from(args.into_iter());
        assert_eq!(launch.lang, Some(Lang::Ar));
        assert_eq!(launch.theme, Some(ThemeMode::Light));
        assert_eq!(launch.files, vec![clip]);
        assert!(launch.shot.is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

fn install_fonts(ctx: &egui::Context) {
    use egui::epaint::text::VariationCoords;
    use egui::{FontData, FontDefinitions, FontFamily, FontTweak};

    let inter: &'static [u8] = include_bytes!("../assets/Inter.ttf");
    let arabic: &'static [u8] = include_bytes!("../assets/Cairo.ttf");

    let face = |bytes: &'static [u8], weight: f32| {
        Arc::new(FontData {
            tweak: FontTweak {
                coords: VariationCoords::new([(b"wght", weight)]),
                ..Default::default()
            },
            ..FontData::from_static(bytes)
        })
    };

    let mut fonts = FontDefinitions::default();
    fonts
        .font_data
        .insert("inter-regular".to_owned(), face(inter, 430.0));
    fonts
        .font_data
        .insert("inter-semibold".to_owned(), face(inter, 600.0));
    fonts
        .font_data
        .insert("inter-bold".to_owned(), face(inter, 720.0));
    fonts
        .font_data
        .insert("arabic-regular".to_owned(), face(arabic, 430.0));
    fonts
        .font_data
        .insert("arabic-semibold".to_owned(), face(arabic, 620.0));
    fonts
        .font_data
        .insert("arabic-bold".to_owned(), face(arabic, 720.0));

    let proportional = fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default();
    proportional.insert(0, "inter-regular".to_owned());
    proportional.push("arabic-regular".to_owned());

    fonts.families.insert(
        FontFamily::Name("semibold".into()),
        vec!["inter-semibold".to_owned(), "arabic-semibold".to_owned()],
    );
    fonts.families.insert(
        FontFamily::Name("bold".into()),
        vec!["inter-bold".to_owned(), "arabic-bold".to_owned()],
    );
    fonts.families.insert(
        FontFamily::Name("regular".into()),
        vec!["inter-regular".to_owned(), "arabic-regular".to_owned()],
    );

    ctx.set_fonts(fonts);
}

/// The window / taskbar icon, taken from the project's multi-size `.ico`.
fn app_icon() -> Arc<egui::IconData> {
    let bytes: &'static [u8] = include_bytes!("../assets/ktool-icon.ico");
    match image::load_from_memory(bytes) {
        Ok(image) => {
            let rgba = image.to_rgba8();
            let (width, height) = rgba.dimensions();
            Arc::new(egui::IconData {
                rgba: rgba.into_raw(),
                width,
                height,
            })
        }
        Err(_) => Arc::new(egui::IconData::default()),
    }
}
