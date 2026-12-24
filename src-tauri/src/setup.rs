// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

//! Seikatsu's own setup. It is Seikatsu itself: an exe named "Seikatsu-Setup..." opens the setup
//! window, and installing copies that same file. Per user, no administrator.

use crate::installed;
use crate::trouble::{quietly, raised};
use crate::words::{fill, sentences, tr};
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

/// The installed version, if this setup would replace it with an older one.
pub fn newer() -> Option<String> {
    newer_than_this(&dir().join(EXE))
}

fn newer_than_this(exe: &Path) -> Option<String> {
    installed::file_version(exe).filter(|v| crate::releases::newer(v, env!("CARGO_PKG_VERSION")))
}

pub fn has_desktop_link() -> bool {
    desktop_link().exists()
}

/// Says what couldn't be done although Seikatsu is in place, or nothing.
/// `update`: Seikatsu itself started this and has closed for it. A copy opened by hand meanwhile is asked to close.
pub fn install(desktop: bool, update: bool) -> Result<String, String> {
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let _alone = Alone::new("Local\\SeikatsuSetup").ok_or_else(|| tr("Another Seikatsu setup is at work. Wait until it is done."))?;
    let close = || if update { installed::ask_to_close(&installed::running(&dir().join(EXE))) };
    install_from(&me, &dir(), &start_link(), &desktop_link(), desktop, close, |dir, exe| if test_dir().is_none() { register(dir, exe) } else { Ok(()) })
}

/// Two setups at once would write the same new file.
struct Alone(windows_sys::Win32::Foundation::HANDLE);
impl Alone {
    fn new(name: &str) -> Option<Alone> {
        use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
        let name: Vec<u16> = name.encode_utf16().chain([0]).collect();
        let (lock, taken) = unsafe {
            let lock = windows_sys::Win32::System::Threading::CreateMutexW(std::ptr::null(), 0, name.as_ptr());
            (lock, GetLastError() == ERROR_ALREADY_EXISTS)
        };
        let lock = (!lock.is_null()).then_some(Alone(lock))?;
        (!taken).then_some(lock)
    }
}
impl Drop for Alone {
    fn drop(&mut self) {
        unsafe { windows_sys::Win32::Foundation::CloseHandle(self.0) };
    }
}

/// Waits until the copy is really on the disk, not only in Windows' memory, and reads it back. A power cut right after
/// could otherwise leave an empty Seikatsu in place of the one that worked.
fn proven(me: &Path, copy: &Path) -> std::io::Result<()> {
    let start = std::time::Instant::now();
    let copied = loop {
        match std::fs::File::options().read(true).write(true).open(copy) {
            // An antivirus may be looking at it just now.
            Err(e) if matches!(e.raw_os_error(), Some(5 | 32)) && start.elapsed() < Duration::from_secs(3) => std::thread::sleep(Duration::from_millis(100)),
            opened => break opened?,
        }
    };
    copied.sync_all()?;
    drop(copied);
    if std::fs::read(me)? == std::fs::read(copy)? { Ok(()) } else { Err(std::io::Error::other(tr("The copy doesn't match."))) }
}

fn install_from(me: &Path, dir: &Path, start: &Path, desk: &Path, desktop: bool, close: impl Fn(), register: impl FnOnce(&Path, &Path) -> std::io::Result<()>) -> Result<String, String> {
    let (exe, fresh) = (dir.join(EXE), dir.join("Seikatsu.new"));
    if let Some(there) = newer_than_this(&exe) {
        return Err(fill("Seikatsu {newer} is installed already, which is newer than this {version}. Nothing was changed.", &[("newer", &there), ("version", &env!("CARGO_PKG_VERSION"))]));
    }
    std::fs::create_dir_all(dir).map_err(|e| fill("Couldn't make {folder}. {why}", &[("folder", &dir.display()), ("why", &e)]))?;
    std::fs::copy(me, &fresh).map(|_| ()).and_then(|()| proven(me, &fresh)).map_err(|e| {
        let _ = std::fs::remove_file(&fresh);
        fill("Couldn't copy Seikatsu, so nothing was changed. {why}", &[("why", &e)])
    })?;
    // The old copy may still be closing.
    let mut moved = std::fs::rename(&fresh, &exe);
    for n in 0..40 {
        if moved.is_ok() {
            break;
        }
        // Not at once: the old copy may be on its way out. Twice, since one that has just started may not hear it yet.
        if n == 6 || n == 20 {
            close();
        }
        std::thread::sleep(Duration::from_millis(250));
        moved = std::fs::rename(&fresh, &exe);
    }
    if moved.is_err() {
        let _ = std::fs::remove_file(&fresh);
        return Err(tr("Seikatsu is open. Close it and try again.").into());
    }
    // Seikatsu is in place now. What is refused from here on is said, but it doesn't undo that. Windows' list comes
    // first: without its entry nobody can uninstall Seikatsu.
    let mut left = Vec::new();
    if register(dir, &exe).is_err() {
        left.push(tr("It couldn't be added to Windows' app list. Run this setup again later to try once more."));
    }
    let link = |to: &Path| ShellLink::new(&exe).is_ok_and(|mut l| {
        l.set_working_dir(Some(dir.display().to_string()));
        l.create_lnk(to).is_ok()
    });
    if !link(start) {
        left.push(tr("Windows or an antivirus didn't allow the shortcut in the Start menu."));
    }
    if !desktop {
        let _ = std::fs::remove_file(desk);
    } else if !link(desk) {
        left.push(tr("Windows or an antivirus didn't allow the shortcut on the desktop."));
    }
    Ok(sentences(&left))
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

const BROWSER: &str = "seikatsu-setup-webview";

/// A new folder in `temp` for the browser that draws the setup's window. It can't be deleted while the window is open,
/// so the next setup or the next start of Seikatsu does that.
pub fn browser_folder(temp: &Path) -> PathBuf {
    forget_browser_folders(temp, Duration::from_secs(3600));
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
    temp.join(format!("{BROWSER}-{}-{stamp}", std::process::id()))
}

/// Takes away what earlier setups left, up to 1.1.0 in one folder without a number. A numbered one that isn't `old` yet
/// can belong to a setup that is open right now. Of a link, only the link goes.
pub fn forget_browser_folders(temp: &Path, old: Duration) {
    for entry in std::fs::read_dir(temp).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let numbered = name.strip_prefix(BROWSER).and_then(|n| n.strip_prefix('-')).is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit() || b == b'-'));
        let done = || entry.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|age| age >= old));
        if name != BROWSER && !(numbered && done()) {
            continue;
        }
        let _ = match std::fs::symlink_metadata(entry.path()) {
            Ok(m) if m.is_symlink() => std::fs::remove_dir(entry.path()),
            Ok(m) if m.is_dir() => std::fs::remove_dir_all(entry.path()),
            _ => Ok(()),
        };
    }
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
    if !owned_folder(data, admin) {
        if std::fs::symlink_metadata(data).is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound) {
            return String::new();
        }
        return tr("The data folder may lead through a link. Its contents, including problems.txt, were left alone.").into();
    }
    // First, while the folder is as Seikatsu left it.
    let list = if forget_problems(data, admin) { "" } else { tr("The list of problems Seikatsu kept (the file problems.txt) couldn't be deleted. It names no apps, only what went wrong and when.") };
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
    let some = ["webview", "downloads", "settings.json", "releases.json"].iter().any(|f| data.join(f).exists());
    let files = if some { fill("Some of Seikatsu's own files couldn't be deleted. You can delete the folder {folder} yourself.", &[("folder", &data.display())]) } else { String::new() };
    sentences(&[list, &files])
}

/// Removes Seikatsu and nothing else: the apps it installed stay. Its exe goes once it has closed.
/// The answer is what had to stay, to say at the end, or nothing.
pub fn uninstall() -> Result<String, String> {
    let data = crate::data_dir();
    if !removal_root(&dir()) || !["Problems", "webview", "downloads"].iter().all(|n| removal_root(&data.join(n))) {
        // Someone whose user folder was moved through a link ends up here too: tell them how to finish by hand.
        return Err(fill(
            "Seikatsu's folder {folder} or its data folder {data} goes through a link or can't be read, so nothing was removed. \
             Delete those folders yourself, then remove Seikatsu from Windows' app list.",
            &[("folder", &dir().display()), ("data", &data.display())],
        ));
    }
    let admin = raised();
    // Before anything is gone: what stays behind a link would have no uninstaller any more.
    if !owned_folder(&dir(), admin) && !std::fs::symlink_metadata(dir()).is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound) {
        return Err(tr("The program folder may lead through a link. Check the folder before removing Seikatsu.").into());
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
    let left = forget(&crate::data_dir(), admin);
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
    let own = if exe.exists() { fill("Seikatsu's own file couldn't be deleted. You can delete the folder {folder} yourself.", &[("folder", &dir().display())]) } else { String::new() };
    Ok(sentences(&[&left, &own]))
}

pub fn launch() -> Result<(), String> {
    quietly(|| Command::new(dir().join(EXE)).current_dir(dir()).spawn()).map(|_| ()).map_err(|e| fill("Couldn't open {app}. {why}", &[("app", &"Seikatsu"), ("why", &e)]))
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

    /// Made-up files in temp only.
    #[test]
    fn a_refused_shortcut_doesnt_undo_the_installation() {
        use std::fs;
        let root = std::env::temp_dir().join(format!("seikatsu-install-{}-{}", std::process::id(), crate::now()));
        let (me, dir, start, desk) = (root.join("setup.exe"), root.join("Seikatsu"), root.join("start.lnk"), root.join("desk.lnk"));
        // A folder is where the shortcut would go, so it can't be written.
        fs::create_dir_all(&desk).unwrap();
        fs::write(&me, b"the new one").unwrap();
        let mut listed = false;
        let left = install_from(&me, &dir, &start, &desk, true, || (), |_, exe| { listed = exe.is_file(); Ok(()) }).unwrap();
        assert!(listed && start.is_file() && left.contains("desktop") && !left.contains("Start menu"), "{left}");
        assert_eq!(fs::read(dir.join(EXE)).unwrap(), b"the new one");
        assert!(!dir.join("Seikatsu.new").exists());
        // The one in the Start menu is refused too.
        let taken = root.join("taken.lnk");
        fs::create_dir_all(&taken).unwrap();
        let left = install_from(&me, &dir, &taken, &desk, true, || (), |_, _| Ok(())).unwrap();
        assert!(left.contains("desktop") && left.contains("Start menu"), "{left}");
        // Nothing refused, nothing said.
        fs::remove_dir(&desk).unwrap();
        assert_eq!(install_from(&me, &dir, &start, &desk, true, || (), |_, _| Ok(())).unwrap(), "");
        // A copy that isn't the whole file never takes the old one's place.
        let half = root.join("half");
        fs::write(&half, b"the new").unwrap();
        assert!(proven(&me, &half).is_err() && proven(&me, &dir.join(EXE)).is_ok());
        fs::remove_dir_all(root).unwrap();
    }

    /// A made-up program that is held open stands in for a Seikatsu opened by hand while it is being updated.
    #[test]
    fn a_seikatsu_opened_during_its_update_is_asked_to_close() {
        use std::{cell::RefCell, fs, os::windows::fs::OpenOptionsExt};
        let root = std::env::temp_dir().join(format!("seikatsu-opened-{}-{}", std::process::id(), crate::now()));
        let (me, dir) = (root.join("setup.exe"), root.join("Seikatsu"));
        fs::create_dir_all(&dir).unwrap();
        fs::write(&me, b"the new one").unwrap();
        fs::write(dir.join(EXE), b"the old one").unwrap();
        let open = RefCell::new(Some(fs::File::options().read(true).share_mode(1).open(dir.join(EXE)).unwrap()));
        let close = || drop(open.borrow_mut().take());
        assert_eq!(install_from(&me, &dir, &root.join("start.lnk"), &root.join("desk.lnk"), true, close, |_, _| Ok(())).unwrap(), "");
        assert_eq!(fs::read(dir.join(EXE)).unwrap(), b"the new one");
        fs::remove_dir_all(root).unwrap();
    }

    /// A program of Windows' own stands in for a newer Seikatsu: its version is 10 or more.
    #[test]
    fn an_older_setup_leaves_a_newer_seikatsu_alone() {
        use std::fs;
        let root = std::env::temp_dir().join(format!("seikatsu-older-{}-{}", std::process::id(), crate::now()));
        let (me, dir) = (root.join("setup.exe"), root.join("Seikatsu"));
        fs::create_dir_all(&dir).unwrap();
        fs::write(&me, b"the older one").unwrap();
        let there = Path::new(&std::env::var_os("SystemRoot").unwrap()).join("System32").join("where.exe");
        fs::copy(&there, dir.join(EXE)).unwrap();
        let said = install_from(&me, &dir, &root.join("start.lnk"), &root.join("desk.lnk"), true, || (), |_, _| panic!("registered")).unwrap_err();
        assert!(said.contains("newer"), "{said}");
        assert!(fs::read(dir.join(EXE)).unwrap() == fs::read(there).unwrap() && !root.join("start.lnk").exists());
        // One without a version, damaged say, is replaced.
        fs::write(dir.join(EXE), b"damaged").unwrap();
        assert!(install_from(&me, &dir, &root.join("start.lnk"), &root.join("desk.lnk"), true, || (), |_, _| Ok(())).is_ok());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_second_setup_at_the_same_time_waits() {
        let name = format!("Local\\SeikatsuSetupTest{}", std::process::id());
        let first = Alone::new(&name);
        assert!(first.is_some() && Alone::new(&name).is_none());
        drop(first);
        assert!(Alone::new(&name).is_some());
    }

    /// Made-up folders in a folder of their own.
    #[test]
    fn a_setup_takes_away_the_browser_folders_of_earlier_ones() {
        use std::fs;
        let root = std::env::temp_dir().join(format!("seikatsu-browser-{}-{}", std::process::id(), crate::now()));
        let (temp, theirs) = (root.join("temp"), root.join("theirs"));
        for d in ["seikatsu-setup-webview", "seikatsu-setup-webview-12-34", "seikatsu-setup-webview-mine", "tenki-setup-webview", "other"] {
            fs::create_dir_all(temp.join(d)).unwrap();
            fs::write(temp.join(d).join("x"), "x").unwrap();
        }
        let left = || { let mut l: Vec<_> = fs::read_dir(&temp).unwrap().flatten().map(|e| e.file_name().into_string().unwrap()).collect(); l.sort(); l };
        // The new one has a name of its own. The numbered one is too young to be left over.
        let new = browser_folder(&temp);
        assert!(!new.exists() && new.parent() == Some(&temp) && new != browser_folder(&temp));
        assert_eq!(left(), ["other", "seikatsu-setup-webview-12-34", "seikatsu-setup-webview-mine", "tenki-setup-webview"]);
        // A link: only the link goes.
        fs::create_dir_all(&theirs).unwrap();
        fs::write(theirs.join("kept"), "x").unwrap();
        assert!(Command::new("cmd").args(["/c", "mklink", "/J"]).arg(temp.join("seikatsu-setup-webview")).arg(&theirs).output().unwrap().status.success());
        forget_browser_folders(&temp, Duration::ZERO);
        assert_eq!(left(), ["other", "seikatsu-setup-webview-mine", "tenki-setup-webview"]);
        assert!(theirs.join("kept").is_file());
        fs::remove_dir_all(root).unwrap();
    }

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
