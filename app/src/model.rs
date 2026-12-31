//! Domain model: files, formats, operations, persisted preferences and log entries.

use std::path::{Path, PathBuf};

use crate::theme::{Accent, ThemeMode};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FileKind {
    Image,
    Video,
    Audio,
    Pdf,
    Archive,
    Text,
    Other,
}

impl FileKind {
    pub fn from_path(path: &Path) -> Self {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        match ext.as_str() {
            "png" | "jpg" | "jpeg" | "jpe" | "jfif" | "webp" | "bmp" | "tif" | "tiff" | "gif"
            | "ico" | "tga" | "qoi" | "ppm" | "pgm" | "pbm" | "pnm" | "ff" | "dds" | "avif"
            | "hdr" | "exr" | "apng" => Self::Image,
            "mp4" | "m4v" | "mov" | "mkv" | "webm" | "avi" | "mpg" | "mpeg" | "wmv" | "flv"
            | "3gp" | "ogv" | "m2ts" | "mts" | "vob" | "asf" | "f4v" | "ts" => Self::Video,
            "mp3" | "wav" | "flac" | "ogg" | "oga" | "m4a" | "aac" | "opus" | "wma" | "aif"
            | "aiff" | "alac" | "ac3" | "mka" | "au" | "caf" | "amr" => Self::Audio,
            "pdf" => Self::Pdf,
            "zip" | "rar" | "7z" | "tar" | "gz" | "bz2" | "xz" => Self::Archive,
            "txt" | "md" | "markdown" | "csv" | "json" | "rtf" => Self::Text,
            _ => Self::Other,
        }
    }

    pub fn tag(self) -> &'static str {
        match self {
            Self::Image => "IMG",
            Self::Video => "VID",
            Self::Audio => "AUD",
            Self::Pdf => "PDF",
            Self::Archive => "ZIP",
            Self::Text => "TXT",
            Self::Other => "BIN",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Image => "Image",
            Self::Video => "Video",
            Self::Audio => "Audio",
            Self::Pdf => "PDF document",
            Self::Archive => "Archive",
            Self::Text => "Text",
            Self::Other => "File",
        }
    }
}

#[derive(Clone)]
pub struct FileItem {
    pub path: PathBuf,
    pub name: String,
    pub size: u64,
    pub kind: FileKind,
    pub detail: String,
}

impl FileItem {
    pub fn from_path(path: PathBuf) -> Self {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("Untitled")
            .to_owned();
        let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        let kind = FileKind::from_path(&path);
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or_default()
            .to_ascii_uppercase();
        let detail = match kind {
            FileKind::Image => image::image_dimensions(&path)
                .map(|(w, h)| format!("{w} × {h} px"))
                .unwrap_or_else(|_| "Image".to_owned()),
            FileKind::Video => format!("{ext} video"),
            FileKind::Audio => format!("{ext} audio"),
            FileKind::Pdf => lopdf::Document::load(&path)
                .ok()
                .map(|doc| match doc.get_pages().len() {
                    1 => "1 page".to_owned(),
                    n => format!("{n} pages"),
                })
                .unwrap_or_else(|| "PDF document".to_owned()),
            FileKind::Archive => "Archive".to_owned(),
            FileKind::Text => "Text".to_owned(),
            FileKind::Other => "File".to_owned(),
        };
        Self {
            path,
            name,
            size,
            kind,
            detail,
        }
    }
}

pub fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    if value >= 100.0 {
        format!("{value:.0} {}", UNITS[unit])
    } else if value >= 10.0 {
        format!("{value:.1} {}", UNITS[unit])
    } else {
        format!("{value:.2} {}", UNITS[unit])
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Operation {
    Convert,
    Compress,
    Resize,
    ToPdf,
    MergeMedia,
    ExtractAudio,
    MergePdf,
    SplitPdf,
    ExtractText,
    Zip,
    PdfToImages,
    RotatePdf,
    StripMetadata,
}

impl Operation {
    pub fn needs_two(self) -> bool {
        matches!(self, Self::MergeMedia | Self::MergePdf)
    }

    /// True when the job writes one file per input.
    pub fn per_file(self) -> bool {
        !matches!(
            self,
            Self::ToPdf | Self::MergeMedia | Self::MergePdf | Self::Zip
        )
    }
}

/// How a free resize maps the source frame into the requested box.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum ResizeMode {
    /// Keep every pixel visible, fitting inside the box.
    Fit,
    /// Cover the box, crop the overflow around the centre.
    Fill,
    /// Force the exact width and height, ignoring proportions.
    Stretch,
    /// Scale by a percentage of the source size.
    Percent,
}

impl ResizeMode {
    pub fn all() -> [Self; 4] {
        [Self::Fit, Self::Fill, Self::Stretch, Self::Percent]
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Fit => "resize.fit",
            Self::Fill => "resize.fill",
            Self::Stretch => "resize.stretch",
            Self::Percent => "resize.percent",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ResizeSettings {
    pub mode: ResizeMode,
    pub width: u32,
    pub height: u32,
    pub percent: u32,
}

impl Default for ResizeSettings {
    fn default() -> Self {
        Self {
            mode: ResizeMode::Fit,
            width: 1920,
            height: 1080,
            percent: 50,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum TextFormat {
    Txt,
    Markdown,
    Csv,
    Json,
}

impl TextFormat {
    pub fn all() -> [Self; 4] {
        [Self::Txt, Self::Markdown, Self::Csv, Self::Json]
    }

    pub fn ext(self) -> &'static str {
        match self {
            Self::Txt => "txt",
            Self::Markdown => "md",
            Self::Csv => "csv",
            Self::Json => "json",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Txt => "TXT",
            Self::Markdown => "MD",
            Self::Csv => "CSV",
            Self::Json => "JSON",
        }
    }
}

impl Default for TextFormat {
    fn default() -> Self {
        Self::Txt
    }
}

/// Every output Ktool can write. One enum keeps format chips, saved
/// preferences and the conversion modules speaking the same language.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum OutputFormat {
    // Images
    Png,
    Jpeg,
    Webp,
    Bmp,
    Tiff,
    Gif,
    Ico,
    Tga,
    Qoi,
    Pnm,
    Farbfeld,
    Dds,
    // Video
    Mp4,
    Mkv,
    Mov,
    Webm,
    Avi,
    Wmv,
    Flv,
    Mpeg,
    M4v,
    Ts,
    // Audio
    Mp3,
    Wav,
    Flac,
    Ogg,
    M4a,
    Aac,
    Opus,
    Wma,
    Aiff,
    Alac,
    Ac3,
    // Documents
    Pdf,
}

impl OutputFormat {
    pub fn ext(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
            Self::Webp => "webp",
            Self::Bmp => "bmp",
            Self::Tiff => "tif",
            Self::Gif => "gif",
            Self::Ico => "ico",
            Self::Tga => "tga",
            Self::Qoi => "qoi",
            Self::Pnm => "pnm",
            Self::Farbfeld => "ff",
            Self::Dds => "dds",
            Self::Mp4 => "mp4",
            Self::Mkv => "mkv",
            Self::Mov => "mov",
            Self::Webm => "webm",
            Self::Avi => "avi",
            Self::Wmv => "wmv",
            Self::Flv => "flv",
            Self::Mpeg => "mpg",
            Self::M4v => "m4v",
            Self::Ts => "ts",
            Self::Mp3 => "mp3",
            Self::Wav => "wav",
            Self::Flac => "flac",
            Self::Ogg => "ogg",
            Self::M4a => "m4a",
            Self::Aac => "aac",
            Self::Opus => "opus",
            Self::Wma => "wma",
            Self::Aiff => "aiff",
            Self::Alac => "m4a",
            Self::Ac3 => "ac3",
            Self::Pdf => "pdf",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Png => "PNG",
            Self::Jpeg => "JPG",
            Self::Webp => "WEBP",
            Self::Bmp => "BMP",
            Self::Tiff => "TIF",
            Self::Gif => "GIF",
            Self::Ico => "ICO",
            Self::Tga => "TGA",
            Self::Qoi => "QOI",
            Self::Pnm => "PNM",
            Self::Farbfeld => "FF",
            Self::Dds => "DDS",
            Self::Mp4 => "MP4",
            Self::Mkv => "MKV",
            Self::Mov => "MOV",
            Self::Webm => "WEBM",
            Self::Avi => "AVI",
            Self::Wmv => "WMV",
            Self::Flv => "FLV",
            Self::Mpeg => "MPG",
            Self::M4v => "M4V",
            Self::Ts => "TS",
            Self::Mp3 => "MP3",
            Self::Wav => "WAV",
            Self::Flac => "FLAC",
            Self::Ogg => "OGG",
            Self::M4a => "M4A",
            Self::Aac => "AAC",
            Self::Opus => "OPUS",
            Self::Wma => "WMA",
            Self::Aiff => "AIFF",
            Self::Alac => "ALAC",
            Self::Ac3 => "AC3",
            Self::Pdf => "PDF",
        }
    }

    pub fn is_image(self) -> bool {
        matches!(
            self,
            Self::Png
                | Self::Jpeg
                | Self::Webp
                | Self::Bmp
                | Self::Tiff
                | Self::Gif
                | Self::Ico
                | Self::Tga
                | Self::Qoi
                | Self::Pnm
                | Self::Farbfeld
                | Self::Dds
        )
    }

    pub fn is_video(self) -> bool {
        matches!(
            self,
            Self::Mp4
                | Self::Mkv
                | Self::Mov
                | Self::Webm
                | Self::Avi
                | Self::Wmv
                | Self::Flv
                | Self::Mpeg
                | Self::M4v
                | Self::Ts
                | Self::Gif
        )
    }

    pub fn is_audio(self) -> bool {
        matches!(
            self,
            Self::Mp3
                | Self::Wav
                | Self::Flac
                | Self::Ogg
                | Self::M4a
                | Self::Aac
                | Self::Opus
                | Self::Wma
                | Self::Aiff
                | Self::Alac
                | Self::Ac3
        )
    }

    /// WebP and the image formats Ktool writes are lossless in this build;
    /// the lossy ones show a quality control.
    pub fn is_lossy(self) -> bool {
        matches!(
            self,
            Self::Jpeg
                | Self::Mp4
                | Self::Mkv
                | Self::Mov
                | Self::Webm
                | Self::Gif
                | Self::Avi
                | Self::Wmv
                | Self::Flv
                | Self::Mpeg
                | Self::M4v
                | Self::Ts
                | Self::Mp3
                | Self::Ogg
                | Self::M4a
                | Self::Aac
                | Self::Opus
                | Self::Wma
                | Self::Ac3
        )
    }

    pub fn image_formats() -> &'static [OutputFormat] {
        &[
            Self::Png,
            Self::Jpeg,
            Self::Webp,
            Self::Bmp,
            Self::Tiff,
            Self::Gif,
            Self::Ico,
            Self::Tga,
            Self::Qoi,
            Self::Pnm,
            Self::Farbfeld,
            Self::Dds,
        ]
    }

    pub fn video_formats() -> &'static [OutputFormat] {
        &[
            Self::Mp4,
            Self::Mkv,
            Self::Mov,
            Self::Webm,
            Self::Avi,
            Self::Wmv,
            Self::Flv,
            Self::Mpeg,
            Self::M4v,
            Self::Ts,
            Self::Gif,
        ]
    }

    pub fn audio_formats() -> &'static [OutputFormat] {
        &[
            Self::Mp3,
            Self::Wav,
            Self::Flac,
            Self::Ogg,
            Self::M4a,
            Self::Aac,
            Self::Opus,
            Self::Wma,
            Self::Aiff,
            Self::Alac,
            Self::Ac3,
        ]
    }
}

impl Default for OutputFormat {
    fn default() -> Self {
        Self::Jpeg
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab {
    Images,
    Video,
    Audio,
    Documents,
}

impl Tab {
    pub fn all() -> [Self; 4] {
        [Self::Images, Self::Video, Self::Audio, Self::Documents]
    }

    pub fn index(self) -> usize {
        match self {
            Self::Images => 0,
            Self::Video => 1,
            Self::Audio => 2,
            Self::Documents => 3,
        }
    }

    pub fn file_kind(self) -> Option<FileKind> {
        match self {
            Self::Images => Some(FileKind::Image),
            Self::Video => Some(FileKind::Video),
            Self::Audio => Some(FileKind::Audio),
            Self::Documents => None,
        }
    }

    pub fn accepts(self, kind: FileKind) -> bool {
        match self {
            Self::Images => kind == FileKind::Image,
            Self::Video => kind == FileKind::Video,
            Self::Audio => kind == FileKind::Audio,
            Self::Documents => matches!(kind, FileKind::Pdf | FileKind::Text | FileKind::Archive),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum View {
    Studio,
    Print,
    Tools,
    Activity,
    Notifications,
    Settings,
}

#[derive(Clone)]
pub struct JobSettings {
    pub operation: Operation,
    pub format: OutputFormat,
    pub quality: u8,
    pub strip_metadata: bool,
    pub output_dir: PathBuf,
    pub text_format: TextFormat,
    pub resize: ResizeSettings,
    pub rotate_deg: u16,
    /// Free rotation in degrees, clockwise, for images and video.
    pub angle: f32,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Prefs {
    pub lang: crate::i18n::Lang,
    pub theme: ThemeMode,
    #[serde(default)]
    pub accent: Accent,
    pub output_dir: String,
    pub quality: u8,
    pub strip_metadata: bool,
    #[serde(default = "default_image_format")]
    pub format_image: OutputFormat,
    #[serde(default = "default_video_format")]
    pub format_video: OutputFormat,
    #[serde(default = "default_audio_format")]
    pub format_audio: OutputFormat,
    #[serde(default = "default_text_format")]
    pub text_format: TextFormat,
    #[serde(default = "default_resize_mode")]
    pub resize_mode: ResizeMode,
    #[serde(default = "default_resize_width")]
    pub resize_width: u32,
    #[serde(default = "default_resize_height")]
    pub resize_height: u32,
    #[serde(default = "default_resize_percent")]
    pub resize_percent: u32,
    #[serde(default = "default_pdf_image_format")]
    pub format_pdf_image: OutputFormat,
    #[serde(default = "default_rotate")]
    pub rotate_deg: u16,
    #[serde(default)]
    pub angle: f32,
    #[serde(default = "default_font_scale")]
    pub font_scale: f32,
    /// Printer chosen in the Print view; `None` follows the system default.
    #[serde(default)]
    pub printer: Option<String>,
    /// Last inner window size, in native logical points, restored on launch.
    #[serde(default)]
    pub window_size: Option<[u32; 2]>,
}

/// Default window size, in native logical points.
pub const DEFAULT_WINDOW: [f32; 2] = [480.0, 700.0];

/// Smallest window Ktool lays out for, in native logical points. The header
/// bar (brand, five tabs, bell) and every view still fit at this size.
pub const MIN_WINDOW: [f32; 2] = [380.0, 520.0];

fn default_font_scale() -> f32 {
    1.0
}

/// The text-size choices offered in Settings (Small, Normal, Large, XL).
pub const FONT_SCALES: [f32; 4] = [0.95, 1.0, 1.1, 1.2];

/// Snaps a saved or newly picked scale to the closest offered step.
pub fn snap_font_scale(value: f32) -> f32 {
    if !value.is_finite() {
        return 1.0;
    }
    FONT_SCALES
        .into_iter()
        .min_by(|a, b| {
            (a - value)
                .abs()
                .partial_cmp(&(b - value).abs())
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .unwrap_or(1.0)
}

fn default_pdf_image_format() -> OutputFormat {
    OutputFormat::Png
}

fn default_rotate() -> u16 {
    90
}

fn default_image_format() -> OutputFormat {
    OutputFormat::Jpeg
}

fn default_video_format() -> OutputFormat {
    OutputFormat::Mp4
}

fn default_audio_format() -> OutputFormat {
    OutputFormat::Mp3
}

fn default_text_format() -> TextFormat {
    TextFormat::Txt
}

fn default_resize_mode() -> ResizeMode {
    ResizeMode::Fit
}

fn default_resize_width() -> u32 {
    1920
}

fn default_resize_height() -> u32 {
    1080
}

fn default_resize_percent() -> u32 {
    50
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            lang: crate::i18n::Lang::En,
            theme: ThemeMode::Light,
            accent: Accent::Ultramarine,
            output_dir: String::new(),
            quality: 82,
            strip_metadata: true,
            format_image: OutputFormat::Jpeg,
            format_video: OutputFormat::Mp4,
            format_audio: OutputFormat::Mp3,
            text_format: TextFormat::Txt,
            resize_mode: ResizeMode::Fit,
            resize_width: 1920,
            resize_height: 1080,
            resize_percent: 50,
            format_pdf_image: OutputFormat::Png,
            rotate_deg: 90,
            angle: 0.0,
            font_scale: 1.0,
            printer: None,
            window_size: None,
        }
    }
}

#[derive(Clone)]
pub struct LogEntry {
    pub title: String,
    pub detail: String,
    pub time: String,
    pub ok: bool,
}

pub fn demo_files(tab: Tab) -> Vec<FileItem> {
    match tab {
        Tab::Images => vec![
            demo(
                r"C:\Pictures\forest_light.jpg",
                "forest_light.jpg",
                5_033_164,
                FileKind::Image,
                "3840 × 2160 px",
            ),
            demo(
                r"C:\Pictures\studio_still.png",
                "studio_still.png",
                2_412_544,
                FileKind::Image,
                "2400 × 1600 px",
            ),
            demo(
                r"C:\Pictures\cover_art.webp",
                "cover_art.webp",
                1_138_688,
                FileKind::Image,
                "1800 × 1800 px",
            ),
        ],
        Tab::Video => vec![
            demo(
                r"C:\Media\city_walk.mp4",
                "city_walk.mp4",
                84_934_656,
                FileKind::Video,
                "MP4 video · 0:42",
            ),
            demo(
                r"C:\Media\product_demo.mov",
                "product_demo.mov",
                142_606_336,
                FileKind::Video,
                "MOV video · 1:18",
            ),
            demo(
                r"C:\Media\teaser.webm",
                "teaser.webm",
                38_797_312,
                FileKind::Video,
                "WEBM video · 0:24",
            ),
        ],
        Tab::Audio => vec![
            demo(
                r"C:\Media\episode_01.mp3",
                "episode_01.mp3",
                9_437_184,
                FileKind::Audio,
                "MP3 audio · 6:24",
            ),
            demo(
                r"C:\Media\ambient_take.wav",
                "ambient_take.wav",
                31_457_280,
                FileKind::Audio,
                "WAV audio · 2:58",
            ),
            demo(
                r"C:\Media\voice_note.m4a",
                "voice_note.m4a",
                4_194_304,
                FileKind::Audio,
                "M4A audio · 1:12",
            ),
        ],
        Tab::Documents => vec![
            demo(
                r"C:\Documents\project_brief.pdf",
                "project_brief.pdf",
                3_774_873,
                FileKind::Pdf,
                "12 pages",
            ),
            demo(
                r"C:\Documents\contract.pdf",
                "contract.pdf",
                1_048_576,
                FileKind::Pdf,
                "4 pages",
            ),
            demo(
                r"C:\Documents\notes.md",
                "notes.md",
                18_432,
                FileKind::Text,
                "Text",
            ),
        ],
    }
}

fn demo(path: &str, name: &str, size: u64, kind: FileKind, detail: &str) -> FileItem {
    FileItem {
        path: PathBuf::from(path),
        name: name.to_owned(),
        size,
        kind,
        detail: detail.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn font_scale_snaps_to_the_offered_steps() {
        assert_eq!(snap_font_scale(1.0), 1.0);
        assert_eq!(snap_font_scale(1.18), 1.2);
        assert_eq!(snap_font_scale(1.07), 1.1);
        assert_eq!(snap_font_scale(0.9), 0.95);
        assert_eq!(snap_font_scale(3.0), 1.2);
        assert_eq!(snap_font_scale(f32::NAN), 1.0);
    }
}
