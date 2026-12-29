# Ktool

A private desktop studio for converting and merging images, video, audio and
documents. Built in Rust with `eframe`/`egui`; nothing is uploaded.

## Build and run

```sh
cargo build --release
./target/release/ktool
```

Windows builds use the GNU toolchain configured in `.cargo/config.toml`.
For screenshots or visual checks:

```sh
ktool --screenshot shot.png --theme light --lang ar --tab video
```

Other flags: `--view tools|activity|settings`, `--tab images|video|audio|docs`,
`--op resize|compress|merge|split|zip|text`, `--resize-mode fit|fill|stretch|percent`,
`--format png|jpg|webp|bmp|tiff|gif`, `--empty`.

Any other argument is treated as a file to open. Dropping files onto the Ktool
icon (Windows Explorer or a Linux file manager) therefore opens Ktool with those
files already in the tray, and the wheel switches to their kind: images, video,
audio or PDF documents.

## What it does

- **Images** — convert between PNG, JPG, WebP, BMP, TIFF, GIF, ICO, TGA, QOI,
  PNM, Farbfeld and DDS; compress; resize with Fit, Fill, Stretch or Percent;
  or make a PDF.
- **Video** — convert MP4, MKV, MOV, WebM, AVI, WMV, FLV, MPEG, M4V, TS or GIF;
  resize the frame freely; merge clips; extract the soundtrack.
- **Audio** — convert MP3, WAV, FLAC, OGG, M4A, AAC, OPUS, WMA, AIFF, ALAC or
  AC3; set the bitrate with the quality slider to trade size for fidelity; merge
  recordings.
- **Documents** — merge, compress or split PDFs, extract text as TXT, Markdown,
  CSV or JSON, or zip the whole batch.

## Media engine

Video and audio jobs use FFmpeg. Ktool looks for it through `KTOOL_FFMPEG`,
its own engine folder, next to the executable, and then `PATH`. If none is
found, it downloads a static build once into the user's local data folder
(`Ktool/engine`). The video resize/rotate preview decodes the clip's first frame
with the same engine; when FFmpeg is not installed yet it shows a sample picture
until the engine is ready.

## Files

- Output defaults to `Downloads/Ktool`.
- Preferences live in `config/Ktool/settings.json`.
- `src/ops/` is split by file family: `images.rs`, `docs.rs`, `media.rs`.
