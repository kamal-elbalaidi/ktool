//! Embeds the Ktool icon into the Windows executable's resource section.

use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/ktool-icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let icon = manifest.join("assets").join("ktool-icon.ico");
    if !icon.is_file() {
        return;
    }

    let rc_path = out_dir.join("ktool-icon.rc");
    let rc_icon = icon.display().to_string().replace('\\', "/");
    let rc = format!("1 ICON \"{rc_icon}\"\n");
    if std::fs::write(&rc_path, rc).is_err() {
        return;
    }

    let Some(windres) = find_windres(&manifest) else {
        println!("cargo:warning=windres was not found; the executable icon was not embedded");
        return;
    };

    let target = match std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
        Ok("aarch64") => "pe-aarch64",
        Ok("x86") => "pe-i386",
        _ => "pe-x86-64",
    };
    let obj = out_dir.join("ktool-icon.res.o");
    // windres looks up its C preprocessor by name, so expose the MinGW bin
    // directory even when it was located through `.cargo/config.toml`.
    let bin_dir = windres
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_default();
    let path_var = std::env::var_os("PATH").unwrap_or_default();
    let mut paths = vec![bin_dir.clone()];
    paths.extend(std::env::split_paths(&path_var));
    let joined = std::env::join_paths(paths).unwrap_or(path_var);
    let status = Command::new(&windres)
        .arg("-i")
        .arg(&rc_path)
        .arg("-o")
        .arg(&obj)
        .arg("-O")
        .arg("coff")
        .arg(format!("--target={target}"))
        .env("PATH", joined)
        .current_dir(&bin_dir)
        .status();
    match status {
        Ok(status) if status.success() => {
            println!("cargo:rustc-link-arg-bins={}", obj.display());
        }
        _ => println!("cargo:warning=windres failed; the executable icon was not embedded"),
    }
}

fn find_windres(manifest: &Path) -> Option<PathBuf> {
    if let Ok(value) = std::env::var("WINDRES") {
        let path = PathBuf::from(value);
        if path.is_file() {
            return Some(path);
        }
    }
    let names = ["windres.exe", "x86_64-w64-mingw32-windres.exe", "windres"];
    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            for name in names {
                let candidate = dir.join(name);
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }
    // The project pins its MinGW linker in .cargo/config.toml; the resource
    // compiler usually sits next to it (for example in w64devkit).
    let config = std::fs::read_to_string(manifest.join(".cargo").join("config.toml")).ok()?;
    for line in config.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if key.trim() != "linker" {
            continue;
        }
        let linker = value.trim().trim_matches('"').replace('/', "\\");
        let dir = Path::new(&linker).parent()?;
        for name in names {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}
