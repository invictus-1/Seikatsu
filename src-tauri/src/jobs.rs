// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

//! Installing and updating: downloads run side by side, setups run one at a time.

use crate::catalog::{self, App, Signed};
use crate::problem_list::Problem;
use crate::problems::Detail;
use crate::trouble::{quietly, Fault};
use crate::{installed, releases, Hub};
use serde::Serialize;
use std::fs::OpenOptions;
use std::io::Read;
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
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

#[derive(Default)]
pub struct Queue {
    busy: Mutex<Vec<(&'static str, Arc<AtomicBool>)>>,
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
    pub fn cancel(&self, id: &str) {
        if let Some((_, stop)) = self.busy.lock().unwrap().iter().find(|(i, _)| *i == id) {
            stop.store(true, Ordering::Relaxed);
        }
    }
}

struct Ready {
    app: &'static App,
    release: releases::Release,
    sig: Option<Vec<u8>>,
    file: PathBuf,
    stop: Arc<AtomicBool>,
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
    if e.text() == releases::CANCELLED {
        end(h, id, "cancelled", None);
    } else {
        end(h, id, "failed", Some(e.told()));
    }
}

/// A new folder each time, so nothing already on disk can be run by mistake.
fn folder(id: &str) -> Result<PathBuf, Fault> {
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let dir = crate::data_dir().join("downloads").join(format!("{id}-{}-{stamp}", std::process::id()));
    let parent = dir.parent().unwrap();
    std::fs::create_dir_all(parent).map_err(|e| Fault::new(Problem::Disk, &e, format!("Couldn't create the downloads folder. {e}")))?;
    if !crate::setup::no_links(&dir) {
        return Err(Fault::new(Problem::Disk, Detail::None, "The downloads folder goes through a link."));
    }
    std::fs::create_dir(&dir).map_err(|e| Fault::new(Problem::Disk, &e, format!("Couldn't make a folder for the download. {e}")))?;
    Ok(dir)
}

fn clean(file: &Path) {
    if let Some(dir) = file.parent().filter(|_| crate::setup::no_links(file)) {
        let _ = std::fs::remove_file(file);
        let _ = std::fs::remove_dir(dir);
    }
}

/// A crash may leave an unfinished setup. Never recursively empty a folder just because it is old.
pub fn clean_old(dir: &Path) {
    let Some(name) = dir.file_name().and_then(|s| s.to_str()) else { return };
    let mut parts = name.split('-');
    let Some(id) = parts.next() else { return };
    if (id != "yours" && catalog::find(id).is_none()) || parts.clone().count() != 2
        || !parts.all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
        || !crate::setup::no_links(&dir.join("entry")) {
        return;
    }
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let file = entry.file_name();
        let Some(name) = file.to_str() else { continue };
        let ours = |a: &App| (a.id == id || (id == "yours" && a.by_hand)) && name.starts_with(a.asset);
        if name.ends_with(".exe") && catalog::APPS.iter().chain([&catalog::HUB]).any(ours) {
            clean(&entry.path());
        }
    }
    let _ = std::fs::remove_dir(dir);
}

fn fetch(h: &AppHandle, app: &'static App, stop: Arc<AtomicBool>) -> Result<Ready, Fault> {
    tell(h, app.id, "downloading", 0.0, None);
    let release = releases::latest(app)?;
    h.state::<Hub>().remember(app.id, &release);
    let file = folder(app.id)?.join(&release.file);
    let mut last = Instant::now();
    let got = releases::download(&release, &file, |pct| {
        if last.elapsed() > Duration::from_millis(60) {
            last = Instant::now();
            tell(h, app.id, "downloading", pct, None);
        }
        !stop.load(Ordering::Relaxed)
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
        Ok(sig) => Ok(Ready { app, release, sig, file, stop }),
        Err(e) => {
            clean(&file);
            Err(e)
        }
    }
}

/// Holds the file so nothing can swap it, and checks what is really on disk.
fn hold(r: &Ready) -> Result<std::fs::File, Fault> {
    const FILE_SHARE_READ: u32 = 1;
    let mut held = OpenOptions::new().read(true).share_mode(FILE_SHARE_READ).open(&r.file).map_err(|e| Fault::new(Problem::Disk, &e, format!("Couldn't open the download. {e}")))?;
    let data = read_setup(&mut held, r.release.size)?;
    releases::verify(r.app, &r.release, &data, r.sig.as_deref())?;
    releases::right_version(r.app, &r.release, &r.file)?;
    if r.stop.load(Ordering::Relaxed) {
        return Err(releases::CANCELLED.into());
    }
    Ok(held)
}

fn read_setup(input: impl Read, expected: u64) -> Result<Vec<u8>, Fault> {
    let mut data = Vec::new();
    input.take(expected + 1).read_to_end(&mut data).map_err(|e| Fault::new(Problem::Disk, &e, format!("Couldn't read the download. {e}")))?;
    if data.len() as u64 != expected {
        return Err(Fault::new(Problem::Refused, Detail::None, "The download changed size, so nothing was run."));
    }
    Ok(data)
}

/// GitHub may offer something else by now than it did when the page was drawn.
fn not_older(r: &Ready, before: Option<&installed::Found>) -> Result<(), Fault> {
    let candidate = &r.release.version;
    let unknown = before.is_some_and(|b| !b.version.as_deref().is_some_and(releases::stable));
    let self_update = r.app.id == catalog::HUB.id;
    if unknown || !releases::stable(candidate) || (self_update && !releases::newer(candidate, env!("CARGO_PKG_VERSION"))) {
        return Err(Fault::new(Problem::Refused, Detail::None, "Couldn't confirm a safe version to install, so nothing was run."));
    }
    match before.and_then(|b| b.version.as_deref()) {
        Some(v) if releases::newer(v, &r.release.version) => {
            Err(Fault::new(Problem::Refused, Detail::None, "GitHub offers an older version than the one you have, so nothing was run."))
        }
        _ => Ok(()),
    }
}

/// Checks a setup and puts it in the folder for the person, who starts it.
fn hand_over(h: &AppHandle, r: &Ready) -> Result<&'static str, Fault> {
    if r.stop.load(Ordering::Relaxed) {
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
    std::fs::rename(&r.file, to).map_err(|e| Fault::new(Problem::Disk, &e, format!("Couldn't put the setup in its folder. Is it still running? {e}")))?;
    Ok("yours")
}

/// Runs one setup and waits for it. Returns the phase it ended in.
fn run(h: &AppHandle, r: &Ready) -> Result<&'static str, Fault> {
    let hub = h.state::<Hub>();
    let before = hub.find(r.app);
    if r.stop.load(Ordering::Relaxed) {
        return Ok("cancelled");
    }
    not_older(r, before.as_ref())?;
    if before.as_ref().is_some_and(|b| !r.app.closes_itself && !installed::running(&b.exe).is_empty()) {
        return Ok("open");
    }
    let _held = hold(r)?;
    tell(h, r.app.id, "installing", 1.0, None);
    let mut setup = Command::new(&r.file);
    if before.is_some() {
        setup.args(r.app.update);
    }
    let unstarted = |e: std::io::Error| Fault::new(Problem::SetupStart, &e, format!("Couldn't start the setup. {e}"));
    if r.app.id == catalog::HUB.id {
        // Our own setup waits for this copy to go, replaces it and opens the new one.
        quietly(|| setup.spawn()).map_err(unstarted)?;
        std::thread::sleep(Duration::from_millis(400));
        h.exit(0);
        return Ok("done");
    }
    let code = quietly(|| setup.spawn()).and_then(|mut s| s.wait()).map_err(unstarted)?;
    // Some setups finish in a second process, so give the new version a moment to appear.
    for _ in 0..if code.success() { 32 } else { 4 } {
        match hub.find(r.app).map(|f| f.version) {
            Some(Some(v)) if !releases::newer(&r.release.version, &v) => return Ok("done"),
            Some(None) if code.success() => return Ok("done"),
            _ => std::thread::sleep(Duration::from_millis(250)),
        }
    }
    // A window the person closed is not an error. A quiet setup that failed is.
    if before.is_some() && !r.app.update.is_empty() && !code.success() {
        return Err(Fault::new(Problem::SetupEnd, Detail::None, "The setup couldn't finish. Try again, or get it from the app's GitHub page."));
    }
    Ok("skipped")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_changed_download_is_bounded_and_refused() {
        let mut input = &b"sample"[..];
        assert!(read_setup(&mut input, 2).is_err());
        assert_eq!(input, b"ple");
        assert!(read_setup(input, 4).is_err());
        assert_eq!(read_setup(input, 3).unwrap(), b"ple");
    }

    #[test]
    fn unrelated_downloads_survive_cleanup() {
        use std::fs;
        let dir = std::env::temp_dir().join(format!("kura-{}-{}", std::process::id(), crate::now()));
        fs::create_dir(&dir).unwrap();
        let setup = dir.join("Kura-Setup-1.0.0.exe");
        let personal = dir.join("draft.txt");
        fs::write(&setup, b"sample").unwrap();
        fs::write(&personal, b"keep").unwrap();
        clean_old(&dir);
        assert!(personal.is_file() && !setup.exists());
        fs::remove_file(personal).unwrap();
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn a_missing_registration_does_not_allow_a_hub_downgrade() {
        let mut r = Ready { app: &catalog::HUB, release: Default::default(), sig: None, file: PathBuf::new(), stop: Default::default() };
        r.release.version = "0.4.2".into();
        assert!(not_older(&r, None).is_err());
        r.release.version = "999.0.0".into();
        assert!(not_older(&r, None).is_ok());
        r.app = catalog::find("zakki").unwrap();
        let mut before = installed::Found { version: None, exe: PathBuf::new(), uninstall: None };
        assert!(not_older(&r, Some(&before)).is_err());
        before.version = Some("1000.0.0".into());
        assert!(not_older(&r, Some(&before)).is_err());
        before.version = Some("1.10.1".into());
        assert!(not_older(&r, Some(&before)).is_ok());
    }
}

pub fn start(h: AppHandle, ids: Vec<String>) {
    let mut list = Vec::new();
    {
        let hub = h.state::<Hub>();
        let mut busy = hub.queue.busy.lock().unwrap();
        for app in ids.iter().filter_map(|id| catalog::find(id)).filter(|a| a.repo.is_some()) {
            if !busy.iter().any(|(i, _)| *i == app.id) {
                let stop = Arc::new(AtomicBool::new(false));
                busy.push((app.id, stop.clone()));
                list.push((app, stop));
            }
        }
    }
    for (app, _) in &list {
        tell(&h, app.id, "queued", 0.0, None);
    }
    let work = Arc::new(Mutex::new(list.into_iter()));
    let (send, ready) = mpsc::channel::<Ready>();
    for _ in 0..3 {
        let (h, work, send) = (h.clone(), work.clone(), send.clone());
        std::thread::spawn(move || loop {
            let next = work.lock().unwrap().next();
            let Some((app, stop)) = next else { break };
            if stop.load(Ordering::Relaxed) {
                end(&h, app.id, "cancelled", None);
                continue;
            }
            match fetch(&h, app, stop) {
                Ok(r) => {
                    tell(&h, app.id, "ready", 1.0, None);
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
            let asks = r.app.update.is_empty() && h.state::<Hub>().find(r.app).is_some();
            if asks {
                clicks.push(r);
                None
            } else {
                Some(r)
            }
        });
        let one = |r: Ready| {
            let hub = h.state::<Hub>();
            let result = {
                let _one = hub.queue.setup.lock().unwrap();
                run(&h, &r)
            };
            clean(&r.file);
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
            let result = hand_over(&h, &r);
            clean(&r.file);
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
