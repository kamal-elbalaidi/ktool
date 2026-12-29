# Ktool

Ktool is a simple desktop app for working with images, videos, audio and PDF files.

It is built with Rust. Your files stay on your computer.

## Features

- Convert, resize and compress images.
- Convert, resize and merge videos.
- Convert and merge audio files.
- Merge, split and compress PDF files.
- Extract text from PDF files.
- Create ZIP files.

## Download

Go to the [Releases page](https://github.com/kamal-elbalaidi/ktool/releases).

Download the file for your operating system, then run it.

> No release files are available yet. You can build Ktool from source by following the steps below.

## Install on Linux

1. Install Rust:
   [rustup.rs](https://rustup.rs/)

2. Install the build tools and libraries.

   **Ubuntu / Debian:**
   ```bash
   sudo apt update
   sudo apt install build-essential pkg-config libx11-dev libwayland-dev libxkbcommon-dev libssl-dev
   ```

   **Fedora:**
   ```bash
   sudo dnf install gcc gcc-c++ make pkgconf-pkg-config libX11-devel wayland-devel libxkbcommon-devel openssl-devel
   ```

   **Arch Linux:**
   ```bash
   sudo pacman -S base-devel pkgconf libx11 wayland libxkbcommon openssl
   ```

   **Void Linux:**
   ```bash
   sudo xbps-install -S rust cargo base-devel pkg-config libX11-devel wayland-devel libxkbcommon-devel openssl-devel
   ```

3. Clone the project and build it:

   ```bash
   git clone https://github.com/kamal-elbalaidi/ktool.git
   cd ktool/app
   cargo build --release
   ```

4. Run Ktool:

   ```bash
   ./target/release/ktool
   ```

## Install on Windows

1. Install Rust from [rustup.rs](https://rustup.rs/).
2. Install the **Visual Studio Build Tools** with the **Desktop development with C++** workload.
3. Open PowerShell and run:

   ```powershell
   git clone https://github.com/kamal-elbalaidi/ktool.git
   cd ktool\app
   cargo build --release
   .\target\release\ktool.exe
   ```

## FFmpeg

Ktool uses FFmpeg for video and audio work.

The app can download FFmpeg when it is needed. You do not need to install it yourself.

## Need help?

Open an [issue](https://github.com/kamal-elbalaidi/ktool/issues).

## License

MIT
