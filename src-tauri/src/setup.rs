// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

//! Seikatsu's own setup. It is Seikatsu itself: an exe named "Seikatsu-Setup..." opens the setup
//! window, and installing copies that same file. Per user, no administrator.

use crate::installed;
use crate::trouble::{quietly, raised};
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
pub fn test_dir() -> Option<PathBuf> {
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

/// Every folder on the way to `file` is a real one, not a link to somewhere else.
pub fn no_links(file: &Path) -> bool {
    use std::os::windows::fs::MetadataExt;
    const REPARSE_POINT: u32 = 0x400;
    file.ancestors().skip(1).all(|d| std::fs::symlink_metadata(d).is_ok_and(|m| m.is_dir() && m.file_attributes() & REPARSE_POINT == 0))
}

/// Like `no_links`, but only from `base` down: `file` is inside `base`, and `base` and every folder between them is a
/// real one. What is above `base` doesn't matter, so a user folder moved to another drive with a link still works.
pub fn real_below(base: &Path, file: &Path) -> bool {
    use std::os::windows::fs::MetadataExt;
    use std::path::Component;
    const REPARSE_POINT: u32 = 0x400;
    let Ok(rest) = file.strip_prefix(base) else { return false };
    !rest.as_os_str().is_empty()
        && rest.components().all(|c| matches!(c, Component::Normal(_)))
        && file.ancestors().skip(1).take_while(|d| d.starts_with(base))
            .all(|d| std::fs::symlink_metadata(d).is_ok_and(|m| m.is_dir() && m.file_attributes() & REPARSE_POINT == 0))
}

// Check the whole path before removal, including any moved profile.
fn owned_folder(dir: &Path, admin: bool) -> bool {
    let check = dir.join("entry");
    removal_root(dir) && if admin { no_links(&check) } else { real_below(dir, &check) }
}

/// Removes the list of problems from Seikatsu's data folder: its own three files and the folder, never whatever else
/// is there. Run as administrator it doesn't go through a link, which anyone could have put there to lead it to a
/// folder that isn't theirs. Says whether the list is gone.
fn forget_problems(data: &Path, admin: bool) -> bool {
    const FILES: [&str; 3] = ["problems.txt", "problems.tmp", "open.txt"];
    let dir = data.join("Problems");
    if !owned_folder(data, admin) {
        return false;
    }
    if !real_below(data, &dir.join(FILES[0])) {
        return std::fs::symlink_metadata(&dir).is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound);
    }
    let gone = || FILES.iter().all(|f| std::fs::symlink_metadata(dir.join(f)).is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound));
    // Another program may be reading one of them, so this is tried for a moment.
    for wait in [0, 250, 250, 500] {
        std::thread::sleep(Duration::from_millis(wait));
        for f in FILES {
            let _ = std::fs::remove_file(dir.join(f));
        }
        if std::fs::remove_dir(&dir).is_ok() || !dir.exists() {
            return true;
        }
    }
    gone()
}

/// Empties Seikatsu's data folder of what Seikatsu itself keeps. As administrator nothing behind a link is touched.
/// Says what had to stay.
fn forget(data: &Path, admin: bool) -> String {
    let mut left = String::new();
    if !owned_folder(data, admin) {
        if std::fs::symlink_metadata(data).is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound) {
            return left;
        }
        return "The data folder may lead through a link. Its contents, including problems.txt, were left alone. ".into();
    }
    // First, while the folder is as Seikatsu left it.
    if !forget_problems(data, admin) {
        left += "The list of problems Seikatsu kept (the file problems.txt) couldn't be deleted. It names no apps, only what went wrong and when. ";
    }
    // A browser process may hold its cache a moment longer.
    for _ in 0..10 {
        let _ = std::fs::remove_dir_all(data.join("webview"));
        if !data.join("webview").exists() {
            break;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    let _ = std::fs::remove_dir_all(data.join("downloads"));
    for file in ["settings.json", "releases.json", "settings.json.new", "releases.json.new"] {
        let _ = std::fs::remove_file(data.join(file));
    }
    let _ = std::fs::remove_dir(data);
    if ["webview", "downloads", "settings.json", "releases.json"].iter().any(|f| data.join(f).exists()) {
        left += &format!("Some of Seikatsu's own files couldn't be deleted. You can delete the folder {} yourself. ", data.display());
    }
    left
}

/// Removes Seikatsu and nothing else: the apps it installed stay. Its exe goes once it has closed.
/// The answer is what had to stay, to say at the end, or nothing.
pub fn uninstall() -> Result<String, String> {
    let data = crate::data_dir();
    if !removal_root(&dir()) || !["Problems", "webview", "downloads"].iter().all(|n| removal_root(&data.join(n))) {
        // Someone whose user folder was moved through a link ends up here too: tell them how to finish by hand.
        return Err(format!(
            "Seikatsu's folder {} or its data folder {} goes through a link or can't be read, so nothing was removed. \
             Delete those folders yourself, then remove Seikatsu from Windows' app list.",
            dir().display(),
            data.display()
        ));
    }
    let admin = raised();
    // Before anything is gone: what stays behind a link would have no uninstaller any more.
    if !owned_folder(&dir(), admin) && !std::fs::symlink_metadata(dir()).is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound) {
        return Err("The program folder may lead through a link. Check the folder before removing Seikatsu.".into());
    }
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
    let mut left = forget(&crate::data_dir(), admin);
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
    if exe.exists() {
        left += &format!("Seikatsu's own file couldn't be deleted. You can delete the folder {} yourself. ", dir().display());
    }
    Ok(left.trim_end().into())
}

pub fn launch() -> Result<(), String> {
    quietly(|| Command::new(dir().join(EXE)).current_dir(dir()).spawn()).map(|_| ()).map_err(|e| format!("Couldn't open Seikatsu. {e}"))
}

/// Check before closing the app, changing registration or removing any shortcuts.
/// A missing leaf is normal. An unreadable or redirected ancestor is not.
fn removal_root(root: &std::path::Path) -> bool {
    use std::os::windows::fs::MetadataExt;
    removal_chain(root, |p| match std::fs::symlink_metadata(p) {
        Ok(m) => m.is_dir() && m.file_attributes() & 0x400 == 0,
        Err(e) => e.kind() == std::io::ErrorKind::NotFound,
    })
}
fn removal_chain(root: &std::path::Path, check: impl FnMut(&std::path::Path) -> bool) -> bool {
    use std::path::{Component, Prefix};
    root.is_absolute() && matches!(root.components().next(), Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(_)))
        && root.file_name().is_some()
        && !root.to_string_lossy().split(['/', '\\']).skip(1).any(|s| s.contains(':') || s.ends_with([' ', '.']))
        && root.ancestors().collect::<Vec<_>>().into_iter().rev().all(check)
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
    fn removing_never_empties_another_folder() {
        use std::fs;
        let root = std::env::temp_dir().join(format!("seikatsu-links-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let (data, other) = (root.join("data"), root.join("other"));
        let link = |at: &Path, to: &Path| assert!(Command::new("cmd").args(["/c", "mklink", "/J"]).arg(at).arg(to).output().unwrap().status.success());
        let fill = |dir: &Path| {
            for f in ["Problems/problems.txt", "Problems/open.txt", "settings.json", "webview/x", "downloads/x"] {
                fs::create_dir_all(dir.join(f).parent().unwrap()).unwrap();
                fs::write(dir.join(f), "x").unwrap();
            }
        };
        // As it is on every PC: everything goes.
        fill(&data);
        assert_eq!(forget(&data, true), "");
        assert!(!data.exists());
        // The data folder is a link: an administrator's rights aren't used behind it, and that is said.
        fill(&other);
        fs::write(other.join("Problems/theirs.txt"), "x").unwrap();
        link(&data, &other);
        assert!(!owned_folder(&data, false));
        assert!(!owned_folder(&data, true));
        assert!(!owned_folder(&data.join("Problems"), false));
        assert!(!owned_folder(&data.join("Problems"), true));
        let left = forget(&data, true);
        assert!(left.contains("problems.txt") && left.contains("through a link"), "{left}");
        for f in ["Problems/problems.txt", "settings.json", "webview/x", "downloads/x"] {
            assert!(other.join(f).exists(), "{f}");
        }
        // The same if the link is higher up.
        link(&root.join("up"), &root);
        assert!(forget(&root.join("up/other"), true).contains("through a link") && other.join("settings.json").exists());
        // An ordinary start must leave the target alone too.
        assert!(forget(&data, false).contains("through a link"));
        assert!(other.join("Problems/problems.txt").exists() && other.join("settings.json").exists() && other.join("Problems/theirs.txt").exists());
        assert!(fs::symlink_metadata(&data).is_ok());
        // Folders inside are links: only the links go, or nothing.
        let data = root.join("inner");
        fs::create_dir_all(&data).unwrap();
        for f in ["Problems", "webview", "downloads"] {
            link(&data.join(f), &other.join(f));
        }
        assert!(forget(&data, true).contains("problems.txt"));
        assert!(!forget_problems(&data, false));
        assert!(other.join("Problems/problems.txt").exists());
        for f in ["Problems/problems.txt", "webview/x", "downloads/x"] {
            assert!(other.join(f).exists(), "{f}");
        }
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn round_two_owned_folder_needs_a_directory() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        assert!(owned_folder(root, false));
        for path in [root.join("Cargo.toml"), root.join("Cargo.toml/inside")] {
            assert!(!owned_folder(&path, false));
            assert!(!owned_folder(&path, true));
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

    #[test]
    fn both_modes_stop_before_a_linked_root() {
        use std::path::Path;
        let root = Path::new(r"Q:\Sample\Books\Local");
        assert!(removal_chain(root, |_| true));
        for denied in root.ancestors() {
            let mut reached = false;
            assert!(!removal_chain(root, |p| {
                assert!(!reached);
                reached = p == denied;
                !reached
            }));
            assert!(reached);
        }
        for bad in [r"relative", r"Q:\Sample\..\Local", r"Q:\Sample. \Local", r"Q:\", r"\\server\share\App"] {
            assert!(!removal_chain(Path::new(bad), |_| true));
        }
    }
}
