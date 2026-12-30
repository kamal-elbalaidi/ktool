//! Job dispatch. Each file family lives in its own small module:
//! images, documents and media (video/audio). The UI only knows this façade.

use std::fs;
use std::path::{Path, PathBuf};

use crate::model::{JobSettings, Operation, Tab};

pub mod clean;
pub mod docs;
pub mod images;
pub mod media;
pub mod print;

pub struct JobOutcome {
    pub outputs: Vec<PathBuf>,
    pub errors: Vec<String>,
}

impl JobOutcome {
    pub fn failed(message: String) -> Self {
        Self {
            outputs: Vec::new(),
            errors: vec![message],
        }
    }
}

pub fn run_job(
    tab: Tab,
    op: Operation,
    paths: &[PathBuf],
    settings: &JobSettings,
    progress: &dyn Fn(usize, usize, &str),
) -> JobOutcome {
    if let Err(err) = fs::create_dir_all(&settings.output_dir) {
        return JobOutcome::failed(format!("Could not create output folder: {err}"));
    }
    // Metadata removal works on every kind of file, whichever wheel is open.
    if op == Operation::StripMetadata {
        return clean::run(paths, settings, progress);
    }
    match tab {
        Tab::Images => images::run(op, paths, settings, progress),
        Tab::Documents => docs::run(op, paths, settings, progress),
        Tab::Video | Tab::Audio => media::run(op, paths, settings, progress),
    }
}

pub(super) fn unique_path(dir: &Path, stem: &str, ext: &str) -> PathBuf {
    let stem = if stem.trim().is_empty() { "ktool" } else { stem };
    let mut candidate = dir.join(format!("{stem}.{ext}"));
    let mut index = 2;
    while candidate.exists() {
        candidate = dir.join(format!("{stem}-{index}.{ext}"));
        index += 1;
    }
    candidate
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{JobSettings, Operation, OutputFormat, ResizeMode, ResizeSettings, TextFormat};

    fn settings(dir: &Path, operation: Operation, format: OutputFormat) -> JobSettings {
        JobSettings {
            operation,
            format,
            quality: 80,
            strip_metadata: false,
            output_dir: dir.to_path_buf(),
            text_format: TextFormat::Txt,
            resize: ResizeSettings {
                mode: ResizeMode::Fit,
                width: 64,
                height: 48,
                percent: 50,
            },
            rotate_deg: 90,
            angle: 0.0,
        }
    }

    fn run(tab: Tab, settings: &JobSettings, paths: &[PathBuf]) -> JobOutcome {
        run_job(tab, settings.operation, paths, settings, &|_, _, _| {})
    }

    #[test]
    fn image_and_document_pipeline() {
        let root = std::env::temp_dir().join(format!("ktool-smoke-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("in")).unwrap();

        let first = root.join("in").join("alpha.png");
        let second = root.join("in").join("beta.png");
        for (path, color) in [(&first, [220, 120, 90]), (&second, [90, 160, 220])] {
            image::RgbImage::from_pixel(128, 96, image::Rgb(color))
                .save(path)
                .unwrap();
        }

        let convert_dir = root.join("convert");
        let outcome = run(
            Tab::Images,
            &settings(&convert_dir, Operation::Convert, OutputFormat::Webp),
            &[first.clone(), second.clone()],
        );
        assert!(outcome.errors.is_empty(), "{:?}", outcome.errors);
        assert_eq!(outcome.outputs.len(), 2);
        assert!(outcome.outputs.iter().all(|path| path.is_file()));

        let resize_dir = root.join("resize");
        let outcome = run(
            Tab::Images,
            &settings(&resize_dir, Operation::Resize, OutputFormat::Png),
            &[first.clone()],
        );
        assert!(outcome.errors.is_empty(), "{:?}", outcome.errors);
        let resized = image::open(&outcome.outputs[0]).unwrap();
        assert_eq!((resized.width(), resized.height()), (64, 48));

        let mut stretch_settings = settings(&root.join("stretch"), Operation::Resize, OutputFormat::Qoi);
        stretch_settings.resize.mode = ResizeMode::Stretch;
        stretch_settings.resize.width = 40;
        stretch_settings.resize.height = 30;
        let outcome = run(Tab::Images, &stretch_settings, &[first.clone()]);
        assert!(outcome.errors.is_empty(), "{:?}", outcome.errors);
        let stretched = image::open(&outcome.outputs[0]).unwrap();
        assert_eq!((stretched.width(), stretched.height()), (40, 30));

        let mut fill_settings = settings(&root.join("fill"), Operation::Resize, OutputFormat::Png);
        fill_settings.resize.mode = ResizeMode::Fill;
        fill_settings.resize.width = 64;
        fill_settings.resize.height = 64;
        let outcome = run(Tab::Images, &fill_settings, &[first.clone()]);
        assert!(outcome.errors.is_empty(), "{:?}", outcome.errors);
        let filled = image::open(&outcome.outputs[0]).unwrap();
        assert_eq!((filled.width(), filled.height()), (64, 64));

        let mut percent_settings =
            settings(&root.join("percent"), Operation::Resize, OutputFormat::Png);
        percent_settings.resize.mode = ResizeMode::Percent;
        percent_settings.resize.percent = 25;
        let outcome = run(Tab::Images, &percent_settings, &[first.clone()]);
        assert!(outcome.errors.is_empty(), "{:?}", outcome.errors);
        let scaled = image::open(&outcome.outputs[0]).unwrap();
        assert_eq!((scaled.width(), scaled.height()), (32, 24));

        let extras = [
            OutputFormat::Gif,
            OutputFormat::Tga,
            OutputFormat::Pnm,
            OutputFormat::Farbfeld,
            OutputFormat::Ico,
            OutputFormat::Bmp,
            OutputFormat::Tiff,
            OutputFormat::Dds,
        ];
        for format in extras {
            let dir = root.join(format!("fmt-{}", format.ext()));
            let outcome = run(
                Tab::Images,
                &settings(&dir, Operation::Convert, format),
                &[first.clone()],
            );
            assert!(outcome.errors.is_empty(), "{format:?}: {:?}", outcome.errors);
            assert!(outcome.outputs[0].is_file(), "{format:?}");
        }

        let pdf_dir = root.join("pdf");
        let outcome = run(
            Tab::Images,
            &settings(&pdf_dir, Operation::ToPdf, OutputFormat::Pdf),
            &[first.clone(), second.clone()],
        );
        assert!(outcome.errors.is_empty(), "{:?}", outcome.errors);
        let pdf = outcome.outputs[0].clone();
        assert_eq!(lopdf::Document::load(&pdf).unwrap().get_pages().len(), 2);

        let pages_dir = root.join("pages");
        let outcome = run(
            Tab::Documents,
            &settings(&pages_dir, Operation::PdfToImages, OutputFormat::Png),
            &[pdf.clone()],
        );
        assert!(outcome.errors.is_empty(), "{:?}", outcome.errors);
        assert_eq!(outcome.outputs.len(), 2);
        let rendered = image::open(&outcome.outputs[0]).unwrap();
        assert!(rendered.width() > 100 && rendered.height() > 100);

        let rotate_dir = root.join("rotate");
        let mut rotate_settings = settings(&rotate_dir, Operation::RotatePdf, OutputFormat::Pdf);
        rotate_settings.rotate_deg = 90;
        let outcome = run(Tab::Documents, &rotate_settings, &[pdf.clone()]);
        assert!(outcome.errors.is_empty(), "{:?}", outcome.errors);
        let rotated = lopdf::Document::load(&outcome.outputs[0]).unwrap();
        let page_id = *rotated.get_pages().values().next().unwrap();
        let page = rotated.get_object(page_id).unwrap().as_dict().unwrap();
        assert_eq!(page.get(b"Rotate").unwrap().as_i64().unwrap(), 90);

        let copy = root.join("in").join("alpha-copy.pdf");
        fs::copy(&pdf, &copy).unwrap();
        let merge_dir = root.join("merge");
        let outcome = run(
            Tab::Documents,
            &settings(&merge_dir, Operation::MergePdf, OutputFormat::Pdf),
            &[pdf, copy],
        );
        assert!(outcome.errors.is_empty(), "{:?}", outcome.errors);
        let merged = outcome.outputs[0].clone();
        assert_eq!(lopdf::Document::load(&merged).unwrap().get_pages().len(), 4);

        let split_dir = root.join("split");
        let outcome = run(
            Tab::Documents,
            &settings(&split_dir, Operation::SplitPdf, OutputFormat::Pdf),
            &[merged],
        );
        assert!(outcome.errors.is_empty(), "{:?}", outcome.errors);
        assert_eq!(outcome.outputs.len(), 4);
        let one_page = outcome.outputs[0].clone();

        let compress_dir = root.join("compress-pdf");
        let outcome = run(
            Tab::Documents,
            &settings(&compress_dir, Operation::Compress, OutputFormat::Pdf),
            &[one_page],
        );
        assert!(outcome.errors.is_empty(), "{:?}", outcome.errors);
        assert!(outcome.outputs[0].is_file());

        let zip_dir = root.join("zip");
        let outcome = run(
            Tab::Documents,
            &settings(&zip_dir, Operation::Zip, OutputFormat::Pdf),
            &[first, second],
        );
        assert!(outcome.errors.is_empty(), "{:?}", outcome.errors);
        let archive = fs::File::open(&outcome.outputs[0]).unwrap();
        assert_eq!(zip::ZipArchive::new(archive).unwrap().len(), 2);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn preview_dimensions_and_corners_match_saved_resize_files() {
        let root = std::env::temp_dir().join(format!("ktool-preview-dims-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("in")).unwrap();
        let source_path = root.join("in").join("landscape.png");
        let mut source = image::RgbaImage::new(320, 180);
        for (x, y, pixel) in source.enumerate_pixels_mut() {
            *pixel = image::Rgba([(x % 256) as u8, (y % 256) as u8, 120, 255]);
        }
        source.save(&source_path).unwrap();

        // The size pill and the output name shown in the editor come from
        // `output_dimensions`; every mode and angle must land on the same pixel
        // size that the saved file really has.
        let modes = [
            (ResizeMode::Fit, 240, 240, 50),
            (ResizeMode::Fill, 200, 200, 50),
            (ResizeMode::Stretch, 260, 130, 50),
            (ResizeMode::Percent, 240, 240, 45),
        ];
        for (mode, width, height, percent) in modes {
            for angle in [0.0_f32, 90.0, 17.5, -33.0, 180.0] {
                let resize = ResizeSettings {
                    mode,
                    width,
                    height,
                    percent,
                };
                let predicted =
                    super::images::output_dimensions(320, 180, &resize, angle);
                let dir = root.join(format!(
                    "{}-{}-{}",
                    mode.key(),
                    width,
                    angle as i32
                ));
                let mut job = settings(&dir, Operation::Resize, OutputFormat::Png);
                job.resize = resize;
                job.angle = angle;
                let outcome = run(Tab::Images, &job, &[source_path.clone()]);
                assert!(outcome.errors.is_empty(), "{:?}", outcome.errors);
                let saved = image::open(&outcome.outputs[0]).unwrap();
                assert_eq!(
                    (saved.width(), saved.height()),
                    predicted,
                    "size mismatch for {mode:?} at {angle}"
                );
                let name = outcome.outputs[0]
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .to_string();
                assert!(
                    name.contains(&format!("_{}x{}.", predicted.0, predicted.1)),
                    "name {name} should carry {}x{}",
                    predicted.0,
                    predicted.1
                );
            }
        }

        // Free rotation of a JPEG flattens the new corners onto white while a
        // PNG keeps them transparent, exactly as the editor preview draws them.
        let resize = ResizeSettings {
            mode: ResizeMode::Fit,
            width: 200,
            height: 200,
            percent: 50,
        };
        for (format, opaque) in [(OutputFormat::Jpeg, true), (OutputFormat::Png, false)] {
            let dir = root.join(format!("corners-{}", format.ext()));
            let mut job = settings(&dir, Operation::Resize, format);
            job.resize = resize;
            job.angle = 20.0;
            let outcome = run(Tab::Images, &job, &[source_path.clone()]);
            assert!(outcome.errors.is_empty(), "{:?}", outcome.errors);
            let saved = image::open(&outcome.outputs[0]).unwrap().to_rgba8();
            let corner = saved.get_pixel(0, 0).0;
            if opaque {
                assert!(
                    corner[..3].iter().all(|&channel| channel >= 250) && corner[3] == 255,
                    "{format:?} corner should be white, got {corner:?}"
                );
            } else {
                assert_eq!(corner[3], 0, "{format:?} corner should stay transparent");
            }
        }
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn pdf_rotate_preview_renders_the_real_first_page() {
        use lopdf::{dictionary, Document, Object, Stream};
        let root =
            std::env::temp_dir().join(format!("ktool-pdf-preview-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let path = root.join("page.pdf");

        let mut doc = Document::with_version("1.5");
        let pages_id = doc.new_object_id();
        let content = b"q 0.1 0.6 0.5 rg 40 40 515 762 re f Q\n".to_vec();
        let content_id = doc.add_object(Stream::new(dictionary! {}, content));
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => Object::Array(vec![0.into(), 0.into(), 595.into(), 842.into()]),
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
        doc.save(&path).unwrap();

        let (page, pages) =
            super::docs::render_first_page(&path, 420).expect("first page renders");
        assert_eq!(pages, 1);
        assert!(page.width() > 20 && page.height() > 20);
        assert!(page.width() <= 420 && page.height() <= 420);
        let center = page.get_pixel(page.width() / 2, page.height() / 2).0;
        assert!(
            center[1] > center[0] && center[3] == 255,
            "teal page fill, got {center:?}"
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn metadata_removal_covers_every_kind_and_rotation_turns_images() {
        let root = std::env::temp_dir().join(format!("ktool-clean-all-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("in")).unwrap();

        // 1. PNG with a hidden text chunk.
        let tagged_png = root.join("in").join("photo.png");
        {
            let mut png = Vec::new();
            {
                let mut cursor = std::io::Cursor::new(&mut png);
                image::RgbaImage::from_pixel(40, 30, image::Rgba([12, 90, 200, 255]))
                    .write_to(&mut cursor, image::ImageFormat::Png)
                    .unwrap();
            }
            let ihdr_end = 8 + 8 + 13 + 4;
            let text = b"tEXtComment\0secret note";
            let mut chunk = Vec::new();
            chunk.extend_from_slice(&((text.len() - 4) as u32).to_be_bytes());
            chunk.extend_from_slice(text);
            chunk.extend_from_slice(&[0, 0, 0, 0]);
            let mut injected = png[..ihdr_end].to_vec();
            injected.extend_from_slice(&chunk);
            injected.extend_from_slice(&png[ihdr_end..]);
            fs::write(&tagged_png, injected).unwrap();
        }

        // 2. PDF with an author in /Info and an XMP metadata stream.
        let tagged_pdf = root.join("in").join("report.pdf");
        {
            use lopdf::{dictionary, Document, Object, Stream};
            let mut doc = Document::with_version("1.5");
            let pages_id = doc.new_object_id();
            let page_id = doc.add_object(dictionary! {
                "Type" => "Page",
                "Parent" => pages_id,
                "MediaBox" => Object::Array(vec![0.into(), 0.into(), 200.into(), 200.into()]),
            });
            doc.objects.insert(
                pages_id,
                Object::Dictionary(dictionary! {
                    "Type" => "Pages",
                    "Kids" => Object::Array(vec![Object::Reference(page_id)]),
                    "Count" => 1,
                }),
            );
            let xmp = doc.add_object(Stream::new(
                dictionary! { "Type" => "Metadata", "Subtype" => "XML" },
                b"<xmp>secret author</xmp>".to_vec(),
            ));
            let catalog = doc.add_object(dictionary! {
                "Type" => "Catalog",
                "Pages" => pages_id,
                "Metadata" => xmp,
            });
            doc.trailer.set("Root", catalog);
            doc.trailer
                .set("Info", dictionary! { "Author" => "secret author" });
            doc.save(&tagged_pdf).unwrap();
        }

        // 3. A plain text file and a small archive travel through unchanged.
        let notes = root.join("in").join("notes.txt");
        fs::write(&notes, "hello ktool").unwrap();
        let zipped = root.join("in").join("bundle.zip");
        {
            let file = fs::File::create(&zipped).unwrap();
            let mut writer = zip::ZipWriter::new(file);
            writer
                .start_file(
                    "inside.txt",
                    zip::write::SimpleFileOptions::default()
                        .compression_method(zip::CompressionMethod::Deflated),
                )
                .unwrap();
            std::io::Write::write_all(&mut writer, b"zipped text").unwrap();
            writer.finish().unwrap();
        }

        let out_dir = root.join("clean");
        let clean_settings = settings(&out_dir, Operation::StripMetadata, OutputFormat::Jpeg);
        let outcome = run(
            Tab::Images,
            &clean_settings,
            &[tagged_png.clone(), notes.clone()],
        );
        assert!(outcome.errors.is_empty(), "{:?}", outcome.errors);
        assert_eq!(outcome.outputs.len(), 2);
        let cleaned_png = fs::read(&outcome.outputs[0]).unwrap();
        assert!(!cleaned_png.windows(6).any(|w| w == b"secret"));
        let decoded = image::load_from_memory(&cleaned_png).unwrap();
        assert_eq!((decoded.width(), decoded.height()), (40, 30));
        assert_eq!(fs::read(&outcome.outputs[1]).unwrap(), b"hello ktool");

        let outcome = run(Tab::Documents, &clean_settings, &[tagged_pdf.clone()]);
        assert!(outcome.errors.is_empty(), "{:?}", outcome.errors);
        let cleaned_pdf = fs::read(&outcome.outputs[0]).unwrap();
        assert!(!cleaned_pdf.windows(6).any(|w| w == b"secret"));
        assert_eq!(
            lopdf::Document::load(&outcome.outputs[0])
                .unwrap()
                .get_pages()
                .len(),
            1
        );

        let outcome = run(Tab::Documents, &clean_settings, &[zipped]);
        assert!(outcome.errors.is_empty(), "{:?}", outcome.errors);
        let mut archive = zip::ZipArchive::new(fs::File::open(&outcome.outputs[0]).unwrap()).unwrap();
        let mut body = String::new();
        std::io::Read::read_to_string(&mut archive.by_index(0).unwrap(), &mut body).unwrap();
        assert_eq!(body, "zipped text");

        // Visual rotation: a quarter turn swaps the resized sides, and any
        // other angle grows the canvas so no corner is lost.
        let src = root.join("in").join("square.png");
        image::RgbImage::from_pixel(128, 96, image::Rgb([200, 80, 40]))
            .save(&src)
            .unwrap();
        let mut quarter = settings(&root.join("quarter"), Operation::Resize, OutputFormat::Png);
        quarter.angle = 90.0;
        let outcome = run(Tab::Images, &quarter, &[src.clone()]);
        assert!(outcome.errors.is_empty(), "{:?}", outcome.errors);
        let turned = image::open(&outcome.outputs[0]).unwrap();
        assert_eq!((turned.width(), turned.height()), (48, 64));

        let mut tilted = settings(&root.join("tilted"), Operation::Resize, OutputFormat::Png);
        tilted.resize.width = 64;
        tilted.resize.height = 48;
        tilted.angle = 30.0;
        let outcome = run(Tab::Images, &tilted, &[src]);
        assert!(outcome.errors.is_empty(), "{:?}", outcome.errors);
        let turned = image::open(&outcome.outputs[0]).unwrap();
        assert!(turned.width() > 64 && turned.height() > 48);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn compress_shrinks_an_image_to_jpeg() {
        let root = std::env::temp_dir().join(format!("ktool-compress-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        // Noise-like picture so PNG has plenty of detail to keep.
        let mut seed = 0x1234_5678u32;
        let mut pixels = Vec::with_capacity(400 * 300 * 3);
        for _ in 0..400 * 300 {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            pixels.push((seed >> 24) as u8);
            pixels.push((seed >> 16) as u8);
            pixels.push((seed >> 8) as u8);
        }
        let src = root.join("photo.png");
        image::RgbImage::from_raw(400, 300, pixels)
            .unwrap()
            .save(&src)
            .unwrap();
        let before = fs::metadata(&src).unwrap().len();

        let out_dir = root.join("out");
        // Even if a stale lossless format is carried along, Compress must
        // write a quality-controlled JPEG that is actually smaller.
        let mut job = settings(&out_dir, Operation::Compress, OutputFormat::Tga);
        job.quality = 82;
        let outcome = run(Tab::Images, &job, &[src]);
        assert!(outcome.errors.is_empty(), "{:?}", outcome.errors);
        let out = outcome.outputs[0].clone();
        assert_eq!(out.extension().and_then(|ext| ext.to_str()), Some("jpg"));
        let after = fs::metadata(&out).unwrap().len();
        assert!(
            after < before,
            "compressed JPEG ({after} bytes) should be smaller than source PNG ({before} bytes)"
        );

        let _ = fs::remove_dir_all(&root);
    }
}
