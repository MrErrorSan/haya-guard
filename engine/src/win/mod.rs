//! The guards themselves. Each works without the others, so one failing leaves the rest in place.
pub mod adapters;
pub mod crypto;
pub mod firewall;
pub mod host;
pub mod install;
pub mod journal;
pub mod pipe;
pub mod policy;
pub mod process;
pub mod service;
pub mod updates;
pub mod watcher;

use std::path::PathBuf;

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

pub fn program_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(PathBuf::from))
        .unwrap_or_default()
}

/// Settings and the record of the PC's state before installing. Administrators only.
pub fn data_dir() -> PathBuf {
    PathBuf::from(std::env::var_os("ProgramData").unwrap_or_else(|| r"C:\ProgramData".into())).join("HayaGuard")
}

/// Problems only. Never a site, a word or a search.
pub fn log(text: &str) {
    use std::io::Write;
    let path = data_dir().join("log.txt");
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > 256 * 1024) {
        let _ = std::fs::remove_file(&path);
    }
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{secs} {text}");
    }
}

/// Runs a Windows tool without a console window. True when it succeeds.
pub fn run(exe: &str, args: &[&str]) -> bool {
    use std::os::windows::process::CommandExt;
    let system = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    std::process::Command::new(format!(r"{system}\System32\{exe}"))
        .args(args)
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}
