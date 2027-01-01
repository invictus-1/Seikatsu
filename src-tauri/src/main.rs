// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Seikatsu 生活: installs, updates and opens every app in the suite.

#[path = "ask.rs"]
mod notes;
mod catalog;
mod installed;
mod jobs;
mod placement;
mod problem_list;
mod problems;
mod releases;
mod setup;
mod trouble;
mod webview2;
mod words;
#[cfg(test)]
mod words_list;

use catalog::{App, APPS, HUB};
use problem_list::Problem;
use releases::Release;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Manager, State, WebviewUrl, WebviewWindowBuilder};
use words::{fill, tr, Lang};

/// Answers from GitHub are kept this long, so opening Seikatsu often doesn't use up the 60
/// questions an hour GitHub allows a PC.
const FRESH: u64 = 60 * 60;
/// "Check now" asks again at once, but not twice within this.
const JUST_ASKED: u64 = 60;
/// After a check where some answer didn't come, neither a start nor a click asks again within this. Asking all 16
/// again at once each time would use up GitHub's 60 questions in four tries, and then installing fails too.
const RETRY: u64 = 5 * 60;

#[derive(Serialize, Deserialize, Clone)]
#[serde(default, rename_all = "camelCase")]
pub struct Prefs {
    /// The file could not be opened or understood. Session changes stay in memory.
    #[serde(skip)]
    protected: bool,
    check_on_open: bool,
    opening: bool,
    motion: bool,
    quiet_art: bool,
    place: Option<placement::Place>,
    /// One of ui/themes.js. The page falls back to the first for a name it doesn't know.
    theme: String,
    /// `de` and the like. Empty: the same as Windows, and so is whatever isn't one of Seikatsu's languages.
    #[serde(deserialize_with = "language")]
    language: String,
    /// Settings from before 0.5 don't have this. See [`Prefs::moved`].
    #[serde(default)]
    royal: bool,
    /// Where an app without a setup lives, by id.
    paths: HashMap<String, String>,
}

/// A damaged language must not cost the other preferences.
fn language<'a, D: serde::Deserializer<'a>>(from: D) -> Result<String, D::Error> {
    let said = serde_json::Value::deserialize(from)?;
    Ok(said.as_str().and_then(Lang::from_tag).map_or("", Lang::tag).into())
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs { protected: false, check_on_open: true, opening: true, motion: true, quiet_art: false, place: None, theme: "royal".into(), language: String::new(), royal: true, paths: HashMap::new() }
    }
}

impl Prefs {
    fn from_file(read: std::io::Result<Vec<u8>>) -> Self {
        match read {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Self::default(),
            Ok(bytes) => if let Ok(p) = serde_json::from_slice::<Self>(&bytes) {
                return p.moved();
            },
            Err(_) => {}
        }
        // Do not assume the owner allowed a startup check.
        Self { protected: true, check_on_open: false, ..Self::default() }
    }

    fn store(&self, write: impl FnOnce(&Self) -> bool) -> bool {
        self.protected || write(self)
    }

    fn reset(&mut self, read: std::io::Result<Vec<u8>>, write: impl FnOnce(&Self) -> bool) -> Result<(), String> {
        if !self.protected {
            return Err(tr("Preferences are already available.").into());
        }
        match read {
            Ok(bytes) if serde_json::from_slice::<Self>(&bytes).is_ok() =>
                return Err(tr("Your preferences are readable again. Reopen Seikatsu to use them.").into()),
            Err(e) if e.kind() != std::io::ErrorKind::NotFound =>
                return Err(tr("The file is still in use or unavailable. Nothing was replaced.").into()),
            _ => {}
        }
        let defaults = Self::default();
        if !write(&defaults) {
            return Err(tr("Couldn't save preferences. Your old file is still there.").into());
        }
        *self = defaults;
        Ok(())
    }

    /// Royal Wisteria took over from Lacquer as the first theme. Lacquer in older settings was
    /// that default, so it moves along once. Any other theme was chosen and stays.
    fn moved(mut self) -> Self {
        if !self.royal && self.theme == "lacquer" {
            self.theme = "royal".into();
        }
        self.royal = true;
        self
    }
}

#[derive(Serialize, Deserialize, Default)]
struct Known {
    asked: u64,
    /// Every app's answer came with the last check. Only then is "up to date" true.
    #[serde(default)]
    complete: bool,
    /// When the last check came back incomplete. Only kept while Seikatsu is open.
    #[serde(skip)]
    failed: u64,
    releases: HashMap<String, Release>,
    #[serde(default)]
    checked: HashMap<String, u64>,
}

impl Known {
    fn record(&mut self, id: &str, release: Release, when: u64) {
        self.releases.insert(id.to_owned(), release);
        self.checked.insert(id.to_owned(), when);
    }

    /// Whether to ask GitHub now: after the hour, or a minute after the last click. After an incomplete check, a few
    /// minutes either way; a click then is told so.
    fn due(&self, now: u64, force: bool) -> Result<bool, String> {
        // On restart the in-memory failure time is gone. An incomplete answer
        // is saved 55 minutes back, leaving five minutes on the normal clock.
        let waiting = !self.complete && self.asked != 0 && (FRESH - RETRY..FRESH).contains(&now.saturating_sub(self.asked));
        if force && (waiting || (self.failed != 0 && now.abs_diff(self.failed) < RETRY)) {
            return Err(tr("Some apps couldn't be checked just now. Try again in a few minutes.").into());
        }
        Ok(now.abs_diff(self.asked) >= if force { JUST_ASKED } else { FRESH })
    }

    fn answered(&mut self, now: u64, complete: bool) {
        self.complete = complete;
        self.failed = if complete { 0 } else { now };
        // Saved as if asked a little less than an hour ago, so the next start asks again after RETRY.
        self.asked = if complete { now } else { now.saturating_sub(FRESH - RETRY) };
    }
}

pub struct Hub {
    prefs: Mutex<Prefs>,
    known: Mutex<Known>,
    queue: jobs::Queue,
}

/// SEIKATSU_DATA points Seikatsu at another folder, for tests. A setup that keeps everything in one folder never
/// touches the real one either.
pub fn data_dir() -> PathBuf {
    let test = std::env::var_os("SEIKATSU_DATA").map(PathBuf::from).or_else(|| Some(setup::test_dir()?.join("data")));
    test.unwrap_or_else(|| PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("Seikatsu"))
}

/// A file was there but couldn't be read. Noted once the problem log is open.
static UNREAD: AtomicBool = AtomicBool::new(false);

fn load<T: serde::de::DeserializeOwned + Default>(file: &str) -> T {
    match std::fs::read(data_dir().join(file)) {
        Ok(b) => serde_json::from_slice(&b).ok(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(T::default()),
        Err(_) => None,
    }
    .unwrap_or_else(|| {
        UNREAD.store(true, SeqCst);
        T::default()
    })
}

/// Written beside the old file first, so a crash never leaves half a file.
fn save<T: Serialize>(file: &str, value: &T) -> bool {
    save_in(&data_dir(), file, value)
}

fn save_in<T: Serialize>(dir: &std::path::Path, file: &str, value: &T) -> bool {
    use std::io::Write;
    let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
    let fresh = dir.join(format!("{file}.{}-{nonce}.new", std::process::id()));
    let mut made = false;
    let saved = std::fs::create_dir_all(dir)
        .and_then(|()| Ok(serde_json::to_vec_pretty(value)?))
        .and_then(|b| {
            if !setup::real_below(dir, &fresh) {
                return Err(std::io::ErrorKind::PermissionDenied.into());
            }
            let mut stream = std::fs::File::create_new(&fresh)?;
            made = true;
            stream.write_all(&b)?;
            stream.sync_all()
        })
        .and_then(|()| std::fs::rename(&fresh, dir.join(file)));
    if let Err(e) = saved {
        // A new name each time: without this, every failed rename (say, while an antivirus holds the file) would
        // leave one more file behind. Only the one this save made.
        if made {
            let _ = std::fs::remove_file(&fresh);
        }
        trouble::note(Problem::Save, &e);
        return false;
    }
    true
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

impl Hub {
    pub fn find(&self, app: &App) -> Option<installed::Found> {
        let extra = self.prefs.lock().unwrap().paths.get(app.id).cloned();
        installed::find(app, extra.as_deref())
    }
    pub fn remember(&self, id: &str, r: &Release) {
        let mut known = self.known.lock().unwrap();
        known.record(id, r.clone(), now());
        save("releases.json", &*known);
    }
}

#[derive(Serialize)]
struct Card {
    id: &'static str,
    kanji: &'static str,
    name: &'static str,
    english: &'static str,
    about: &'static str,
    note: &'static str,
    /// The person starts its setup.
    hand: bool,
    /// Its setup asks for administrator rights.
    admin: bool,
    /// Bytes that a new installation downloads on top of the setup.
    later: u64,
    /// The tab it has its place under.
    tray: catalog::Tray,
    repo: Option<&'static str>,
    installed: Option<String>,
    here: bool,
    removable: bool,
    /// Windows has lost its entry. Its own setup puts that back.
    lost: bool,
    /// That needs a click in its setup's window.
    clicks: bool,
    settings: bool,
    /// Its notes can be searched from here.
    searches: bool,
    latest: Option<String>,
    update: bool,
    size: u64,
    notes: String,
    date: String,
    checked: Option<u64>,
}

fn opens_settings(app: &App, version: Option<&str>) -> bool {
    matches!((app.settings_since, version), (Some(since), Some(v)) if !releases::newer(since, v))
}

fn card(hub: &Hub, app: &'static App) -> Card {
    let found = hub.find(app);
    let version = found.as_ref().and_then(|f| f.version.clone());
    let (release, checked) = {
        let known = hub.known.lock().unwrap();
        (known.releases.get(app.id).cloned(), known.checked.get(app.id).copied())
    };
    Card {
        id: app.id,
        kanji: app.kanji,
        name: app.name,
        english: tr(app.english),
        about: tr(app.about),
        note: tr(app.note),
        hand: app.by_hand,
        admin: app.admin,
        later: app.later << 20,
        tray: app.tray,
        repo: app.repo,
        here: found.is_some(),
        removable: found.as_ref().is_some_and(|f| f.uninstall.is_some()),
        lost: app.repo.is_some() && found.as_ref().is_some_and(|f| f.lost),
        clicks: app.repairs_by_click,
        settings: opens_settings(app, version.as_deref()),
        searches: notes::can(app, version.as_deref()),
        update: matches!((&release, &version), (Some(r), Some(v)) if releases::newer(&r.version, v)),
        latest: release.as_ref().map(|r| r.version.clone()),
        size: release.as_ref().map_or(0, |r| r.size),
        notes: release.as_ref().map(|r| r.notes.clone()).unwrap_or_default(),
        date: release.map(|r| r.date).unwrap_or_default(),
        checked,
        installed: version,
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct View {
    version: &'static str,
    hub_update: Option<String>,
    asked: u64,
    /// The last check had every answer.
    complete: bool,
    prefs: Prefs,
    protected: bool,
    /// Free bytes on the drive that downloads go to.
    free: Option<u64>,
    apps: Vec<Card>,
}

#[tauri::command(async)]
fn view(hub: State<Hub>) -> View {
    look(&hub)
}

fn look(hub: &Hub) -> View {
    let (hub_update, asked, complete) = {
        let known = hub.known.lock().unwrap();
        (known.releases.get(HUB.id).map(|r| r.version.clone()).filter(|v| releases::newer(v, env!("CARGO_PKG_VERSION"))), known.asked, known.complete)
    };
    // Copied out first: a lock taken inside the View below would be held while `card` needs it.
    let prefs = hub.prefs.lock().unwrap().clone();
    View {
        version: env!("CARGO_PKG_VERSION"),
        hub_update,
        asked,
        complete,
        protected: prefs.protected,
        free: std::env::var_os("LOCALAPPDATA").and_then(|d| releases::free_space(d.as_ref())),
        prefs,
        apps: APPS.iter().map(|a| card(hub, a)).filter(|c| c.here || c.repo.is_some()).collect(),
    }
}

/// Asks GitHub for every app's newest release, all at once.
#[tauri::command(async)]
fn check(hub: State<Hub>, force: bool) -> Result<(), String> {
    if !hub.known.lock().unwrap().due(now(), force)? {
        return Ok(());
    }
    let answers: Vec<(&App, Result<Release, trouble::Fault>)> = std::thread::scope(|s| {
        let asks: Vec<_> = APPS.iter().chain([&HUB]).filter(|a| a.repo.is_some()).map(|a| (a, s.spawn(move || releases::latest(a)))).collect();
        asks.into_iter().map(|(a, t)| (a, t.join().unwrap_or_else(|_| Err(tr("Couldn't check.").into())))).collect()
    });
    let mut known = hub.known.lock().unwrap();
    let (mut problem, mut any) = (None, false);
    for (app, answer) in answers {
        match answer {
            Ok(r) => {
                any = true;
                known.record(app.id, r, now());
            }
            Err(e) => {
                let e = e.told();
                problem = Some((app.name, e));
            }
        }
    }
    // Partial answers are kept, but the next question waits a few minutes, not the hour.
    known.answered(now(), problem.is_none());
    save("releases.json", &*known);
    match problem {
        Some((name, e)) if any => Err(fill("{app} couldn't be checked. {why}", &[("app", &name), ("why", &e)])),
        Some((_, e)) => Err(e),
        None => Ok(()),
    }
}

#[tauri::command]
fn start(app: AppHandle, ids: Vec<String>) {
    jobs::start(app, ids);
}

#[tauri::command]
fn cancel(app: AppHandle, id: String) {
    jobs::cancel(&app, &id);
}

#[tauri::command]
fn busy(hub: State<Hub>) -> bool {
    hub.queue.is_busy()
}

fn get(hub: &Hub, id: &str) -> Result<(&'static App, installed::Found), String> {
    let app = catalog::find(id).ok_or_else(|| tr("Unknown app."))?;
    Ok((app, hub.find(app).ok_or_else(|| fill("{app} isn't installed any more.", &[("app", &app.name)]))?))
}

#[tauri::command(async)]
fn open(hub: State<Hub>, id: String, settings: bool) -> Result<(), String> {
    let (app, found) = get(&hub, &id)?;
    let mut run = Command::new(&found.exe);
    if let Some(dir) = found.exe.parent() {
        run.current_dir(dir);
    }
    if settings && opens_settings(app, found.version.as_deref()) {
        run.arg("--settings");
    }
    trouble::quietly(|| run.spawn()).map(|_| ()).map_err(|e| {
        trouble::no_app();
        fill("Couldn't open {app}. {why}", &[("app", &app.name), ("why", &e)])
    })
}

/// Closes an open app the polite way. `false`: it is still open, perhaps asking about unsaved work.
#[tauri::command(async)]
fn close_app(hub: State<Hub>, id: String) -> Result<bool, String> {
    let (app, found) = get(&hub, &id)?;
    match app.quit {
        Some(quit) => {
            let _ = trouble::quietly(|| Command::new(&found.exe).arg(quit).spawn());
        }
        None => installed::ask_to_close(&installed::running(&found.exe)),
    }
    for _ in 0..40 {
        if installed::running(&found.exe).is_empty() {
            return Ok(true);
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    Ok(false)
}

#[tauri::command(async)]
/// Says whether the app's own uninstaller ran (true) or Windows' app list was opened instead (false).
fn remove(hub: State<Hub>, id: String) -> Result<bool, String> {
    let (app, found) = get(&hub, &id)?;
    if trouble::raised() {
        return Err(tr("Open Installed apps in Windows Settings to remove an app.").into());
    }
    match removal(&found)? {
        Removal::Run(exe, args) if local_program(&found.exe, &exe) => {
            use std::os::windows::process::CommandExt;
            trouble::quietly(|| Command::new(exe).raw_arg(args).spawn()).and_then(|mut u| u.wait()).map(|_| true).map_err(|e| {
                // No number: what Windows says can depend on the app.
                trouble::note(Problem::Uninstaller, problems::Detail::None);
                fill("Couldn't open {app}'s uninstaller. {why}", &[("app", &app.name), ("why", &e)])
            })
        }
        Removal::Run(..) | Removal::Windows => shell_open("ms-settings:appsfeatures".as_ref()).then_some(false).ok_or_else(|| tr("Open the Apps list in Windows Settings.").into()),
    }
}

// After the lexical folder check, refuse missing files, links and redirects within
// the detected install. A profile junction above that folder is still allowed.
fn local_program(app: &std::path::Path, exe: &std::path::Path) -> bool {
    use std::os::windows::fs::MetadataExt;
    let (Some(home), Some(name)) = (app.parent(), exe.file_name()) else { return false };
    if !exe.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("exe")) || name.to_string_lossy().contains(['/', '\\', ':']) {
        return false;
    }
    // Use the spelling of the command to handle different drive and folder case.
    let depth = home.components().count();
    let root: PathBuf = exe.components().take(depth).collect();
    crate::setup::real_below(&root, exe)
        && std::fs::symlink_metadata(exe).is_ok_and(|m| m.is_file() && m.file_attributes() & 0x400 == 0)
}

#[derive(Debug, PartialEq)]
enum Removal {
    /// The app's own uninstaller, with its arguments.
    Run(PathBuf, String),
    /// Windows' list of installed apps, where the person checks the name themself.
    Windows,
}

/// Windows' entry for an app can be stale or point at another program. Its uninstaller only runs when it sits in the
/// folder of the app that was found, or below it; otherwise Windows' app list opens.
fn removal(found: &installed::Found) -> Result<Removal, String> {
    let cmd = found.uninstall.as_deref().ok_or_else(|| tr("Windows has no uninstaller for this app."))?;
    let Some((exe, args)) = installed::split_command(cmd) else { return Ok(Removal::Windows) };
    let Some(home) = found.exe.parent() else { return Ok(Removal::Windows) };
    // Both full drive paths, no `..`, no shares, no streams: then folder by folder, case ignored.
    let parts = |p: &std::path::Path| p.components().map(|c| c.as_os_str().to_string_lossy().to_lowercase()).collect::<Vec<_>>();
    let (home_parts, exe_parts) = (parts(home), parts(&exe));
    let inside = installed::drive_path(home) && installed::drive_path(&exe) && exe_parts.len() > home_parts.len() && exe_parts.starts_with(&home_parts);
    Ok(if inside { Removal::Run(exe, args) } else { Removal::Windows })
}

/// Opens a page or a folder the way a double-click does.
fn shell_open(what: &std::ffi::OsStr) -> bool {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
    let wide = |s: &std::ffi::OsStr| s.encode_wide().chain([0]).collect::<Vec<u16>>();
    let (verb, what) = (wide("open".as_ref()), wide(what));
    let opened = unsafe { ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), what.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL) } as isize;
    // Windows' way of saying yes is any number above 32.
    if opened <= 32 {
        // No number: some only fit a folder, and only a few apps' setups are shown in one.
        trouble::note(Problem::Shell, problems::Detail::None);
    }
    opened > 32
}

/// Opens an app's GitHub page. Only pages from the catalog, never a link from the window.
#[tauri::command]
fn page(id: String) {
    if let Some(repo) = catalog::find(&id).and_then(|a| a.repo) {
        shell_open(format!("https://github.com/{repo}").as_ref());
    }
}

/// Shows the folder with the setups that are the person's to start.
#[tauri::command(async)]
fn show_setups(hub: State<Hub>) -> Result<(), String> {
    let dir = hub.queue.handed().filter(|d| d.is_dir()).ok_or_else(|| tr("The setup is gone. Update it again."))?;
    shell_open(dir.as_ref());
    Ok(())
}

#[tauri::command]
fn set_prefs(hub: State<Hub>, check_on_open: bool, opening: bool, motion: bool, quiet_art: bool, theme: String, language: Option<String>) -> Result<(), String> {
    let mut p = hub.prefs.lock().unwrap();
    (p.check_on_open, p.opening, p.motion, p.quiet_art, p.theme) = (check_on_open, opening, motion, quiet_art, theme);
    if let Some(tag) = language {
        p.language = Lang::from_tag(&tag).map_or("", Lang::tag).into();
        words::speak(Lang::from_tag(&p.language));
    }
    p.store(|p| save("settings.json", p)).then_some(()).ok_or_else(|| tr("Couldn't save preferences. Changes are temporary.").into())
}

#[tauri::command]
fn reset_prefs(hub: State<Hub>) -> Result<(), String> {
    let mut p = hub.prefs.lock().unwrap();
    p.reset(std::fs::read(data_dir().join("settings.json")), |p| save("settings.json", p))?;
    words::speak(None);
    Ok(())
}

#[derive(Serialize)]
struct SetupInfo {
    mode: setup::Mode,
    version: &'static str,
    existing: bool,
    /// The installed version, when it is newer than this setup's.
    newer: Option<String>,
    desktop: bool,
    theme: String,
    dir: String,
}

#[tauri::command]
fn setup_info(hub: State<Hub>, mode: State<setup::Mode>) -> SetupInfo {
    let existing = setup::existing();
    SetupInfo { mode: *mode, version: env!("CARGO_PKG_VERSION"), existing, newer: setup::newer(), desktop: !existing || setup::has_desktop_link(), theme: hub.prefs.lock().unwrap().theme.clone(), dir: setup::dir().display().to_string() }
}

#[tauri::command(async)]
fn setup_run(mode: State<setup::Mode>, desktop: bool) -> Result<String, String> {
    match *mode {
        setup::Mode::Hub => Err(tr("This copy isn't a setup.").into()),
        // What had to stay, or nothing.
        setup::Mode::Uninstall => setup::uninstall(),
        _ => setup::install(desktop, *mode == setup::Mode::Update),
    }
}

#[tauri::command]
fn setup_launch(app: AppHandle) -> Result<(), String> {
    setup::launch()?;
    app.exit(0);
    Ok(())
}

/// Seikatsu was asked to close, and the last start that reached this copy, with its time. A start that came after the
/// close would go with it, so Seikatsu opens again for it once it has closed.
static CLOSING: AtomicBool = AtomicBool::new(false);
static AGAIN: Mutex<Option<(u32, Vec<String>, String)>> = Mutex::new(None);

/// Whether a start came clearly before the close. The X is in the page, so the close is noted a moment after the click:
/// a start from the last half second counts as later. The clock starts over every 49 days.
fn came_before(start: u32, close: u32) -> bool {
    (start.wrapping_add(500).wrapping_sub(close) as i32) < 0
}

/// When Seikatsu is busy, Windows hands it a later start before the close, so what counts is when the close was asked for.
fn closing() {
    let asked = unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetMessageTime() } as u32;
    let mut again = AGAIN.lock().unwrap_or_else(|e| e.into_inner());
    if again.as_ref().is_some_and(|(start, ..)| came_before(*start, asked)) {
        *again = None;
    }
    CLOSING.store(true, SeqCst);
}

fn keep_start(args: &[String], cwd: &str) {
    let now = unsafe { windows_sys::Win32::System::SystemInformation::GetTickCount() };
    *AGAIN.lock().unwrap_or_else(|e| e.into_inner()) = Some((now, args.to_vec(), cwd.to_string()));
}

/// Takes in what is already on its way, then lets go of "Seikatsu is running": a later start opens
/// its own Seikatsu.
fn stop_taking_starts(app: &AppHandle) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{PeekMessageW, MSG, PM_NOREMOVE};
    let mut msg: MSG = unsafe { std::mem::zeroed() };
    unsafe { PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_NOREMOVE) };
    tauri_plugin_single_instance::destroy(app);
}

fn open_again() {
    // Leaving for an update isn't a close: the setup opens the new one.
    if !CLOSING.load(SeqCst) {
        return;
    }
    let Some((_, args, cwd)) = AGAIN.lock().unwrap_or_else(|e| e.into_inner()).take() else { return };
    let Ok(exe) = std::env::current_exe() else { return };
    let mut new = std::process::Command::new(exe);
    new.args(args.into_iter().skip(1));
    if std::path::Path::new(&cwd).is_dir() {
        new.current_dir(cwd);
    }
    if let Ok(child) = new.spawn() {
        unsafe { windows_sys::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(child.id()) };
    }
}

/// Tries again until it works or the time is up, and then gives the last error.
fn patiently<T, E>(most: Duration, pause: Duration, mut attempt: impl FnMut() -> Result<T, E>) -> Result<T, E> {
    let start = std::time::Instant::now();
    loop {
        match attempt() {
            Err(_) if start.elapsed() < most => std::thread::sleep(pause),
            r => return r,
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mode = setup::mode(&args, &std::env::current_exe().unwrap_or_default());
    if mode != setup::Mode::Hub {
        // A setup sits among other downloads: no DLL from beside it.
        use windows_sys::Win32::System::LibraryLoader::{SetDefaultDllDirectories, LOAD_LIBRARY_SEARCH_SYSTEM32};
        unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32) };
    }
    // Only Windows' language until the preferences are read. A setup keeps to that.
    words::speak(None);
    // All modes work with this user's files, registrations and shortcuts.
    if trouble::raised() {
        webview2::normal_start();
        return;
    }
    let is_hub = mode == setup::Mode::Hub;
    let prefs = Prefs::from_file(std::fs::read(data_dir().join("settings.json")));
    if is_hub {
        words::speak(Lang::from_tag(&prefs.language));
    }
    if !webview2::ensure("Seikatsu", false) {
        std::process::exit(1);
    }
    let mut builder = tauri::Builder::default();
    if is_hub {
        if std::env::var_os("SEIKATSU_DATA").is_none() {
            // Must come first: a second start brings the open window forward instead.
            builder = builder.plugin(tauri_plugin_single_instance::init(|app, args, cwd| {
                keep_start(&args, &cwd);
                if let Some(w) = app.get_webview_window("main") {
                    // Starting again always helps: a window that isn't shown yet is placed and shown, and one that is
                    // hidden or minimized comes back.
                    placement::show(&w);
                    placement::unhide(&w);
                    let _ = w.show();
                    let _ = w.unminimize();
                    let _ = w.set_focus();
                }
            }));
        }
        // Setups left behind by a crash.
        std::thread::spawn(|| {
            let data = data_dir();
            let downloads = data.join("downloads");
            if setup::real_below(&data, &downloads.join("entry")) {
                let old = std::fs::read_dir(downloads).into_iter().flatten().flatten();
                for d in old.filter(|d| d.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|e| e.as_secs() > 86_400))) {
                    jobs::clean_old(&data, &d.path());
                }
            }
            setup::forget_browser_folders(&std::env::temp_dir(), Duration::from_secs(3600));
            // Uninstallers that stepped aside, because a running exe can't be deleted.
            for f in std::fs::read_dir(std::env::temp_dir()).into_iter().flatten().flatten() {
                if f.file_type().is_ok_and(|t| t.is_file()) && setup::left_over(&f.file_name().to_string_lossy()) {
                    let _ = std::fs::remove_file(f.path());
                }
            }
        });
    }
    if prefs.protected {
        UNREAD.store(true, SeqCst);
    }
    let theme = prefs.theme.clone();
    // The window's own colour, seen for a moment while it grows: --black in ui/themes.css.
    let (r, g, b) = match prefs.theme.as_str() {
        "yozakura" => (13, 10, 28),
        "aizome" => (10, 26, 53),
        "hotaru" => (6, 17, 14),
        "yukiguni" => (23, 36, 58),
        "dennou" => (7, 7, 15),
        "kintsugi" => (227, 231, 230),
        "suiboku" => (236, 232, 222),
        "lacquer" => (10, 6, 6),
        _ => (26, 7, 53),
    };
    builder
        .manage(Hub { prefs: Mutex::new(prefs), known: Mutex::new(load("releases.json")), queue: Default::default() })
        .manage(mode)
        .invoke_handler(tauri::generate_handler![placement::reveal, words::words, view, check, start, cancel, busy, open, close_app, notes::find_notes, notes::open_note, remove, page, show_setups, set_prefs, reset_prefs, setup_info, setup_run, setup_launch, trouble::problem_log, trouble::clear_problems, trouble::record_problems, trouble::ended_badly, trouble::page_problem])
        .setup(move |app| {
            if is_hub {
                trouble::start();
                if UNREAD.swap(false, SeqCst) {
                    trouble::note(Problem::Load, problems::Detail::None);
                }
            }
            let (url, title, w, h) = match mode {
                setup::Mode::Hub => ("index.html", "Seikatsu", 1200.0, 780.0),
                setup::Mode::Uninstall => ("setup.html", tr("Uninstall Seikatsu"), 860.0, 540.0),
                _ => ("setup.html", tr("Seikatsu Setup"), 860.0, 540.0),
            };
            let data = if is_hub { data_dir().join("webview") } else { setup::browser_folder(&std::env::temp_dir()) };
            // Right after its processes were ended, WebView2 can refuse a window for some seconds.
            let built = patiently(Duration::from_secs(30), Duration::from_millis(500), || {
                let mut window = WebviewWindowBuilder::new(app, "main", WebviewUrl::App(format!("{url}?theme={theme}").into()))
                    .title(title)
                    .inner_size(w, h)
                    .resizable(is_hub)
                    .maximizable(is_hub)
                    .decorations(false)
                    .shadow(true)
                    .center()
                    .visible(false)
                    .background_color(tauri::window::Color(r, g, b, 255))
                    .data_directory(data.clone());
                if is_hub {
                    window = window.min_inner_size(980.0, 660.0);
                }
                window.build()
            })?;
            if let Ok(hwnd) = built.hwnd() {
                trouble::at_sign_out(hwnd.0);
            }
            // The page shows the window once it has painted; this is the fallback.
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(4000));
                // On the main thread, like the page's reveal: the window is placed and shown where it lives.
                let main = handle.clone();
                let _ = handle.run_on_main_thread(move || {
                    if let Some(w) = main.get_webview_window("main") {
                        if is_hub { placement::show(&w); } else { let _ = w.show(); }
                    }
                });
            });
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("Seikatsu couldn't start")
        .run(move |app, event| {
            // Also each time the window is left: Windows ends Seikatsu at a shutdown without asking it to close.
            if is_hub && matches!(&event, tauri::RunEvent::WindowEvent { event: tauri::WindowEvent::CloseRequested { .. } | tauri::WindowEvent::Focused(false), .. }
                | tauri::RunEvent::ExitRequested { .. }) {
                placement::remember(app);
                if matches!(&event, tauri::RunEvent::WindowEvent { event: tauri::WindowEvent::CloseRequested { .. }, .. }) {
                    closing();
                }
            }
            if let tauri::RunEvent::Exit = event {
                // First, while this is still the only copy: a new one would take a mark that's left for a crash, and this
                // one would take the new one's mark away.
                problems::finish();
                if is_hub && std::env::var_os("SEIKATSU_DATA").is_none() {
                    stop_taking_starts(app);
                }
                open_again();
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A language that is damaged or not one of Seikatsu's counts as "same as Windows" and costs no other preference.
    #[test]
    fn the_language_is_kept_and_a_damaged_one_is_windows() {
        for (written, kept) in [(r#""ja""#, "ja"), (r#""""#, ""), (r#""tlh""#, ""), ("7", ""), ("null", ""), (r#"["de"]"#, "")] {
            let p = Prefs::from_file(Ok(format!(r#"{{ "theme": "lacquer", "royal": true, "language": {written} }}"#).into_bytes()));
            assert_eq!((p.language.as_str(), p.theme.as_str(), p.protected), (kept, "lacquer", false), "{written}");
            let again: Prefs = serde_json::from_value(serde_json::to_value(&p).unwrap()).unwrap();
            assert_eq!(again.language, kept);
        }
        assert_eq!(Prefs::from_file(Ok(b"{}".to_vec())).language, "", "from before there were languages");
    }

    #[test]
    fn a_window_that_is_refused_is_tried_again() {
        let mut tries = 0;
        let mut third = || { tries += 1; if tries < 3 { Err(tries) } else { Ok(tries) } };
        assert_eq!(patiently(Duration::from_secs(60), Duration::ZERO, &mut third), Ok(3));
        // Not for ever, and at least once.
        assert_eq!(patiently(Duration::ZERO, Duration::ZERO, || Err::<(), _>("still refused")), Err("still refused"));
    }

    #[test]
    fn a_start_clearly_before_the_close_stays_closed() {
        assert!(came_before(1_000, 1_501));
        assert!(!came_before(1_000, 1_500), "the X is in the page");
        assert!(!came_before(1_001, 1_000) && !came_before(9_000, 1_000));
        // Over the moment the clock starts again.
        assert!(came_before(u32::MAX - 600, 3));
        assert!(!came_before(3, u32::MAX));
    }

    /// A made-up folder in temp. A save that can't finish leaves no temporary file behind.
    #[test]
    fn a_failed_save_leaves_no_temporary_file() {
        let dir = std::env::temp_dir().join(format!("seikatsu-save-{}-{}", std::process::id(), now()));
        // The rename fails: a folder with something in it is where the file would go.
        std::fs::create_dir_all(dir.join("sample.json").join("inside")).unwrap();
        for _ in 0..3 {
            assert!(!save_in(&dir, "sample.json", &serde_json::json!({ "theme": "royal" })));
        }
        let left: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name()).collect();
        assert_eq!(left, ["sample.json"]);
        // An ordinary save still works.
        assert!(save_in(&dir, "other.json", &serde_json::json!({ "theme": "royal" })));
        assert!(dir.join("other.json").is_file());
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Made-up answers and times only: nothing is asked.
    #[test]
    fn an_incomplete_check_waits_a_few_minutes_not_the_hour() {
        let t = 1_800_000_000;
        let mut known = Known::default();
        assert_eq!(known.due(t, false), Ok(true));
        // All answers came: the normal hour, and a click a minute later may ask.
        known.answered(t, true);
        assert!(known.complete);
        assert_eq!(known.due(t + 10, true), Ok(false));
        assert_eq!(known.due(t + JUST_ASKED, true), Ok(true));
        assert_eq!(known.due(t + FRESH - 1, false), Ok(false));
        assert_eq!(known.due(t + FRESH, false), Ok(true));
        // One answer missing: nothing new for a few minutes, at start or on a click.
        let t = t + FRESH;
        known.answered(t, false);
        assert!(!known.complete);
        for wait in [0, 60, RETRY - 1] {
            assert_eq!(known.due(t + wait, false), Ok(false), "{wait}");
            assert!(known.due(t + wait, true).is_err(), "{wait}");
        }
        assert_eq!(known.due(t + RETRY, false), Ok(true));
        assert_eq!(known.due(t + RETRY, true), Ok(true));
        // After a restart only the saved time is left, and it still waits.
        let saved: Known = serde_json::from_str(&serde_json::to_string(&known).unwrap()).unwrap();
        assert!(!saved.complete && saved.failed == 0);
        assert_eq!(saved.due(t + RETRY - 1, false), Ok(false));
        assert_eq!(saved.due(t + RETRY, false), Ok(true));
        assert!(saved.due(t + 60, true).is_err());
        assert!(saved.due(t + RETRY - 1, true).is_err());
        assert_eq!(saved.due(t + RETRY, true), Ok(true));
        // A file from 0.7.0 has no `complete`: not promised.
        let old: Known = serde_json::from_str(r#"{"asked":1,"releases":{}}"#).unwrap();
        assert!(!old.complete);
        // Then a complete check again: back to the hour.
        known.answered(t + RETRY, true);
        assert_eq!(known.due(t + RETRY + 61, true), Ok(true));
        assert_eq!(known.due(t + RETRY + FRESH - 1, false), Ok(false));
    }

    /// Made-up paths only: nothing is looked up, started or opened.
    #[test]
    fn only_an_uninstaller_in_the_apps_own_folder_runs() {
        let found = |uninstall: Option<&str>| installed::Found {
            exe: PathBuf::from(r"C:\Sample\PaperGarden\garden.exe"),
            version: Some("1.2.3".into()),
            uninstall: uninstall.map(Into::into), lost: false,
        };
        let run = |exe: &str, args: &str| Ok(Removal::Run(exe.into(), args.into()));
        // Same folder, quoted or not, any case.
        assert_eq!(removal(&found(Some(r#""C:\Sample\PaperGarden\unins000.exe" /x"#))), run(r"C:\Sample\PaperGarden\unins000.exe", "/x"));
        assert_eq!(removal(&found(Some(r"c:\sample\papergarden\Uninstall.exe"))), run(r"c:\sample\papergarden\Uninstall.exe", ""));
        // A folder below it.
        assert_eq!(removal(&found(Some(r#""C:\Sample\PaperGarden\tools\remove.exe" --quiet"#))), run(r"C:\Sample\PaperGarden\tools\remove.exe", "--quiet"));
        // Another program's folder, or a name that only starts the same.
        for other in [r#""C:\Sample\BlueMoon\remove.exe" /sample"#, r"C:\Sample\PaperGardenX\remove.exe", r"C:\Sample\remove.exe",
                      r"..\..\Other\x.exe", r"C:\Sample\PaperGarden\..\BlueMoon\x.exe", r"\\example.invalid\share\PaperGarden\x.exe",
                      r"C:\Sample\PaperGarden", "sample text"] {
            assert_eq!(removal(&found(Some(other))), Ok(Removal::Windows), "{other}");
        }
        // No entry at all.
        assert!(removal(&found(None)).is_err());
    }

    #[test]
    fn round_two_removal_needs_a_real_program() {
        let exe = std::env::current_exe().unwrap();
        let base = exe.parent().unwrap();
        assert!(local_program(&base.join("sample.exe"), &exe));
        assert!(!local_program(&exe, &base.join("missing-uninstaller.exe")));
        assert!(!local_program(&exe, &base.join("readme.txt")));
        assert!(!local_program(&exe, &base.join("missing/remove.exe")));
    }

    #[test]
    fn round_two_check_times_only_advance_for_successful_answers() {
        let mut known: Known = serde_json::from_str(r#"{"asked":123,"releases":{}}"#).unwrap();
        assert!(known.checked.is_empty());
        known.record("kura", Release::default(), 123);
        known.record("tenki", Release::default(), 124);
        known.answered(125, true);
        known.record("tenki", Release::default(), 456);
        known.answered(457, false);
        let saved: Known = serde_json::from_slice(&serde_json::to_vec(&known).unwrap()).unwrap();
        assert_eq!(saved.checked["kura"], 123);
        assert_eq!(saved.checked["tenki"], 456);
        assert!(!saved.checked.contains_key("doga"));
    }

    #[test]
    fn round_two_quiet_art_is_opt_in() {
        let mut p: Prefs = serde_json::from_str(r#"{"theme":"dennou","motion":false}"#).unwrap();
        assert!(!p.quiet_art);
        p.quiet_art = true;
        let data = serde_json::to_value(&p).unwrap();
        assert_eq!(data["quietArt"], true);
        assert!(!serde_json::from_value::<Prefs>(data).unwrap().motion);
    }

    #[test]
    fn round_two_preferences_wait_for_a_reset() {
        let bad = || Ok(b"{bad".to_vec());
        let denied = || Err(std::io::ErrorKind::PermissionDenied.into());
        for mut p in [Prefs::from_file(bad()), Prefs::from_file(denied())] {
            assert!(p.protected && !p.check_on_open);
            p.theme = "hotaru".into();
            assert!(p.store(|_| panic!("overwrote protected settings")));
            assert!(p.reset(denied(), |_| panic!()).is_err());
            assert!(p.reset(Ok(b"{}".to_vec()), |_| panic!()).is_err());
            assert!(p.reset(bad(), |_| false).is_err());
            assert!(p.protected && p.theme == "hotaru");
            assert!(p.reset(bad(), |fresh| fresh.theme == "royal").is_ok());
            assert!(!p.protected && p.check_on_open);
            assert!(p.reset(bad(), |_| panic!()).is_err());
        }
        assert!(!Prefs::from_file(Err(std::io::ErrorKind::NotFound.into())).protected);
        assert!(!Prefs::from_file(Ok(b"{}".to_vec())).protected);
    }

    #[test]
    fn only_the_old_default_theme_moves() {
        let theme = |json: &str| serde_json::from_str::<Prefs>(json).unwrap().moved().theme;
        assert_eq!(theme("{}"), "royal");
        assert_eq!(theme(r#"{"theme": "lacquer"}"#), "royal");
        assert_eq!(theme(r#"{"theme": "hotaru"}"#), "hotaru");
        assert_eq!(theme(r#"{"theme": "lacquer", "royal": true}"#), "lacquer");
        // What set_prefs saves after Lacquer was picked again
        let mut p = serde_json::from_str::<Prefs>(r#"{"theme": "lacquer"}"#).unwrap().moved();
        p.theme = "lacquer".into();
        assert_eq!(theme(&serde_json::to_string(&p).unwrap()), "lacquer");
    }

    #[test]
    fn the_view_is_built_without_waiting_for_itself() {
        let (send, got) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut hub = Hub { prefs: Default::default(), known: Default::default(), queue: Default::default() };
            hub.known.get_mut().unwrap().releases.insert("doga".into(), Release { version: "999.0.0".into(), ..Default::default() });
            let _ = send.send(look(&hub).apps.iter().filter(|a| a.repo.is_some()).count());
        });
        let listed = got.recv_timeout(Duration::from_secs(20)).expect("look() hung");
        assert_eq!(listed, APPS.iter().filter(|a| a.repo.is_some()).count());
    }
}
