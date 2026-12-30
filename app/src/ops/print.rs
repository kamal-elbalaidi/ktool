//! Printing backend. Files are sent one after another to the chosen printer
//! (or the system default): PowerPoint decks and PDFs go through their
//! registered print handler, while pictures and text / code files are drawn
//! straight onto the print document.

use std::path::Path;

/// One printer installed on this machine, as offered in the Print view.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Printer {
    pub name: String,
    pub is_default: bool,
}

/// Reads the tab-separated output of the PowerShell printer listing.
fn parse_printer_lines(output: &str) -> Vec<Printer> {
    let mut printers = Vec::new();
    for line in output.lines() {
        let Some((flag, name)) = line.split_once('\t') else {
            continue;
        };
        let name = name.trim();
        if name.is_empty() {
            continue;
        }
        printers.push(Printer {
            name: name.to_owned(),
            is_default: flag.trim() == "1",
        });
    }
    printers.sort_by(|a, b| {
        b.is_default
            .cmp(&a.is_default)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    printers
}

/// Lists the printers installed on this machine, system default first.
pub fn list_printers() -> Result<Vec<Printer>, String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        use std::process::Command;

        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let script = "[Console]::OutputEncoding=[System.Text.Encoding]::UTF8; \
            Get-CimInstance Win32_Printer | ForEach-Object { \
            \"$(if ($_.Default) { 1 } else { 0 })`t$($_.Name)\" }";
        let output = Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|err| format!("Could not list printers: {err}"))?;
        if output.status.success() {
            Ok(parse_printer_lines(&String::from_utf8_lossy(&output.stdout)))
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
            Err(if stderr.is_empty() {
                "Could not list printers.".to_owned()
            } else {
                stderr
            })
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        Err("Printing uses the system print service and is available on Windows.".to_owned())
    }
}

pub const PRESENTATION_EXTENSIONS: &[&str] =
    &["ppt", "pptx", "pptm", "pps", "ppsx", "ppsm", "odp"];
pub const PDF_EXTENSIONS: &[&str] = &["pdf"];
pub const IMAGE_EXTENSIONS: &[&str] = &[
    "png", "jpg", "jpeg", "jpe", "jfif", "webp", "bmp", "tif", "tiff", "gif", "ico", "tga", "qoi",
    "ppm", "pgm", "pbm", "pnm", "dds",
];
pub const TEXT_EXTENSIONS: &[&str] = &[
    "txt", "text", "md", "markdown", "rst", "log", "csv", "tsv", "json", "xml", "yaml", "yml",
    "toml", "ini", "cfg", "conf", "env", "html", "htm", "css", "scss", "less", "js", "jsx", "ts",
    "tsx", "mjs", "cjs", "py", "pyw", "rb", "php", "java", "kt", "kts", "scala", "go", "rs", "c",
    "h", "cc", "cpp", "cxx", "hpp", "hh", "cs", "vb", "swift", "m", "mm", "lua", "pl", "pm", "r",
    "dart", "ex", "exs", "erl", "hrl", "hs", "lhs", "clj", "cljs", "sql", "sh", "bash", "zsh",
    "fish", "bat", "cmd", "ps1", "psm1", "psd1", "vbs", "asm", "s", "cmake", "mk", "gradle",
    "groovy", "vue", "svelte", "tex", "bib",
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PrintKind {
    Presentation,
    Pdf,
    Image,
    Text,
}

impl PrintKind {
    pub fn key(self) -> &'static str {
        match self {
            Self::Presentation => "print.kind.presentation",
            Self::Pdf => "print.kind.pdf",
            Self::Image => "print.kind.image",
            Self::Text => "print.kind.text",
        }
    }

    pub fn tag(self) -> &'static str {
        match self {
            Self::Presentation => "PPT",
            Self::Pdf => "PDF",
            Self::Image => "IMG",
            Self::Text => "TXT",
        }
    }

    pub fn extensions(self) -> &'static [&'static str] {
        match self {
            Self::Presentation => PRESENTATION_EXTENSIONS,
            Self::Pdf => PDF_EXTENSIONS,
            Self::Image => IMAGE_EXTENSIONS,
            Self::Text => TEXT_EXTENSIONS,
        }
    }

    fn helper_mode(self) -> &'static str {
        match self {
            Self::Presentation | Self::Pdf => "shell",
            Self::Image => "image",
            Self::Text => "text",
        }
    }
}

/// Which printer path a file takes, or `None` when Ktool cannot print it.
pub fn print_kind(path: &Path) -> Option<PrintKind> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    let kinds = [
        PrintKind::Presentation,
        PrintKind::Pdf,
        PrintKind::Image,
        PrintKind::Text,
    ];
    kinds
        .into_iter()
        .find(|kind| kind.extensions().contains(&ext.as_str()))
}

/// Every extension the print file picker offers.
pub fn extensions() -> Vec<&'static str> {
    [
        PrintKind::Presentation,
        PrintKind::Pdf,
        PrintKind::Image,
        PrintKind::Text,
    ]
    .into_iter()
    .flat_map(|kind| kind.extensions().iter().copied())
    .collect()
}

/// Sends one file to the chosen printer (or the system default when `printer`
/// is `None`) and waits for the helper to finish, so the queue can move on to
/// the next file in order.
pub fn print_file(path: &Path, kind: PrintKind, printer: Option<&str>) -> Result<(), String> {
    if !path.is_file() {
        return Err(format!("File not found: {}", path.display()));
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        use std::process::Command;

        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let helper = helper_script()?;
        let mut command = Command::new("powershell.exe");
        command
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-File",
            ])
            .arg(&helper)
            .arg("-Mode")
            .arg(kind.helper_mode())
            .arg("-Path")
            .arg(path);
        if let Some(printer) = printer.map(str::trim).filter(|name| !name.is_empty()) {
            command.arg("-Printer").arg(printer);
        }
        let output = command
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|err| format!("Could not start the print helper: {err}"))?;
        if output.status.success() {
            Ok(())
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
            let stdout = String::from_utf8_lossy(&output.stdout).trim().to_owned();
            if !stderr.is_empty() {
                Err(stderr)
            } else if !stdout.is_empty() {
                Err(stdout)
            } else {
                Err(format!("The print helper exited with {:?}", output.status.code()))
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (kind, printer);
        Err("Printing uses the system print service and is available on Windows.".to_owned())
    }
}

#[cfg(target_os = "windows")]
fn helper_script() -> Result<std::path::PathBuf, String> {
    let dir = std::env::temp_dir().join("ktool-print");
    std::fs::create_dir_all(&dir)
        .map_err(|err| format!("Could not prepare the print helper: {err}"))?;
    let path = dir.join("ktool-print.ps1");
    std::fs::write(&path, include_str!("print_helper.ps1"))
        .map_err(|err| format!("Could not prepare the print helper: {err}"))?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn files_are_sorted_into_print_kinds() {
        let kind = |name: &str| print_kind(&PathBuf::from(name));
        assert_eq!(kind("Kickoff Deck.PPTX"), Some(PrintKind::Presentation));
        assert_eq!(kind("slides.ppsx"), Some(PrintKind::Presentation));
        assert_eq!(kind("invoice.pdf"), Some(PrintKind::Pdf));
        assert_eq!(kind("poster.png"), Some(PrintKind::Image));
        assert_eq!(kind("photo.JPG"), Some(PrintKind::Image));
        assert_eq!(kind("notes.txt"), Some(PrintKind::Text));
        assert_eq!(kind("main.rs"), Some(PrintKind::Text));
        assert_eq!(kind("script.py"), Some(PrintKind::Text));
        assert_eq!(kind("README.md"), Some(PrintKind::Text));
        assert_eq!(kind("clip.mp4"), None);
        assert_eq!(kind("archive.zip"), None);
        assert_eq!(kind("no_extension"), None);
    }

    #[test]
    fn picker_extensions_have_no_duplicates() {
        let all = extensions();
        let mut sorted = all.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), all.len());
        assert!(all.contains(&"pptx"));
        assert!(all.contains(&"pdf"));
        assert!(all.contains(&"png"));
        assert!(all.contains(&"rs"));
    }

    #[test]
    fn printer_list_puts_the_default_first() {
        let printers = parse_printer_lines("0\tMicrosoft Print to PDF\r\n1\tKONICA MINOLTA USB\r\n0\tOneNote (Desktop)\r\n\r\n");
        assert_eq!(printers.len(), 3);
        assert_eq!(printers[0].name, "KONICA MINOLTA USB");
        assert!(printers[0].is_default);
        assert_eq!(printers[1].name, "Microsoft Print to PDF");
        assert!(!printers[1].is_default);
        assert_eq!(printers[2].name, "OneNote (Desktop)");
        assert!(parse_printer_lines("").is_empty());
        assert!(parse_printer_lines("garbage line").is_empty());
    }
}
