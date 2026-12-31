//! Embeds the Ktool icon and version info into the Windows executable.

use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/ktool-icon.ico");
    println!("cargo:rerun-if-changed=Cargo.toml");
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
    let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.0.0".to_owned());
    let mut parts = version
        .split(['.', '-', '+'])
        .filter_map(|part| part.parse::<u32>().ok())
        .collect::<Vec<_>>();
    parts.resize(4, 0);
    let numeric = format!("{},{},{},{}", parts[0], parts[1], parts[2], parts[3]);
    let rc = format!(
        "1 ICON \"{rc_icon}\"\n\
         1 VERSIONINFO\n\
         FILEVERSION {numeric}\n\
         PRODUCTVERSION {numeric}\n\
         FILEFLAGSMASK 0x3fL\n\
         FILEFLAGS 0x0L\n\
         FILEOS 0x40004L\n\
         FILETYPE 0x1L\n\
         FILESUBTYPE 0x0L\n\
         BEGIN\n\
         \x20   BLOCK \"StringFileInfo\"\n\
         \x20   BEGIN\n\
         \x20       BLOCK \"040904b0\"\n\
         \x20       BEGIN\n\
         \x20           VALUE \"CompanyName\", \"Ktool\"\n\
         \x20           VALUE \"FileDescription\", \"Ktool - convert and merge images, video, audio and documents\"\n\
         \x20           VALUE \"FileVersion\", \"{version}\"\n\
         \x20           VALUE \"InternalName\", \"ktool\"\n\
         \x20           VALUE \"OriginalFilename\", \"ktool.exe\"\n\
         \x20           VALUE \"ProductName\", \"Ktool\"\n\
         \x20           VALUE \"ProductVersion\", \"{version}\"\n\
         \x20       END\n\
         \x20   END\n\
         \x20   BLOCK \"VarFileInfo\"\n\
         \x20   BEGIN\n\
         \x20       VALUE \"Translation\", 0x409, 1200\n\
         \x20   END\n\
         END\n"
    );
    if std::fs::write(&rc_path, rc).is_err() {
        return;
    }

    let target_env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    let (obj, embedded) = if target_env == "msvc" {
        let obj = out_dir.join("ktool-icon.res");
        let ok = find_rc().is_some_and(|rc| compile_with_rc(&rc, &rc_path, &obj));
        (obj, ok)
    } else {
        let target = match std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
            Ok("aarch64") => "pe-aarch64",
            Ok("x86") => "pe-i386",
            _ => "pe-x86-64",
        };
        let obj = out_dir.join("ktool-icon.res.o");
        let ok = find_windres(&manifest)
            .is_some_and(|windres| compile_with_windres(&windres, target, &rc_path, &obj));
        (obj, ok)
    };
    if embedded {
        println!("cargo:rustc-link-arg-bins={}", obj.display());
    } else {
        println!("cargo:warning=no resource compiler was found; the executable icon was not embedded");
    }
}

fn compile_with_windres(windres: &Path, target: &str, rc_path: &Path, obj: &Path) -> bool {
    // windres looks up its C preprocessor by name, so expose the toolchain bin
    // directory even when it was located through `.cargo/config.toml`.
    let bin_dir = windres
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_default();
    let path_var = std::env::var_os("PATH").unwrap_or_default();
    let mut paths = vec![bin_dir.clone()];
    paths.extend(std::env::split_paths(&path_var));
    let joined = std::env::join_paths(paths).unwrap_or(path_var);
    Command::new(windres)
        .arg("-i")
        .arg(rc_path)
        .arg("-o")
        .arg(obj)
        .arg("-O")
        .arg("coff")
        .arg(format!("--target={target}"))
        .env("PATH", joined)
        .current_dir(&bin_dir)
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

fn compile_with_rc(rc: &Path, rc_path: &Path, obj: &Path) -> bool {
    Command::new(rc)
        .arg("/nologo")
        .arg("/fo")
        .arg(obj)
        .arg(rc_path)
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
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
    if let Ok(config) = std::fs::read_to_string(manifest.join(".cargo").join("config.toml")) {
        for line in config.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            if key.trim() != "linker" {
                continue;
            }
            let linker = value.trim().trim_matches('"').replace('/', "\\");
            if let Some(dir) = Path::new(&linker).parent() {
                for name in names {
                    let candidate = dir.join(name);
                    if candidate.is_file() {
                        return Some(candidate);
                    }
                }
            }
        }
    }
    // CI runners (windows-latest) ship MinGW/MSYS2 toolchains outside PATH.
    let common = [
        r"C:\msys64\ucrt64\bin\windres.exe",
        r"C:\msys64\mingw64\bin\windres.exe",
        r"C:\mingw64\bin\windres.exe",
        r"C:\ProgramData\mingw64\mingw64\bin\windres.exe",
        r"C:\ProgramData\chocolatey\lib\mingw\tools\install\mingw64\bin\windres.exe",
        r"C:\Program Files\Git\mingw64\bin\windres.exe",
    ];
    common
        .into_iter()
        .map(PathBuf::from)
        .find(|candidate| candidate.is_file())
}

/// Resource compiler shipped with Visual Studio (used for the MSVC target
/// on CI runners, where MinGW's windres is not installed).
fn find_rc() -> Option<PathBuf> {
    if let Ok(value) = std::env::var("RC") {
        let path = PathBuf::from(value);
        if path.is_file() {
            return Some(path);
        }
    }
    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join("rc.exe");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    // The resource compiler ships with the Windows SDK, not with MSVC itself.
    // CI images install the SDK under Windows Kits\10\bin\<version>\<arch>.
    for kits in [r"C:\Program Files (x86)\Windows Kits\10\bin", r"C:\Program Files\Windows Kits\10\bin"] {
        let Ok(entries) = std::fs::read_dir(kits) else {
            continue;
        };
        let mut versions: Vec<PathBuf> = entries
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| path.is_dir())
            .collect();
        versions.sort();
        versions.reverse();
        for version in versions {
            for arch in ["x64", "x86"] {
                let candidate = version.join(arch).join("rc.exe");
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }
    // Last resort: the Visual Studio installer may know where the SDK lives.
    for program_files in [r"C:\Program Files (x86)", r"C:\Program Files"] {
        let vswhere = Path::new(program_files)
            .join("Microsoft Visual Studio")
            .join("Installer")
            .join("vswhere.exe");
        if !vswhere.is_file() {
            continue;
        }
        let Ok(output) = Command::new(&vswhere)
            .args(["-latest", "-products", "*", "-property", "installationPath"])
            .output()
        else {
            continue;
        };
        let root = PathBuf::from(String::from_utf8_lossy(&output.stdout).trim());
        let Ok(entries) = std::fs::read_dir(root.join("VC").join("Tools").join("MSVC")) else {
            continue;
        };
        let mut versions: Vec<PathBuf> = entries
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| path.is_dir())
            .collect();
        versions.sort();
        versions.reverse();
        for version in versions {
            for host in ["Hostx64", "Hostx86"] {
                for arch in ["x64", "x86"] {
                    let candidate = version
                        .join("bin")
                        .join(host)
                        .join(arch)
                        .join("rc.exe");
                    if candidate.is_file() {
                        return Some(candidate);
                    }
                }
            }
        }
    }
    None
}
