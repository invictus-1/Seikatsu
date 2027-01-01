// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

//! What is on this PC: where each app is, which version, and whether it is open.

use crate::catalog::App;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use windows_sys::Win32::Foundation::{CloseHandle, BOOL, HWND, INVALID_HANDLE_VALUE, LPARAM};
use windows_sys::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW, VS_FIXEDFILEINFO};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS};
use windows_sys::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindow, GetWindowLongW, GWL_EXSTYLE, GW_OWNER, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, EnumWindows, GetWindowThreadProcessId, IsWindowVisible, PostMessageW, WM_CLOSE};
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_64KEY};
use winreg::RegKey;

pub struct Found {
    pub exe: PathBuf,
    pub version: Option<String>,
    pub uninstall: Option<String>,
    /// It is in its usual folder, but Windows' list of programs has no entry for it any more.
    pub lost: bool,
}

fn entry(app: &App) -> Option<RegKey> {
    let path = format!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{}", app.key);
    // An app that needs no administrator registers for this user; only Saihai and Shimatsu are for everyone.
    let root = if app.admin { HKEY_LOCAL_MACHINE } else { HKEY_CURRENT_USER };
    RegKey::predef(root).open_subkey_with_flags(path, KEY_READ | KEY_WOW64_64KEY).ok()
}

/// The program at the start of a command line such as `"C:\a b\x.exe" --uninstall`.
pub fn split_command(cmd: &str) -> Option<(PathBuf, String)> {
    let cmd = cmd.trim();
    if let Some(rest) = cmd.strip_prefix('"') {
        let (exe, args) = rest.split_once('"')?;
        return Some((exe.into(), args.trim().into()));
    }
    let end = cmd.to_ascii_lowercase().find(".exe")? + 4;
    Some((cmd[..end].into(), cmd[end..].trim().into()))
}

/// Check the spelling before even asking Windows if the file exists.
pub fn drive_path(p: &Path) -> bool {
    use std::path::{Component, Prefix};
    let mut parts = p.components();
    matches!(parts.next(), Some(Component::Prefix(root)) if matches!(root.kind(), Prefix::Disk(_)))
        && matches!(parts.next(), Some(Component::RootDir))
        && parts.all(|c| matches!(c, Component::Normal(s) if !s.to_string_lossy().contains(':')))
}

fn app_path(p: &Path, app: &App) -> bool {
    drive_path(p) && p.file_name().is_some_and(|s| s.eq_ignore_ascii_case(std::ffi::OsStr::new(app.exe)))
}

pub fn find(app: &App, extra: Option<&str>) -> Option<Found> {
    let entry = entry(app);
    let value = |name: &str| entry.as_ref().and_then(|e| e.get_value::<String, _>(name).ok()).filter(|v| !v.trim().is_empty());
    let uninstall = value("UninstallString");
    let mut places: Vec<PathBuf> = Vec::new();
    places.extend(value("InstallLocation").map(|d| Path::new(d.trim_matches('"')).join(app.exe)));
    places.extend(uninstall.as_deref().and_then(split_command).and_then(|(exe, _)| Some(exe.parent()?.join(app.exe))));
    let base = std::env::var_os(if app.admin { "ProgramFiles" } else { "LOCALAPPDATA" }).map(PathBuf::from).unwrap_or_default();
    let usual: Vec<PathBuf> = app.dirs.iter().map(|d| base.join(d).join(app.exe)).collect();
    places.extend(usual.iter().cloned());
    places.extend(extra.map(PathBuf::from));
    let exe = places.into_iter().find(|p| app_path(p, app) && p.is_file())?;
    // The exe knows best: an app that replaced itself may have left an old number in the registry.
    let version = file_version(&exe)
        .or_else(|| std::fs::read_to_string(exe.with_file_name(".doga-install")).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty()))
        .or_else(|| value("DisplayVersion"));
    // A copy the person pointed to, somewhere else, never had an entry.
    let lost = entry.is_none() && usual.contains(&exe);
    Some(Found { exe, version, uninstall, lost })
}

pub fn file_version(exe: &Path) -> Option<String> {
    let path: Vec<u16> = exe.as_os_str().encode_wide().chain([0]).collect();
    unsafe {
        let size = GetFileVersionInfoSizeW(path.as_ptr(), std::ptr::null_mut());
        if size == 0 {
            return None;
        }
        let mut data = vec![0u8; size as usize];
        if GetFileVersionInfoW(path.as_ptr(), 0, size, data.as_mut_ptr().cast()) == 0 {
            return None;
        }
        let (mut info, mut len) = (std::ptr::null_mut(), 0u32);
        let root = [b'\\' as u16, 0];
        if VerQueryValueW(data.as_ptr().cast(), root.as_ptr(), &mut info, &mut len) == 0 || (len as usize) < std::mem::size_of::<VS_FIXEDFILEINFO>() {
            return None;
        }
        let v = std::ptr::read_unaligned(info as *const VS_FIXEDFILEINFO);
        let (ms, ls) = (v.dwFileVersionMS, v.dwFileVersionLS);
        (ms != 0 || ls != 0).then(|| format!("{}.{}.{}", ms >> 16, ms & 0xffff, ls >> 16))
    }
}

/// Process ids running exactly this exe.
pub fn running(exe: &Path) -> Vec<u32> {
    let want = exe.to_string_lossy().to_lowercase();
    let name = exe.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
    let mut ids = Vec::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return ids;
        }
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(snap, &mut e);
        while more != 0 {
            let len = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(e.szExeFile.len());
            if String::from_utf16_lossy(&e.szExeFile[..len]).to_lowercase() == name {
                let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, e.th32ProcessID);
                if !p.is_null() {
                    let (mut buf, mut n) = ([0u16; 1024], 1024u32);
                    if QueryFullProcessImageNameW(p, 0, buf.as_mut_ptr(), &mut n) != 0
                        && std::ffi::OsString::from_wide(&buf[..n as usize]).to_string_lossy().to_lowercase() == want
                    {
                        ids.push(e.th32ProcessID);
                    }
                    CloseHandle(p);
                }
            }
            more = Process32NextW(snap, &mut e);
        }
        CloseHandle(snap);
    }
    ids
}

/// Asks an app's windows to close, as their X button would. Unsaved work still gets its question.
/// Only windows Alt+Tab would show: Tauri apps keep a helper window that Windows calls visible, and
/// closing that one leaves the app running with no window.
pub fn ask_to_close(ids: &[u32]) {
    unsafe extern "system" fn each(h: HWND, ids: LPARAM) -> BOOL {
        let ids = &*(ids as *const &[u32]);
        let mut pid = 0;
        GetWindowThreadProcessId(h, &mut pid);
        let real = GetWindow(h, GW_OWNER).is_null() && GetWindowLongW(h, GWL_EXSTYLE) as u32 & (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) == 0;
        if ids.contains(&pid) && IsWindowVisible(h) != 0 && real {
            PostMessageW(h, WM_CLOSE, 0, 0);
        }
        1
    }
    unsafe { EnumWindows(Some(each), &ids as *const &[u32] as LPARAM) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drive_paths_only() {
        let app = crate::catalog::find("kura").unwrap();
        assert!(app_path(Path::new(r"C:\花\🌿\KURA.exe"), app));
        assert!(!app_path(Path::new(r"C:\花\another.exe"), app));
        for s in [r"\\example.invalid\share\kura.exe", "//example.invalid/share/kura.exe", r"\??\UNC\example.invalid\share",
                  r"\\?\UNC\example.invalid\share", "file://example.invalid/x", "%5C%5Cexample.invalid", "C:note", r"C:\x:stream", r"C:\a\..\b"] {
            assert!(!drive_path(Path::new(s)), "{s}");
        }
    }

    #[test]
    fn commands_split() {
        let s = |c| split_command(c).map(|(e, a)| (e.display().to_string(), a));
        assert_eq!(s(r#""C:\a b\un.exe" --uninstall"#), Some((r"C:\a b\un.exe".into(), "--uninstall".into())));
        assert_eq!(s(r"C:\a b\un.exe /x"), Some((r"C:\a b\un.exe".into(), "/x".into())));
        assert_eq!(s("nothing"), None);
    }

    /// Prints what is on this PC: cargo test here -- --ignored --nocapture
    #[test]
    #[ignore]
    fn here() {
        for app in crate::catalog::APPS {
            let f = find(app, None);
            println!("{:9} {:?} uninstaller: {}", app.id, f.as_ref().map(|f| (&f.version, running(&f.exe).len())), f.as_ref().is_some_and(|f| f.uninstall.is_some()));
        }
    }
}
