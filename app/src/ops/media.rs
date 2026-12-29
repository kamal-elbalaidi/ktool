//! Video and audio conversion through a small FFmpeg adapter.
//!
//! Ktool is a Rust app; this module keeps the media engine at one narrow edge.
//! FFmpeg is looked up beside the executable, on PATH or through KTOOL_FFMPEG,
//! and installed once into the user's data folder when a media job first needs it.

use std::env;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::model::{JobSettings, Operation, OutputFormat};

use super::{unique_path, JobOutcome};

pub fn engine_available() -> bool {
    find_ffmpeg().is_some()
}

/// Decodes the first frame of a video (already turned upright the way the
/// saved output will be) into a small RGBA picture. The resize and rotate
/// editor uses it so the preview shows the chosen clip instead of a sample.
/// Returns `None` when the media engine is missing or the file has no picture.
pub fn first_frame(path: &Path, max_side: u32) -> Option<image::RgbaImage> {
    let ffmpeg = find_ffmpeg()?;
    if !path.is_file() {
        return None;
    }
    let max_side = max_side.clamp(64, 4096);
    let stamp = env::temp_dir();
    let stamp = stamp.join(format!(
        "ktool-frame-{}-{}.png",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    let filter = format!(
        "scale='min({max_side},iw)':'min({max_side},ih)':force_original_aspect_ratio=decrease"
    );
    let args: Vec<String> = vec![
        "-y".into(),
        "-hide_banner".into(),
        "-loglevel".into(),
        "error".into(),
        "-i".into(),
        path.to_string_lossy().into_owned(),
        "-frames:v".into(),
        "1".into(),
        "-an".into(),
        "-vf".into(),
        filter,
        "-f".into(),
        "image2".into(),
        "-c:v".into(),
        "png".into(),
        stamp.to_string_lossy().into_owned(),
    ];
    let frame = match run_ffmpeg(&ffmpeg, &args) {
        Ok(()) => image::ImageReader::open(&stamp)
            .ok()
            .and_then(|reader| reader.with_guessed_format().ok())
            .and_then(|reader| reader.decode().ok())
            .map(|decoded| decoded.to_rgba8()),
        Err(_) => None,
    };
    let _ = fs::remove_file(&stamp);
    frame
}

/// Encodes a still picture as a short H.264 clip. The demo batch uses it so
/// video screenshot checks run against a real video file and exercise the
/// same frame-decoding path a dropped video takes.
pub fn clip_from_image(image: &Path, out: &Path, seconds: f32) -> bool {
    let Some(ffmpeg) = find_ffmpeg() else {
        return false;
    };
    let args: Vec<String> = vec![
        "-y".into(),
        "-hide_banner".into(),
        "-loglevel".into(),
        "error".into(),
        "-loop".into(),
        "1".into(),
        "-framerate".into(),
        "12".into(),
        "-t".into(),
        format!("{seconds:.2}"),
        "-i".into(),
        image.to_string_lossy().into_owned(),
        "-vf".into(),
        "scale=trunc(iw/2)*2:trunc(ih/2)*2,format=yuv420p".into(),
        "-c:v".into(),
        "libx264".into(),
        "-preset".into(),
        "veryfast".into(),
        "-movflags".into(),
        "+faststart".into(),
        out.to_string_lossy().into_owned(),
    ];
    run_ffmpeg(&ffmpeg, &args).is_ok()
}

pub fn run(
    op: Operation,
    paths: &[PathBuf],
    settings: &JobSettings,
    progress: &dyn Fn(usize, usize, &str),
) -> JobOutcome {
    let ffmpeg = match find_ffmpeg() {
        Some(path) => path,
        None => {
            progress(0, paths.len().max(1), "Preparing media engine");
            match install_engine() {
                Ok(path) => path,
                Err(err) => {
                    return JobOutcome::failed(format!(
                        "Video and audio need the free FFmpeg engine. {err}"
                    ));
                }
            }
        }
    };

    match op {
        Operation::Convert => convert_each(&ffmpeg, paths, settings, progress),
        Operation::Resize => resize_each(&ffmpeg, paths, settings, progress),
        Operation::ExtractAudio => extract_each(&ffmpeg, paths, settings, progress),
        Operation::MergeMedia => merge(&ffmpeg, paths, settings, progress),
        _ => JobOutcome::failed("This action is not available for media.".to_owned()),
    }
}

fn find_ffmpeg() -> Option<PathBuf> {
    let name = if cfg!(windows) { "ffmpeg.exe" } else { "ffmpeg" };

    if let Ok(custom) = env::var("KTOOL_FFMPEG") {
        let path = PathBuf::from(custom);
        if path.is_file() {
            return Some(path);
        }
    }

    let mut candidates = Vec::new();
    if let Some(dir) = engine_dir() {
        candidates.push(dir.join(name));
    }
    if let Ok(exe) = env::current_exe()
        && let Some(dir) = exe.parent()
    {
        candidates.push(dir.join(name));
        candidates.push(dir.join("ffmpeg").join(name));
    }
    if let Ok(path) = env::var("PATH") {
        for dir in env::split_paths(&path) {
            candidates.push(dir.join(name));
        }
    }
    for dir in [
        r"C:\ffmpeg\bin",
        r"C:\ProgramData\chocolatey\bin",
        "/usr/bin",
        "/usr/local/bin",
        "/opt/homebrew/bin",
    ] {
        candidates.push(PathBuf::from(dir).join(name));
    }

    candidates.into_iter().find(|path| path.is_file())
}

/// Ktool keeps its own copy of FFmpeg in the user's data folder, so the app
/// still works when it is installed somewhere read-only.
fn engine_dir() -> Option<PathBuf> {
    dirs::data_local_dir().map(|dir| dir.join("Ktool").join("engine"))
}

fn install_engine() -> Result<PathBuf, String> {
    let destination = engine_dir().ok_or_else(|| "No writable data folder found.".to_owned())?;
    fs::create_dir_all(&destination).map_err(|e| e.to_string())?;

    let mut last_error = String::new();
    for (url, kind) in download_sources() {
        let archive = destination.join(match kind {
            Archive::Zip => "ffmpeg-download.zip",
            Archive::TarXz => "ffmpeg-download.tar.xz",
        });
        if let Err(err) = download(url, &archive) {
            last_error = err;
            continue;
        }

        let staging = destination.join("unpack");
        let _ = fs::remove_dir_all(&staging);
        fs::create_dir_all(&staging).map_err(|e| e.to_string())?;
        let extracted = match kind {
            Archive::Zip => unpack_zip(&archive, &staging),
            Archive::TarXz => unpack_tar_xz(&archive, &staging),
        };
        let _ = fs::remove_file(&archive);

        match extracted.and_then(|_| promote(&staging, &destination)) {
            Ok(()) => {
                let _ = fs::remove_dir_all(&staging);
                return find_ffmpeg().ok_or_else(|| {
                    "FFmpeg was downloaded but could not be found. Set KTOOL_FFMPEG to its path."
                        .to_owned()
                });
            }
            Err(err) => last_error = err,
        }
        let _ = fs::remove_dir_all(&staging);
    }

    Err(format!(
        "The media engine could not be downloaded. {last_error} Install FFmpeg or set KTOOL_FFMPEG to the full ffmpeg path."
    ))
}

#[derive(Clone, Copy)]
enum Archive {
    Zip,
    TarXz,
}

/// Official static builds, chosen per platform. The first source is tried,
/// then the rest, so one unavailable mirror does not disable media support.
fn download_sources() -> Vec<(&'static str, Archive)> {
    match (env::consts::OS, env::consts::ARCH) {
        ("windows", "aarch64") => vec![(
            "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-winarm64-gpl.zip",
            Archive::Zip,
        )],
        ("windows", _) => vec![
            (
                "https://github.com/GyanD/codexffmpeg/releases/download/7.1/ffmpeg-7.1-essentials_build.zip",
                Archive::Zip,
            ),
            (
                "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-gpl.zip",
                Archive::Zip,
            ),
        ],
        ("macos", "aarch64") => vec![(
            "https://www.osxexperts.net/ffmpeg91arm.zip",
            Archive::Zip,
        )],
        ("macos", _) => vec![(
            "https://ffmpeg.martin-riedl.de/download/macos/amd64/1789931006_9.0.2/ffmpeg.zip",
            Archive::Zip,
        )],
        ("linux", "aarch64") => vec![(
            "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-linuxarm64-gpl.tar.xz",
            Archive::TarXz,
        )],
        _ => vec![(
            "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-linux64-gpl.tar.xz",
            Archive::TarXz,
        )],
    }
}

fn download(url: &str, destination: &Path) -> Result<(), String> {
    let with_curl = Command::new("curl")
        .args(["-L", "--fail", "--silent", "--show-error", "--retry", "2", "-o"])
        .arg(destination)
        .arg(url)
        .status();
    if matches!(with_curl, Ok(status) if status.success()) {
        return Ok(());
    }

    #[cfg(windows)]
    {
        let script = format!(
            "$ProgressPreference='SilentlyContinue'; Invoke-WebRequest -Uri '{}' -OutFile '{}'",
            url.replace('\'', "''"),
            destination.to_string_lossy().replace('\'', "''")
        );
        let with_powershell = Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", &script])
            .status();
        if matches!(with_powershell, Ok(status) if status.success()) {
            return Ok(());
        }
    }

    #[cfg(not(windows))]
    {
        let with_wget = Command::new("wget")
            .arg("-q")
            .arg("-O")
            .arg(destination)
            .arg(url)
            .status();
        if matches!(with_wget, Ok(status) if status.success()) {
            return Ok(());
        }
    }

    Err(format!("Could not download {url}"))
}

fn unpack_zip(archive: &Path, destination: &Path) -> Result<(), String> {
    let file = File::open(archive).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    let wanted = if cfg!(windows) { "ffmpeg.exe" } else { "ffmpeg" };

    for index in 0..zip.len() {
        let mut entry = zip.by_index(index).map_err(|e| e.to_string())?;
        if entry.is_dir() {
            continue;
        }
        let matches = {
            let name = entry.name().map_err(|e| e.to_string())?;
            name.rsplit('/').next() == Some(wanted)
        };
        if !matches {
            continue;
        }
        let out = destination.join(wanted);
        let mut file = File::create(&out).map_err(|e| e.to_string())?;
        std::io::copy(&mut entry, &mut file).map_err(|e| e.to_string())?;
        make_executable(&out);
        return Ok(());
    }

    Err("The downloaded archive did not contain FFmpeg.".to_owned())
}

fn unpack_tar_xz(archive: &Path, destination: &Path) -> Result<(), String> {
    let status = Command::new("tar")
        .args(["-xJf"])
        .arg(archive)
        .arg("-C")
        .arg(destination)
        .status()
        .map_err(|e| e.to_string())?;
    if !status.success() {
        return Err("Could not unpack the FFmpeg archive.".to_owned());
    }
    Ok(())
}

fn promote(staging: &Path, destination: &Path) -> Result<(), String> {
    let wanted = if cfg!(windows) { "ffmpeg.exe" } else { "ffmpeg" };
    let found = find_named(staging, wanted)
        .ok_or_else(|| "The downloaded archive did not contain FFmpeg.".to_owned())?;
    let out = destination.join(wanted);
    fs::copy(found, &out).map_err(|e| e.to_string())?;
    make_executable(&out);
    Ok(())
}

fn find_named(dir: &Path, wanted: &str) -> Option<PathBuf> {
    let entries = fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_dir() {
            if let Some(found) = find_named(&path, wanted) {
                return Some(found);
            }
        } else if path.file_name().and_then(|name| name.to_str()) == Some(wanted) {
            return Some(path);
        }
    }
    None
}

fn make_executable(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(metadata) = fs::metadata(path) {
            let mut permissions = metadata.permissions();
            permissions.set_mode(0o755);
            let _ = fs::set_permissions(path, permissions);
        }
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
}

fn convert_each(
    ffmpeg: &Path,
    paths: &[PathBuf],
    settings: &JobSettings,
    progress: &dyn Fn(usize, usize, &str),
) -> JobOutcome {
    let mut outcome = JobOutcome {
        outputs: Vec::new(),
        errors: Vec::new(),
    };
    let total = paths.len();
    let format = normalize_format(settings.format, settings.operation);

    for (index, path) in paths.iter().enumerate() {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("media");
        progress(index, total, name);

        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("media");
        let out = unique_path(&settings.output_dir, stem, format.ext());
        let mut args = base_args(path);
        args.extend(metadata_args(settings));
        args.extend(codec_args(format, settings.quality, None));
        args.push(out.to_string_lossy().to_string());

        match run_ffmpeg(ffmpeg, &args) {
            Ok(()) => outcome.outputs.push(out),
            Err(err) => outcome.errors.push(format!("{name}: {err}")),
        }
    }
    outcome
}

/// Free video resize: the frame is mapped into the requested box before the
/// chosen codec encodes it. The output keeps the selected container format.
fn resize_each(
    ffmpeg: &Path,
    paths: &[PathBuf],
    settings: &JobSettings,
    progress: &dyn Fn(usize, usize, &str),
) -> JobOutcome {
    let mut outcome = JobOutcome {
        outputs: Vec::new(),
        errors: Vec::new(),
    };
    let total = paths.len();
    let format = normalize_format(settings.format, settings.operation);
    let mut filter = String::new();
    if settings.angle.abs() >= 0.5 {
        // Straighten the frame first, keep even sides for common pixel formats,
        // then map the turned picture into the requested box.
        let rad = settings.angle.to_radians();
        filter.push_str(&format!(
            "rotate={rad:.6}:ow=rotw({rad:.6}):oh=roth({rad:.6}):c=black,pad=ceil(iw/2)*2:ceil(ih/2)*2,"
        ));
    }
    filter.push_str(&scale_filter(&settings.resize));

    for (index, path) in paths.iter().enumerate() {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("video");
        progress(index, total, name);

        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("video");
        let (label_w, label_h) = match settings.resize.mode {
            crate::model::ResizeMode::Percent => {
                (format!("{}pct", settings.resize.percent), String::new())
            }
            _ => (
                settings.resize.width.to_string(),
                settings.resize.height.to_string(),
            ),
        };
        let suffix = if label_h.is_empty() {
            format!("{stem}_resized_{label_w}")
        } else {
            format!("{stem}_{label_w}x{label_h}")
        };
        let out = unique_path(&settings.output_dir, &suffix, format.ext());
        let mut args = base_args(path);
        args.extend(metadata_args(settings));
        args.extend(codec_args(format, settings.quality, Some(filter.clone())));
        args.push(out.to_string_lossy().to_string());

        match run_ffmpeg(ffmpeg, &args) {
            Ok(()) => outcome.outputs.push(out),
            Err(err) => outcome.errors.push(format!("{name}: {err}")),
        }
    }
    outcome
}

fn extract_each(
    ffmpeg: &Path,
    paths: &[PathBuf],
    settings: &JobSettings,
    progress: &dyn Fn(usize, usize, &str),
) -> JobOutcome {
    let mut outcome = JobOutcome {
        outputs: Vec::new(),
        errors: Vec::new(),
    };
    let total = paths.len();
    let format = if settings.format.is_audio() {
        settings.format
    } else {
        OutputFormat::Mp3
    };

    for (index, path) in paths.iter().enumerate() {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("video");
        progress(index, total, name);

        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("video");
        let out = unique_path(&settings.output_dir, &format!("{stem}_audio"), format.ext());
        let mut args = base_args(path);
        args.extend(metadata_args(settings));
        args.extend(audio_args(format, settings.quality));
        args.push(out.to_string_lossy().to_string());

        match run_ffmpeg(ffmpeg, &args) {
            Ok(()) => outcome.outputs.push(out),
            Err(err) => outcome.errors.push(format!("{name}: {err}")),
        }
    }
    outcome
}

fn merge(
    ffmpeg: &Path,
    paths: &[PathBuf],
    settings: &JobSettings,
    progress: &dyn Fn(usize, usize, &str),
) -> JobOutcome {
    let format = normalize_format(settings.format, settings.operation);
    let stem = if format.is_audio() { "ktool_audio" } else { "ktool_video" };
    let out = unique_path(&settings.output_dir, stem, format.ext());
    let list = settings
        .output_dir
        .join(format!(".ktool_concat_{}.txt", std::process::id()));

    let mut text = String::new();
    for (index, path) in paths.iter().enumerate() {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("media");
        progress(index, paths.len(), name);
        let path = path.to_string_lossy().replace('\\', "/");
        let escaped = path.replace('\'', "'\\''");
        text.push_str(&format!("file '{escaped}'\n"));
    }
    if let Err(err) = fs::write(&list, text) {
        return JobOutcome::failed(format!("Could not prepare the merge: {err}"));
    }

    let mut copy = vec![
        "-y".to_owned(),
        "-hide_banner".to_owned(),
        "-loglevel".to_owned(),
        "error".to_owned(),
        "-f".to_owned(),
        "concat".to_owned(),
        "-safe".to_owned(),
        "0".to_owned(),
        "-i".to_owned(),
        list.to_string_lossy().to_string(),
        "-c".to_owned(),
        "copy".to_owned(),
        out.to_string_lossy().to_string(),
    ];
    if settings.strip_metadata {
        copy.insert(1, "-map_metadata".to_owned());
        copy.insert(2, "-1".to_owned());
    }
    let copied = run_ffmpeg(ffmpeg, &copy);
    if copied.is_err() {
        let _ = fs::remove_file(&out);
        let mut retry = vec![
            "-y".to_owned(),
            "-hide_banner".to_owned(),
            "-loglevel".to_owned(),
            "error".to_owned(),
            "-f".to_owned(),
            "concat".to_owned(),
            "-safe".to_owned(),
            "0".to_owned(),
            "-i".to_owned(),
            list.to_string_lossy().to_string(),
        ];
        if format.is_audio() {
            retry.extend(audio_args(format, settings.quality));
        } else {
            retry.extend(codec_args(format, settings.quality, None));
        }
        retry.push(out.to_string_lossy().to_string());
        match run_ffmpeg(ffmpeg, &retry) {
            Ok(()) => {}
            Err(err) => {
                let _ = fs::remove_file(&list);
                return JobOutcome::failed(format!(
                    "The files could not be merged. Try converting them to the same format first. {err}"
                ));
            }
        }
    }
    let _ = fs::remove_file(&list);

    JobOutcome {
        outputs: vec![out],
        errors: Vec::new(),
    }
}

fn normalize_format(format: OutputFormat, op: Operation) -> OutputFormat {
    if op == Operation::ExtractAudio {
        return if format.is_audio() {
            format
        } else {
            OutputFormat::Mp3
        };
    }
    if format.is_audio() || format.is_video() {
        format
    } else {
        OutputFormat::Mp4
    }
}

fn base_args(input: &Path) -> Vec<String> {
    vec![
        "-y".to_owned(),
        "-hide_banner".to_owned(),
        "-loglevel".to_owned(),
        "error".to_owned(),
        "-i".to_owned(),
        input.to_string_lossy().to_string(),
    ]
}

fn metadata_args(settings: &JobSettings) -> Vec<String> {
    if settings.strip_metadata {
        strings(&[
            "-map_metadata",
            "-1",
            "-map_metadata:s:v",
            "-1",
            "-map_metadata:s:a",
            "-1",
            "-map_chapters",
            "-1",
        ])
    } else {
        Vec::new()
    }
}

/// Removes every tag from an audio or video container without re-encoding.
/// The stream copy is tried first; if the container refuses it, the built-in
/// codec defaults re-encode the stream cleanly instead.
pub fn strip_with_ffmpeg(input: &Path, out: &Path) -> Result<(), String> {
    let ffmpeg = match find_ffmpeg() {
        Some(path) => path,
        None => install_engine()?,
    };
    let mut args = base_args(input);
    args.extend(strings(&[
        "-map",
        "0:v?",
        "-map",
        "0:a?",
        "-c",
        "copy",
        "-map_metadata",
        "-1",
        "-map_metadata:s:v",
        "-1",
        "-map_metadata:s:a",
        "-1",
        "-map_chapters",
        "-1",
        "-fflags",
        "+bitexact",
    ]));
    args.push(out.to_string_lossy().to_string());
    if run_ffmpeg(&ffmpeg, &args).is_ok() {
        return Ok(());
    }
    let _ = fs::remove_file(out);
    let mut retry = base_args(input);
    retry.extend(strings(&[
        "-map_metadata",
        "-1",
        "-map_metadata:s:v",
        "-1",
        "-map_metadata:s:a",
        "-1",
        "-map_chapters",
        "-1",
    ]));
    retry.push(out.to_string_lossy().to_string());
    run_ffmpeg(&ffmpeg, &retry)
}

/// Builds the FFmpeg scale chain for a free resize. Sides are kept even so
/// common H.264 pixel formats accept the result.
fn scale_filter(resize: &crate::model::ResizeSettings) -> String {
    let w = (resize.width.clamp(2, 7680) / 2 * 2).max(2);
    let h = (resize.height.clamp(2, 7680) / 2 * 2).max(2);
    let p = resize.percent.clamp(1, 400);
    match resize.mode {
        crate::model::ResizeMode::Fit => format!(
            "scale={w}:{h}:force_original_aspect_ratio=decrease:force_divisible_by=2:flags=lanczos"
        ),
        crate::model::ResizeMode::Fill => format!(
            "scale={w}:{h}:force_original_aspect_ratio=increase:force_divisible_by=2:flags=lanczos,crop={w}:{h}"
        ),
        crate::model::ResizeMode::Stretch => format!("scale={w}:{h}:flags=lanczos"),
        crate::model::ResizeMode::Percent => format!(
            "scale=trunc(iw*{p}/100/2)*2:trunc(ih*{p}/100/2)*2:flags=lanczos"
        ),
    }
}

fn codec_args(format: OutputFormat, quality: u8, filter: Option<String>) -> Vec<String> {
    let crf = crf_for(quality);
    let bitrate = format!("{}k", 900 + quality.clamp(40, 100) as u16 * 12);
    let audio_bitrate = format!("{}k", 96 + quality.clamp(40, 100) as u16 * 2);
    let mut args = match format {
        OutputFormat::Mp4 | OutputFormat::M4v | OutputFormat::Mov | OutputFormat::Mkv
        | OutputFormat::Ts => {
            let mut args = strings(&[
                "-map", "0:v:0", "-map", "0:a?", "-c:v", "libx264", "-preset", "medium",
                "-crf", &crf, "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "160k",
            ]);
            if matches!(format, OutputFormat::Mp4 | OutputFormat::M4v | OutputFormat::Mov) {
                args.extend(strings(&["-movflags", "+faststart"]));
            }
            args
        }
        OutputFormat::Webm => strings(&[
            "-map", "0:v:0", "-map", "0:a?", "-c:v", "libvpx-vp9", "-crf", &crf, "-b:v", "0",
            "-c:a", "libopus", "-b:a", "128k",
        ]),
        OutputFormat::Avi => strings(&[
            "-map", "0:v:0", "-map", "0:a?", "-c:v", "mpeg4", "-vtag", "XVID", "-b:v", &bitrate,
            "-c:a", "libmp3lame", "-b:a", &audio_bitrate,
        ]),
        OutputFormat::Wmv => strings(&[
            "-map", "0:v:0", "-map", "0:a?", "-c:v", "wmv2", "-b:v", &bitrate,
            "-c:a", "wmav2", "-b:a", &audio_bitrate,
        ]),
        OutputFormat::Flv => strings(&[
            "-map", "0:v:0", "-map", "0:a?", "-c:v", "libx264", "-preset", "medium", "-crf",
            &crf, "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", &audio_bitrate,
        ]),
        OutputFormat::Mpeg => strings(&[
            "-map", "0:v:0", "-map", "0:a?", "-c:v", "mpeg2video", "-q:v",
            &format!("{}", 31 - (quality.clamp(40, 100) as i32 - 40) * 27 / 60),
            "-c:a", "mp2", "-b:a", "192k",
        ]),
        OutputFormat::Gif => {
            let chain = match &filter {
                Some(filter) => format!("{filter},fps=12"),
                None => "fps=12,scale=960:-1:flags=lanczos".to_owned(),
            };
            strings(&["-map", "0:v:0", "-vf", &chain, "-loop", "0", "-an"])
        }
        other if other.is_audio() => audio_args(other, quality),
        _ => Vec::new(),
    };
    if let Some(filter) = filter
        && !args.iter().any(|arg| arg == "-vf")
    {
        args.push("-vf".to_owned());
        args.push(filter);
    }
    args
}

fn audio_args(format: OutputFormat, quality: u8) -> Vec<String> {
    let bitrate = format!("{}k", 96 + (quality.clamp(40, 100) as u16 * 2));
    match format {
        OutputFormat::Mp3 => strings(&["-vn", "-c:a", "libmp3lame", "-b:a", &bitrate]),
        OutputFormat::Wav => strings(&["-vn", "-c:a", "pcm_s16le"]),
        OutputFormat::Flac => strings(&["-vn", "-c:a", "flac"]),
        OutputFormat::Ogg => strings(&["-vn", "-c:a", "libvorbis", "-q:a", "5"]),
        OutputFormat::M4a => strings(&["-vn", "-c:a", "aac", "-b:a", &bitrate]),
        OutputFormat::Aac => strings(&["-vn", "-c:a", "aac", "-b:a", &bitrate]),
        OutputFormat::Opus => strings(&["-vn", "-c:a", "libopus", "-b:a", &bitrate]),
        OutputFormat::Wma => strings(&["-vn", "-c:a", "wmav2", "-b:a", &bitrate]),
        OutputFormat::Aiff => strings(&["-vn", "-c:a", "pcm_s16be"]),
        OutputFormat::Alac => strings(&["-vn", "-c:a", "alac"]),
        OutputFormat::Ac3 => strings(&["-vn", "-c:a", "ac3", "-b:a", "192k"]),
        _ => Vec::new(),
    }
}

fn crf_for(quality: u8) -> String {
    let quality = quality.clamp(40, 100) as i32;
    let crf = 32 - (quality - 40) * 14 / 60;
    crf.clamp(18, 32).to_string()
}

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_owned()).collect()
}

fn run_ffmpeg(ffmpeg: &Path, args: &[String]) -> Result<(), String> {
    let mut command = Command::new(ffmpeg);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    let output = command.output().map_err(|e| e.to_string())?;
    if output.status.success() {
        return Ok(());
    }
    let message = String::from_utf8_lossy(&output.stderr);
    let message = message.trim();
    let short: String = message.chars().rev().take(420).collect::<String>().chars().rev().collect();
    if short.is_empty() {
        Err(format!("FFmpeg exited with {}", output.status))
    } else {
        Err(short)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn generate_clip(ffmpeg: &Path, out: &Path) {
        let args: Vec<String> = [
            "-y",
            "-hide_banner",
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=320x240:rate=12:duration=1",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:duration=1",
            "-shortest",
            "-c:v",
            "libx264",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            out.to_string_lossy().as_ref(),
        ]
        .iter()
        .map(|value| (*value).to_owned())
        .collect();
        run_ffmpeg(ffmpeg, &args).unwrap();
    }

    #[test]
    fn first_frame_decodes_the_real_video() {
        let ffmpeg = match find_ffmpeg() {
            Some(path) => path,
            None => return,
        };
        let root = std::env::temp_dir().join(format!("ktool-frame-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let clip = root.join("clip.mp4");
        generate_clip(&ffmpeg, &clip);

        let frame = first_frame(&clip, 960).expect("the first frame should decode");
        assert_eq!(frame.dimensions(), (320, 240));
        let first = *frame.get_pixel(0, 0);
        assert!(
            frame.pixels().any(|pixel| *pixel != first),
            "the decoded frame should carry picture data, not a flat fill"
        );
        // A missing file gives nothing back instead of panicking.
        assert!(first_frame(&root.join("missing.mp4"), 960).is_none());
        let _ = fs::remove_dir_all(&root);
    }

    fn settings(dir: &Path, operation: Operation, format: OutputFormat) -> JobSettings {
        fs::create_dir_all(dir).unwrap();
        JobSettings {
            operation,
            format,
            quality: 80,
            strip_metadata: false,
            output_dir: dir.to_path_buf(),
            text_format: crate::model::TextFormat::Txt,
            resize: crate::model::ResizeSettings {
                mode: crate::model::ResizeMode::Stretch,
                width: 160,
                height: 120,
                percent: 50,
            },
            rotate_deg: 90,
            angle: 0.0,
        }
    }

    #[test]
    fn media_pipeline() {
        let ffmpeg = match find_ffmpeg() {
            Some(path) => path,
            None => return,
        };
        let root = std::env::temp_dir().join(format!("ktool-media-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("in")).unwrap();

        let first = root.join("in").join("clip.mp4");
        let second = root.join("in").join("clip-2.mp4");
        generate_clip(&ffmpeg, &first);
        fs::copy(&first, &second).unwrap();

        let convert_dir = root.join("convert");
        let outcome = run(
            Operation::Convert,
            &[first.clone()],
            &settings(&convert_dir, Operation::Convert, OutputFormat::Mp4),
            &|_, _, _| {},
        );
        assert!(outcome.errors.is_empty(), "{:?}", outcome.errors);
        assert!(outcome.outputs[0].metadata().unwrap().len() > 1_000);

        let resize_dir = root.join("resize");
        let outcome = run(
            Operation::Resize,
            &[first.clone()],
            &settings(&resize_dir, Operation::Resize, OutputFormat::Mp4),
            &|_, _, _| {},
        );
        assert!(outcome.errors.is_empty(), "{:?}", outcome.errors);
        assert!(outcome.outputs[0].metadata().unwrap().len() > 1_000);
        let probe = Command::new(&ffmpeg)
            .args(["-hide_banner", "-i"])
            .arg(&outcome.outputs[0])
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&probe.stderr);
        assert!(text.contains("160x120"), "resized frame was not 160x120: {text}");

        let audio_dir = root.join("audio");
        let outcome = run(
            Operation::ExtractAudio,
            &[first.clone()],
            &settings(&audio_dir, Operation::ExtractAudio, OutputFormat::Mp3),
            &|_, _, _| {},
        );
        assert!(outcome.errors.is_empty(), "{:?}", outcome.errors);
        assert!(outcome.outputs[0].metadata().unwrap().len() > 500);

        let merge_dir = root.join("merge");
        let outcome = run(
            Operation::MergeMedia,
            &[first, second],
            &settings(&merge_dir, Operation::MergeMedia, OutputFormat::Mp4),
            &|_, _, _| {},
        );
        assert!(outcome.errors.is_empty(), "{:?}", outcome.errors);
        assert!(outcome.outputs[0].metadata().unwrap().len() > 1_000);

        let _ = fs::remove_dir_all(&root);
    }
}
