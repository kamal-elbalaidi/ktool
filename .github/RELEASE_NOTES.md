# Ktool 1.1.1

Ktool is a compact, private desktop studio for images, video, audio, documents
and printing. Everything runs locally.

## Downloads

| Platform | File |
| --- | --- |
| Linux (x86_64) | `Ktool-1.1.1-x86_64.AppImage` |
| Windows (x64) | `Ktool-1.1.1-windows-x64.exe` |

`SHA256SUMS.txt` contains the checksums of both files.

## What's new in 1.1.1

- **New app icon** — the retro pixel-art Ktool badge now ships everywhere: in
  the executable, the window and taskbar, the Linux desktop entry and the
  AppImage. The Windows `.ico` includes seven sizes (16 to 256 px) and the
  AppImage installs PNG icons from 32 to 512 px, so the icon stays crisp on
  every dock, panel and display scale.

## Highlights

- **Images** — convert, resize and compress pictures. Compress always writes a
  real JPEG (quality slider, default 82%), so files actually get smaller.
- **Video & audio** — convert, resize, extract audio and merge clips with
  FFmpeg, downloaded automatically when needed.
- **Documents** — merge, split, compress and extract text from PDFs, and build
  ZIP archives.
- **Tools** — clean metadata from images, PDFs and Office files, plus a
  visual resize editor.
- **Print centre** — queue PDFs, slides, images and text files and send them
  to any installed printer (Windows print service).
- **Notifications** — every result is collected in the bell menu.
- **Look and feel** — a flat, calm Linux/Adwaita-style interface in light or
  dark theme, English, French and Arabic (RTL), with four text sizes and six
  accent colours.
- **Resizable window** — free resizing from 380×520 up to any size; the
  window remembers its last size and every view adapts to it.

## Running the AppImage

```sh
chmod +x Ktool-1.1.1-x86_64.AppImage
./Ktool-1.1.1-x86_64.AppImage
```

If your distribution does not ship FUSE 2 (for example Ubuntu 24.04 without
`libfuse2t64`), run it with `--appimage-extract-and-run`.

## Running the Windows executable

Download `Ktool-1.1.1-windows-x64.exe` and double-click it. No installer is
needed. The build is not code-signed, so Windows SmartScreen may ask you to
confirm: choose **More info → Run anyway**.
