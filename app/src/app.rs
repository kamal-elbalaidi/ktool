//! Application state, job plumbing and the eframe entry point.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::Duration;

use eframe::egui;

use crate::i18n::{self, Lang};
use crate::model::{
    demo_files, snap_font_scale, FileItem, FileKind, JobSettings, LogEntry, Operation,
    OutputFormat, Prefs, ResizeSettings, Tab, TextFormat, View, DEFAULT_WINDOW, MIN_WINDOW,
};
use crate::ops::print::{self, PrintKind};
use crate::ops::{self, JobOutcome};
use crate::theme::{self, Accent, Palette, ThemeMode};
use crate::Launch;

pub enum JobMsg {
    Progress { done: usize, total: usize, name: String },
    Finished { outcome: JobOutcome, op: Operation },
}

/// One file waiting in the print queue.
#[derive(Clone)]
pub struct PrintItem {
    pub path: PathBuf,
    pub name: String,
    pub kind: PrintKind,
}

impl PrintItem {
    pub fn new(path: PathBuf) -> Option<Self> {
        let kind = print::print_kind(&path)?;
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .map(|name| name.to_owned())
            .unwrap_or_else(|| path.to_string_lossy().to_string());
        Some(Self { path, name, kind })
    }
}

pub enum PrintMsg {
    Progress { done: usize, total: usize, name: String },
    Finished {
        ok: usize,
        failed: Vec<(String, String)>,
        printer: Option<String>,
    },
}

/// One entry in the Notifications view. Every toast raised by Ktool is also
/// kept here so nothing disappears before it has been read.
#[derive(Clone)]
pub struct Notice {
    pub message: String,
    pub time: String,
    pub ok: bool,
    pub read: bool,
}

pub struct ShotState {
    pub path: PathBuf,
    pub frames: u32,
    pub requested: bool,
    pub saved: Arc<AtomicBool>,
}

/// The source picture shown inside the visual resize and rotate editor. It
/// follows the first file of the batch, or a built-in sample when there is
/// none yet. The decoded pixels stay in memory so the editor can run the
/// real resize and rotation on them and show the exact saved result.
#[derive(Clone)]
pub struct Preview {
    /// First file of the batch that produced this texture (None for the sample).
    pub key: Option<PathBuf>,
    pub texture: egui::TextureHandle,
    pub src_w: u32,
    pub src_h: u32,
    pub name: String,
    /// True when the built-in illustration stands in for a missing picture.
    pub sample: bool,
    /// Decoded source at preview resolution (never larger than 960 px).
    pub source: Arc<image::DynamicImage>,
}

/// How the empty corners left by free rotation are filled in the saved file:
/// lossless picture formats keep them transparent, JPEG lays them on white and
/// video frames are drawn on black.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CornerFill {
    Keep,
    White,
    Black,
}

/// Everything that changes the pixels of the resize result. When this key is
/// unchanged the rendered preview texture is reused.
#[derive(Clone, PartialEq)]
pub struct OutputKey {
    pub source: Option<PathBuf>,
    pub sample: bool,
    pub mode: crate::model::ResizeMode,
    pub width: u32,
    pub height: u32,
    pub percent: u32,
    /// Angle in tenths of a degree, so tiny float noise does not re-render.
    pub angle_tenths: i32,
    pub corner: CornerFill,
}

/// The live picture of what the resize/rotate job will save: the source run
/// through the same resize and free-rotation maths as the real output.
pub struct OutputPreview {
    pub key: OutputKey,
    pub texture: egui::TextureHandle,
    /// Pixel size of the saved file after resize and rotation.
    pub final_w: u32,
    pub final_h: u32,
    /// Size of the frame before the free rotation (the handles sit on it).
    pub frame_w: u32,
    pub frame_h: u32,
    /// True when the saved format keeps transparency (so gaps are checkered).
    pub transparent: bool,
}

/// First page of the chosen PDF, used by the rotate dial preview.
pub struct PdfPreview {
    pub key: Option<PathBuf>,
    pub texture: Option<egui::TextureHandle>,
    pub tex_w: f32,
    pub tex_h: f32,
    pub pages: usize,
    pub sample: bool,
}

pub struct KtoolApp {
    pub lang: Lang,
    pub theme: ThemeMode,
    pub accent: Accent,
    pub palette: Palette,
    pub view: View,
    pub files: Vec<FileItem>,
    pub tab: Tab,
    pub image_op: Operation,
    pub video_op: Operation,
    pub audio_op: Operation,
    pub doc_op: Operation,
    pub format_image: OutputFormat,
    pub format_video: OutputFormat,
    pub format_audio: OutputFormat,
    pub format_pdf_image: OutputFormat,
    pub text_format: TextFormat,
    pub resize: ResizeSettings,
    pub rotate_deg: u16,
    /// Free clockwise rotation in degrees for the visual resize editor.
    pub angle: f32,
    pub resize_popup: bool,
    pub preview: Option<Preview>,
    pub output_preview: Option<OutputPreview>,
    pub pdf_preview: Option<PdfPreview>,
    pub quality: u8,
    pub strip_metadata: bool,
    pub output_dir: PathBuf,
    pub media_ready: bool,
    pub running: bool,
    pub progress: Option<(usize, usize, String)>,
    pub log: Vec<LogEntry>,
    pub toast: Option<(String, f64, bool)>,
    /// Text / UI scale chosen in Settings, applied as egui's zoom factor.
    pub font_scale: f32,
    /// Last inner window size in native logical points, saved to settings.
    window_size: [u32; 2],
    pub print_queue: Vec<PrintItem>,
    pub printing: bool,
    pub print_progress: Option<(usize, usize, String)>,
    print_rx: Option<Receiver<PrintMsg>>,
    /// Notifications shown in the bell panel, newest first.
    pub notifications: Vec<Notice>,
    /// Printer picked in the Print view; `None` means the system default.
    pub printer_choice: Option<String>,
    pub printers: Vec<print::Printer>,
    pub printers_loading: bool,
    pub printer_error: Option<String>,
    pub printer_menu_open: bool,
    printers_rx: Option<Receiver<Result<Vec<print::Printer>, String>>>,
    /// The project's icon, drawn beside the wordmark in the top bar.
    pub logo: Option<egui::TextureHandle>,
    rx: Option<Receiver<JobMsg>>,
    pub shot: Option<ShotState>,
}

impl KtoolApp {
    pub fn new(cc: &eframe::CreationContext<'_>, launch: Launch) -> Self {
        let screenshot = launch.shot.is_some();
        let prefs = if screenshot {
            Prefs::default()
        } else {
            load_prefs()
        };
        let lang = launch.lang.unwrap_or(prefs.lang);
        let theme = launch.theme.unwrap_or(prefs.theme);
        let accent = launch.accent.unwrap_or(prefs.accent);
        let output_dir = if !prefs.output_dir.is_empty() {
            PathBuf::from(&prefs.output_dir)
        } else {
            default_output_dir()
        };
        let tab = launch.tab.unwrap_or(Tab::Images);
        let font_scale = launch
            .font_scale
            .map(snap_font_scale)
            .unwrap_or_else(|| snap_font_scale(prefs.font_scale));
        let view = launch.view.unwrap_or(View::Studio);
        let files = if !launch.files.is_empty() && !launch.empty {
            // Real files were handed to the app; they are added right below.
            Vec::new()
        } else if screenshot && !launch.empty {
            prepare_demo_files(tab)
        } else {
            Vec::new()
        };
        let mut app = Self {
            lang,
            theme,
            accent,
            palette: Palette::make(theme, accent),
            view,
            files,
            tab,
            image_op: Operation::Convert,
            video_op: Operation::Convert,
            audio_op: Operation::Convert,
            doc_op: Operation::MergePdf,
            format_image: if prefs.format_image.is_image() {
                prefs.format_image
            } else {
                OutputFormat::Jpeg
            },
            format_video: if prefs.format_video.is_video() {
                prefs.format_video
            } else {
                OutputFormat::Mp4
            },
            format_audio: if prefs.format_audio.is_audio() {
                prefs.format_audio
            } else {
                OutputFormat::Mp3
            },
            format_pdf_image: if matches!(
                prefs.format_pdf_image,
                OutputFormat::Png | OutputFormat::Jpeg | OutputFormat::Webp
            ) {
                prefs.format_pdf_image
            } else {
                OutputFormat::Png
            },
            text_format: prefs.text_format,
            rotate_deg: match prefs.rotate_deg {
                180 | 270 => prefs.rotate_deg,
                _ => 90,
            },
            angle: launch.angle.unwrap_or(0.0).clamp(-180.0, 180.0),
            resize_popup: false,
            preview: None,
            output_preview: None,
            pdf_preview: None,
            resize: ResizeSettings {
                mode: prefs.resize_mode,
                width: prefs.resize_width.clamp(1, 16_384),
                height: prefs.resize_height.clamp(1, 16_384),
                percent: prefs.resize_percent.clamp(1, 400),
            },
            quality: prefs.quality.clamp(40, 100),
            strip_metadata: prefs.strip_metadata,
            output_dir,
            media_ready: ops::media::engine_available(),
            running: false,
            progress: None,
            log: Vec::new(),
            toast: None,
            font_scale,
            window_size: if screenshot {
                [DEFAULT_WINDOW[0] as u32, DEFAULT_WINDOW[1] as u32]
            } else {
                prefs.window_size.map_or(
                    [DEFAULT_WINDOW[0] as u32, DEFAULT_WINDOW[1] as u32],
                    |[w, h]| {
                        [
                            w.max(MIN_WINDOW[0] as u32),
                            h.max(MIN_WINDOW[1] as u32),
                        ]
                    },
                )
            },
            print_queue: Vec::new(),
            printing: false,
            print_progress: None,
            print_rx: None,
            notifications: Vec::new(),
            printer_choice: if screenshot {
                None
            } else {
                prefs.printer.clone().filter(|name| !name.trim().is_empty())
            },
            printers: Vec::new(),
            printers_loading: false,
            printer_error: None,
            printer_menu_open: false,
            printers_rx: None,
            logo: load_logo(&cc.egui_ctx),
            rx: None,
            shot: None,
        };

        // Files dropped onto the Ktool icon (or passed on the command line)
        // land straight in the tray, and the wheel follows their kind.
        if !launch.empty && !launch.files.is_empty() {
            if view == View::Print {
                app.add_print_files(launch.files.clone(), &cc.egui_ctx);
            } else {
                app.add_files(launch.files.clone(), &cc.egui_ctx);
            }
        }

        if screenshot {
            if !(view == View::Notifications && launch.empty) {
                app.seed_demo_notices();
            }
            if view == View::Activity {
                app.seed_demo_log();
            }
            if view == View::Print && launch.empty {
                // `--empty` keeps the queue empty for the empty-state shot.
            } else if view == View::Print {
                app.seed_demo_print();
            }
            if view == View::Print {
                app.seed_demo_printers();
            }
            if let Some(path) = launch.shot {
                app.shot = Some(ShotState {
                    path,
                    frames: 0,
                    requested: false,
                    saved: Arc::new(AtomicBool::new(false)),
                });
            }
        }

        theme::apply(&cc.egui_ctx, theme, accent);
        cc.egui_ctx.set_zoom_factor(app.font_scale);
        if let Some(format) = launch.format
            && format.is_image()
        {
            app.format_image = format;
        }
        if let Some(op) = launch.op {
            match app.tab {
                Tab::Images => app.image_op = op,
                Tab::Video => app.video_op = op,
                Tab::Audio => app.audio_op = op,
                Tab::Documents => app.doc_op = op,
            }
        }
        if let Some(mode) = launch.resize_mode {
            app.resize.mode = mode;
        }
        if app.tab == Tab::Images && app.image_op == Operation::Compress {
            app.ensure_compress_defaults();
        }
        if launch.op == Some(Operation::Resize) && matches!(app.tab, Tab::Images | Tab::Video) {
            app.resize_popup = true;
            if launch.angle.is_some() {
                app.angle = launch.angle.unwrap_or(0.0).clamp(-180.0, 180.0);
            }
        }
        if !screenshot {
            app.refresh_printers(&cc.egui_ctx);
        }
        app
    }

    /// Compression only shrinks files as a quality-controlled JPEG, so picking
    /// Compress always lands on JPEG and on a quality that actually saves
    /// space instead of carrying over an uncompressed or near-lossless choice.
    pub fn ensure_compress_defaults(&mut self) {
        if self.tab != Tab::Images || self.image_op != Operation::Compress {
            return;
        }
        self.format_image = OutputFormat::Jpeg;
        if self.quality > 85 {
            self.quality = 82;
        }
    }

    /// Keeps the editor preview in sync with the first target file. Called
    /// while the resize dialog is open; reloads only when the source changes.
    pub fn ensure_preview(&mut self, ctx: &egui::Context) {
        let key = self
            .target_indices()
            .into_iter()
            .next()
            .map(|index| self.files[index].path.clone());
        if self.preview.as_ref().is_some_and(|preview| preview.key == key) {
            return;
        }
        self.preview = Some(load_preview(ctx, key, self.tab));
        self.output_preview = None;
    }

    /// Renders the resize/rotate result as it will be saved whenever the source,
    /// the size settings, the angle or the output format's corner fill change.
    pub fn ensure_output_preview(&mut self, ctx: &egui::Context, corner: CornerFill) {
        let Some(preview) = self.preview.clone() else {
            return;
        };
        let key = OutputKey {
            source: preview.key.clone(),
            sample: preview.sample,
            mode: self.resize.mode,
            width: self.resize.width,
            height: self.resize.height,
            percent: self.resize.percent,
            angle_tenths: (self.angle * 10.0).round() as i32,
            corner,
        };
        if self
            .output_preview
            .as_ref()
            .is_some_and(|rendered| rendered.key == key)
        {
            return;
        }
        self.output_preview = Some(render_output_preview(ctx, &preview, &key));
    }

    /// Loads the first page of the chosen PDF for the rotate dial preview.
    pub fn ensure_pdf_preview(&mut self, ctx: &egui::Context) {
        let key = self
            .target_indices()
            .into_iter()
            .next()
            .map(|index| self.files[index].path.clone());
        if self.pdf_preview.as_ref().is_some_and(|pdf| pdf.key == key) {
            return;
        }
        let rendered = key.as_ref().and_then(|path| {
            if !path.is_file() {
                return None;
            }
            ops::docs::render_first_page(path, 420)
        });
        self.pdf_preview = Some(match rendered {
            Some((page, pages)) => {
                let (w, h) = page.dimensions();
                let color = egui::ColorImage::from_rgba_unmultiplied(
                    [w as usize, h as usize],
                    page.as_raw(),
                );
                let texture =
                    ctx.load_texture("ktool_pdf_preview", color, egui::TextureOptions::LINEAR);
                PdfPreview {
                    key,
                    texture: Some(texture),
                    tex_w: w as f32,
                    tex_h: h as f32,
                    pages,
                    sample: false,
                }
            }
            None => PdfPreview {
                key,
                texture: None,
                tex_w: 54.0,
                tex_h: 72.0,
                pages: 0,
                sample: true,
            },
        });
    }

    pub fn rtl(&self) -> bool {
        self.lang.rtl()
    }

    pub fn current_op(&self) -> Operation {
        match self.tab {
            Tab::Images => self.image_op,
            Tab::Video => self.video_op,
            Tab::Audio => self.audio_op,
            Tab::Documents => self.doc_op,
        }
    }

    pub fn current_format(&self) -> OutputFormat {
        match self.tab {
            Tab::Images => self.format_image,
            Tab::Video if self.video_op == Operation::ExtractAudio => self.format_audio,
            Tab::Video => self.format_video,
            Tab::Audio => self.format_audio,
            Tab::Documents => {
                if self.doc_op == Operation::PdfToImages {
                    self.format_pdf_image
                } else {
                    OutputFormat::Pdf
                }
            }
        }
    }

    pub fn set_format(&mut self, format: OutputFormat) {
        if self.current_format() == format {
            return;
        }
        match self.tab {
            Tab::Images => self.format_image = format,
            Tab::Video if self.video_op == Operation::ExtractAudio => self.format_audio = format,
            Tab::Video => self.format_video = format,
            Tab::Audio => self.format_audio = format,
            Tab::Documents => {
                if self.doc_op == Operation::PdfToImages {
                    self.format_pdf_image = format;
                }
            }
        }
        self.save_prefs();
    }

    pub fn format_options(&self) -> &'static [OutputFormat] {
        if self.current_op() == Operation::StripMetadata {
            return &[];
        }
        match self.tab {
            Tab::Images => {
                if self.image_op == Operation::ToPdf {
                    &[]
                } else if self.image_op == Operation::Compress {
                    // Lossless formats (TGA, BMP, PNG) and the lossless-only
                    // WebP writer would grow the file instead of shrinking it,
                    // so Compress is JPEG-only with the quality slider.
                    &[OutputFormat::Jpeg]
                } else {
                    OutputFormat::image_formats()
                }
            }
            Tab::Video => match self.video_op {
                Operation::ExtractAudio => OutputFormat::audio_formats(),
                Operation::MergeMedia => &[OutputFormat::Mp4, OutputFormat::Webm],
                _ => OutputFormat::video_formats(),
            },
            Tab::Audio => OutputFormat::audio_formats(),
            Tab::Documents => {
                if self.doc_op == Operation::PdfToImages {
                    &[OutputFormat::Png, OutputFormat::Jpeg, OutputFormat::Webp]
                } else {
                    &[]
                }
            }
        }
    }

    pub fn target_kind(&self) -> Option<FileKind> {
        match self.tab {
            Tab::Images => Some(FileKind::Image),
            Tab::Video => Some(FileKind::Video),
            Tab::Audio => Some(FileKind::Audio),
            Tab::Documents => None,
        }
    }

    pub fn target_indices(&self) -> Vec<usize> {
        let op = self.current_op();
        // In the documents wheel, Zip and metadata removal take every file in
        // the batch, whatever its kind: metadata removal works on any file.
        let all = self.tab == Tab::Documents
            && matches!(op, Operation::Zip | Operation::StripMetadata);
        self.files
            .iter()
            .enumerate()
            .filter(|(_, file)| {
                if all {
                    return true;
                }
                match self.tab {
                    Tab::Documents => file.kind == FileKind::Pdf,
                    _ => Some(file.kind) == self.target_kind(),
                }
            })
            .map(|(index, _)| index)
            .collect()
    }

    pub fn target_count(&self) -> usize {
        self.target_indices().len()
    }

    pub fn total_size(&self) -> u64 {
        self.files.iter().map(|f| f.size).sum()
    }

    pub fn pretty_output(&self) -> String {
        let path = self.output_dir.to_string_lossy().replace('\\', "/");
        if let Some(home) = dirs::home_dir() {
            let home = home.to_string_lossy().replace('\\', "/");
            if let Some(rest) = path.strip_prefix(&home) {
                return format!("~{rest}");
            }
        }
        path
    }

    pub fn toast(&mut self, ctx: &egui::Context, message: impl Into<String>, ok: bool) {
        let now = ctx.input(|i| i.time);
        let message = message.into();
        self.notifications.insert(
            0,
            Notice {
                message: message.clone(),
                time: chrono::Local::now().format("%H:%M").to_string(),
                ok,
                read: false,
            },
        );
        if self.notifications.len() > 60 {
            self.notifications.truncate(60);
        }
        self.toast = Some((message, now, ok));
    }

    pub fn unread_notices(&self) -> usize {
        self.notifications.iter().filter(|notice| !notice.read).count()
    }

    pub fn mark_notices_read(&mut self) {
        for notice in &mut self.notifications {
            notice.read = true;
        }
    }

    pub fn clear_notices(&mut self) {
        self.notifications.clear();
        self.toast = None;
    }

    pub fn default_printer_name(&self) -> Option<&str> {
        self.printers
            .iter()
            .find(|printer| printer.is_default)
            .map(|printer| printer.name.as_str())
    }

    /// Name shown on the printer selector in the Print view.
    pub fn chosen_printer_label(&self, lang: Lang) -> String {
        match &self.printer_choice {
            Some(name) => name.clone(),
            None => match self.default_printer_name() {
                Some(name) => format!("{} — {}", i18n::t(lang, "print.printer_default"), name),
                None => i18n::t(lang, "print.printer_default").to_owned(),
            },
        }
    }

    /// Looks up the installed printers in the background so a slow print
    /// spooler never freezes the window.
    pub fn refresh_printers(&mut self, ctx: &egui::Context) {
        if self.printers_loading {
            return;
        }
        if self.shot.is_some() {
            self.seed_demo_printers();
            return;
        }
        let (tx, rx) = mpsc::channel();
        let repaint = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(print::list_printers());
            repaint.request_repaint();
        });
        self.printers_rx = Some(rx);
        self.printers_loading = true;
        self.printer_error = None;
    }

    pub fn poll_printers(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.printers_rx else {
            return;
        };
        match rx.try_recv() {
            Ok(result) => {
                self.printers_rx = None;
                self.printers_loading = false;
                match result {
                    Ok(list) => {
                        self.printers = list;
                        self.printer_error = None;
                        // A printer removed from Windows falls back to the default.
                        if let Some(choice) = &self.printer_choice {
                            if !self.printers.iter().any(|printer| &printer.name == choice) {
                                self.printer_choice = None;
                                self.save_prefs();
                            }
                        }
                    }
                    Err(err) => {
                        self.printers.clear();
                        self.printer_error = Some(err);
                    }
                }
                ctx.request_repaint();
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                self.printers_rx = None;
                self.printers_loading = false;
            }
        }
    }

    pub fn set_printer_choice(&mut self, name: Option<String>) {
        self.printer_choice = name;
        self.printer_menu_open = false;
        self.save_prefs();
    }

    fn seed_demo_printers(&mut self) {
        self.printers = vec![
            print::Printer {
                name: "KONICA MINOLTA USB".to_owned(),
                is_default: true,
            },
            print::Printer {
                name: "Microsoft Print to PDF".to_owned(),
                is_default: false,
            },
            print::Printer {
                name: "OneNote (Desktop)".to_owned(),
                is_default: false,
            },
        ];
        self.printers_loading = false;
        self.printer_error = None;
    }

    fn seed_demo_notices(&mut self) {
        let time = |offset: usize| -> String {
            let now = chrono::Local::now() - chrono::Duration::minutes(offset as i64);
            now.format("%H:%M").to_string()
        };
        self.notifications = vec![
            Notice {
                message: format!(
                    "{} · {}",
                    i18n::t(self.lang, "print.done"),
                    i18n::file_count(self.lang, 5)
                ),
                time: time(4),
                ok: true,
                read: false,
            },
            Notice {
                message: format!(
                    "{} · {}: {}",
                    i18n::t(self.lang, "status.added"),
                    i18n::file_count(self.lang, 3),
                    "forest_light.jpg"
                ),
                time: time(19),
                ok: true,
                read: false,
            },
            Notice {
                message: format!(
                    "{}: {}",
                    i18n::t(self.lang, "print.failed"),
                    "Invoice_2026.pdf — Printer not found"
                ),
                time: time(41),
                ok: false,
                read: true,
            },
        ];
    }

    pub fn add_files(&mut self, paths: Vec<PathBuf>, ctx: &egui::Context) {
        if self.running {
            return;
        }
        let mut added = 0;
        let mut first_kind = None;
        for path in paths {
            if !path.is_file() || self.files.iter().any(|f| f.path == path) {
                continue;
            }
            let item = FileItem::from_path(path);
            if first_kind.is_none() {
                first_kind = Some(item.kind);
            }
            self.files.push(item);
            added += 1;
        }
        if added == 0 {
            return;
        }

        if let Some(kind) = first_kind
            && self.files.iter().all(|file| file.kind == kind)
        {
            self.tab = match kind {
                FileKind::Image => Tab::Images,
                FileKind::Video => Tab::Video,
                FileKind::Audio => Tab::Audio,
                FileKind::Pdf => Tab::Documents,
                _ => self.tab,
            };
        }

        let message = format!(
            "{} · {}",
            i18n::t(self.lang, "status.added"),
            i18n::file_count(self.lang, added)
        );
        self.toast(ctx, message, true);
    }

    pub fn pick_files(&mut self, ctx: &egui::Context) {
        if self.running {
            return;
        }
        let picked = rfd::FileDialog::new()
            .set_title("Add files to Ktool")
            .add_filter(
                "Images, video, audio and documents",
                &[
                    "png", "jpg", "jpeg", "webp", "bmp", "tif", "tiff", "gif", "ico", "mp4",
                    "m4v", "mov", "mkv", "webm", "avi", "mpg", "mpeg", "wmv", "flv", "3gp",
                    "mp3", "wav", "flac", "ogg", "oga", "m4a", "aac", "opus", "wma", "aif",
                    "aiff", "alac", "pdf", "zip", "txt", "md", "csv",
                ],
            )
            .add_filter("All files", &["*"])
            .pick_files();
        if let Some(paths) = picked {
            self.add_files(paths, ctx);
        }
    }

    pub fn pick_output(&mut self, ctx: &egui::Context) {
        if let Some(folder) = rfd::FileDialog::new()
            .set_title("Choose an output folder")
            .set_directory(&self.output_dir)
            .pick_folder()
        {
            self.output_dir = folder;
            self.save_prefs();
        }
        ctx.request_repaint();
    }

    pub fn set_theme(&mut self, mode: ThemeMode, ctx: &egui::Context) {
        if self.theme == mode {
            return;
        }
        self.theme = mode;
        self.palette = Palette::make(mode, self.accent);
        theme::apply(ctx, mode, self.accent);
        self.save_prefs();
    }

    pub fn set_accent(&mut self, accent: Accent, ctx: &egui::Context) {
        if self.accent == accent {
            return;
        }
        self.accent = accent;
        self.palette = Palette::make(self.theme, accent);
        theme::apply(ctx, self.theme, accent);
        self.save_prefs();
    }

    pub fn set_language(&mut self, lang: Lang) {
        if self.lang == lang {
            return;
        }
        self.lang = lang;
        self.save_prefs();
    }

    /// Changes the global text / UI scale (egui zoom factor) and remembers it.
    pub fn set_font_scale(&mut self, scale: f32, ctx: &egui::Context) {
        let scale = snap_font_scale(scale);
        if (self.font_scale - scale).abs() < 0.001 {
            return;
        }
        self.font_scale = scale;
        ctx.set_zoom_factor(scale);
        self.save_prefs();
    }

    /// Adds files to the print queue, in the order they will be printed.
    /// Files Ktool has no printer path for are called out in one toast.
    pub fn add_print_files(&mut self, paths: Vec<PathBuf>, ctx: &egui::Context) {
        if self.printing {
            return;
        }
        let mut added = 0usize;
        let mut unsupported: Vec<String> = Vec::new();
        for path in paths {
            if !path.is_file() {
                continue;
            }
            match PrintItem::new(path.clone()) {
                Some(item) => {
                    if !self.print_queue.iter().any(|queued| queued.path == item.path) {
                        self.print_queue.push(item);
                        added += 1;
                    }
                }
                None => {
                    let name = path
                        .file_name()
                        .and_then(|name| name.to_str())
                        .map(|name| name.to_owned())
                        .unwrap_or_else(|| path.to_string_lossy().to_string());
                    unsupported.push(name);
                }
            }
        }
        if added > 0 {
            let message = format!(
                "{} · {}",
                i18n::t(self.lang, "status.added"),
                i18n::file_count(self.lang, added)
            );
            self.toast(ctx, message, true);
        } else if !unsupported.is_empty() {
            let message = format!(
                "{}: {}",
                i18n::t(self.lang, "print.unsupported"),
                unsupported.join(", ")
            );
            self.toast(ctx, message, false);
        }
    }

    pub fn pick_print_files(&mut self, ctx: &egui::Context) {
        if self.printing {
            return;
        }
        let extensions = print::extensions();
        let picked = rfd::FileDialog::new()
            .set_title(i18n::t(self.lang, "print.add_title"))
            .add_filter("Printable files", &extensions)
            .add_filter("All files", &["*"])
            .pick_files();
        if let Some(paths) = picked {
            self.add_print_files(paths, ctx);
        }
        ctx.request_repaint();
    }

    pub fn remove_print_file(&mut self, index: usize) {
        if self.printing {
            return;
        }
        if index < self.print_queue.len() {
            self.print_queue.remove(index);
        }
    }

    /// Moves one queued file one step earlier or later in the print order.
    pub fn move_print_file(&mut self, index: usize, up: bool) {
        if self.printing || index >= self.print_queue.len() {
            return;
        }
        let target = if up {
            index.checked_sub(1)
        } else {
            (index + 1 < self.print_queue.len()).then_some(index + 1)
        };
        if let Some(target) = target {
            self.print_queue.swap(index, target);
        }
    }

    pub fn clear_print_queue(&mut self, ctx: &egui::Context) {
        if self.printing || self.print_queue.is_empty() {
            return;
        }
        self.print_queue.clear();
        self.toast(ctx, i18n::t(self.lang, "print.cleared"), true);
    }

    /// Prints the queued files one after another on a background thread. Each
    /// file has to finish (or be handed to its own print handler) before the
    /// next one is sent, so the pages arrive at the printer in queue order.
    pub fn start_print(&mut self, ctx: &egui::Context) {
        if self.printing || self.print_queue.is_empty() {
            return;
        }
        let jobs = self.print_queue.clone();
        let printer = self.printer_choice.clone();
        let total = jobs.len();
        let (tx, rx) = mpsc::channel();
        let repaint = ctx.clone();
        std::thread::spawn(move || {
            let mut ok = 0usize;
            let mut failed: Vec<(String, String)> = Vec::new();
            for (index, item) in jobs.into_iter().enumerate() {
                let _ = tx.send(PrintMsg::Progress {
                    done: index,
                    total,
                    name: item.name.clone(),
                });
                repaint.request_repaint();
                match print::print_file(&item.path, item.kind, printer.as_deref()) {
                    Ok(()) => ok += 1,
                    Err(err) => failed.push((item.name, err)),
                }
                // A short breather lets the spooler keep the pages in order
                // when several documents are sent back to back.
                std::thread::sleep(Duration::from_millis(400));
            }
            let _ = tx.send(PrintMsg::Finished {
                ok,
                failed,
                printer,
            });
            repaint.request_repaint();
        });
        self.print_rx = Some(rx);
        self.printing = true;
        self.print_progress = Some((0, total, String::new()));
        self.printer_menu_open = false;
        self.toast = None;
        self.view = View::Print;
    }

    pub fn poll_print(&mut self, ctx: &egui::Context) {
        let mut events = Vec::new();
        if let Some(rx) = &self.print_rx {
            loop {
                match rx.try_recv() {
                    Ok(message) => events.push(message),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => break,
                }
            }
        }
        for event in events {
            match event {
                PrintMsg::Progress { done, total, name } => {
                    self.print_progress = Some((done, total, name));
                }
                PrintMsg::Finished { ok, failed, printer } => {
                    self.printing = false;
                    self.print_rx = None;
                    self.print_progress = None;
                    let time = chrono::Local::now().format("%H:%M").to_string();
                    if failed.is_empty() && ok > 0 {
                        let title = format!(
                            "{} · {}",
                            i18n::t(self.lang, "print.done"),
                            i18n::file_count(self.lang, ok)
                        );
                        let detail = match &printer {
                            Some(name) => {
                                format!("{}: {name}", i18n::t(self.lang, "print.printer"))
                            }
                            None => i18n::t(self.lang, "print.sent_to_printer").to_owned(),
                        };
                        self.log.insert(
                            0,
                            LogEntry {
                                title,
                                detail,
                                time,
                                ok: true,
                            },
                        );
                        let message = format!(
                            "{} {}",
                            i18n::t(self.lang, "print.sent"),
                            i18n::file_count(self.lang, ok)
                        );
                        self.toast(ctx, message, true);
                    } else {
                        let detail = failed
                            .first()
                            .map(|(name, err)| format!("{name} — {err}"))
                            .unwrap_or_else(|| i18n::t(self.lang, "print.unsupported").to_owned());
                        self.log.insert(
                            0,
                            LogEntry {
                                title: i18n::t(self.lang, "print.failed").to_owned(),
                                detail: detail.clone(),
                                time,
                                ok: false,
                            },
                        );
                        let message = format!("{}: {}", i18n::t(self.lang, "print.failed"), detail);
                        self.toast(ctx, message, false);
                    }
                    if self.log.len() > 40 {
                        self.log.truncate(40);
                    }
                    ctx.request_repaint();
                }
            }
        }
    }

    /// A representative queue for screenshot runs of the Print view.
    fn seed_demo_print(&mut self) {
        let demo = [
            r"C:\Users\You\Desktop\Kickoff_deck.pptx",
            r"C:\Users\You\Desktop\Invoice_2026.pdf",
            r"C:\Users\You\Desktop\poster.png",
            r"C:\Users\You\Desktop\main.rs",
            r"C:\Users\You\Desktop\release_notes.txt",
        ];
        self.print_queue = demo
            .into_iter()
            .filter_map(|name| PrintItem::new(PathBuf::from(name)))
            .collect();
    }

    pub fn clear_files(&mut self, ctx: &egui::Context) {
        if self.running {
            return;
        }
        self.files.clear();
        self.toast(ctx, i18n::t(self.lang, "status.cleared"), true);
    }

    pub fn start_job(&mut self, ctx: &egui::Context) {
        if self.running {
            return;
        }
        let indices = self.target_indices();
        let op = self.current_op();
        if indices.is_empty() {
            let key = match self.tab {
                Tab::Images => "status.no_images",
                Tab::Video => "status.no_video",
                Tab::Audio => "status.no_audio",
                Tab::Documents if matches!(op, Operation::Zip | Operation::StripMetadata) => {
                    "status.no_files"
                }
                Tab::Documents => "status.no_pdfs",
            };
            self.toast(ctx, i18n::t(self.lang, key), false);
            return;
        }
        if op.needs_two() && indices.len() < 2 {
            self.toast(ctx, i18n::t(self.lang, "status.need_two"), false);
            return;
        }

        let paths: Vec<PathBuf> = indices
            .iter()
            .map(|index| self.files[*index].path.clone())
            .collect();
        let settings = JobSettings {
            operation: op,
            format: self.current_format(),
            quality: self.quality,
            strip_metadata: self.strip_metadata,
            output_dir: self.output_dir.clone(),
            text_format: self.text_format,
            resize: self.resize,
            rotate_deg: self.rotate_deg,
            angle: self.angle,
        };
        let tab = self.tab;
        let total = paths.len();
        let (tx, rx) = mpsc::channel();
        let repaint = ctx.clone();
        std::thread::spawn(move || {
            let progress_tx = tx.clone();
            let progress_ctx = repaint.clone();
            let outcome = ops::run_job(tab, op, &paths, &settings, &|done, total, name| {
                let _ = progress_tx.send(JobMsg::Progress {
                    done,
                    total,
                    name: name.to_owned(),
                });
                progress_ctx.request_repaint();
            });
            let _ = tx.send(JobMsg::Finished { outcome, op });
            repaint.request_repaint();
        });

        self.rx = Some(rx);
        self.running = true;
        self.resize_popup = false;
        self.progress = Some((0, total, String::new()));
        self.toast = None;
        self.save_prefs();
    }

    pub fn poll_jobs(&mut self, ctx: &egui::Context) {
        let mut events = Vec::new();
        if let Some(rx) = &self.rx {
            loop {
                match rx.try_recv() {
                    Ok(message) => events.push(message),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => break,
                }
            }
        }
        for event in events {
            match event {
                JobMsg::Progress { done, total, name } => {
                    self.progress = Some((done, total, name));
                }
                JobMsg::Finished { outcome, op } => {
                    self.running = false;
                    self.rx = None;
                    self.progress = None;
                    self.media_ready = ops::media::engine_available();
                    self.finish_job(ctx, op, outcome);
                }
            }
        }
    }

    fn finish_job(&mut self, ctx: &egui::Context, op: Operation, outcome: JobOutcome) {
        let count = outcome.outputs.len();
        let ok = outcome.errors.is_empty() && count > 0;
        let detail = outcome
            .outputs
            .first()
            .and_then(|path| path.file_name())
            .and_then(|name| name.to_str())
            .map(|name| name.to_owned())
            .unwrap_or_else(|| {
                outcome
                    .errors
                    .first()
                    .cloned()
                    .unwrap_or_else(|| i18n::t(self.lang, "status.failed").to_owned())
            });

        let message = if ok {
            format!("{} {}", i18n::t(self.lang, "status.saved"), detail)
        } else if count > 0 {
            format!(
                "{} · {} {}",
                detail,
                outcome.errors.len(),
                i18n::t(self.lang, "misc.files")
            )
        } else {
            format!("{}: {}", i18n::t(self.lang, "status.failed"), detail)
        };

        let title = if ok {
            format!(
                "{} · {}",
                i18n::op_name(self.lang, op),
                i18n::file_count(self.lang, count)
            )
        } else {
            i18n::t(self.lang, "status.failed").to_owned()
        };
        self.log.insert(
            0,
            LogEntry {
                title,
                detail,
                time: chrono::Local::now().format("%H:%M").to_string(),
                ok,
            },
        );
        if self.log.len() > 40 {
            self.log.truncate(40);
        }
        self.toast(ctx, message, ok);
        ctx.request_repaint();
    }

    pub fn drive_screenshot(&mut self, ctx: &egui::Context) {
        let Some(shot) = &mut self.shot else {
            return;
        };
        ctx.request_repaint();
        ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaintWhileHidden);
        shot.frames += 1;
        if shot.frames >= 120 && !shot.requested {
            shot.requested = true;
            let path = shot.path.clone();
            let saved = shot.saved.clone();
            ctx.request_screenshot(move |image| {
                let [width, height] = image.resolution();
                let mut rgba = Vec::with_capacity(width * height * 4);
                for pixel in image.pixels() {
                    rgba.extend_from_slice(&pixel.to_array());
                }
                if let Some(parent) = path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let _ = image::save_buffer(
                    &path,
                    &rgba,
                    width as u32,
                    height as u32,
                    image::ColorType::Rgba8,
                );
                saved.store(true, Ordering::SeqCst);
            });
            ctx.request_repaint();
        }
        if shot.saved.load(Ordering::SeqCst) || shot.frames > 600 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn seed_demo_log(&mut self) {
        self.log = vec![
            LogEntry {
                title: "Converted · 3 files".to_owned(),
                detail: "forest_light.jpg".to_owned(),
                time: "09:41".to_owned(),
                ok: true,
            },
            LogEntry {
                title: "Merged · 4 files".to_owned(),
                detail: "ktool_video.mp4".to_owned(),
                time: "Yesterday".to_owned(),
                ok: true,
            },
        ];
    }

    pub fn save_prefs(&self) {
        if self.shot.is_some() {
            return;
        }
        let Some(path) = prefs_path() else {
            return;
        };
        let prefs = Prefs {
            lang: self.lang,
            theme: self.theme,
            accent: self.accent,
            output_dir: self.output_dir.to_string_lossy().to_string(),
            quality: self.quality,
            strip_metadata: self.strip_metadata,
            format_image: self.format_image,
            format_video: self.format_video,
            format_audio: self.format_audio,
            text_format: self.text_format,
            resize_mode: self.resize.mode,
            resize_width: self.resize.width,
            resize_height: self.resize.height,
            resize_percent: self.resize.percent,
            format_pdf_image: self.format_pdf_image,
            rotate_deg: self.rotate_deg,
            angle: self.angle,
            font_scale: self.font_scale,
            printer: self.printer_choice.clone(),
            window_size: Some(self.window_size),
        };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(&prefs) {
            let _ = std::fs::write(path, json);
        }
    }

    fn show_toast(&mut self, ctx: &egui::Context) {
        let Some((message, created, ok)) = self.toast.clone() else {
            return;
        };
        let now = ctx.input(|i| i.time);
        if now - created > 4.2 {
            self.toast = None;
            return;
        }
        let p = self.palette;
        let accent = if ok { p.mint } else { p.rose };
        egui::Area::new(egui::Id::unique("ktool_toast"))
            .anchor(egui::Align2::CENTER_BOTTOM, egui::Vec2::new(0.0, -16.0))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(p.card)
                    .stroke(egui::Stroke::new(1.0, p.border))
                    .corner_radius(egui::CornerRadius::same(6))
                    .inner_margin(egui::Margin::symmetric(14, 10))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let (rect, _) = ui
                                .allocate_exact_size(egui::Vec2::new(4.0, 16.0), egui::Sense::hover());
                            ui.painter().rect_filled(rect, 2, accent);
                            ui.add_space(4.0);
                            ui.label(
                                egui::RichText::new(message)
                                    .font(theme::semibold(12.5))
                                    .color(p.text),
                            );
                        });
                    });
            });
        ctx.request_repaint_after(Duration::from_millis(90));
    }
}

impl eframe::App for KtoolApp {
    /// Ktool's own settings (including the text scale and window size) live in
    /// `settings.json`; egui's memory is kept out of the session file so a
    /// stale zoom factor cannot leak between launches.
    fn persist_egui_memory(&self) -> bool {
        false
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if (ctx.zoom_factor() - self.font_scale).abs() > 0.001 {
            ctx.set_zoom_factor(self.font_scale);
        }
        if self.shot.is_none() {
            // Keep the minimum window size in egui points so the layout never
            // gets narrower than it can handle at a larger text scale.
            ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(egui::vec2(
                MIN_WINDOW[0],
                MIN_WINDOW[1],
            )));
            self.track_window_size(&ctx);
        }
        self.poll_jobs(&ctx);
        self.poll_print(&ctx);
        self.poll_printers(&ctx);
        let dropped: Vec<PathBuf> = ctx.input(|input| {
            input
                .raw
                .dropped_files
                .iter()
                .filter_map(|file| {
                    let path = file.path();
                    if path.as_os_str().is_empty() {
                        None
                    } else {
                        Some(path.to_path_buf())
                    }
                })
                .collect()
        });
        if !dropped.is_empty() {
            if self.view == View::Print {
                self.add_print_files(dropped, &ctx);
            } else {
                self.add_files(dropped, &ctx);
            }
        }

        self.draw_shell(ui);
        // Opening the Notifications view counts as reading them; the seeded
        // screenshot run keeps its unread markers so the states stay visible.
        if self.view == View::Notifications && self.shot.is_none() {
            self.mark_notices_read();
        }
        self.resize_dialog(&ctx);
        self.show_toast(&ctx);
        self.drive_screenshot(&ctx);
    }
}

/// The project icon, decoded from the bundled `.ico` for the top bar brand.
fn load_logo(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    let bytes: &'static [u8] = include_bytes!("../assets/ktool-icon.ico");
    let decoded = image::load_from_memory(bytes).ok()?;
    let resized = decoded
        .resize_exact(128, 128, image::imageops::FilterType::Lanczos3)
        .to_rgba8();
    let color = egui::ColorImage::from_rgba_unmultiplied([128, 128], resized.as_raw());
    Some(ctx.load_texture("ktool_logo", color, egui::TextureOptions::LINEAR))
}

/// Window size restored at launch: the last saved size clamped to what the
/// layout supports, or the 480×700 default on a first run.
pub fn initial_window_size() -> [f32; 2] {
    match load_prefs().window_size {
        Some([w, h]) => [
            (w as f32).clamp(MIN_WINDOW[0], 7680.0),
            (h as f32).clamp(MIN_WINDOW[1], 7680.0),
        ],
        None => DEFAULT_WINDOW,
    }
}

impl KtoolApp {
    /// Remembers the size the person drags the window to, once the drag has
    /// settled, in native logical points (egui's zoom factor is divided out so
    /// the same physical size returns on the next launch).
    fn track_window_size(&mut self, ctx: &egui::Context) {
        let (rect, maximized, fullscreen, pointer_down) = ctx.input(|input| {
            let vp = input.viewport();
            (
                vp.inner_rect,
                vp.maximized == Some(true),
                vp.fullscreen == Some(true),
                input.pointer.any_down(),
            )
        });
        if maximized || fullscreen || pointer_down {
            return;
        }
        let Some(rect) = rect else {
            return;
        };
        let zoom = ctx.zoom_factor().max(0.1);
        let w = (rect.width() * zoom).round() as u32;
        let h = (rect.height() * zoom).round() as u32;
        let size = [
            w.clamp(MIN_WINDOW[0] as u32, 7680),
            h.clamp(MIN_WINDOW[1] as u32, 7680),
        ];
        if w >= MIN_WINDOW[0] as u32
            && h >= MIN_WINDOW[1] as u32
            && self.window_size != size
        {
            self.window_size = size;
            self.save_prefs();
        }
    }
}

fn prefs_path() -> Option<PathBuf> {
    dirs::config_dir().map(|dir| dir.join("Ktool").join("settings.json"))
}

fn load_prefs() -> Prefs {
    let Some(path) = prefs_path() else {
        return Prefs::default();
    };
    let Ok(text) = std::fs::read_to_string(path) else {
        return Prefs::default();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

fn load_preview(ctx: &egui::Context, key: Option<PathBuf>, tab: Tab) -> Preview {
    let existing = key.as_ref().filter(|path| path.is_file());
    let name = existing
        .and_then(|path| path.file_name())
        .and_then(|name| name.to_str())
        .map(|name| name.to_owned())
        .unwrap_or_default();

    if let Some(path) = existing
        && let Ok(reader) = image::ImageReader::open(path)
        && let Ok(reader) = reader.with_guessed_format()
        && let Ok(decoded) = reader.decode()
    {
        let (src_w, src_h) = (decoded.width().max(1), decoded.height().max(1));
        let shown = if src_w > 960 || src_h > 960 {
            decoded.thumbnail(960, 960)
        } else {
            decoded
        };
        let rgba = shown.to_rgba8();
        let (w, h) = rgba.dimensions();
        let color =
            egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], rgba.as_raw());
        let texture =
            ctx.load_texture("ktool_preview_photo", color, egui::TextureOptions::LINEAR);
        return Preview {
            key,
            texture,
            src_w,
            src_h,
            name,
            sample: false,
            source: Arc::new(shown),
        };
    }

    // A video has no still for the image decoder, so ask the media engine for
    // its first frame and show the real clip in the editor.
    if let Some(path) = existing
        && let Some(frame) = ops::media::first_frame(path, 960)
    {
        let (w, h) = frame.dimensions();
        let color = egui::ColorImage::from_rgba_unmultiplied(
            [w.max(1) as usize, h.max(1) as usize],
            frame.as_raw(),
        );
        let texture = ctx.load_texture("ktool_preview_video", color, egui::TextureOptions::LINEAR);
        return Preview {
            key,
            texture,
            src_w: w.max(1),
            src_h: h.max(1),
            name,
            sample: false,
            source: Arc::new(image::DynamicImage::ImageRgba8(frame)),
        };
    }

    // No readable picture yet (an empty tray or the demo batch): paint a calm
    // sample so the handles can still be tried out.
    let sample = sample_preview(tab);
    let (src_w, src_h) = sample.dimensions();
    let color =
        egui::ColorImage::from_rgba_unmultiplied([src_w as usize, src_h as usize], sample.as_raw());
    let texture = ctx.load_texture("ktool_preview_sample", color, egui::TextureOptions::LINEAR);
    Preview {
        key,
        texture,
        src_w,
        src_h,
        name,
        sample: true,
        source: Arc::new(image::DynamicImage::ImageRgba8(sample)),
    }
}

/// Paints what the job will save. The cached source is pushed through the same
/// resize steps (Fit, Fill crop, Stretch, Percent) and the same free rotation
/// as the real output, at a small working resolution that keeps the identical
/// proportions, crop, expanded canvas and corners. JPEG output is flattened
/// onto white exactly like the encoder does; video corners are black.
fn render_output_preview(
    ctx: &egui::Context,
    preview: &Preview,
    key: &OutputKey,
) -> OutputPreview {
    let resize = ResizeSettings {
        mode: key.mode,
        width: key.width,
        height: key.height,
        percent: key.percent,
    };
    let angle = key.angle_tenths as f32 / 10.0;
    let (scaled_w, scaled_h, out_w, out_h) =
        ops::images::resize_steps(preview.src_w, preview.src_h, &resize);
    let (final_w, final_h) = ops::images::rotated_dimensions(out_w, out_h, angle);

    let max_side = 720.0_f32;
    let k = (max_side / final_w.max(final_h) as f32).min(1.0);
    let src_rgba = preview.source.to_rgba8();
    let (sw, sh) = src_rgba.dimensions();
    let prw = ((scaled_w as f32 * k).round() as u32).max(1);
    let prh = ((scaled_h as f32 * k).round() as u32).max(1);
    let scaled = if sw == prw && sh == prh {
        src_rgba
    } else {
        image::imageops::resize(&src_rgba, prw, prh, image::imageops::FilterType::Triangle)
    };
    let pow = ((out_w as f32 * k).round() as u32).clamp(1, prw);
    let poh = ((out_h as f32 * k).round() as u32).clamp(1, prh);
    let x = (prw - pow) / 2;
    let y = (prh - poh) / 2;
    let cropped = if x > 0 || y > 0 || pow != prw || poh != prh {
        image::imageops::crop_imm(&scaled, x, y, pow, poh).to_image()
    } else {
        scaled
    };
    let mut result = if angle.abs() >= 0.5 {
        ops::images::rotate_free(&image::DynamicImage::ImageRgba8(cropped), angle).to_rgba8()
    } else {
        cropped
    };
    let backdrop: Option<[u32; 3]> = match key.corner {
        CornerFill::Keep => None,
        CornerFill::White => Some([255, 255, 255]),
        CornerFill::Black => Some([0, 0, 0]),
    };
    if let Some(bg) = backdrop {
        for pixel in result.pixels_mut() {
            let alpha = pixel[3] as u32;
            for channel in 0..3 {
                pixel[channel] = ((pixel[channel] as u32 * alpha + bg[channel] * (255 - alpha))
                    / 255) as u8;
            }
            pixel[3] = 255;
        }
    }
    let (w, h) = result.dimensions();
    let color =
        egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], result.as_raw());
    let texture = ctx.load_texture("ktool_output_preview", color, egui::TextureOptions::LINEAR);
    OutputPreview {
        key: key.clone(),
        texture,
        final_w,
        final_h,
        frame_w: out_w,
        frame_h: out_h,
        transparent: key.corner == CornerFill::Keep,
    }
}

/// Picture drawn pixel by pixel: a sky, a low sun and layered hills. Variant 0
/// is a teal dusk, 1 a cool lake morning and 2 a warm terracotta evening.
fn sample_image(w: u32, h: u32, variant: u8) -> image::RgbaImage {
    let mut img = image::RgbaImage::new(w, h);
    let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t.clamp(0.0, 1.0);
    let (top, bottom, sun, sun_x, sun_y, hill_a, hill_b) = match variant {
        1 => (
            [22.0, 62.0, 108.0],
            [176.0, 220.0, 232.0],
            [255.0, 250.0, 236.0],
            0.30,
            0.30,
            [92.0, 132.0, 158.0],
            [28.0, 66.0, 86.0],
        ),
        2 => (
            [88.0, 34.0, 46.0],
            [250.0, 176.0, 102.0],
            [255.0, 238.0, 190.0],
            0.58,
            0.44,
            [176.0, 92.0, 66.0],
            [74.0, 38.0, 48.0],
        ),
        _ => (
            [18.0, 70.0, 94.0],
            [240.0, 198.0, 164.0],
            [255.0, 236.0, 196.0],
            0.68,
            0.36,
            [150.0, 106.0, 82.0],
            [54.0, 44.0, 62.0],
        ),
    };
    let phase = variant as f32 * 1.7;
    for y in 0..h {
        for x in 0..w {
            let fx = x as f32 / (w.max(2) - 1) as f32;
            let fy = y as f32 / (h.max(2) - 1) as f32;
            let sky = (fy * 1.12).clamp(0.0, 1.0);
            let mut rgb = [
                lerp(top[0], bottom[0], sky),
                lerp(top[1], bottom[1], sky),
                lerp(top[2], bottom[2], sky),
            ];
            let sx = fx - sun_x;
            let sy = fy - sun_y;
            let dist = (sx * sx + sy * sy).sqrt();
            let halo = (1.0 - dist / 0.44).clamp(0.0, 1.0);
            let disc = (1.0 - dist / 0.13).clamp(0.0, 1.0);
            let glow = (halo * halo * 0.5 + disc * 0.95).clamp(0.0, 1.0);
            rgb = [
                lerp(rgb[0], sun[0], glow),
                lerp(rgb[1], sun[1], glow),
                lerp(rgb[2], sun[2], glow),
            ];
            let far = 0.60 + (fx * 5.2 + 0.4 + phase).sin() * 0.045 + (fx * 2.1 + phase).sin() * 0.055;
            if fy > far {
                let t = ((fy - far) / 0.42).clamp(0.0, 1.0);
                rgb = [
                    lerp(hill_a[0], hill_b[0], t),
                    lerp(hill_a[1], hill_b[1], t),
                    lerp(hill_a[2], hill_b[2], t),
                ];
            }
            let near = 0.79 + (fx * 4.0 + 2.0 + phase).sin() * 0.04 + (fx * 1.3).sin() * 0.028;
            if fy > near {
                let t = ((fy - near) / 0.28).clamp(0.0, 1.0);
                rgb = [
                    lerp(hill_a[0] * 0.5, 22.0, t),
                    lerp(hill_a[1] * 0.5, 34.0, t),
                    lerp(hill_a[2] * 0.5, 48.0, t),
                ];
            }
            img.put_pixel(
                x,
                y,
                image::Rgba([
                    rgb[0].round().clamp(0.0, 255.0) as u8,
                    rgb[1].round().clamp(0.0, 255.0) as u8,
                    rgb[2].round().clamp(0.0, 255.0) as u8,
                    255,
                ]),
            );
        }
    }
    img
}

/// A small desert-at-dusk illustration drawn pixel by pixel: dunes, a low sun
/// and a teal sky. It doubles as a clean sample for the visual editor.
fn sample_preview(tab: Tab) -> image::RgbaImage {
    let (w, h) = if tab == Tab::Video {
        (960u32, 540u32)
    } else {
        (960u32, 640u32)
    };
    sample_image(w, h, 0)
}

/// Screenshot runs have no real files to look at, so the demo batch writes
/// small real pictures and a real one-page PDF into the temporary folder. That
/// way the editor and the PDF rotate dial are checked against genuine files.
fn prepare_demo_files(tab: Tab) -> Vec<FileItem> {
    let base = std::env::temp_dir().join("ktool-demo-shots");
    if std::fs::create_dir_all(&base).is_err() {
        return demo_files(tab);
    }
    match tab {
        Tab::Images => {
            let specs = [
                ("forest_light.jpg", 1280u32, 720u32, OutputFormat::Jpeg, 0u8),
                ("studio_still.png", 960, 640, OutputFormat::Png, 1),
                ("cover_art.webp", 800, 800, OutputFormat::Webp, 2),
            ];
            let mut files = Vec::new();
            for (name, w, h, format, variant) in specs {
                let path = base.join(name);
                if !path.is_file() {
                    let img = image::DynamicImage::ImageRgba8(sample_image(w, h, variant));
                    let _ = ops::images::save_image(&img, format, 86, &path);
                }
                if path.is_file() {
                    files.push(FileItem::from_path(path));
                }
            }
            if files.is_empty() {
                demo_files(tab)
            } else {
                files
            }
        }
        Tab::Documents => {
            let path = base.join("project_brief.pdf");
            if !path.is_file() {
                let _ = write_demo_pdf(&path);
            }
            if path.is_file() {
                let mut files = vec![FileItem::from_path(path)];
                for extra in demo_files(tab)
                    .into_iter()
                    .filter(|file| file.name != "project_brief.pdf")
                {
                    files.push(extra);
                }
                files
            } else {
                demo_files(tab)
            }
        }
        Tab::Video => {
            // Real little clips so the editor and its frame-decoding path are
            // checked against a video file, not just a mock list.
            if !ops::media::engine_available() {
                return demo_files(tab);
            }
            let specs = [
                ("preview_clip.mp4", "preview_clip_still.png", 2u8),
                ("lake_clip.mp4", "lake_clip_still.png", 1),
                ("dunes_clip.mp4", "dunes_clip_still.png", 0),
            ];
            let mut files = Vec::new();
            for (name, still_name, variant) in specs {
                let path = base.join(name);
                if !path.is_file() {
                    let still = base.join(still_name);
                    let img = image::DynamicImage::ImageRgba8(sample_image(640, 360, variant));
                    let _ = ops::images::save_image(&img, OutputFormat::Png, 90, &still);
                    if ops::media::clip_from_image(&still, &path, 1.2) {
                        let _ = std::fs::remove_file(&still);
                    }
                }
                if path.is_file() {
                    files.push(FileItem::from_path(path));
                }
            }
            if files.is_empty() {
                demo_files(tab)
            } else {
                files
            }
        }
        _ => demo_files(tab),
    }
}

/// A one-page sample PDF with a coloured header, headings and placeholder
/// blocks, made with shapes and standard fonts so every viewer can draw it.
fn write_demo_pdf(path: &std::path::Path) -> Result<(), String> {
    use lopdf::{dictionary, Document, Object, Stream};

    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let font_bold = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica-Bold",
    });
    let font_regular = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica",
    });
    let content = r#"q
0.86 0.95 0.93 rg
0 742 595 100 re f
0.06 0.48 0.43 rg
0 738 595 4 re f
Q
BT /F1 30 Tf 0.05 0.2 0.18 rg 48 782 Td (Project Brief) Tj ET
BT /F2 11 Tf 0.35 0.42 0.40 rg 48 762 Td (Ktool document preview - page 1) Tj ET
0.06 0.48 0.43 RG 2 w
48 660 m 547 660 l S
BT /F1 14 Tf 0.05 0.2 0.18 rg 48 626 Td (1. Overview) Tj ET
BT /F2 11 Tf 0.28 0.34 0.33 rg 48 600 Td (This page shows how the first page looks before rotating.) Tj ET
BT /F2 11 Tf 0.28 0.34 0.33 rg 48 582 Td (Use the dial to turn every page a quarter turn clockwise.) Tj ET
BT /F1 14 Tf 0.05 0.2 0.18 rg 48 540 Td (2. Plan) Tj ET
0.90 0.93 0.93 rg
48 470 156 48 re f
48 408 156 48 re f
48 346 156 48 re f
0.06 0.48 0.43 rg
48 504 156 14 re f
48 442 156 14 re f
48 380 156 14 re f
0.06 0.48 0.43 rg
336 380 211 138 re f
0.85 0.94 0.92 rg
348 392 187 34 re f
0.06 0.48 0.43 rg
336 300 211 64 re f
BT /F2 10 Tf 0.25 0.30 0.30 rg 48 220 Td (Ktool keeps every file on this device.) Tj ET
BT /F2 10 Tf 0.45 0.50 0.50 rg 500 60 Td (Page 1) Tj ET
"#;
    let content_id = doc.add_object(Stream::new(dictionary! {}, content.as_bytes().to_vec()));
    let page_id = doc.add_object(dictionary! {
        "Type" => "Page",
        "Parent" => pages_id,
        "MediaBox" => Object::Array(vec![0.into(), 0.into(), 595.into(), 842.into()]),
        "Resources" => dictionary! {
            "Font" => dictionary! { "F1" => font_bold, "F2" => font_regular },
        },
        "Contents" => content_id,
    });
    doc.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => Object::Array(vec![Object::Reference(page_id)]),
            "Count" => 1,
        }),
    );
    let catalog_id = doc.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    });
    doc.trailer.set("Root", catalog_id);
    doc.compress();
    doc.save(path).map_err(|e| e.to_string())?;
    Ok(())
}

fn default_output_dir() -> PathBuf {
    dirs::download_dir()
        .or_else(dirs::home_dir)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Ktool")
}
