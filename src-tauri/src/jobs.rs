// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

//! Installing and updating: downloads run side by side, setups run one at a time.

use crate::catalog::{self, App, Signed};
use crate::problem_list::Problem;
use crate::problems::Detail;
use crate::trouble::{quietly, Fault};
use crate::words::{fill, sentences, tr};
use crate::{installed, releases, Hub};
use serde::Serialize;
use crate::webview2::publisher;
use std::io::Read;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

#[derive(Serialize, Clone)]
pub struct Job {
    pub id: &'static str,
    /// queued, downloading, checking, ready, installing, done, skipped, open, yours, failed, cancelled
    pub phase: &'static str,
    pub pct: f64,
    pub error: Option<String>,
}

/// One job's place in the line. One that only waits can be cancelled on the spot; one at work stops when it looks.
#[derive(Default)]
struct Turn {
    stop: AtomicBool,
    at: AtomicU8,
}
const WAITS: u8 = 0;
const WORKS: u8 = 1;
const GONE: u8 = 2;

impl Turn {
    fn change(&self, to: u8) -> bool {
        self.at.compare_exchange(WAITS, to, Ordering::SeqCst, Ordering::SeqCst).is_ok()
    }
    /// It's this job's turn. `false`: it was cancelled while it waited, and that has been told.
    fn take(&self) -> bool {
        self.change(WORKS)
    }
    fn wait(&self) {
        self.at.store(WAITS, Ordering::SeqCst);
    }
    fn stopped(&self) -> bool {
        self.stop.load(Ordering::SeqCst)
    }
    /// `true`: it waited, so it is over now.
    fn cancel(&self) -> bool {
        self.stop.store(true, Ordering::SeqCst);
        self.change(GONE)
    }
}

#[derive(Default)]
pub struct Queue {
    busy: Mutex<Vec<(&'static str, Arc<Turn>)>>,
    /// Held while a setup runs, so two batches never run setups together.
    setup: Mutex<()>,
    /// The folder with setups that are the person's to start.
    yours: Mutex<Option<PathBuf>>,
}

impl Queue {
    pub fn handed(&self) -> Option<PathBuf> {
        self.yours.lock().unwrap().clone()
    }
    pub fn is_busy(&self) -> bool {
        !self.busy.lock().unwrap().is_empty()
    }
    /// An antivirus that stops one setup may judge by who started it, and take away everything else that Seikatsu starts
    /// next, or Seikatsu itself (2026-12-08 and 2026-12-23). So after a setup was stopped, nothing that waits is started.
    /// Gives those that are over with this.
    fn after(&self, e: &Fault) -> Vec<&'static str> {
        if e.is(Problem::Blocked) { self.cancel(|_| true) } else { Vec::new() }
    }
    /// Puts apps in the line, each once. Seikatsu closes for its own update, so while that one is in the line nothing new
    /// comes in. Gives the new jobs, and those that were turned away.
    fn begin(&self, apps: impl Iterator<Item = &'static App>) -> (Vec<(&'static App, Arc<Turn>)>, Vec<&'static str>) {
        let (mut list, mut away) = (Vec::new(), Vec::new());
        let mut busy = self.busy.lock().unwrap();
        for app in apps {
            if busy.iter().any(|(i, _)| *i == app.id) {
                continue;
            }
            if busy.iter().any(|(i, _)| *i == catalog::HUB.id) {
                away.push(app.id);
                continue;
            }
            let turn = Arc::new(Turn::default());
            busy.push((app.id, turn.clone()));
            list.push((app, turn));
        }
        (list, away)
    }
    fn alone(&self, id: &str) -> bool {
        self.busy.lock().unwrap().iter().all(|(i, _)| *i == id)
    }
    /// Cancels the jobs that are meant, and gives those that are over at once.
    fn cancel(&self, meant: impl Fn(&str) -> bool) -> Vec<&'static str> {
        let mut over = Vec::new();
        self.busy.lock().unwrap().retain(|(id, turn)| {
            let gone = meant(id) && turn.cancel();
            if gone {
                over.push(*id);
            }
            !gone
        });
        over
    }
}

struct Ready {
    app: &'static App,
    release: releases::Release,
    sig: Option<Vec<u8>>,
    file: PathBuf,
    turn: Arc<Turn>,
}

fn tell(h: &AppHandle, id: &'static str, phase: &'static str, pct: f64, error: Option<String>) {
    let _ = h.emit("job", Job { id, phase, pct, error });
}

fn end(h: &AppHandle, id: &'static str, phase: &'static str, error: Option<String>) {
    h.state::<Hub>().queue.busy.lock().unwrap().retain(|(i, _)| *i != id);
    tell(h, id, phase, 1.0, error);
}

/// Ends a job that went wrong. Everything comes through here, so that the log's place tells nothing about the app.
fn failed(h: &AppHandle, id: &'static str, e: Fault) {
    for other in h.state::<Hub>().queue.after(&e) {
        tell(h, other, "cancelled", 1.0, None);
    }
    if e.text() == releases::CANCELLED {
        end(h, id, "cancelled", None);
    } else {
        end(h, id, "failed", Some(e.told()));
    }
}

/// A click on Cancel.
pub fn cancel(h: &AppHandle, id: &str) {
    for over in h.state::<Hub>().queue.cancel(|i| i == id) {
        tell(h, over, "cancelled", 1.0, None);
    }
}

/// A new folder each time, so nothing already on disk can be run by mistake.
fn folder(id: &str) -> Result<PathBuf, Fault> {
    folder_in(&crate::data_dir(), id)
}

fn folder_in(base: &Path, id: &str) -> Result<PathBuf, Fault> {
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let dir = base.join("downloads").join(format!("{id}-{}-{stamp}", std::process::id()));
    let parent = dir.parent().unwrap();
    std::fs::create_dir_all(parent).map_err(|e| Fault::new(Problem::Disk, &e, fill("Couldn't create the downloads folder. {why}", &[("why", &e)])))?;
    // Only from Seikatsu's own folder down: above it, a user folder moved with a link is fine.
    if !crate::setup::real_below(base, &dir) {
        return Err(Fault::new(Problem::Disk, Detail::None, tr("The downloads folder goes through a link.")));
    }
    std::fs::create_dir(&dir).map_err(|e| Fault::new(Problem::Disk, &e, fill("Couldn't make a folder for the download. {why}", &[("why", &e)])))?;
    Ok(dir)
}

fn clean(file: &Path) {
    clean_in(&crate::data_dir(), file);
}

fn clean_in(base: &Path, file: &Path) {
    if let Some(dir) = file.parent().filter(|_| crate::setup::real_below(base, file)) {
        let _ = std::fs::remove_file(file);
        let _ = std::fs::remove_dir(dir);
    }
}

/// A crash may leave an unfinished setup. Never recursively empty a folder just because it is old.
/// `base` is Seikatsu's data folder; nothing outside it is touched.
pub fn clean_old(base: &Path, dir: &Path) {
    let Some(name) = dir.file_name().and_then(|s| s.to_str()) else { return };
    let mut parts = name.split('-');
    let Some(id) = parts.next() else { return };
    if (id != "yours" && catalog::find(id).is_none()) || parts.clone().count() != 2
        || !parts.all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
        || !crate::setup::real_below(base, &dir.join("entry")) {
        return;
    }
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let file = entry.file_name();
        let Some(name) = file.to_str() else { continue };
        let ours = |a: &App| (a.id == id || (id == "yours" && a.by_hand)) && name.starts_with(a.asset);
        if name.ends_with(".exe") && catalog::APPS.iter().chain([&catalog::HUB]).any(ours) {
            clean_in(base, &entry.path());
        }
    }
    let _ = std::fs::remove_dir(dir);
}

fn fetch(h: &AppHandle, app: &'static App, turn: Arc<Turn>) -> Result<Ready, Fault> {
    tell(h, app.id, "downloading", 0.0, None);
    let release = releases::latest(app)?;
    h.state::<Hub>().remember(app.id, &release);
    let dir = folder(app.id)?;
    let file = dir.join(&release.file);
    let mut last = Instant::now();
    // Whatever stops it here, the empty folder goes again.
    let out = releases::room(releases::free_space(&dir), release.size).and_then(|()| releases::new_download(&file)).inspect_err(|_| {
        let _ = std::fs::remove_dir(&dir);
    })?;
    let got = releases::download(&release, out, |pct| {
        if last.elapsed() > Duration::from_millis(60) {
            last = Instant::now();
            tell(h, app.id, "downloading", pct, None);
        }
        !turn.stopped()
    })
    .and_then(|()| {
        tell(h, app.id, "checking", 1.0, None);
        if matches!(app.signed, Signed::No) {
            Ok(None)
        } else {
            releases::signature(&release).map(Some)
        }
    });
    match got {
        Ok(sig) => Ok(Ready { app, release, sig, file, turn }),
        Err(e) => {
            clean(&file);
            Err(e)
        }
    }
}

/// Windows' own words for "I didn't let this run": an antivirus found something (225) or took the file (226), a rule of
/// this PC (1260), Smart App Control (4551), or no access to a setup that Seikatsu itself has just written.
/// Anything else is an ordinary failure.
fn stopped(e: &std::io::Error) -> bool {
    matches!(e.raw_os_error(), Some(5 | 225 | 226 | 1260 | 4551))
}

fn blocked(e: &std::io::Error) -> Fault {
    Fault::new(Problem::Blocked, e, sentences(&[
        tr("Your antivirus or Windows stopped this setup before it started. Nothing was changed, and Seikatsu didn't start any others."),
        tr("Your antivirus can tell you what it found. Try again later, or ask on the app's GitHub page."),
    ]))
}

/// Opens the finished download so that nobody can change it. An antivirus may be reading it just now, so this is tried
/// for a moment. The file was there when the download ended: if it is gone, something took it away.
fn keep(file: &Path, most: Duration) -> Result<publisher::Checked, Fault> {
    let start = Instant::now();
    loop {
        match publisher::lock(file) {
            Err(e) if matches!(e.raw_os_error(), Some(5 | 32 | 33)) && start.elapsed() < most => std::thread::sleep(Duration::from_millis(100)),
            Err(e) if stopped(&e) || e.kind() == std::io::ErrorKind::NotFound => return Err(blocked(&e)),
            Err(e) => return Err(Fault::new(Problem::Disk, &e, tr("Couldn't keep the download safe. Try again."))),
            Ok(held) => return Ok(held),
        }
    }
}

/// Why a setup didn't start.
fn unstarted(e: std::io::Error) -> Fault {
    if stopped(&e) { blocked(&e) } else { Fault::new(Problem::SetupStart, &e, fill("Couldn't start the setup. {why}", &[("why", &e)])) }
}

/// Holds the file so nothing can swap it, and checks what is really on disk.
fn hold(r: &Ready) -> Result<publisher::Checked, Fault> {
    if !crate::setup::real_below(&crate::data_dir(), &r.file) {
        return Err(Fault::new(Problem::Disk, Detail::None, tr("Couldn't keep the download safe. Try again.")));
    }
    let held = keep(&r.file, Duration::from_secs(2))?;
    let data = read_setup(&held.file, r.release.size)?;
    releases::verify(r.app, &r.release, &data, r.sig.as_deref())?;
    releases::right_version(r.app, &r.release, &held.path)?;
    if r.turn.stopped() {
        return Err(releases::CANCELLED.into());
    }
    Ok(held)
}

fn read_setup(input: impl Read, expected: u64) -> Result<Vec<u8>, Fault> {
    // All at once: growing bit by bit, a setup of 120 MB takes twice that.
    let mut data = Vec::with_capacity(expected as usize + 1);
    input.take(expected + 1).read_to_end(&mut data).map_err(|e| Fault::new(Problem::Disk, &e, fill("Couldn't read the download. {why}", &[("why", &e)])))?;
    if data.len() as u64 != expected {
        return Err(Fault::new(Problem::Refused, Detail::None, tr("The download changed size, so nothing was run.")));
    }
    Ok(data)
}

/// GitHub may offer something else by now than it did when the page was drawn.
fn not_older(r: &Ready, before: Option<&installed::Found>) -> Result<(), Fault> {
    let candidate = &r.release.version;
    let unknown = before.is_some_and(|b| !b.version.as_deref().is_some_and(releases::stable));
    let self_update = r.app.id == catalog::HUB.id;
    if unknown || !releases::stable(candidate) || (self_update && !releases::newer(candidate, env!("CARGO_PKG_VERSION"))) {
        return Err(Fault::new(Problem::Refused, Detail::None, tr("Couldn't confirm a safe version to install, so nothing was run.")));
    }
    match before.and_then(|b| b.version.as_deref()) {
        Some(v) if releases::newer(v, &r.release.version) => {
            Err(Fault::new(Problem::Refused, Detail::None, tr("GitHub offers an older version than the one you have, so nothing was run.")))
        }
        _ => Ok(()),
    }
}

/// Checks a setup and puts it in the folder for the person, who starts it.
fn hand_over(h: &AppHandle, r: &Ready) -> Result<&'static str, Fault> {
    if r.turn.stopped() {
        return Ok("cancelled");
    }
    let hub = h.state::<Hub>();
    not_older(r, hub.find(r.app).as_ref())?;
    drop(hold(r)?);
    let mut yours = hub.queue.yours.lock().unwrap();
    let dir = match yours.take().filter(|d| d.is_dir()) {
        Some(d) => d,
        None => folder("yours")?,
    };
    let to = dir.join(&r.release.file);
    *yours = Some(dir);
    // Noted like any other download that couldn't be saved: only a few apps' setups are handed over.
    std::fs::rename(&r.file, to).map_err(|e| Fault::new(Problem::Disk, &e, fill("Couldn't put the setup in its folder. Is it still running? {why}", &[("why", &e)])))?;
    Ok("yours")
}

/// Whether a program is still running after a moment.
fn lasts(program: &mut std::process::Child, moment: Duration) -> bool {
    let start = Instant::now();
    while start.elapsed() < moment {
        if matches!(program.try_wait(), Ok(Some(_))) {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    true
}

/// Whether the setup of an app that is here opens its window and waits for a click.
fn by_click(r: &Ready, before: Option<&installed::Found>) -> bool {
    before.is_some_and(|b| r.app.update.is_empty() || (b.lost && r.app.repairs_by_click && !b.version.as_deref().is_some_and(|v| releases::newer(&r.release.version, v))))
}

/// Runs one setup and waits for it. Returns the phase it ended in.
fn run(h: &AppHandle, r: &Ready) -> Result<&'static str, Fault> {
    let hub = h.state::<Hub>();
    let before = hub.find(r.app);
    if r.turn.stopped() {
        return Ok("cancelled");
    }
    not_older(r, before.as_ref())?;
    if before.as_ref().is_some_and(|b| !r.app.closes_itself && !installed::running(&b.exe).is_empty()) {
        return Ok("open");
    }
    let held = hold(r)?;
    tell(h, r.app.id, "installing", 1.0, None);
    let mut setup = Command::new(&held.path);
    if before.is_some() {
        setup.args(r.app.update);
    }
    if r.app.id == catalog::HUB.id {
        // Our own setup waits for this copy to go, replaces it and opens the new one.
        let mut own = quietly(|| setup.spawn()).map_err(unstarted)?;
        if !lasts(&mut own, Duration::from_millis(400)) {
            return Err(Fault::new(Problem::SetupEnd, Detail::None, tr("Seikatsu's setup closed right away, so nothing was changed. Try again, or get it from Seikatsu's GitHub page.")));
        }
        h.exit(0);
        // Until it has closed, this job stays in the line, so nothing else starts.
        std::thread::sleep(Duration::from_secs(5));
        return Ok("done");
    }
    let mut program = quietly(|| setup.spawn()).map_err(unstarted)?;
    let repair = before.as_ref().is_some_and(|b| b.lost);
    let quiet = before.is_some() && !by_click(r, before.as_ref());
    let code = wait_for(&mut program, Duration::from_secs(300), || if quiet {
        tell(h, r.app.id, "installing", 1.0, Some(tr("This takes longer than usual. The setup may be waiting for something, or an antivirus is looking at it. It goes on by itself.").into()));
    }).map_err(unstarted)?;
    // Some setups finish in a second process, so give the new version a moment to appear.
    for _ in 0..if code.success() { 32 } else { 4 } {
        // For a repair the same version is right at once; what has to come back is the entry.
        match hub.find(r.app).filter(|f| !(repair && f.lost)).map(|f| f.version) {
            Some(Some(v)) if !releases::newer(&r.release.version, &v) => return Ok("done"),
            Some(None) if code.success() => return Ok("done"),
            _ => std::thread::sleep(Duration::from_millis(250)),
        }
    }
    let taken = std::fs::symlink_metadata(&held.path).is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound);
    let now = hub.find(r.app);
    if repair && quiet && !taken && code.success() && now.as_ref().is_some_and(|f| f.lost && f.version.as_deref().is_some_and(|v| !releases::newer(&r.release.version, v))) {
        return Err(Fault::new(Problem::SetupEnd, Detail::None, sentences(&[
            &fill("The setup ended, but Windows still has no entry for {app}.", &[("app", &r.app.name)]),
            tr("If that doesn't change in a moment, try again."),
        ])));
    }
    unchanged(r.app, quiet, code.code(), taken, now.map(|f| f.version.unwrap_or_default()))
}

/// Waits for a setup as long as it takes, and says so once when that is long. It is never ended: that could leave the
/// app half replaced.
fn wait_for(program: &mut std::process::Child, long: Duration, mut say: impl FnMut()) -> std::io::Result<std::process::ExitStatus> {
    let (start, mut said) = (Instant::now(), false);
    loop {
        if let Some(status) = program.try_wait()? {
            return Ok(status);
        }
        if !said && start.elapsed() >= long {
            said = true;
            say();
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// A setup ended, and the new version isn't there. `now`: the version that is, if the app is there at all.
fn unchanged(app: &App, quiet: bool, code: Option<i32>, taken: bool, now: Option<String>) -> Result<&'static str, Fault> {
    let (app_is, name) = (now.as_deref(), app.name);
    let is = match app_is {
        Some("") => fill("{app} is still there.", &[("app", &name)]),
        Some(v) => fill("{app} is still at version {version}.", &[("app", &name), ("version", &v)]),
        None => fill("{app} isn't installed now.", &[("app", &name)]),
    };
    if taken {
        // Checked and held until just now, and Seikatsu itself hasn't removed it yet.
        return Err(Fault::new(Problem::Blocked, Detail::None, sentences(&[
            tr("Your antivirus took this setup away while it ran, so Seikatsu didn't start any others."), &is,
            tr("Your antivirus can tell you what it found. Try again later, or ask on the app's GitHub page."),
        ])));
    }
    // A window the person closed is not an error. A quiet setup that changed nothing is.
    if !quiet {
        return Ok("skipped");
    }
    if code.is_some() && code == app.still_open {
        return Ok("open");
    }
    Err(Fault::new(Problem::SetupEnd, Detail::None, if code == Some(0) {
        let ended = match app_is {
            Some("") => fill("The setup ended, but {app} is still there.", &[("app", &name)]),
            Some(v) => fill("The setup ended, but {app} is still at version {version}.", &[("app", &name), ("version", &v)]),
            None => fill("The setup ended, but {app} isn't installed now.", &[("app", &name)]),
        };
        sentences(&[&ended, tr("If that doesn't change in a moment, try again.")])
    } else {
        sentences(&[tr("The setup couldn't finish."), &is, tr("Try again, or get it from the app's GitHub page.")])
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_two_setup_lock_uses_the_same_path_and_bytes() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
        let held = publisher::lock(&path).unwrap();
        assert_eq!(held.path, dunce::canonicalize(&path).unwrap());
        let expected = std::fs::read(&path).unwrap();
        assert_eq!(read_setup(&held.file, expected.len() as u64).unwrap(), expected);
        assert!(std::fs::OpenOptions::new().write(true).open(&held.path).is_err());
        assert!(publisher::lock(path.parent().unwrap()).is_err());
    }

    /// Made-up files only.
    #[test]
    fn a_setup_the_antivirus_took_is_told_from_any_other_failure() {
        let quick = Duration::from_millis(250);
        let dir = std::env::temp_dir().join(format!("seikatsu-taken-{}-{}", std::process::id(), crate::now()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("Kura-Setup-1.0.0.exe");
        // It was there when the download ended, and now it isn't.
        assert!(keep(&file, quick).err().unwrap().is(Problem::Blocked));
        // Another program writes to it: an ordinary failure, once the moment is over.
        std::fs::write(&file, b"sample").unwrap();
        let busy = std::fs::File::options().write(true).open(&file).unwrap();
        assert!(keep(&file, quick).err().unwrap().is(Problem::Disk));
        // It lets go within that moment.
        let let_go = std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(300)); drop(busy); });
        assert!(keep(&file, Duration::from_secs(20)).is_ok());
        let_go.join().unwrap();
        std::fs::remove_dir_all(dir).unwrap();
        for (code, taken) in [(5, true), (225, true), (226, true), (1260, true), (4551, true), (2, false), (32, false), (112, false), (193, false), (740, false)] {
            let e = unstarted(std::io::Error::from_raw_os_error(code));
            assert_eq!(e.is(Problem::Blocked), taken, "{code}");
            assert!(taken == e.text().contains("Nothing was changed"), "{code}");
        }
    }

    #[test]
    fn after_a_blocked_setup_nothing_else_is_started() {
        let q = Queue::default();
        *q.busy.lock().unwrap() = vec![("kura", Default::default()), ("doga", Default::default())];
        let left = || q.busy.lock().unwrap().len();
        q.after(&Fault::new(Problem::SetupEnd, Detail::None, "x"));
        q.after(&Fault::new(Problem::Cut, Detail::None, "x"));
        assert_eq!(left(), 2);
        assert_eq!(q.after(&unstarted(std::io::Error::from_raw_os_error(225))), ["kura", "doga"]);
        assert_eq!(left(), 0);
    }

    #[test]
    fn seikatsus_own_update_and_other_work_dont_meet() {
        let q = Queue::default();
        let app = |id: &str| catalog::find(id).unwrap();
        // Other work first: the own update gets in line, and has to wait until it is alone.
        assert_eq!(q.begin([app("kura"), app("kura")].into_iter()).0.len(), 1);
        let (own, away) = q.begin([app("seikatsu")].into_iter());
        assert!(own.len() == 1 && away.is_empty() && !q.alone("seikatsu"));
        // Nothing new comes in after it.
        let (more, away) = q.begin([app("doga"), app("kura"), app("seikatsu")].into_iter());
        assert!(more.is_empty());
        assert_eq!(away, ["doga"]);
        q.cancel(|i| i == "kura");
        assert!(q.alone("seikatsu"));
        // Once it is over, everything goes on as before.
        q.cancel(|i| i == "seikatsu");
        assert_eq!(q.begin([app("doga")].into_iter()).0.len(), 1);
    }

    #[test]
    fn a_setup_that_changed_nothing_is_told_as_it_was() {
        let (kura, hikyaku) = (catalog::find("kura").unwrap(), catalog::find("hikyaku").unwrap());
        let v = || Some("1.2.0".to_string());
        // Hikyaku is copying and stays open: that is no failure.
        assert_eq!(unchanged(hikyaku, true, Some(2), false, v()), Ok("open"));
        assert!(unchanged(kura, true, Some(2), false, v()).unwrap_err().text().contains("couldn't finish"));
        // It says that all went well, but the version is the old one.
        let e = unchanged(kura, true, Some(0), false, v()).unwrap_err();
        assert!(e.is(Problem::SetupEnd) && e.text().contains("Kura is still at version 1.2.0"), "{}", e.text());
        // A setup with a window that the person closed.
        assert_eq!(unchanged(kura, false, Some(0), false, None), Ok("skipped"));
        assert_eq!(unchanged(kura, false, Some(1), false, None), Ok("skipped"));
        // The file is gone although it was held.
        for (now, said) in [(v(), "still at version 1.2.0"), (None, "isn't installed now")] {
            let e = unchanged(kura, true, Some(1), true, now).unwrap_err();
            assert!(e.is(Problem::Blocked) && e.text().contains(said), "{}", e.text());
        }
    }

    #[test]
    fn a_setup_that_takes_long_is_said_once_and_never_ended() {
        let run = || Command::new("ping").args(["-n", "2", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        let mut said = 0;
        assert!(wait_for(&mut run(), Duration::ZERO, || said += 1).unwrap().success());
        assert_eq!(said, 1);
        assert!(wait_for(&mut run(), Duration::from_secs(600), || said += 1).unwrap().success());
        assert_eq!(said, 1);
    }

    #[test]
    fn a_setup_that_ends_right_away_is_noticed() {
        let run = |args: &[&str]| Command::new(args[0]).args(&args[1..]).stdout(std::process::Stdio::null()).spawn().unwrap();
        assert!(!lasts(&mut run(&["cmd", "/c", "exit 1"]), Duration::from_secs(20)));
        let mut stays = run(&["ping", "-n", "10", "127.0.0.1"]);
        assert!(lasts(&mut stays, Duration::from_millis(200)));
        stays.kill().unwrap();
        stays.wait().unwrap();
    }

    #[test]
    fn a_job_that_waits_is_cancelled_at_once() {
        let q = Queue::default();
        let (waits, works) = (Arc::new(Turn::default()), Arc::new(Turn::default()));
        assert!(works.take());
        *q.busy.lock().unwrap() = vec![("kura", waits.clone()), ("doga", works.clone())];
        assert_eq!(q.cancel(|i| i == "kura"), ["kura"]);
        // Over: its turn never comes, and the same app can be asked for again.
        assert!(!waits.take() && q.busy.lock().unwrap().len() == 1);
        // One at work stops by itself, and is still there until then.
        assert!(q.cancel(|i| i == "doga").is_empty());
        assert!(works.stopped() && q.busy.lock().unwrap().len() == 1);
        // It had just finished its download: it gets its turn, and stops there.
        works.wait();
        assert!(works.take() && works.stopped());
    }

    #[test]
    fn a_changed_download_is_bounded_and_refused() {
        let mut input = &b"sample"[..];
        assert!(read_setup(&mut input, 2).is_err());
        assert_eq!(input, b"ple");
        assert!(read_setup(input, 4).is_err());
        assert_eq!(read_setup(input, 3).unwrap(), b"ple");
        let big = vec![7u8; 3_000_000];
        assert!(read_setup(&big[..], 3_000_000).unwrap().capacity() < 3_100_000);
    }

    #[test]
    fn unrelated_downloads_survive_cleanup() {
        use std::fs;
        let base = std::env::temp_dir().join(format!("seikatsu-clean-{}-{}", std::process::id(), crate::now()));
        let dir = base.join("downloads").join(format!("kura-{}-{}", std::process::id(), crate::now()));
        fs::create_dir_all(&dir).unwrap();
        let setup = dir.join("Kura-Setup-1.0.0.exe");
        let personal = dir.join("draft.txt");
        fs::write(&setup, b"sample").unwrap();
        fs::write(&personal, b"keep").unwrap();
        clean_old(&base, &dir);
        assert!(personal.is_file() && !setup.exists());
        fs::remove_dir_all(base).unwrap();
    }

    /// Made-up folders in temp only. A link above Seikatsu's own folder is fine; one below it is refused.
    #[test]
    fn only_links_below_the_data_folder_stop_a_download() {
        use std::fs;
        use std::process::Command;
        let link = |at: &Path, to: &Path| assert!(Command::new("cmd").args(["/c", "mklink", "/J"]).arg(at).arg(to).output().unwrap().status.success());
        let root = std::env::temp_dir().join(format!("seikatsu-links-{}-{}", std::process::id(), crate::now()));
        let real_home = root.join("D-drive-home");
        fs::create_dir_all(&real_home).unwrap();
        // Like a user folder moved to another drive: the base is reached through a junction above it.
        let moved = root.join("home");
        link(&moved, &real_home);
        let base = moved.join("Seikatsu");
        let dir = folder_in(&base, "kura").unwrap();
        assert!(dir.is_dir() && real_home.join("Seikatsu/downloads").join(dir.file_name().unwrap()).is_dir());
        // A junction inside Seikatsu's own folder: refused, and nothing is made behind it.
        let other = root.join("elsewhere");
        fs::create_dir_all(&other).unwrap();
        let base2 = root.join("plain");
        fs::create_dir_all(&base2).unwrap();
        link(&base2.join("downloads"), &other);
        assert!(folder_in(&base2, "kura").is_err());
        assert_eq!(fs::read_dir(&other).unwrap().count(), 0);
        // The same check guards removing a file.
        let kept = other.join("Kura-Setup-1.0.0.exe");
        fs::write(&kept, b"sample").unwrap();
        clean_in(&base2, &base2.join("downloads").join("Kura-Setup-1.0.0.exe"));
        assert!(kept.is_file());
        // Junctions go first, so removing the rest never follows them.
        fs::remove_dir(&moved).unwrap();
        fs::remove_dir(base2.join("downloads")).unwrap();
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_missing_registration_does_not_allow_a_hub_downgrade() {
        let mut r = Ready { app: &catalog::HUB, release: Default::default(), sig: None, file: PathBuf::new(), turn: Default::default() };
        r.release.version = "0.4.2".into();
        assert!(not_older(&r, None).is_err());
        r.release.version = "999.0.0".into();
        assert!(not_older(&r, None).is_ok());
        r.app = catalog::find("zakki").unwrap();
        let mut before = installed::Found { version: None, exe: PathBuf::new(), uninstall: None, lost: false };
        assert!(not_older(&r, Some(&before)).is_err());
        before.version = Some("1000.0.0".into());
        assert!(not_older(&r, Some(&before)).is_err());
        before.version = Some("1.10.1".into());
        assert!(not_older(&r, Some(&before)).is_ok());
        // Updates are quiet. Only the repair of a few apps, at the version they have, waits for a click.
        r.app = catalog::find("kanade").unwrap();
        assert!(!by_click(&r, None) && !by_click(&r, Some(&before)));
        before.lost = true;
        assert!(!by_click(&r, Some(&before)));
        r.release.version = "1.10.1".into();
        assert!(by_click(&r, Some(&before)));
        r.app = catalog::find("tenki").unwrap();
        assert!(!by_click(&r, Some(&before)));
    }
}

pub fn start(h: AppHandle, ids: Vec<String>) {
    let (list, away) = h.state::<Hub>().queue.begin(ids.iter().filter_map(|id| catalog::find(id)).filter(|a| a.repo.is_some()));
    for id in away {
        tell(&h, id, "cancelled", 1.0, None);
    }
    // Seikatsu's own update waits for all others, so it can't stand in one line with them.
    let (own, others) = list.into_iter().partition::<Vec<_>, _>(|(a, _)| a.id == catalog::HUB.id);
    for list in [others, own] {
        if !list.is_empty() {
            work_through(h.clone(), list);
        }
    }
}

fn work_through(h: AppHandle, list: Vec<(&'static App, Arc<Turn>)>) {
    for (app, _) in &list {
        tell(&h, app.id, "queued", 0.0, None);
    }
    let work = Arc::new(Mutex::new(list.into_iter()));
    let (send, ready) = mpsc::channel::<Ready>();
    for _ in 0..3 {
        let (h, work, send) = (h.clone(), work.clone(), send.clone());
        std::thread::spawn(move || loop {
            let next = work.lock().unwrap().next();
            let Some((app, turn)) = next else { break };
            if !turn.take() {
                continue;
            }
            match fetch(&h, app, turn) {
                Ok(r) => {
                    // Told first: once it waits, it can be cancelled.
                    tell(&h, app.id, "ready", 1.0, None);
                    r.turn.wait();
                    let _ = send.send(r);
                }
                Err(e) => failed(&h, app.id, e),
            }
        });
    }
    drop(send);
    std::thread::spawn(move || {
        // An update that opens a window waits for a click, so those go last and hold up nobody.
        let (mut clicks, mut yours) = (Vec::new(), Vec::new());
        let quiet = ready.into_iter().filter_map(|r| {
            if r.app.by_hand {
                yours.push(r);
                return None;
            }
            let asks = by_click(&r, h.state::<Hub>().find(r.app).as_ref());
            if asks {
                clicks.push(r);
                None
            } else {
                Some(r)
            }
        });
        let one = |r: Ready| {
            let hub = h.state::<Hub>();
            // Seikatsu closes for its own update. It waits until nothing else is being fetched or installed.
            while r.app.id == catalog::HUB.id && !hub.queue.alone(r.app.id) && !r.turn.stopped() {
                std::thread::sleep(Duration::from_millis(200));
            }
            let result = {
                let _one = hub.queue.setup.lock().unwrap();
                r.turn.take().then(|| run(&h, &r))
            };
            clean(&r.file);
            let Some(result) = result else { return };
            match result {
                Ok(phase) => end(&h, r.app.id, phase, None),
                Err(e) => failed(&h, r.app.id, e),
            }
        };
        quiet.for_each(one);
        clicks.into_iter().for_each(one);
        // Last, so nobody starts one of these while another setup runs.
        let mut any = false;
        for r in yours {
            let result = r.turn.take().then(|| hand_over(&h, &r));
            clean(&r.file);
            let Some(result) = result else { continue };
            any |= result == Ok("yours");
            match result {
                Ok(phase) => end(&h, r.app.id, phase, None),
                Err(e) => failed(&h, r.app.id, e),
            }
        }
        if let Some(dir) = h.state::<Hub>().queue.handed().filter(|_| any) {
            crate::shell_open(dir.as_ref());
        }
    });
}
