// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

//! Seikatsu's own setup. It is Seikatsu itself: an exe named "Seikatsu-Setup..." opens the setup
//! window, and installing copies that same file. Per user, no administrator.

use crate::installed;
use mslnk::ShellLink;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use winreg::{enums::HKEY_CURRENT_USER, RegKey};

const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Seikatsu";
const EXE: &str = "Seikatsu.exe";

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Hub,
    Install,
    Update,
    Uninstall,
}

pub fn mode(args: &[String], exe: &Path) -> Mode {
    let has = |a: &str| args.iter().any(|x| x == a);
    let named = exe.file_stem().is_some_and(|s| s.to_string_lossy().to_lowercase().starts_with("seikatsu-setup"));
    match () {
        _ if has("--uninstall") => Mode::Uninstall,
        _ if named && has("--update") => Mode::Update,
        _ if named => Mode::Install,
        _ => Mode::Hub,
    }
}

fn env(name: &str) -> PathBuf {
    std::env::var_os(name).map(PathBuf::from).unwrap_or_default()
}

/// SEIKATSU_TEST_DIR keeps everything (files, shortcuts) in one folder and leaves the registry alone.
fn test_dir() -> Option<PathBuf> {
    std::env::var_os("SEIKATSU_TEST_DIR").map(PathBuf::from)
}

pub fn dir() -> PathBuf {
    test_dir().unwrap_or_else(|| env("LOCALAPPDATA").join("Programs")).join("Seikatsu")
}

fn start_link() -> PathBuf {
    test_dir().unwrap_or_else(|| env("APPDATA").join(r"Microsoft\Windows\Start Menu\Programs")).join("Seikatsu.lnk")
}

fn desktop_link() -> PathBuf {
    if let Some(d) = test_dir() {
        return d.join("Desktop Seikatsu.lnk");
    }
    // OneDrive may have moved the desktop; Windows keeps where it is here.
    let moved = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders")
        .and_then(|k| k.get_value::<String, _>("Desktop"))
        .map(|d| PathBuf::from(d.replace("%USERPROFILE%", &env("USERPROFILE").to_string_lossy())));
    moved.ok().filter(|d| d.is_dir()).unwrap_or_else(|| env("USERPROFILE").join("Desktop")).join("Seikatsu.lnk")
}

pub fn existing() -> bool {
    dir().join(EXE).is_file()
}

pub fn has_desktop_link() -> bool {
    desktop_link().exists()
}

pub fn install(desktop: bool) -> Result<(), String> {
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let dir = dir();
    let (exe, fresh) = (dir.join(EXE), dir.join("Seikatsu.new"));
    std::fs::create_dir_all(&dir).map_err(|e| format!("Couldn't make {}. {e}", dir.display()))?;
    std::fs::copy(&me, &fresh).map_err(|e| format!("Couldn't copy Seikatsu. {e}"))?;
    // The old copy may still be closing.
    let mut moved = std::fs::rename(&fresh, &exe);
    for _ in 0..40 {
        if moved.is_ok() {
            break;
        }
        std::thread::sleep(Duration::from_millis(250));
        moved = std::fs::rename(&fresh, &exe);
    }
    if moved.is_err() {
        let _ = std::fs::remove_file(&fresh);
        return Err("Seikatsu is open. Close it and try again.".into());
    }
    let link = |to: PathBuf| -> Result<(), String> {
        let mut l = ShellLink::new(&exe).map_err(|e| format!("Couldn't make the shortcut. {e}"))?;
        l.set_working_dir(Some(dir.display().to_string()));
        l.create_lnk(to).map_err(|e| format!("Couldn't make the shortcut. {e}"))
    };
    link(start_link())?;
    if desktop {
        link(desktop_link())?;
    } else {
        let _ = std::fs::remove_file(desktop_link());
    }
    if test_dir().is_none() {
        register(&dir, &exe).map_err(|e| format!("Couldn't add Seikatsu to Windows' app list. {e}"))?;
    }
    Ok(())
}

fn register(dir: &Path, exe: &Path) -> std::io::Result<()> {
    let (k, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(KEY)?;
    let size = exe.metadata().map_or(0, |m| m.len() / 1024) as u32;
    k.set_value("DisplayName", &"Seikatsu")?;
    k.set_value("DisplayVersion", &env!("CARGO_PKG_VERSION"))?;
    k.set_value("Publisher", &"Seikatsu")?;
    k.set_value("DisplayIcon", &exe.display().to_string())?;
    k.set_value("InstallLocation", &dir.display().to_string())?;
    k.set_value("UninstallString", &format!("\"{}\" --uninstall", exe.display()))?;
    k.set_value("EstimatedSize", &size)?;
    k.set_value("NoModify", &1u32)?;
    k.set_value("NoRepair", &1u32)
}

/// What an uninstaller of the suite leaves among the temporary files: "shoko-uninstalled-1234.tmp".
pub fn left_over(name: &str) -> bool {
    let Some((app, id)) = name.strip_suffix(".tmp").and_then(|n| n.split_once("-uninstalled-")) else { return false };
    let ours = app == "seikatsu" || crate::catalog::APPS.iter().any(|a| a.id == app);
    ours && !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit())
}

/// Removes Seikatsu and nothing else: the apps it installed stay. Its exe goes once it has closed.
pub fn uninstall() {
    // This uninstaller may be the installed exe too, so it leaves itself out.
    let exe = dir().join(EXE);
    let open = || installed::running(&exe).into_iter().filter(|id| *id != std::process::id()).collect::<Vec<_>>();
    installed::ask_to_close(&open());
    for _ in 0..20 {
        if open().is_empty() {
            break;
        }
        std::thread::sleep(Duration::from_millis(150));
    }
    // Only what Seikatsu itself keeps. A browser process may hold its cache a moment longer.
    let data = crate::data_dir();
    for _ in 0..10 {
        let _ = std::fs::remove_dir_all(data.join("webview"));
        if !data.join("webview").exists() {
            break;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    let _ = std::fs::remove_dir_all(data.join("downloads"));
    for file in ["settings.json", "releases.json"] {
        let _ = std::fs::remove_file(data.join(file));
    }
    let _ = std::fs::remove_dir(&data);
    let _ = std::fs::remove_file(start_link());
    let _ = std::fs::remove_file(desktop_link());
    if test_dir().is_none() {
        let _ = RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(KEY);
    }
    // A running exe can't be deleted, but it can be moved: into Windows' folder for temporary files,
    // where Seikatsu or Windows' own cleaning takes it.
    let exe = dir().join(EXE);
    if std::fs::remove_file(&exe).is_err() {
        let _ = std::fs::rename(&exe, std::env::temp_dir().join(format!("seikatsu-uninstalled-{}.tmp", std::process::id())));
    }
    let _ = std::fs::remove_dir(dir());
}

pub fn launch() -> Result<(), String> {
    Command::new(dir().join(EXE)).current_dir(dir()).spawn().map(|_| ()).map_err(|e| format!("Couldn't open Seikatsu. {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn left_overs() {
        assert!(left_over("shoko-uninstalled-1234.tmp") && left_over("seikatsu-uninstalled-1.tmp"));
        for other in ["shoko-uninstalled-.tmp", "word-uninstalled-1.tmp", "shoko-uninstalled-1.exe", "shoko-uninstalled-1a.tmp", "x"] {
            assert!(!left_over(other), "{other}");
        }
    }

    #[test]
    fn modes() {
        let m = |exe: &str, args: &[&str]| mode(&args.iter().map(|a| a.to_string()).collect::<Vec<_>>(), Path::new(exe));
        assert_eq!(m("Seikatsu.exe", &[]), Mode::Hub);
        assert_eq!(m("Seikatsu.exe", &["--update"]), Mode::Hub);
        assert_eq!(m("Seikatsu-Setup-0.1.0 (1).exe", &[]), Mode::Install);
        assert_eq!(m("Seikatsu-Setup-0.1.0.exe", &["--update"]), Mode::Update);
        assert_eq!(m("Seikatsu.exe", &["--uninstall"]), Mode::Uninstall);
    }
}
