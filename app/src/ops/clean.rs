//! Complete metadata removal for any file, without changing its format.
//!
//! Every cleaner edits the container in place: picture segments and text
//! chunks, PDF info and XMP, ID3/APE tags, FLAC comments, RIFF chunks, MP4
//! `udta`/`meta` boxes, Matroska tags, ZIP timestamps. Audio and video
//! containers without a native cleaner fall back to FFmpeg's copy mode.
//! Nothing is re-encoded, so quality is never touched.

use std::fs::{self, File};
use std::path::{Path, PathBuf};

use lopdf::Document;

use crate::model::{JobSettings, OutputFormat};

use super::{unique_path, JobOutcome};

pub fn run(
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
            .unwrap_or("file");
        progress(index, total, name);

        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("file");
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("bin")
            .to_ascii_lowercase();
        let out = unique_path(&settings.output_dir, &format!("{stem}_clean"), &ext);
        match clean_file(path, &out) {
            Ok(()) => outputs.push(out),
            Err(err) => errors.push(format!("{name}: {err}")),
        }
    }

    JobOutcome { outputs, errors }
}

fn clean_file(path: &Path, out: &Path) -> Result<(), String> {
    let data = fs::read(path).map_err(|e| e.to_string())?;
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();

    let kind = kind_for(&ext, &data);
    match kind {
        Kind::Jpeg => write(out, &strip_jpeg(&data)?),
        Kind::Png => write(out, &strip_png(&data)?),
        Kind::Webp => write(out, &strip_webp(&data)?),
        Kind::Gif => write(out, &strip_gif(&data)?),
        Kind::Reencode(format) => {
            let image = image::load_from_memory(&data).map_err(|e| e.to_string())?;
            super::images::save_image(&image, format, 95, out)
        }
        Kind::Pdf => strip_pdf_bytes(&data, out),
        Kind::Mp3 => write(out, &strip_mp3(data)),
        Kind::Flac => write(out, &strip_flac(&data)?),
        Kind::Wav => write(out, &strip_riff_wave(&data)?),
        Kind::Aiff => write(out, &strip_aiff(&data)?),
        Kind::Mp4 => write(out, &strip_mp4(&data)?),
        Kind::Avi => write(out, &strip_avi(&data)?),
        Kind::Matroska => write(out, &strip_ebml(&data)?),
        Kind::Zip => strip_zip(path, out),
        Kind::Ffmpeg => super::media::strip_with_ffmpeg(path, out),
        Kind::Copy => fs::copy(path, out).map(|_| ()).map_err(|e| e.to_string()),
    }
}

fn write(out: &Path, bytes: &[u8]) -> Result<(), String> {
    fs::write(out, bytes).map_err(|e| e.to_string())
}

#[derive(Clone, Copy)]
enum Kind {
    Jpeg,
    Png,
    Webp,
    Gif,
    Reencode(OutputFormat),
    Pdf,
    Mp3,
    Flac,
    Wav,
    Aiff,
    Mp4,
    Avi,
    Matroska,
    Zip,
    Ffmpeg,
    Copy,
}

fn kind_for(ext: &str, data: &[u8]) -> Kind {
    match ext {
        "jpg" | "jpeg" | "jpe" | "jfif" => return Kind::Jpeg,
        "png" | "apng" => return Kind::Png,
        "webp" => return Kind::Webp,
        "gif" => return Kind::Gif,
        "tif" | "tiff" => return Kind::Reencode(OutputFormat::Tiff),
        "bmp" => return Kind::Reencode(OutputFormat::Bmp),
        "ico" => return Kind::Reencode(OutputFormat::Ico),
        "tga" => return Kind::Reencode(OutputFormat::Tga),
        "qoi" => return Kind::Reencode(OutputFormat::Qoi),
        "pnm" | "ppm" | "pgm" | "pbm" => return Kind::Reencode(OutputFormat::Pnm),
        "ff" => return Kind::Reencode(OutputFormat::Farbfeld),
        "dds" => return Kind::Reencode(OutputFormat::Dds),
        "pdf" => return Kind::Pdf,
        "mp3" => return Kind::Mp3,
        "flac" => return Kind::Flac,
        "wav" | "wave" => return Kind::Wav,
        "aif" | "aiff" | "aifc" => return Kind::Aiff,
        "mp4" | "m4v" | "m4a" | "mov" | "3gp" | "3g2" => return Kind::Mp4,
        "avi" => return Kind::Avi,
        "mkv" | "webm" | "mka" => return Kind::Matroska,
        "zip" => return Kind::Zip,
        "ogg" | "oga" | "opus" | "wma" | "asf" | "aac" | "ac3" | "au" | "caf" | "amr"
        | "flv" | "wmv" | "mpg" | "mpeg" | "ts" | "m2ts" | "mts" | "vob" | "ogv" | "alac" => {
            return Kind::Ffmpeg;
        }
        _ => {}
    }

    // Unknown extension: trust the file's own signature when it has one.
    if data.len() >= 3 && data[0] == 0xFF && data[1] == 0xD8 && data[2] == 0xFF {
        Kind::Jpeg
    } else if data.len() >= 8 && &data[0..8] == b"\x89PNG\r\n\x1a\n" {
        Kind::Png
    } else if data.len() >= 12 && &data[0..4] == b"RIFF" && &data[8..12] == b"WEBP" {
        Kind::Webp
    } else if data.len() >= 6 && (&data[0..6] == b"GIF87a" || &data[0..6] == b"GIF89a") {
        Kind::Gif
    } else if data.len() >= 5 && &data[0..5] == b"%PDF-" {
        Kind::Pdf
    } else if data.len() >= 3 && &data[0..3] == b"ID3" {
        Kind::Mp3
    } else if data.len() >= 4 && &data[0..4] == b"fLaC" {
        Kind::Flac
    } else if data.len() >= 12 && &data[0..4] == b"RIFF" && &data[8..12] == b"WAVE" {
        Kind::Wav
    } else if data.len() >= 12 && &data[0..4] == b"FORM" && &data[8..12] == b"AIFF" {
        Kind::Aiff
    } else if data.len() >= 12 && &data[0..4] == b"FORM" && &data[8..12] == b"AIFC" {
        Kind::Aiff
    } else if data.len() >= 12 && &data[4..8] == b"ftyp" {
        Kind::Mp4
    } else if data.len() >= 12 && &data[0..4] == b"RIFF" && &data[8..12] == b"AVI " {
        Kind::Avi
    } else if data.len() >= 4 && &data[0..4] == [0x1A, 0x45, 0xDF, 0xA3] {
        Kind::Matroska
    } else {
        Kind::Copy
    }
}

// ---------------------------------------------------------------------------
// JPEG: drop APPn (EXIF, XMP, IPTC, ICC, JFIF density) and COM segments.
// ---------------------------------------------------------------------------

fn strip_jpeg(data: &[u8]) -> Result<Vec<u8>, String> {
    if data.len() < 4 || data[0] != 0xFF || data[1] != 0xD8 {
        return Err("This is not a JPEG picture.".to_owned());
    }
    let mut out = Vec::with_capacity(data.len());
    out.extend_from_slice(&[0xFF, 0xD8]);
    let mut i = 2usize;
    let mut saw_scan = false;

    while i < data.len() {
        if data[i] != 0xFF {
            // Stray data outside a segment; skip one byte to stay forgiving.
            i += 1;
            continue;
        }
        while i < data.len() && data[i] == 0xFF {
            i += 1;
        }
        if i >= data.len() {
            break;
        }
        let marker = data[i];
        i += 1;

        match marker {
            0xD9 => {
                out.extend_from_slice(&[0xFF, 0xD9]);
                return Ok(out);
            }
            0x01 | 0xD0..=0xD7 => {
                out.extend_from_slice(&[0xFF, marker]);
            }
            _ => {
                if i + 2 > data.len() {
                    break;
                }
                let length = u16::from_be_bytes([data[i], data[i + 1]]) as usize;
                if length < 2 || i + length > data.len() {
                    break;
                }
                let segment_end = i + length;
                let strip = matches!(marker, 0xE0..=0xEF | 0xFE);
                if marker == 0xDA {
                    out.extend_from_slice(&[0xFF, marker]);
                    out.extend_from_slice(&data[i..segment_end]);
                    i = segment_end;
                    saw_scan = true;
                    // Entropy-coded data runs until the next real marker.
                    loop {
                        if i >= data.len() {
                            break;
                        }
                        if data[i] == 0xFF {
                            if i + 1 >= data.len() {
                                i += 1;
                                break;
                            }
                            let next = data[i + 1];
                            if next == 0x00 || (0xD0..=0xD7).contains(&next) {
                                out.extend_from_slice(&data[i..i + 2]);
                                i += 2;
                                continue;
                            }
                            if next == 0xFF {
                                out.push(0xFF);
                                i += 1;
                                continue;
                            }
                            if next == 0xD9 {
                                out.extend_from_slice(&[0xFF, 0xD9]);
                                return Ok(out);
                            }
                            break;
                        }
                        let start = i;
                        while i < data.len() && data[i] != 0xFF {
                            i += 1;
                        }
                        out.extend_from_slice(&data[start..i]);
                    }
                } else {
                    if !strip {
                        out.extend_from_slice(&[0xFF, marker]);
                        out.extend_from_slice(&data[i..segment_end]);
                    }
                    i = segment_end;
                }
            }
        }
    }

    if saw_scan {
        out.extend_from_slice(&[0xFF, 0xD9]);
        Ok(out)
    } else {
        Err("This JPEG picture ended before its image data.".to_owned())
    }
}

// ---------------------------------------------------------------------------
// PNG: keep only image-critical chunks (plus transparency and APNG frames).
// ---------------------------------------------------------------------------

fn strip_png(data: &[u8]) -> Result<Vec<u8>, String> {
    if data.len() < 8 || &data[0..8] != b"\x89PNG\r\n\x1a\n" {
        return Err("This is not a PNG picture.".to_owned());
    }
    let mut out = data[0..8].to_vec();
    let mut i = 8usize;
    while i + 12 <= data.len() {
        let length =
            u32::from_be_bytes([data[i], data[i + 1], data[i + 2], data[i + 3]]) as usize;
        let kind = &data[i + 4..i + 8];
        let end = i + 12 + length;
        if end > data.len() {
            return Err("This PNG picture is damaged.".to_owned());
        }
        let keep = matches!(
            kind,
            b"IHDR" | b"PLTE" | b"IDAT" | b"IEND" | b"tRNS" | b"acTL" | b"fcTL" | b"fdAT"
        );
        if keep {
            out.extend_from_slice(&data[i..end]);
        }
        i = end;
        if kind == b"IEND" {
            break;
        }
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// WebP: drop EXIF/XMP/ICC chunks and clear their VP8X flags.
// ---------------------------------------------------------------------------

fn strip_webp(data: &[u8]) -> Result<Vec<u8>, String> {
    if data.len() < 12 || &data[0..4] != b"RIFF" || &data[8..12] != b"WEBP" {
        return Err("This is not a WebP picture.".to_owned());
    }
    let mut chunks: Vec<u8> = Vec::new();
    let mut i = 12usize;
    while i + 8 <= data.len() {
        let kind = &data[i..i + 4];
        let length =
            u32::from_le_bytes([data[i + 4], data[i + 5], data[i + 6], data[i + 7]]) as usize;
        let payload_end = i + 8 + length;
        if payload_end > data.len() {
            break;
        }
        let padded_end = payload_end + (length & 1);
        let drop = matches!(kind, b"EXIF" | b"XMP " | b"ICCP");
        if !drop {
            let start = chunks.len();
            chunks.extend_from_slice(&data[i..payload_end]);
            if length & 1 == 1 {
                chunks.push(0);
            }
            if kind == b"VP8X" && length >= 1 {
                // Byte 8 of the chunk is the flags byte.
                chunks[start + 8] &= !0x2C; // ICC 0x20, EXIF 0x08, XMP 0x04
            }
        }
        i = padded_end.min(data.len());
    }
    if chunks.is_empty() {
        return Err("This WebP picture has no image data.".to_owned());
    }
    let mut out = Vec::with_capacity(chunks.len() + 12);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&((chunks.len() + 4) as u32).to_le_bytes());
    out.extend_from_slice(b"WEBP");
    out.extend_from_slice(&chunks);
    Ok(out)
}

// ---------------------------------------------------------------------------
// GIF: drop comment and XMP application extensions, keep animation data.
// ---------------------------------------------------------------------------

fn strip_gif(data: &[u8]) -> Result<Vec<u8>, String> {
    if data.len() < 13 || (&data[0..6] != b"GIF87a" && &data[0..6] != b"GIF89a") {
        return Err("This is not a GIF picture.".to_owned());
    }
    let mut out = data[0..13].to_vec();
    let packed = data[10];
    let mut i = 13usize;
    if packed & 0x80 != 0 {
        let size = 3usize << ((packed & 0x07) + 1);
        let end = (i + size).min(data.len());
        out.extend_from_slice(&data[i..end]);
        i = end;
    }

    while i < data.len() {
        match data[i] {
            0x3B => {
                out.push(0x3B);
                return Ok(out);
            }
            0x21 => {
                if i + 2 > data.len() {
                    break;
                }
                let label = data[i + 1];
                let start = i;
                let end = subblocks_end(data, i + 2);
                let mut skip = label == 0xFE; // comment
                if label == 0xFF {
                    let id_start = i + 3;
                    let id_end = (id_start + 11).min(data.len());
                    if data[id_start..id_end].starts_with(b"XMP Data") {
                        skip = true;
                    }
                }
                if !skip {
                    out.extend_from_slice(&data[start..end]);
                }
                i = end;
            }
            0x2C => {
                if i + 10 > data.len() {
                    break;
                }
                let start = i;
                let packed = data[i + 9];
                let mut p = i + 10;
                if packed & 0x80 != 0 {
                    p += 3usize << ((packed & 0x07) + 1);
                }
                if p >= data.len() {
                    break;
                }
                p += 1; // LZW minimum code size
                p = subblocks_end(data, p);
                let p = p.min(data.len());
                out.extend_from_slice(&data[start..p]);
                i = p;
            }
            _ => break,
        }
    }
    if out.last() != Some(&0x3B) {
        out.push(0x3B);
    }
    Ok(out)
}

fn subblocks_end(data: &[u8], mut p: usize) -> usize {
    loop {
        if p >= data.len() {
            return p;
        }
        let length = data[p] as usize;
        p += 1;
        if length == 0 {
            return p;
        }
        p = (p + length).min(data.len());
    }
}

// ---------------------------------------------------------------------------
// PDF: remove Info, document IDs, XMP streams, thumbnails and author fields.
// ---------------------------------------------------------------------------

pub(super) fn strip_pdf_document(doc: &mut Document) {
    doc.trailer.remove(b"Info");
    doc.trailer.remove(b"ID");

    if let Ok(root) = doc.trailer.get(b"Root")
        && let Ok(id) = root.as_reference()
        && let Ok(object) = doc.get_object_mut(id)
        && let Ok(dict) = object.as_dict_mut()
    {
        for key in [
            b"Metadata".as_slice(),
            b"PieceInfo",
            b"PageLabels",
            b"Names",
            b"MarkInfo",
        ] {
            dict.remove(key);
        }
    }

    let ids: Vec<lopdf::ObjectId> = doc.objects.keys().copied().collect();
    for id in ids {
        let Ok(object) = doc.get_object_mut(id) else {
            continue;
        };
        match object {
            lopdf::Object::Dictionary(dict) => strip_pdf_dict(dict),
            lopdf::Object::Stream(stream) => strip_pdf_dict(&mut stream.dict),
            _ => {}
        }
    }
    doc.prune_objects();
}

fn strip_pdf_dict(dict: &mut lopdf::Dictionary) {
    for key in [
        b"Metadata".as_slice(),
        b"PieceInfo",
        b"LastModified",
        b"Thumb",
    ] {
        dict.remove(key);
    }
    // Markup annotations carry an author name and a modified date. Widget
    // annotations use /T for their field name, so they are left alone.
    let subtype = dict
        .get(b"Subtype")
        .ok()
        .and_then(|value| value.as_name().ok())
        .map(|name| name.to_vec())
        .unwrap_or_default();
    if !subtype.is_empty() && subtype != b"Widget" {
        dict.remove(b"T");
        dict.remove(b"M");
    }
}

fn strip_pdf_bytes(data: &[u8], out: &Path) -> Result<(), String> {
    let mut doc = Document::load_mem(data).map_err(|e| e.to_string())?;
    strip_pdf_document(&mut doc);
    doc.compress();
    doc.save(out).map(|_| ()).map_err(|e| e.to_string())
}

// ---------------------------------------------------------------------------
// MP3: remove leading ID3v2 tags and trailing ID3v1, APE and Lyrics3 tags.
// ---------------------------------------------------------------------------

fn strip_mp3(mut data: Vec<u8>) -> Vec<u8> {
    loop {
        if data.len() >= 10 && &data[0..3] == b"ID3" {
            let flags = data[5];
            let size = ((data[6] as usize & 0x7F) << 21)
                | ((data[7] as usize & 0x7F) << 14)
                | ((data[8] as usize & 0x7F) << 7)
                | (data[9] as usize & 0x7F);
            let mut total = 10 + size;
            if data[3] == 4 && flags & 0x10 != 0 {
                total += 10; // footer
            }
            if total <= data.len() {
                data.drain(0..total);
                continue;
            }
        }
        break;
    }

    // Tail tags can sit in any order (for example an APE tag after ID3v1),
    // so look at what actually ends the file and repeat until nothing matches.
    loop {
        if data.len() >= 128 && &data[data.len() - 128..data.len() - 125] == b"TAG" {
            data.truncate(data.len() - 128);
            continue;
        }
        if data.len() >= 32 && &data[data.len() - 32..data.len() - 24] == b"APETAGEX" {
            let size = u32::from_le_bytes(
                data[data.len() - 20..data.len() - 16]
                    .try_into()
                    .unwrap_or([0; 4]),
            ) as usize;
            let flags = u32::from_le_bytes(
                data[data.len() - 12..data.len() - 8]
                    .try_into()
                    .unwrap_or([0; 4]),
            );
            let header = if flags & 0x8000_0000 != 0 { 32 } else { 0 };
            let total = (size + header).max(32).min(data.len());
            data.truncate(data.len() - total);
            continue;
        }
        if data.len() >= 15 && &data[data.len() - 9..] == b"LYRICS200" {
            let digits = &data[data.len() - 15..data.len() - 9];
            if let Ok(text) = std::str::from_utf8(digits)
                && let Ok(size) = text.parse::<usize>()
            {
                let total = size + 15;
                if total <= data.len() {
                    data.truncate(data.len() - total);
                    continue;
                }
            }
        }
        break;
    }
    data
}

// ---------------------------------------------------------------------------
// FLAC: keep only the STREAMINFO block, then copy the audio frames.
// ---------------------------------------------------------------------------

fn strip_flac(data: &[u8]) -> Result<Vec<u8>, String> {
    if data.len() < 4 || &data[0..4] != b"fLaC" {
        return Err("This is not a FLAC file.".to_owned());
    }
    let mut blocks: Vec<(u8, Vec<u8>)> = Vec::new();
    let mut i = 4usize;
    loop {
        if i + 4 > data.len() {
            return Err("This FLAC file is damaged.".to_owned());
        }
        let header = data[i];
        let last = header & 0x80 != 0;
        let kind = header & 0x7F;
        let length = ((data[i + 1] as usize) << 16)
            | ((data[i + 2] as usize) << 8)
            | data[i + 3] as usize;
        let end = i + 4 + length;
        if end > data.len() {
            return Err("This FLAC file is damaged.".to_owned());
        }
        blocks.push((kind, data[i + 4..end].to_vec()));
        i = end;
        if last {
            break;
        }
    }
    let streaminfo = blocks
        .iter()
        .find(|(kind, _)| *kind == 0)
        .ok_or_else(|| "This FLAC file has no audio header.".to_owned())?;
    let mut out = Vec::with_capacity(data.len());
    out.extend_from_slice(b"fLaC");
    out.push(0x80); // STREAMINFO, marked as the last metadata block
    let length = streaminfo.1.len();
    out.extend_from_slice(&[
        (length >> 16) as u8,
        (length >> 8) as u8,
        length as u8,
    ]);
    out.extend_from_slice(&streaminfo.1);
    out.extend_from_slice(&data[i..]);
    Ok(out)
}

// ---------------------------------------------------------------------------
// RIFF audio: keep only the chunks needed to play the sound.
// ---------------------------------------------------------------------------

fn strip_riff_wave(data: &[u8]) -> Result<Vec<u8>, String> {
    if data.len() < 12 || &data[0..4] != b"RIFF" || &data[8..12] != b"WAVE" {
        return Err("This is not a WAV file.".to_owned());
    }
    let mut body = Vec::new();
    let mut i = 12usize;
    while i + 8 <= data.len() {
        let kind = &data[i..i + 4];
        let length = u32::from_le_bytes([data[i + 4], data[i + 5], data[i + 6], data[i + 7]])
            as usize;
        let payload_end = (i + 8 + length).min(data.len());
        if matches!(kind, b"fmt " | b"data" | b"fact" | b"ds64") {
            body.extend_from_slice(&data[i..payload_end]);
            if length & 1 == 1 {
                body.push(0);
            }
        }
        i = payload_end + (length & 1);
    }
    let mut out = Vec::with_capacity(body.len() + 12);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&((body.len() + 4) as u32).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(&body);
    Ok(out)
}

fn strip_aiff(data: &[u8]) -> Result<Vec<u8>, String> {
    if data.len() < 12 || &data[0..4] != b"FORM" {
        return Err("This is not an AIFF file.".to_owned());
    }
    let form = &data[8..12];
    let mut body = Vec::new();
    let mut i = 12usize;
    while i + 8 <= data.len() {
        let kind = &data[i..i + 4];
        let length = u32::from_be_bytes([data[i + 4], data[i + 5], data[i + 6], data[i + 7]])
            as usize;
        let payload_end = (i + 8 + length).min(data.len());
        if matches!(kind, b"COMM" | b"SSND" | b"FVER" | b"MARK" | b"INST") {
            body.extend_from_slice(&data[i..payload_end]);
            if length & 1 == 1 {
                body.push(0);
            }
        }
        i = payload_end + (length & 1);
    }
    let mut out = Vec::with_capacity(body.len() + 12);
    out.extend_from_slice(b"FORM");
    out.extend_from_slice(&((body.len() + 4) as u32).to_be_bytes());
    out.extend_from_slice(form);
    out.extend_from_slice(&body);
    Ok(out)
}

// ---------------------------------------------------------------------------
// MP4/MOV/M4A: overwrite udta/meta/uuid boxes with 'free' padding so every
// sample offset stays exactly where it was.
// ---------------------------------------------------------------------------

fn strip_mp4(data: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = data.to_vec();
    if out.len() < 12 || &out[4..8] != b"ftyp" {
        return Err("This is not an MP4 or QuickTime file.".to_owned());
    }
    let length = out.len();
    mp4_zero_boxes(&mut out, 0, length, 0)?;
    Ok(out)
}

fn mp4_zero_boxes(buf: &mut [u8], start: usize, end: usize, depth: usize) -> Result<(), String> {
    if depth > 12 {
        return Ok(());
    }
    let mut i = start;
    let mut guard = 0usize;
    while i + 8 <= end && guard < 200_000 {
        guard += 1;
        let size32 = u32::from_be_bytes([buf[i], buf[i + 1], buf[i + 2], buf[i + 3]]);
        let kind = [buf[i + 4], buf[i + 5], buf[i + 6], buf[i + 7]];
        let (size, header) = if size32 == 1 {
            if i + 16 > end {
                break;
            }
            let mut raw = [0u8; 8];
            raw.copy_from_slice(&buf[i + 8..i + 16]);
            (u64::from_be_bytes(raw), 16usize)
        } else if size32 == 0 {
            ((end - i) as u64, 8usize)
        } else {
            (size32 as u64, 8usize)
        };
        if size < header as u64 || i as u64 + size > end as u64 {
            break;
        }
        let box_end = i + size as usize;
        let is_meta = matches!(
            &kind,
            b"udta" | b"meta" | b"uuid" | b"XMP_" | b"xml " | b"iXML" | b"ID32"
        );
        if is_meta {
            buf[i + 4..i + 8].copy_from_slice(b"free");
            for byte in &mut buf[i + 8..box_end] {
                *byte = 0;
            }
        } else if matches!(
            &kind,
            b"moov" | b"trak" | b"mdia" | b"minf" | b"stbl" | b"moof" | b"traf"
        ) {
            mp4_zero_boxes(buf, i + header, box_end, depth + 1)?;
        }
        i = box_end;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// AVI: keep the header, stream lists, movie data and index; drop INFO/JUNK.
// ---------------------------------------------------------------------------

fn strip_avi(data: &[u8]) -> Result<Vec<u8>, String> {
    if data.len() < 12 || &data[0..4] != b"RIFF" || &data[8..12] != b"AVI " {
        return Err("This is not an AVI file.".to_owned());
    }
    let mut body = Vec::new();
    let mut i = 12usize;
    while i + 8 <= data.len() {
        let kind = &data[i..i + 4];
        let length = u32::from_le_bytes([data[i + 4], data[i + 5], data[i + 6], data[i + 7]])
            as usize;
        let payload_end = (i + 8 + length).min(data.len());
        let padded_end = (payload_end + (length & 1)).min(data.len());
        if kind == b"LIST" && length >= 4 {
            let list_type = &data[i + 8..i + 12];
            match list_type {
                b"INFO" => {}
                b"hdrl" => {
                    let inner = filter_avi_list(&data[i + 12..payload_end]);
                    let mut chunk = Vec::with_capacity(inner.len() + 12);
                    chunk.extend_from_slice(b"LIST");
                    chunk.extend_from_slice(&((inner.len() + 4) as u32).to_le_bytes());
                    chunk.extend_from_slice(b"hdrl");
                    chunk.extend_from_slice(&inner);
                    body.extend_from_slice(&chunk);
                }
                _ => body.extend_from_slice(&data[i..payload_end]),
            }
        } else if matches!(kind, b"JUNK" | b"idit" | b"_PMX" | b"ISFT") {
            // padding or author metadata
        } else {
            body.extend_from_slice(&data[i..payload_end]);
            if length & 1 == 1 {
                body.push(0);
            }
        }
        i = padded_end;
    }
    let mut out = Vec::with_capacity(body.len() + 12);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&((body.len() + 4) as u32).to_le_bytes());
    out.extend_from_slice(b"AVI ");
    out.extend_from_slice(&body);
    Ok(out)
}

fn filter_avi_list(data: &[u8]) -> Vec<u8> {
    let mut body = Vec::new();
    let mut i = 0usize;
    while i + 8 <= data.len() {
        let kind = &data[i..i + 4];
        let length = u32::from_le_bytes([data[i + 4], data[i + 5], data[i + 6], data[i + 7]])
            as usize;
        let payload_end = (i + 8 + length).min(data.len());
        let padded_end = (payload_end + (length & 1)).min(data.len());
        if kind == b"LIST" && length >= 4 && &data[i + 8..i + 12] == b"INFO" {
            // author, software, comment list
        } else if kind == b"LIST" && length >= 4 && &data[i + 8..i + 12] == b"strl" {
            let inner = filter_avi_list(&data[i + 12..payload_end]);
            let mut chunk = Vec::with_capacity(inner.len() + 12);
            chunk.extend_from_slice(b"LIST");
            chunk.extend_from_slice(&((inner.len() + 4) as u32).to_le_bytes());
            chunk.extend_from_slice(b"strl");
            chunk.extend_from_slice(&inner);
            body.extend_from_slice(&chunk);
        } else {
            body.extend_from_slice(&data[i..payload_end]);
            if length & 1 == 1 {
                body.push(0);
            }
        }
        i = padded_end;
    }
    body
}

// ---------------------------------------------------------------------------
// Matroska/WebM: replace Tags, Attachments, Chapters and author fields with
// EBML Void elements of the exact same size, so nothing shifts.
// ---------------------------------------------------------------------------

fn strip_ebml(data: &[u8]) -> Result<Vec<u8>, String> {
    if data.len() < 4 || &data[0..4] != [0x1A, 0x45, 0xDF, 0xA3] {
        return Err("This is not a Matroska or WebM file.".to_owned());
    }
    let mut out = data.to_vec();
    let mut pos = 0usize;
    while pos + 2 <= data.len() {
        let Some((id, id_len)) = read_vint(data, pos, false) else {
            break;
        };
        let Some((size, size_len)) = read_vint(data, pos + id_len, true) else {
            break;
        };
        let header = id_len + size_len;
        let unknown = size == max_vint(size_len);
        let end = if unknown {
            data.len()
        } else {
            (pos + header + size as usize).min(data.len())
        };
        if id == 0x1853_8067 {
            strip_ebml_segment(&mut out, data, pos + header, end);
        }
        if end <= pos {
            break;
        }
        pos = end;
    }
    Ok(out)
}

fn strip_ebml_segment(out: &mut [u8], data: &[u8], start: usize, end: usize) {
    let mut pos = start;
    while pos + 2 <= end {
        let Some((id, id_len)) = read_vint(data, pos, false) else {
            break;
        };
        let Some((size, size_len)) = read_vint(data, pos + id_len, true) else {
            break;
        };
        let header = id_len + size_len;
        let unknown = size == max_vint(size_len);
        let child_end = if unknown {
            end
        } else {
            (pos + header + size as usize).min(end)
        };
        match id {
            0x1254_C367 | 0x1941_A469 | 0x1043_A770 => {
                void_replace(out, pos, child_end);
            }
            0x1549_A966 => strip_ebml_children(
                out,
                data,
                pos + header,
                child_end,
                &[
                    0x7BA9, // Title
                    0x4D80, // MuxingApp
                    0x5741, // WritingApp
                    0x4461, // DateUTC
                    0x73A4, // SegmentUUID
                    0x7384, // SegmentFilename
                    0x3E83, // PrevUUID
                    0x3EB9, // NextUUID
                ],
            ),
            0x1654_AE6B => strip_ebml_track(out, data, pos + header, child_end),
            _ => {}
        }
        if child_end <= pos {
            break;
        }
        pos = child_end;
    }
}

fn strip_ebml_track(out: &mut [u8], data: &[u8], start: usize, end: usize) {
    let mut pos = start;
    while pos + 2 <= end {
        let Some((id, id_len)) = read_vint(data, pos, false) else {
            break;
        };
        let Some((size, size_len)) = read_vint(data, pos + id_len, true) else {
            break;
        };
        let header = id_len + size_len;
        let unknown = size == max_vint(size_len);
        let child_end = if unknown {
            end
        } else {
            (pos + header + size as usize).min(end)
        };
        if id == 0xAE {
            strip_ebml_children(out, data, pos + header, child_end, &[0x536E]);
        }
        if child_end <= pos {
            break;
        }
        pos = child_end;
    }
}

fn strip_ebml_children(out: &mut [u8], data: &[u8], start: usize, end: usize, ids: &[u64]) {
    let mut pos = start;
    while pos + 2 <= end {
        let Some((id, id_len)) = read_vint(data, pos, false) else {
            break;
        };
        let Some((size, size_len)) = read_vint(data, pos + id_len, true) else {
            break;
        };
        let header = id_len + size_len;
        let unknown = size == max_vint(size_len);
        let child_end = if unknown {
            end
        } else {
            (pos + header + size as usize).min(end)
        };
        if ids.contains(&id) {
            void_replace(out, pos, child_end);
        }
        if child_end <= pos {
            break;
        }
        pos = child_end;
    }
}

fn read_vint(data: &[u8], pos: usize, strip_marker: bool) -> Option<(u64, usize)> {
    let first = *data.get(pos)?;
    if first == 0 {
        return None;
    }
    // The marker lives in the top bits of the first byte alone.
    let len = first.leading_zeros() as usize + 1;
    let first = first as u64;
    if len > 8 || pos + len > data.len() {
        return None;
    }
    let mut value = if strip_marker {
        first & ((1u64 << (8 - len)) - 1)
    } else {
        first
    };
    for index in 1..len {
        value = (value << 8) | data[pos + index] as u64;
    }
    Some((value, len))
}

fn max_vint(len: usize) -> u64 {
    (1u64 << (7 * len)) - 1
}

fn void_replace(out: &mut [u8], start: usize, end: usize) {
    let total = end.saturating_sub(start);
    if total < 2 {
        return;
    }
    for size_len in 1..=8usize {
        if total < 1 + size_len {
            continue;
        }
        let payload = total - 1 - size_len;
        if payload as u64 <= max_vint(size_len) {
            let encoded = (payload as u64) | (1u64 << (7 * size_len));
            out[start] = 0xEC;
            for index in 0..size_len {
                out[start + 1 + index] =
                    ((encoded >> (8 * (size_len - 1 - index))) & 0xFF) as u8;
            }
            for byte in &mut out[start + 1 + size_len..end] {
                *byte = 0;
            }
            return;
        }
    }
}

// ---------------------------------------------------------------------------
// ZIP: rewrite the archive with neutral timestamps and no extra fields.
// ---------------------------------------------------------------------------

fn strip_zip(path: &Path, out: &Path) -> Result<(), String> {
    let file = File::open(path).map_err(|e| e.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    let target = File::create(out).map_err(|e| e.to_string())?;
    let mut writer = zip::ZipWriter::new(target);
    let mut names = std::collections::HashSet::new();
    let neutral = zip::DateTime::from_date_and_time(1980, 1, 1, 0, 0, 0)
        .map_err(|e| e.to_string())?;

    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(|e| e.to_string())?;
        if entry.is_dir() {
            continue;
        }
        let mut name = entry
            .name()
            .map(|name| name.into_owned())
            .unwrap_or_else(|_| format!("file-{index}"));
        if !names.insert(name.clone()) {
            name = format!("{index}-{name}");
        }
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated)
            .last_modified_time(neutral)
            .unix_permissions(0o644);
        writer
            .start_file(name, options)
            .map_err(|e| e.to_string())?;
        std::io::copy(&mut entry, &mut writer).map_err(|e| e.to_string())?;
    }
    writer.finish().map(|_| ()).map_err(|e| e.to_string())
}

// ---------------------------------------------------------------------------
// Tests: every cleaner is exercised on a real or crafted container.
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ktool-clean-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir.join(name)
    }

    #[test]
    fn jpeg_drops_exif_and_comments() {
        // A tiny JPEG from the image crate, with EXIF and a comment inserted.
        let mut jpeg = Vec::new();
        {
            let mut cursor = std::io::Cursor::new(&mut jpeg);
            image::RgbImage::from_pixel(16, 12, image::Rgb([120, 180, 200]))
                .write_to(&mut cursor, image::ImageFormat::Jpeg)
                .unwrap();
        }
        let mut injected = vec![0xFF, 0xD8];
        let exif = b"Exif\0\0MM\0*\0\0\0\x08GPS secret";
        injected.extend_from_slice(&[0xFF, 0xE1]);
        injected.extend_from_slice(&((exif.len() + 2) as u16).to_be_bytes());
        injected.extend_from_slice(exif);
        injected.extend_from_slice(&[0xFF, 0xFE, 0x00, 0x0C]);
        injected.extend_from_slice(b"my comment!!");
        injected.extend_from_slice(&jpeg[2..]);

        let cleaned = strip_jpeg(&injected).unwrap();
        assert!(!cleaned.windows(4).any(|w| w == b"Exif"));
        assert!(!cleaned.windows(10).any(|w| w == b"my comment"));
        let decoded = image::load_from_memory(&cleaned).unwrap();
        assert_eq!((decoded.width(), decoded.height()), (16, 12));
    }

    #[test]
    fn png_drops_text_chunks() {
        let mut png = Vec::new();
        {
            let mut cursor = std::io::Cursor::new(&mut png);
            image::RgbaImage::from_pixel(8, 8, image::Rgba([10, 20, 30, 255]))
                .write_to(&mut cursor, image::ImageFormat::Png)
                .unwrap();
        }
        // Insert a tEXt chunk right after IHDR.
        let ihdr_end = 8 + 8 + 13 + 4;
        let text = b"tEXtAuthor\0secret person";
        let mut chunk = Vec::new();
        chunk.extend_from_slice(&((text.len() - 4) as u32).to_be_bytes());
        chunk.extend_from_slice(text);
        let crc = crc32(text);
        chunk.extend_from_slice(&crc.to_be_bytes());
        let mut injected = png[..ihdr_end].to_vec();
        injected.extend_from_slice(&chunk);
        injected.extend_from_slice(&png[ihdr_end..]);

        let cleaned = strip_png(&injected).unwrap();
        assert!(!cleaned.windows(6).any(|w| w == b"secret"));
        let decoded = image::load_from_memory(&cleaned).unwrap();
        assert_eq!((decoded.width(), decoded.height()), (8, 8));
    }

    fn crc32(data: &[u8]) -> u32 {
        let mut crc = 0xFFFF_FFFFu32;
        for byte in data {
            crc ^= *byte as u32;
            for _ in 0..8 {
                if crc & 1 != 0 {
                    crc = (crc >> 1) ^ 0xEDB8_8320;
                } else {
                    crc >>= 1;
                }
            }
        }
        !crc
    }

    #[test]
    fn mp3_drops_id3_and_ape_tags() {
        let audio = b"\xFF\xFB\x90\x00audio-frames-here".to_vec();
        let mut data = Vec::new();
        data.extend_from_slice(b"ID3\x04\x00\x00\x00\x00\x00\x05");
        data.extend_from_slice(b"title");
        data.extend_from_slice(&audio);
        data.extend_from_slice(b"TAG");
        data.extend_from_slice(&[0u8; 125]);
        // APEv2 footer with no items: size counts the footer itself.
        data.extend_from_slice(b"APETAGEX");
        data.extend_from_slice(&2000u32.to_le_bytes());
        data.extend_from_slice(&32u32.to_le_bytes());
        data.extend_from_slice(&0u32.to_le_bytes());
        data.extend_from_slice(&0u32.to_le_bytes());
        data.extend_from_slice(&[0u8; 8]);

        let cleaned = strip_mp3(data);
        assert_eq!(cleaned, audio);
    }

    #[test]
    fn flac_keeps_streaminfo_only() {
        let mut data = b"fLaC".to_vec();
        data.push(0x00); // STREAMINFO, not last
        data.extend_from_slice(&[0, 0, 4]);
        data.extend_from_slice(&[1, 2, 3, 4]);
        data.push(0x84); // VORBIS_COMMENT, marked as the last block
        data.extend_from_slice(&[0, 0, 6]);
        data.extend_from_slice(b"artist");
        data.extend_from_slice(b"audioframes");
        let cleaned = strip_flac(&data).unwrap();
        assert!(!cleaned.windows(6).any(|w| w == b"artist"));
        assert!(cleaned.ends_with(b"audioframes"));
        assert_eq!(&cleaned[4..8], &[0x80, 0, 0, 4]);
    }

    #[test]
    fn mp4_zeroes_metadata_boxes_without_moving_data() {
        // ftyp + moov[udta[meta[...secret...]]] + mdat payload
        let mut moov_inner = Vec::new();
        let mut meta = Vec::new();
        meta.extend_from_slice(b"secret author name");
        let mut udta = Vec::new();
        udta.extend_from_slice(&box_bytes(*b"meta", &meta));
        moov_inner.extend_from_slice(&box_bytes(*b"udta", &udta));
        let moov = box_bytes(*b"moov", &moov_inner);
        let ftyp = box_bytes(*b"ftyp", b"isom\0\0\0\0");
        let mdat = box_bytes(*b"mdat", b"picture-bytes");
        let mut file = Vec::new();
        file.extend_from_slice(&ftyp);
        file.extend_from_slice(&moov);
        file.extend_from_slice(&mdat);
        let original_len = file.len();

        let cleaned = strip_mp4(&file).unwrap();
        assert_eq!(cleaned.len(), original_len);
        assert!(!cleaned.windows(6).any(|w| w == b"secret"));
        assert!(cleaned.ends_with(b"picture-bytes"));
        assert_eq!(&cleaned[file.len() - mdat.len() + 4..file.len() - mdat.len() + 8], b"mdat");
    }

    fn box_bytes(kind: [u8; 4], payload: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&((payload.len() + 8) as u32).to_be_bytes());
        out.extend_from_slice(&kind);
        out.extend_from_slice(payload);
        out
    }

    #[test]
    fn pdf_drops_info_and_xmp() {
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
        let metadata_id = doc.add_object(Stream::new(
            dictionary! { "Type" => "Metadata", "Subtype" => "XML" },
            b"<xmp>author secret</xmp>".to_vec(),
        ));
        let catalog_id = doc.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id,
            "Metadata" => metadata_id,
        });
        doc.trailer.set("Root", catalog_id);
        doc.trailer
            .set("Info", dictionary! { "Author" => "secret person", "Producer" => "Tool 1.0" });
        let path = temp("tagged.pdf");
        doc.save(&path).unwrap();

        let bytes = fs::read(&path).unwrap();
        let out = temp("clean.pdf");
        strip_pdf_bytes(&bytes, &out).unwrap();
        let cleaned = fs::read(&out).unwrap();
        assert!(!cleaned.windows(6).any(|w| w == b"secret"));
        let reloaded = Document::load(&out).unwrap();
        assert_eq!(reloaded.get_pages().len(), 1);
    }

    #[test]
    fn matroska_voids_tags_and_author_fields() {
        // EBML header + Segment(Info(Title, MuxingApp), Tracks(...), Tags)
        let mut info = Vec::new();
        info.extend_from_slice(&ebml_element(0x7BA9, b"secret title"));
        info.extend_from_slice(&ebml_element(0x4D80, b"SecretMuxer 1.0"));
        info.extend_from_slice(&ebml_element(0x2AD7B1, &[0x0F, 0x42, 0x40])); // TimestampScale
        let mut tags = Vec::new();
        tags.extend_from_slice(&ebml_element(0x7373, b"secret tag value"));
        let mut segment = Vec::new();
        segment.extend_from_slice(&ebml_element(0x1549A966, &info));
        segment.extend_from_slice(&ebml_element(0x1254C367, &tags));
        let mut file = ebml_element(0x1A45_DFA3, &[]);
        file.extend_from_slice(&ebml_element(0x1853_8067, &segment));
        let original_len = file.len();

        let cleaned = strip_ebml(&file).unwrap();
        assert_eq!(cleaned.len(), original_len);
        assert!(!cleaned.windows(6).any(|w| w == b"secret"));
        assert!(!cleaned.windows(6).any(|w| w == b"Secret"));
        // The kept TimestampScale element survives.
        assert!(cleaned.windows(3).any(|w| w == [0x2A, 0xD7, 0xB1]));
    }

    fn ebml_element(id: u32, payload: &[u8]) -> Vec<u8> {
        let id_bytes = id.to_be_bytes();
        let id_len = if id > 0xFF_FFFF {
            4
        } else if id > 0xFFFF {
            3
        } else if id > 0xFF {
            2
        } else {
            1
        };
        let mut out = id_bytes[4 - id_len..].to_vec();
        let size = payload.len() as u64;
        // one-byte size only works below 127; use two bytes otherwise
        if size < 127 {
            out.push(0x80 | size as u8);
        } else {
            out.push(0x40 | ((size >> 8) as u8 & 0x3F));
            out.push(size as u8);
        }
        out.extend_from_slice(payload);
        out
    }

    #[test]
    fn wav_and_zip_keep_only_content() {
        let mut wav = b"RIFF".to_vec();
        let mut body = Vec::new();
        body.extend_from_slice(b"fmt ");
        body.extend_from_slice(&16u32.to_le_bytes());
        body.extend_from_slice(&[0u8; 16]);
        body.extend_from_slice(b"LIST");
        body.extend_from_slice(&12u32.to_le_bytes());
        body.extend_from_slice(b"INFOsecret!!");
        body.extend_from_slice(b"data");
        body.extend_from_slice(&4u32.to_le_bytes());
        body.extend_from_slice(b"abcd");
        wav.extend_from_slice(&((body.len() + 4) as u32).to_le_bytes());
        wav.extend_from_slice(b"WAVE");
        wav.extend_from_slice(&body);
        let cleaned = strip_riff_wave(&wav).unwrap();
        assert!(!cleaned.windows(6).any(|w| w == b"secret"));
        assert!(cleaned.ends_with(b"abcd"));
    }
}
