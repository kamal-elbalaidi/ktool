//! PDF merging, splitting, text extraction and batch archives.

use std::collections::HashSet;
use std::fs::{self, File};
use std::path::{Path, PathBuf};

use lopdf::{dictionary, Document, Object, ObjectId};

use crate::model::{JobSettings, Operation, OutputFormat};

use super::{unique_path, JobOutcome};

pub fn run(
    op: Operation,
    paths: &[PathBuf],
    settings: &JobSettings,
    progress: &dyn Fn(usize, usize, &str),
) -> JobOutcome {
    match op {
        Operation::MergePdf => merge_pdf(paths, settings, progress),
        Operation::Compress => compress_pdf(paths, settings, progress),
        Operation::SplitPdf => split_pdf(paths, settings, progress),
        Operation::ExtractText => extract_text(paths, settings, progress),
        Operation::Zip => zip_batch(paths, settings, progress),
        Operation::PdfToImages => pdf_to_images(paths, settings, progress),
        Operation::RotatePdf => rotate_pdf(paths, settings, progress),
        _ => JobOutcome::failed("This action is not available for documents.".to_owned()),
    }
}

/// Renders every page of each PDF into a picture. Pages are rasterised at
/// double resolution (144 dpi) with hayro, a pure-Rust PDF engine, then
/// encoded as PNG, JPG or WebP through the shared image writer.
fn pdf_to_images(
    paths: &[PathBuf],
    settings: &JobSettings,
    progress: &dyn Fn(usize, usize, &str),
) -> JobOutcome {
    let format = match settings.format {
        OutputFormat::Png | OutputFormat::Jpeg | OutputFormat::Webp => settings.format,
        _ => OutputFormat::Png,
    };
    let mut outputs = Vec::new();
    let mut errors = Vec::new();
    let total = paths.len();

    for (index, path) in paths.iter().enumerate() {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("document.pdf");
        progress(index, total, name);

        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("document")
            .to_owned();
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            render_pages(path, &stem, format, settings, &mut outputs)
        }));
        match result {
            Ok(Ok(count)) if count > 0 => {}
            Ok(Ok(_)) => errors.push(format!("{name}: no pages")),
            Ok(Err(err)) => errors.push(format!("{name}: {err}")),
            Err(_) => errors.push(format!("{name}: could not render this PDF")),
        }
    }

    JobOutcome { outputs, errors }
}

fn render_pages(
    path: &PathBuf,
    stem: &str,
    format: OutputFormat,
    settings: &JobSettings,
    outputs: &mut Vec<PathBuf>,
) -> Result<usize, String> {
    use hayro::hayro_interpret::InterpreterSettings;
    use hayro::hayro_syntax::Pdf;
    use hayro::{PixmapSettings, RenderCache, RenderSettings};

    let bytes = fs::read(path).map_err(|err| err.to_string())?;
    let pdf = Pdf::new(bytes).map_err(|err| format!("{err:?}"))?;
    let page_count = pdf.pages().len();
    if page_count == 0 {
        return Ok(0);
    }
    let cache = RenderCache::new();
    let interpreter = InterpreterSettings::default();
    let render_settings = RenderSettings::default();
    let pixmap_settings = PixmapSettings {
        x_scale: 2.0,
        y_scale: 2.0,
        bg_color: hayro::vello_cpu::color::palette::css::WHITE,
    };
    let width = page_count.to_string().len().max(2);
    let mut count = 0;

    for (index, page) in pdf.pages().iter().enumerate() {
        let pixmap = hayro::render(page, &cache, &interpreter, &render_settings, &pixmap_settings);
        let png = pixmap
            .into_png()
            .map_err(|err| format!("could not encode page {}: {err}", index + 1))?;
        let decoded =
            image::load_from_memory(&png).map_err(|err| err.to_string())?;
        let page_name = format!("{stem}_page_{:0width$}", index + 1);
        let out = unique_path(&settings.output_dir, &page_name, format.ext());
        super::images::save_image(&decoded, format, settings.quality, &out)?;
        outputs.push(out);
        count += 1;
    }
    Ok(count)
}

/// Renders the first page of a PDF as a small picture for the rotate preview.
/// Returns the page image and the total number of pages, or `None` when the
/// file cannot be read as a PDF. The page is rendered with a white sheet
/// behind it so the preview looks like a viewer would print it.
pub fn render_first_page(path: &Path, max_side: u32) -> Option<(image::RgbaImage, usize)> {
    use hayro::hayro_interpret::InterpreterSettings;
    use hayro::hayro_syntax::Pdf;
    use hayro::{PixmapSettings, RenderCache, RenderSettings};

    let bytes = fs::read(path).ok()?;
    let pdf = Pdf::new(bytes).ok()?;
    let page_count = pdf.pages().len();
    let page = pdf.pages().iter().next()?;
    let cache = RenderCache::new();
    let interpreter = InterpreterSettings::default();
    let render_settings = RenderSettings::default();
    let pixmap_settings = PixmapSettings {
        x_scale: 1.0,
        y_scale: 1.0,
        bg_color: hayro::vello_cpu::color::palette::css::WHITE,
    };
    let pixmap = hayro::render(page, &cache, &interpreter, &render_settings, &pixmap_settings);
    let png = pixmap.into_png().ok()?;
    let decoded = image::load_from_memory(&png).ok()?;
    let side = max_side.max(64);
    let thumb = if decoded.width() > side || decoded.height() > side {
        decoded.thumbnail(side, side)
    } else {
        decoded
    };
    Some((thumb.to_rgba8(), page_count))
}

/// Adds the chosen quarter turns to each page's /Rotate entry, so every
/// viewer shows the document turned the same way.
fn rotate_pdf(
    paths: &[PathBuf],
    settings: &JobSettings,
    progress: &dyn Fn(usize, usize, &str),
) -> JobOutcome {
    let angle = match settings.rotate_deg {
        90 | 180 | 270 => settings.rotate_deg as i64,
        _ => 90,
    };
    let mut outputs = Vec::new();
    let mut errors = Vec::new();
    let total = paths.len();

    for (index, path) in paths.iter().enumerate() {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("document.pdf");
        progress(index, total, name);

        let mut doc = match Document::load(path) {
            Ok(doc) => doc,
            Err(err) => {
                errors.push(format!("{name}: {err}"));
                continue;
            }
        };
        let page_ids: Vec<ObjectId> = doc.get_pages().values().copied().collect();
        if page_ids.is_empty() {
            errors.push(format!("{name}: no pages"));
            continue;
        }
        for page_id in page_ids {
            if let Ok(page) = doc.get_object_mut(page_id)
                && let Ok(dict) = page.as_dict_mut()
            {
                let current = dict
                    .get(b"Rotate")
                    .ok()
                    .and_then(|value| value.as_i64().ok())
                    .unwrap_or(0);
                let next = (current + angle).rem_euclid(360);
                dict.set("Rotate", next);
            }
        }
        if settings.strip_metadata {
            super::clean::strip_pdf_document(&mut doc);
        }
        doc.compress();
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("document");
        let out = unique_path(&settings.output_dir, &format!("{stem}_rotated"), "pdf");
        match doc.save(&out) {
            Ok(_) => outputs.push(out),
            Err(err) => errors.push(format!("{name}: {err}")),
        }
    }

    JobOutcome { outputs, errors }
}

fn merge_pdf(
    paths: &[PathBuf],
    settings: &JobSettings,
    progress: &dyn Fn(usize, usize, &str),
) -> JobOutcome {
    let mut errors = Vec::new();
    let mut merged = Document::with_version("1.5");
    let pages_id = merged.new_object_id();
    let mut kids: Vec<Object> = Vec::new();

    for (index, path) in paths.iter().enumerate() {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("document.pdf");
        progress(index, paths.len(), name);

        let mut source = match Document::load(path) {
            Ok(doc) => doc,
            Err(err) => {
                errors.push(format!("{name}: {err}"));
                continue;
            }
        };

        source.renumber_objects_with(merged.max_id + 1);
        merged.max_id = merged.max_id.max(source.max_id);
        let page_ids: Vec<ObjectId> = source.get_pages().values().copied().collect();

        for (id, object) in std::mem::take(&mut source.objects) {
            merged.objects.insert(id, object);
        }

        for page_id in page_ids {
            if let Ok(page) = merged.get_object_mut(page_id)
                && let Ok(dict) = page.as_dict_mut()
            {
                dict.set("Parent", pages_id);
            }
            kids.push(Object::Reference(page_id));
        }
    }

    if kids.is_empty() {
        errors.push("No readable PDF pages were found.".to_owned());
        return JobOutcome {
            outputs: Vec::new(),
            errors,
        };
    }

    let count = kids.len() as i64;
    merged.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => Object::Array(kids),
            "Count" => count,
        }),
    );
    let catalog_id = merged.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    });
    merged.trailer.set("Root", catalog_id);
    merged.compress();

    let out = unique_path(&settings.output_dir, "ktool_merged", "pdf");
    if let Err(err) = merged.save(&out) {
        errors.push(format!("Could not write merged PDF: {err}"));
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

fn compress_pdf(
    paths: &[PathBuf],
    settings: &JobSettings,
    progress: &dyn Fn(usize, usize, &str),
) -> JobOutcome {
    let mut outputs = Vec::new();
    let mut errors = Vec::new();
    let total = paths.len();

    for (index, path) in paths.iter().enumerate() {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("document.pdf");
        progress(index, total, name);

        let mut doc = match Document::load(path) {
            Ok(doc) => doc,
            Err(err) => {
                errors.push(format!("{name}: {err}"));
                continue;
            }
        };
        doc.delete_zero_length_streams();
        doc.prune_objects();
        doc.renumber_objects();
        doc.compress();

        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("document");
        let out = unique_path(&settings.output_dir, &format!("{stem}_compressed"), "pdf");
        match doc.save(&out) {
            Ok(_) => outputs.push(out),
            Err(err) => errors.push(format!("{name}: {err}")),
        }
    }

    JobOutcome { outputs, errors }
}

fn split_pdf(
    paths: &[PathBuf],
    settings: &JobSettings,
    progress: &dyn Fn(usize, usize, &str),
) -> JobOutcome {
    let mut outputs = Vec::new();
    let mut errors = Vec::new();
    let total = paths.len();

    for (index, path) in paths.iter().enumerate() {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("document.pdf");
        progress(index, total, name);

        let doc = match Document::load(path) {
            Ok(doc) => doc,
            Err(err) => {
                errors.push(format!("{name}: {err}"));
                continue;
            }
        };
        let numbers: Vec<u32> = doc.get_pages().keys().copied().collect();
        if numbers.is_empty() {
            errors.push(format!("{name}: no pages"));
            continue;
        }
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("document");
        let width = numbers.len().to_string().len().max(2);

        for number in &numbers {
            let mut single = doc.clone();
            let others: Vec<u32> = numbers
                .iter()
                .copied()
                .filter(|candidate| candidate != number)
                .collect();
            single.delete_pages(&others);
            single.compress();
            let page_name = format!("{stem}_page_{number:0width$}");
            let out = unique_path(&settings.output_dir, &page_name, "pdf");
            match single.save(&out) {
                Ok(_) => outputs.push(out),
                Err(err) => errors.push(format!("{name}, page {number}: {err}")),
            }
        }
    }

    JobOutcome { outputs, errors }
}

fn extract_text(
    paths: &[PathBuf],
    settings: &JobSettings,
    progress: &dyn Fn(usize, usize, &str),
) -> JobOutcome {
    let mut outputs = Vec::new();
    let mut errors = Vec::new();

    for (index, path) in paths.iter().enumerate() {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("document.pdf");
        progress(index, paths.len(), name);

        match pdf_extract::extract_text(path) {
            Ok(text) => {
                let stem = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("document");
                let format = settings.text_format;
                let out = unique_path(&settings.output_dir, stem, format.ext());
                let body = render_text(&name, &text, format);
                match fs::write(&out, body) {
                    Ok(()) => outputs.push(out),
                    Err(err) => errors.push(format!("{name}: {err}")),
                }
            }
            Err(err) => errors.push(format!("{name}: {err}")),
        }
    }

    JobOutcome { outputs, errors }
}

/// Turns the extracted words into the chosen text format. Markdown adds a
/// titled heading, CSV quotes the passage as one cell, JSON keeps the file name.
fn render_text(name: &str, text: &str, format: crate::model::TextFormat) -> String {
    use crate::model::TextFormat;
    match format {
        TextFormat::Txt => text.to_owned(),
        TextFormat::Markdown => format!("# {name}\n\n{text}\n"),
        TextFormat::Csv => {
            let escaped = text.replace('"', "\"\"");
            format!("\"file\",\"text\"\n\"{}\",\"{}\"\n", name.replace('"', "\"\""), escaped)
        }
        TextFormat::Json => serde_json::to_string_pretty(&serde_json::json!({
            "file": name,
            "text": text,
        }))
        .unwrap_or_else(|_| "{}".to_owned()),
    }
}

fn zip_batch(
    paths: &[PathBuf],
    settings: &JobSettings,
    progress: &dyn Fn(usize, usize, &str),
) -> JobOutcome {
    let out = unique_path(&settings.output_dir, "ktool_batch", "zip");
    let file = match File::create(&out) {
        Ok(file) => file,
        Err(err) => return JobOutcome::failed(format!("Could not create archive: {err}")),
    };
    let mut writer = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .unix_permissions(0o644);
    let mut used_names = HashSet::new();
    let mut errors = Vec::new();

    for (index, path) in paths.iter().enumerate() {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("file");
        progress(index, paths.len(), name);

        let mut entry = name.to_owned();
        let mut attempt = index + 2;
        while !used_names.insert(entry.clone()) {
            entry = format!("{attempt}-{name}");
            attempt += 1;
        }

        if let Err(err) = writer.start_file(entry.as_str(), options) {
            errors.push(format!("{name}: {err}"));
            continue;
        }
        match File::open(path) {
            Ok(mut input) => {
                if let Err(err) = std::io::copy(&mut input, &mut writer) {
                    errors.push(format!("{name}: {err}"));
                }
            }
            Err(err) => errors.push(format!("{name}: {err}")),
        }
    }

    if let Err(err) = writer.finish() {
        errors.push(format!("Could not finish archive: {err}"));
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
