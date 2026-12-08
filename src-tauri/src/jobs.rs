// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

//! Installing and updating: downloads run side by side, setups run one at a time.

use crate::catalog::{self, App, Signed};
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
    /// queued, downloading, checking, ready, installing, done, skipped, open, failed, cancelled
    pub phase: &'static str,
    pub pct: f64,
    pub error: Option<String>,
}

#[derive(Default)]
pub struct Queue {
    busy: Mutex<Vec<(&'static str, Arc<AtomicBool>)>>,
    /// Held while a setup runs, so two batches never run setups together.
    setup: Mutex<()>,
}

impl Queue {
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

/// A new folder each time, so nothing already on disk can be run by mistake.
fn folder(id: &str) -> Result<PathBuf, String> {
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let dir = crate::data_dir().join("downloads").join(format!("{id}-{}-{stamp}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| format!("Couldn't make a folder for the download. {e}"))?;
    Ok(dir)
}

fn clean(file: &Path) {
    if let Some(dir) = file.parent() {
        let _ = std::fs::remove_dir_all(dir);
    }
}

fn fetch(h: &AppHandle, app: &'static App, stop: Arc<AtomicBool>) -> Result<Ready, String> {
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

/// Runs one setup and waits for it. Returns the phase it ended in.
fn run(h: &AppHandle, r: &Ready) -> Result<&'static str, String> {
    let hub = h.state::<Hub>();
    let before = hub.find(r.app);
    if r.stop.load(Ordering::Relaxed) {
        return Ok("cancelled");
    }
    if let Some(b) = &before {
        // GitHub may offer something else by now than it did when the page was drawn.
        if b.version.as_deref().is_some_and(|v| releases::newer(v, &r.release.version)) {
            return Err("GitHub offers an older version than the one you have, so nothing was run.".into());
        }
        if !r.app.closes_itself && !installed::running(&b.exe).is_empty() {
            return Ok("open");
        }
    }
    // Hold the file so nothing can swap it, then check what is really on disk before it runs.
    const FILE_SHARE_READ: u32 = 1;
    let mut held = OpenOptions::new().read(true).share_mode(FILE_SHARE_READ).open(&r.file).map_err(|e| format!("Couldn't open the download. {e}"))?;
    let mut data = Vec::with_capacity(r.release.size as usize);
    held.read_to_end(&mut data).map_err(|e| format!("Couldn't read the download. {e}"))?;
    releases::verify(r.app, &r.release, &data, r.sig.as_deref())?;
    drop(data);
    releases::right_version(r.app, &r.release, &r.file)?;
    tell(h, r.app.id, "installing", 1.0, None);
    let mut setup = Command::new(&r.file);
    if before.is_some() {
        setup.args(r.app.update);
    }
    if r.app.id == catalog::HUB.id {
        // Our own setup waits for this copy to go, replaces it and opens the new one.
        setup.spawn().map_err(|e| format!("Couldn't start the setup. {e}"))?;
        std::thread::sleep(Duration::from_millis(400));
        h.exit(0);
        return Ok("done");
    }
    let code = setup.status().map_err(|e| format!("Couldn't start the setup. {e}"))?;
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
        return Err("The setup couldn't finish. Try again, or get it from the app's GitHub page.".into());
    }
    Ok("skipped")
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
                Err(e) if e == releases::CANCELLED => end(&h, app.id, "cancelled", None),
                Err(e) => end(&h, app.id, "failed", Some(e)),
            }
        });
    }
    drop(send);
    std::thread::spawn(move || {
        // An update that opens a window waits for a click, so those go last and hold up nobody.
        let mut clicks = Vec::new();
        let quiet = ready.into_iter().filter_map(|r| {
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
                Err(e) => end(&h, r.app.id, "failed", Some(e)),
            }
        };
        quiet.for_each(one);
        clicks.into_iter().for_each(one);
    });
}
