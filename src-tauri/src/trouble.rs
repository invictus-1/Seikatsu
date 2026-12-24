// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

//! The problem log's place in Seikatsu: where it is, what may be noted, and what the page shows of it.

use crate::problem_list::Problem;
use crate::problems::{self, Detail};
use crate::words::{fill, tr};
use serde::Serialize;
use std::panic::Location;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Mutex, PoisonError};

/// The last run ended without closing, and nobody was told yet.
static CRASHED: AtomicBool = AtomicBool::new(false);
static KEPT: AtomicBool = AtomicBool::new(false);

/// Call in the hub's setup, in the one copy that keeps running. Never in a setup or uninstaller: only one
/// program may write to the list.
pub fn start() {
    let Some(dir) = folder() else { return };
    CRASHED.store(problems::start(&dir), SeqCst);
    KEPT.store(true, SeqCst);
}

/// Where the list is. Nowhere if Seikatsu runs as administrator: someone else could lead it to a folder only
/// administrators may write to.
fn folder() -> Option<PathBuf> {
    (!raised()).then(|| crate::data_dir().join("Problems"))
}

/// What went wrong, in words for the person in front of the screen, and what the log may know about it. The words can
/// hold an app's name or a folder, so they never go into the log.
#[derive(Debug, PartialEq)]
pub struct Fault {
    text: String,
    /// None: nothing. It's no problem of Seikatsu's, such as Cancel.
    about: Option<(Problem, Detail)>,
}

impl Fault {
    pub fn new(problem: Problem, detail: impl Into<Detail>, text: impl Into<String>) -> Fault {
        Fault { text: text.into(), about: Some((problem, detail.into())) }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn is(&self, problem: Problem) -> bool {
        self.about.as_ref().is_some_and(|(p, _)| *p == problem)
    }

    /// Notes it if it belongs in the log, and gives the words for the screen.
    #[track_caller]
    pub fn told(self) -> String {
        if let Some((problem, detail)) = self.about {
            note(problem, detail);
        }
        self.text
    }
}

/// Words alone: nothing for the log.
impl From<&str> for Fault {
    fn from(text: &str) -> Fault {
        Fault { text: text.into(), about: None }
    }
}

/// For how many days the same problem isn't noted again. The window asks GitHub each time it opens, and a line for
/// every time that fails would tell when this PC was used. A day more than it says, for the time zones.
fn quiet_days(problem: Problem) -> i64 {
    use Problem::*;
    match problem {
        // Only when someone does something.
        Cut | Disk | Refused | SetupStart | SetupEnd | App | Uninstaller | Shell => 2,
        _ => 7,
    }
}

/// Notes a problem, unless the list has the same one from the last days. The list itself remembers, also after a
/// restart, and an emptied one notes it again.
#[track_caller]
pub fn note(problem: Problem, detail: impl Into<Detail>) {
    // Several apps are asked about at once, and they mustn't all find the list without it.
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    let (detail, at) = (detail.into(), Location::caller());
    let spot = format!("{} {}", at.file().rsplit(['/', '\\']).next().unwrap_or_default(), at.line());
    let number = match detail {
        Detail::None => String::new(),
        Detail::System(n) => format!("Windows error {n}"),
        Detail::Http(n) => format!("web answer {n}"),
        Detail::Files(n) => format!("files: {n}"),
        Detail::Page(l, c) => format!("page {l}:{c}"),
    };
    let today = (crate::now() / 86400) as i64;
    let recent = |when: &str| day(when).is_some_and(|d| (today - d).abs() < quiet_days(problem));
    if !problems::list().iter().any(|p| p.code == problem as u16 && p.detail == number && p.spot == spot && p.version == env!("CARGO_PKG_VERSION") && recent(&p.when)) {
        problems::note(problem, detail);
    }
}

/// "2026-12-13 …" as days since 1970.
fn day(when: &str) -> Option<i64> {
    let mut parts = when.get(..10)?.split('-').map(|n| n.parse::<i64>().ok());
    let (y, m, d) = (parts.next()??, parts.next()??, parts.next()??);
    // Years that start in March, so that the leap day comes last.
    let (y, m) = if m > 2 { (y, m - 3) } else { (y - 1, m + 9) };
    Some(365 * y + y / 4 - y / 100 + y / 400 + (153 * m + 2) / 5 + d - 1 - 719468)
}

/// One of the apps couldn't be started or didn't answer. From here and without Windows' number, or the entry would
/// tell which: only one of them is asked questions, and only a failed start has a number.
pub fn no_app() {
    note(Problem::App, Detail::None);
}

/// Windows' own number somewhere in an error. Never its text, which can hold a folder or an address.
pub fn number(e: &(dyn std::error::Error + 'static)) -> Detail {
    let mut next = Some(e);
    while let Some(e) = next {
        let io = e.downcast_ref::<std::io::Error>();
        if let Some(d) = io.map(Detail::from).filter(|d| *d != Detail::None) {
            return d;
        }
        // An error wrapped in one of these isn't called its source.
        next = match io.and_then(|e| e.get_ref()) {
            Some(inner) => Some(inner),
            None => e.source(),
        };
    }
    Detail::None
}

// ---- for the page --------------------------------------------------------------------

#[derive(Serialize)]
pub struct ProblemDto {
    when: String,
    version: String,
    place: &'static str,
    what: &'static str,
    fix: &'static str,
    code: u16,
    detail: String,
    spot: String,
    times: u32,
}

#[derive(Serialize)]
pub struct ProblemsDto {
    on: bool,
    /// False: Seikatsu runs as administrator and keeps no list.
    kept: bool,
    list: Vec<ProblemDto>,
    /// Exactly what "Copy report" copies.
    report: String,
}

/// The number of an entry in the reader's language. The report keeps it as it is, for whoever helps.
fn shown(detail: &str) -> String {
    match (detail.strip_prefix("Windows error "), detail.strip_prefix("web answer ")) {
        (Some(n), _) => fill("Windows error {n}", &[("n", &n)]),
        (_, Some(n)) => fill("web answer {n}", &[("n", &n)]),
        _ => detail.into(),
    }
}

#[tauri::command(async)]
pub fn problem_log() -> ProblemsDto {
    // The list first: it reads the file again if that failed before, and so decides what is on.
    let list = problems::list()
        .into_iter()
        .map(|p| ProblemDto { when: p.when, version: p.version, place: tr(p.place), what: tr(p.what), fix: tr(p.fix), code: p.code, detail: shown(&p.detail), spot: p.spot, times: p.times })
        .collect();
    ProblemsDto { on: problems::is_on(), kept: KEPT.load(SeqCst), list, report: problems::report() }
}

#[tauri::command(async)]
pub fn clear_problems() -> bool {
    problems::clear()
}

#[tauri::command(async)]
pub fn record_problems(on: bool) -> bool {
    problems::set_on(on)
}

/// Whether the last run ended without closing. Says yes once.
#[tauri::command]
pub fn ended_badly() -> bool {
    CRASHED.swap(false, SeqCst)
}

/// Something failed in the page itself. It can only say where: a line and a column.
#[tauri::command(async)]
pub fn page_problem(line: u32, column: u32) {
    note(Problem::Page, Detail::Page(line, column));
}

// ---- Windows -------------------------------------------------------------------------

/// Runs `start`, which starts a program. If that program's file is damaged, Windows would show a box of its own and
/// hold Seikatsu up until someone closes it. This way the start just fails.
pub fn quietly<T>(start: impl FnOnce() -> T) -> T {
    #[link(name = "kernel32")]
    extern "system" {
        fn SetThreadErrorMode(mode: u32, before: *mut u32) -> i32;
    }
    const FAIL_CRITICAL_ERRORS: u32 = 0x0001;
    const NO_OPEN_FILE_ERROR_BOX: u32 = 0x8000;
    let mut before = 0;
    let set = unsafe { SetThreadErrorMode(FAIL_CRITICAL_ERRORS | NO_OPEN_FILE_ERROR_BOX, &mut before) } != 0;
    let result = start();
    if set {
        unsafe { SetThreadErrorMode(before, std::ptr::null_mut()) };
    }
    result
}

/// Windows signs out or shuts down, and ends Seikatsu without its usual way out. Also keeps Alt from opening the window's hidden menu. Call on the main thread.
pub fn at_sign_out(hwnd: *mut std::ffi::c_void) {
    use std::ffi::c_void;
    type SubclassProc = unsafe extern "system" fn(*mut c_void, u32, usize, isize, usize, usize) -> isize;
    #[link(name = "comctl32")]
    extern "system" {
        fn SetWindowSubclass(hwnd: *mut c_void, proc: SubclassProc, id: usize, data: usize) -> i32;
        fn DefSubclassProc(hwnd: *mut c_void, msg: u32, w: usize, l: isize) -> isize;
    }
    unsafe extern "system" fn heard(hwnd: *mut c_void, msg: u32, w: usize, l: isize, _: usize, _: usize) -> isize {
        const WM_ENDSESSION: u32 = 0x16;
        const WM_SYSCOMMAND: u32 = 0x112;
        const SC_KEYMENU: usize = 0xF100;
        if msg == WM_ENDSESSION && w != 0 {
            problems::finish();
        }
        // Alt or F10 alone would open a menu nobody sees: the page then waits for it, and the next key is lost.
        // Alt+Space, which has the space with it, still opens the one to move the window with.
        if msg == WM_SYSCOMMAND && w & 0xFFF0 == SC_KEYMENU && l == 0 {
            return 0;
        }
        DefSubclassProc(hwnd, msg, w, l)
    }
    unsafe { SetWindowSubclass(hwnd, heard, 1, 0) };
}

/// Whether someone chose "Run as administrator". Not where Windows gives every program those rights.
pub fn raised() -> bool {
    use std::ffi::c_void;
    #[link(name = "advapi32")]
    extern "system" {
        fn OpenProcessToken(process: *mut c_void, access: u32, token: *mut *mut c_void) -> i32;
        fn GetTokenInformation(token: *mut c_void, what: i32, into: *mut c_void, room: u32, size: *mut u32) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentProcess() -> *mut c_void;
        fn CloseHandle(h: *mut c_void) -> i32;
    }
    const TOKEN_QUERY: u32 = 8;
    const TOKEN_ELEVATION_TYPE: i32 = 18;
    const FULL: i32 = 2;
    let (mut token, mut kind, mut size) = (std::ptr::null_mut(), 0i32, 0);
    unsafe {
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return true;
        }
        let asked = GetTokenInformation(token, TOKEN_ELEVATION_TYPE, (&raw mut kind).cast(), 4, &mut size);
        CloseHandle(token);
        asked == 0 || kind == FULL
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_are_counted_right() {
        assert_eq!(day("1970-01-01 00:00"), Some(0));
        assert_eq!(day("2024-02-29 12:00"), Some(19782));
        assert_eq!(day("2026-12-13 06:14"), Some(20800));
        assert_eq!(day("nothing"), None);
    }

    #[test]
    fn an_error_gives_its_number_only() {
        let inner = std::io::Error::from_raw_os_error(5);
        assert_eq!(number(&inner), Detail::System(5));
        assert_eq!(number(&std::io::Error::other(inner)), Detail::System(5));
        assert_eq!(number(&std::io::Error::other("C:\\Users\\Someone")), Detail::None);
    }

    #[test]
    fn a_damaged_program_only_fails_to_start() {
        let file = std::env::temp_dir().join(format!("seikatsu-damaged-{}.exe", std::process::id()));
        std::fs::write(&file, b"MZ, and then nothing that could run").unwrap();
        let started = quietly(|| std::process::Command::new(&file).spawn().map(drop));
        std::fs::remove_file(&file).unwrap();
        assert!(started.is_err());
    }
}
