//! Image conversion, compression, free resizing and image-to-PDF.

use std::fs::File;
use std::path::{Path, PathBuf};

use image::DynamicImage;
use image::ImageFormat;
use image::RgbImage;
use lopdf::{dictionary, Document, Object, Stream};

use crate::model::{JobSettings, Operation, OutputFormat, ResizeMode, ResizeSettings};

use super::{unique_path, JobOutcome};

pub fn run(
    op: Operation,
    paths: &[PathBuf],
    settings: &JobSettings,
    progress: &dyn Fn(usize, usize, &str),
) -> JobOutcome {
    match op {
        Operation::Convert | Operation::Compress | Operation::Resize => {
            run_each(op, paths, settings, progress)
        }
        Operation::ToPdf => to_pdf(paths, settings, progress),
        _ => JobOutcome::failed("This action is not available for images.".to_owned()),
    }
}

fn run_each(
    op: Operation,
    paths: &[PathBuf],
    settings: &JobSettings,
    progress: &dyn Fn(usize, usize, &str),
) -> JobOutcome {
    let mut outcome = JobOutcome {
        outputs: Vec::new(),
        errors: Vec::new(),
    };
    let total = paths.len();

    for (index, path) in paths.iter().enumerate() {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("image");
        progress(index, total, name);

        match process_image(op, path, settings) {
            Ok(out) => outcome.outputs.push(out),
            Err(err) => outcome.errors.push(format!("{name}: {err}")),
        }
    }

    outcome
}

fn process_image(op: Operation, path: &Path, settings: &JobSettings) -> Result<PathBuf, String> {
    let reader = image::ImageReader::open(path)
        .map_err(|e| e.to_string())?
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    let mut image = reader.decode().map_err(|e| e.to_string())?;

    // Compressing always re-encodes as JPEG: the quality setting only has an
    // effect on lossy formats, and lossless ones would grow the file instead.
    let format = if op == Operation::Compress {
        OutputFormat::Jpeg
    } else if settings.format.is_image() {
        settings.format
    } else {
        OutputFormat::Jpeg
    };

    if op == Operation::Resize {
        image = apply_resize(image, &settings.resize)?;
        if settings.angle.abs() >= 0.5 {
            image = rotate_free(&image, settings.angle);
        }
    }

    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("image");
    let stem = match op {
        Operation::Compress => format!("{stem}_compressed"),
        Operation::Resize => format!("{stem}_{}x{}", image.width(), image.height()),
        _ => stem.to_owned(),
    };
    let out = unique_path(&settings.output_dir, &stem, format.ext());
    save_image(&image, format, settings.quality, &out)?;
    Ok(out)
}

/// Dimensions produced by the resize step before any rotation:
/// `(scaled_w, scaled_h, output_w, output_h)`. `scaled_*` are the sides of the
/// scaled frame; `output_*` are the sides after Fill's centre crop. Both the
/// real job and the live preview read these numbers, so a preview can never
/// promise a size the saved file does not have.
pub fn resize_steps(src_w: u32, src_h: u32, resize: &ResizeSettings) -> (u32, u32, u32, u32) {
    let width = src_w.max(1);
    let height = src_h.max(1);
    let target_w = resize.width.clamp(1, 16_384);
    let target_h = resize.height.clamp(1, 16_384);
    let percent = resize.percent.clamp(1, 400);

    match resize.mode {
        ResizeMode::Fit => {
            let scale = (target_w as f64 / width as f64).min(target_h as f64 / height as f64);
            let w = (width as f64 * scale).round().max(1.0) as u32;
            let h = (height as f64 * scale).round().max(1.0) as u32;
            let (w, h) = (w.min(target_w).max(1), h.min(target_h).max(1));
            (w, h, w, h)
        }
        ResizeMode::Fill => {
            let scale = (target_w as f64 / width as f64).max(target_h as f64 / height as f64);
            let w = (width as f64 * scale).round().max(1.0) as u32;
            let h = (height as f64 * scale).round().max(1.0) as u32;
            (w, h, target_w.min(w).max(1), target_h.min(h).max(1))
        }
        ResizeMode::Stretch => (target_w, target_h, target_w, target_h),
        ResizeMode::Percent => {
            let w = ((width as u64 * percent as u64) / 100).max(1) as u32;
            let h = ((height as u64 * percent as u64) / 100).max(1) as u32;
            (w, h, w, h)
        }
    }
}

/// The pixel size the resize step alone will produce for a source frame.
pub fn resized_dimensions(src_w: u32, src_h: u32, resize: &ResizeSettings) -> (u32, u32) {
    let (_, _, out_w, out_h) = resize_steps(src_w, src_h, resize);
    (out_w, out_h)
}

/// Normalises an angle to (-180, 180], the range `rotate_free` works in.
pub fn normalized_angle(degrees: f32) -> f32 {
    let mut deg = degrees % 360.0;
    if deg > 180.0 {
        deg -= 360.0;
    }
    if deg < -180.0 {
        deg += 360.0;
    }
    deg
}

/// The canvas size the saved picture will have after `rotate_free` turns a
/// frame of `width × height` by `degrees`. Quarter and half turns keep exact
/// sides; any other angle grows the canvas to hold every corner.
pub fn rotated_dimensions(width: u32, height: u32, degrees: f32) -> (u32, u32) {
    let (width, height) = (width.max(1), height.max(1));
    let deg = normalized_angle(degrees);
    if deg.abs() < 0.5 {
        return (width, height);
    }
    if (deg - 90.0).abs() < 0.5 || (deg + 90.0).abs() < 0.5 {
        return (height, width);
    }
    if (deg.abs() - 180.0).abs() < 0.5 {
        return (width, height);
    }
    let (sin, cos) = deg.to_radians().sin_cos();
    let (wf, hf) = (width as f32, height as f32);
    let out_w = (wf * cos.abs() + hf * sin.abs()).ceil().max(1.0) as u32;
    let out_h = (wf * sin.abs() + hf * cos.abs()).ceil().max(1.0) as u32;
    (out_w, out_h.max(1))
}

/// Final pixel size of a resized picture after the free rotation.
pub fn output_dimensions(src_w: u32, src_h: u32, resize: &ResizeSettings, angle: f32) -> (u32, u32) {
    let (out_w, out_h) = resized_dimensions(src_w, src_h, resize);
    rotated_dimensions(out_w, out_h, angle)
}

/// Maps a decoded frame into the requested width and height. Fit keeps the
/// whole picture, Fill crops around the centre, Stretch accepts distortion and
/// Percent scales by a share of the source size.
pub fn apply_resize(image: DynamicImage, resize: &ResizeSettings) -> Result<DynamicImage, String> {
    let (width, height) = (image.width().max(1), image.height().max(1));
    let (new_w, new_h, crop_w, crop_h) = resize_steps(width, height, resize);

    let scaled = image.resize_exact(new_w, new_h, image::imageops::FilterType::Lanczos3);
    if resize.mode != ResizeMode::Fill {
        return Ok(scaled);
    }
    let crop_w = crop_w.min(scaled.width());
    let crop_h = crop_h.min(scaled.height());
    let x = (scaled.width() - crop_w) / 2;
    let y = (scaled.height() - crop_h) / 2;
    Ok(scaled.crop_imm(x, y, crop_w, crop_h))
}

/// Turns a picture clockwise by any angle around its centre. The canvas grows
/// to hold every corner and new pixels stay transparent, which JPEG flattens
/// onto white when saving. Quarter turns use the exact lossless fast path.
pub fn rotate_free(image: &DynamicImage, degrees: f32) -> DynamicImage {
    let deg = normalized_angle(degrees);
    if deg.abs() < 0.5 {
        return image.clone();
    }
    if (deg - 90.0).abs() < 0.5 {
        return DynamicImage::ImageRgba8(image::imageops::rotate90(&image.to_rgba8()));
    }
    if (deg + 180.0).abs() < 0.5 || (deg - 180.0).abs() < 0.5 {
        return DynamicImage::ImageRgba8(image::imageops::rotate180(&image.to_rgba8()));
    }
    if (deg + 90.0).abs() < 0.5 {
        return DynamicImage::ImageRgba8(image::imageops::rotate270(&image.to_rgba8()));
    }

    let rgba = image.to_rgba8();
    let (w, h) = rgba.dimensions();
    let (wf, hf) = (w as f32, h as f32);
    let (sin, cos) = deg.to_radians().sin_cos();
    let out_w = (wf * cos.abs() + hf * sin.abs()).ceil().max(1.0) as u32;
    let out_h = (wf * sin.abs() + hf * cos.abs()).ceil().max(1.0) as u32;
    let cx = (wf - 1.0) / 2.0;
    let cy = (hf - 1.0) / 2.0;
    let ocx = (out_w as f32 - 1.0) / 2.0;
    let ocy = (out_h as f32 - 1.0) / 2.0;
    let src = rgba.as_raw();
    let mut pixels = vec![0u8; (out_w as usize) * (out_h as usize) * 4];

    for y in 0..out_h {
        for x in 0..out_w {
            let dx = x as f32 - ocx;
            let dy = y as f32 - ocy;
            // Inverse rotation maps the output pixel back into the source.
            let sx = dx * cos + dy * sin + cx;
            let sy = -dx * sin + dy * cos + cy;
            if sx < 0.0 || sy < 0.0 || sx > wf - 1.0 || sy > hf - 1.0 {
                continue;
            }
            let x0 = sx.floor() as u32;
            let y0 = sy.floor() as u32;
            let x1 = (x0 + 1).min(w - 1);
            let y1 = (y0 + 1).min(h - 1);
            let fx = sx - x0 as f32;
            let fy = sy - y0 as f32;
            let at = |px: u32, py: u32| -> [f32; 4] {
                let i = ((py * w + px) * 4) as usize;
                [
                    src[i] as f32,
                    src[i + 1] as f32,
                    src[i + 2] as f32,
                    src[i + 3] as f32,
                ]
            };
            let p00 = at(x0, y0);
            let p10 = at(x1, y0);
            let p01 = at(x0, y1);
            let p11 = at(x1, y1);
            let mut out = [0u8; 4];
            for c in 0..4 {
                let top = p00[c] * (1.0 - fx) + p10[c] * fx;
                let bottom = p01[c] * (1.0 - fx) + p11[c] * fx;
                out[c] = (top * (1.0 - fy) + bottom * fy).round().clamp(0.0, 255.0) as u8;
            }
            let i = ((y * out_w + x) * 4) as usize;
            pixels[i..i + 4].copy_from_slice(&out);
        }
    }
    DynamicImage::ImageRgba8(
        image::RgbaImage::from_raw(out_w, out_h, pixels)
            .unwrap_or_else(|| image::RgbaImage::new(out_w, out_h)),
    )
}

pub(crate) fn save_image(
    image: &DynamicImage,
    format: OutputFormat,
    quality: u8,
    out: &Path,
) -> Result<(), String> {
    match format {
        OutputFormat::Jpeg => {
            let rgb = flatten_on_white(image);
            let file = File::create(out).map_err(|e| e.to_string())?;
            let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(
                file,
                quality.clamp(1, 100),
            );
            encoder.encode_image(&rgb).map_err(|e| e.to_string())?;
        }
        OutputFormat::Png => write_format(image, ImageFormat::Png, out)?,
        OutputFormat::Webp => write_format(image, ImageFormat::WebP, out)?,
        OutputFormat::Bmp => write_format(image, ImageFormat::Bmp, out)?,
        OutputFormat::Tiff => write_format(image, ImageFormat::Tiff, out)?,
        OutputFormat::Gif => write_format(image, ImageFormat::Gif, out)?,
        OutputFormat::Tga => write_format(image, ImageFormat::Tga, out)?,
        OutputFormat::Qoi => write_format(image, ImageFormat::Qoi, out)?,
        OutputFormat::Pnm => write_format(image, ImageFormat::Pnm, out)?,
        OutputFormat::Farbfeld => {
            // Farbfeld stores 16-bit RGBA.
            image
                .to_rgba16()
                .save_with_format(out, ImageFormat::Farbfeld)
                .map_err(|e| e.to_string())?;
        }
        OutputFormat::Ico => {
            // Icons top out at 256 px per side.
            let icon = if image.width() > 256 || image.height() > 256 {
                image.thumbnail(256, 256)
            } else {
                image.clone()
            };
            write_format(&icon, ImageFormat::Ico, out)?;
        }
        OutputFormat::Dds => {
            save_dds(image, out)?;
        }
        _ => return Err("Unsupported image format.".to_owned()),
    }
    Ok(())
}

/// Minimal uncompressed DDS writer (32-bit BGRA, no mipmaps). The image crate
/// decodes DDS but does not encode it, so Ktool writes the small header itself.
fn save_dds(image: &DynamicImage, out: &Path) -> Result<(), String> {
    use std::io::Write;

    let rgba = image.to_rgba8();
    let (width, height) = rgba.dimensions();
    let pitch = width * 4;
    let mut header = Vec::with_capacity(128);
    header.extend_from_slice(b"DDS ");
    header.extend_from_slice(&124u32.to_le_bytes());
    header.extend_from_slice(&0x0000_100Fu32.to_le_bytes());
    header.extend_from_slice(&height.to_le_bytes());
    header.extend_from_slice(&width.to_le_bytes());
    header.extend_from_slice(&pitch.to_le_bytes());
    header.extend_from_slice(&0u32.to_le_bytes());
    header.extend_from_slice(&0u32.to_le_bytes());
    for _ in 0..11 {
        header.extend_from_slice(&0u32.to_le_bytes());
    }
    header.extend_from_slice(&32u32.to_le_bytes());
    header.extend_from_slice(&0x41u32.to_le_bytes());
    header.extend_from_slice(&0u32.to_le_bytes());
    header.extend_from_slice(&32u32.to_le_bytes());
    header.extend_from_slice(&0x00FF_0000u32.to_le_bytes());
    header.extend_from_slice(&0x0000_FF00u32.to_le_bytes());
    header.extend_from_slice(&0x0000_00FFu32.to_le_bytes());
    header.extend_from_slice(&0xFF00_0000u32.to_le_bytes());
    header.extend_from_slice(&0x0000_1000u32.to_le_bytes());
    for _ in 0..4 {
        header.extend_from_slice(&0u32.to_le_bytes());
    }

    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for pixel in rgba.pixels() {
        pixels.extend_from_slice(&[pixel[2], pixel[1], pixel[0], pixel[3]]);
    }

    let mut file = File::create(out).map_err(|e| e.to_string())?;
    file.write_all(&header).map_err(|e| e.to_string())?;
    file.write_all(&pixels).map_err(|e| e.to_string())
}

fn write_format(image: &DynamicImage, format: ImageFormat, out: &Path) -> Result<(), String> {
    image
        .save_with_format(out, format)
        .map_err(|e| e.to_string())
}

fn flatten_on_white(image: &DynamicImage) -> RgbImage {
    let rgba = image.to_rgba8();
    let mut rgb = RgbImage::new(rgba.width(), rgba.height());
    for (x, y, pixel) in rgba.enumerate_pixels() {
        let alpha = pixel[3] as u16;
        let blend = |channel: u8| -> u8 {
            ((channel as u16 * alpha + 255 * (255 - alpha)) / 255) as u8
        };
        rgb.put_pixel(
            x,
            y,
            image::Rgb([blend(pixel[0]), blend(pixel[1]), blend(pixel[2])]),
        );
    }
    rgb
}

fn to_pdf(
    paths: &[PathBuf],
    settings: &JobSettings,
    progress: &dyn Fn(usize, usize, &str),
) -> JobOutcome {
    let mut errors = Vec::new();
    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let mut kids: Vec<Object> = Vec::new();

    for (index, path) in paths.iter().enumerate() {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("image");
        progress(index, paths.len(), name);

        let image = match image::ImageReader::open(path)
            .map_err(|e| e.to_string())
            .and_then(|reader| reader.with_guessed_format().map_err(|e| e.to_string()))
            .and_then(|reader| reader.decode().map_err(|e| e.to_string()))
        {
            Ok(image) => image,
            Err(err) => {
                errors.push(format!("{name}: {err}"));
                continue;
            }
        };

        let rgb = image.to_rgb8();
        let (width, height) = rgb.dimensions();
        if width == 0 || height == 0 {
            errors.push(format!("{name}: empty image"));
            continue;
        }

        // Fit the image on an A4 page, keeping its proportions.
        let page_w = 595.0_f32;
        let page_h = 842.0_f32;
        let scale = (page_w / width as f32)
            .min(page_h / height as f32)
            .min(1.0);
        let draw_w = width as f32 * scale;
        let draw_h = height as f32 * scale;
        let x = (page_w - draw_w) / 2.0;
        let y = (page_h - draw_h) / 2.0;

        let image_stream = Stream::new(
            dictionary! {
                "Type" => "XObject",
                "Subtype" => "Image",
                "Width" => width as i64,
                "Height" => height as i64,
                "ColorSpace" => "DeviceRGB",
                "BitsPerComponent" => 8,
            },
            rgb.into_raw(),
        );
        let image_id = doc.add_object(image_stream);

        let content = format!(
            "q\n{draw_w:.3} 0 0 {draw_h:.3} {x:.3} {y:.3} cm\n/Im0 Do\nQ\n"
        );
        let content_id = doc.add_object(Stream::new(dictionary! {}, content.into_bytes()));

        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => Object::Array(vec![
                0.into(),
                0.into(),
                (page_w as i64).into(),
                (page_h as i64).into(),
            ]),
            "Resources" => dictionary! {
                "XObject" => dictionary! { "Im0" => image_id },
            },
            "Contents" => content_id,
        });
        kids.push(Object::Reference(page_id));
    }

    if kids.is_empty() {
        errors.push("No readable images were found.".to_owned());
        return JobOutcome {
            outputs: Vec::new(),
            errors,
        };
    }

    let count = kids.len() as i64;
    doc.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => Object::Array(kids),
            "Count" => count,
        }),
    );
    let catalog_id = doc.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    });
    doc.trailer.set("Root", catalog_id);
    doc.compress();

    let out = unique_path(&settings.output_dir, "ktool_images", "pdf");
    if let Err(err) = doc.save(&out) {
        errors.push(format!("Could not write PDF: {err}"));
        return JobOutcome {
            outputs: Vec::new(),
            errors,
        };
    }

    JobOutcome {
        outputs: vec![out],
        errors,
    }
}
