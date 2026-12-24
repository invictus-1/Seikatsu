// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

//! Searching Zakki's notes. Zakki does the looking; the answers are shown and never saved.
//! The file isn't named after that: the problem log gives the file something crashed in.

use crate::trouble::{no_app, quietly};
use crate::words::{fill, tr};
use crate::{catalog, installed, releases, Hub};
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;
use tauri::State;

const PATIENCE: Duration = Duration::from_secs(8);

#[derive(Serialize, Deserialize)]
pub struct Note {
    title: String,
    text: String,
    path: String,
    line: u32,
    locked: bool,
}

/// An older Zakki doesn't know the question and would open its window instead.
pub fn can(app: &catalog::App, version: Option<&str>) -> bool {
    app.id == "zakki" && version.is_some_and(|v| !releases::newer("1.6.0", v))
}

fn zakki(hub: &Hub) -> Result<PathBuf, String> {
    let app = catalog::find("zakki").ok_or_else(|| tr("Unknown app."))?;
    let found: Option<installed::Found> = hub.find(app);
    found.filter(|f| can(app, f.version.as_deref())).map(|f| f.exe).ok_or_else(|| fill("Searching notes needs {app} {version} or newer.", &[("app", &"Zakki"), ("version", &"1.6.0")]))
}

fn tidy(words: &str) -> String {
    words.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(200).collect()
}

fn ask(exe: &Path, words: &str) -> Result<Vec<Note>, String> {
    let fail = || tr("Zakki couldn't search your notes.").to_string();
    let mut zakki = Command::new(exe);
    zakki
        .args(["--find-notes", words])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut zakki = quietly(|| zakki.spawn()).map_err(|_| fail())?;
    let out = zakki.stdout.take().ok_or_else(fail)?;
    let (send, got) = mpsc::channel();
    std::thread::spawn(move || {
        let mut all = Vec::new();
        let read = out.take(4 << 20).read_to_end(&mut all);
        let _ = send.send(read.map(|_| all));
    });
    let answer = got.recv_timeout(PATIENCE);
    let _ = zakki.kill();
    let _ = zakki.wait();
    serde_json::from_slice(&answer.map_err(|_| fail())?.map_err(|_| fail())?).map_err(|_| fail())
}

#[tauri::command(async)]
pub fn find_notes(hub: State<Hub>, words: String) -> Result<Vec<Note>, String> {
    let words = tidy(&words);
    if words.is_empty() {
        return Ok(Vec::new());
    }
    ask(&zakki(&hub)?, &words).inspect_err(|_| no_app())
}

/// Opens one note, or with `words` Zakki's own search.
#[tauri::command(async)]
pub fn open_note(hub: State<Hub>, path: Option<String>, line: u32, locked: bool, words: String) -> Result<(), String> {
    let mut run = Command::new(zakki(&hub)?);
    match path.as_deref().map(Path::new) {
        // A whole path can never be read as one of Zakki's orders.
        Some(p) if installed::drive_path(p) && p.is_file() => {
            run.arg(p);
            if !locked {
                run.arg(format!("-n{line}"));
            }
        }
        Some(_) => return Err(tr("That note isn't there any more.").into()),
        None => {
            run.args(["--search", &tidy(&words)]);
        }
    }
    quietly(|| run.spawn()).map(|_| ()).map_err(|e| {
        no_app();
        fill("Couldn't open {app}. {why}", &[("app", &"Zakki"), ("why", &e)])
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_zakki_that_knows_how() {
        let z = catalog::find("zakki").unwrap();
        assert!(can(z, Some("1.6.0")) && can(z, Some("1.10.0")));
        assert!(!can(z, Some("1.5.9")) && !can(z, None) && !can(catalog::find("doga").unwrap(), Some("9.0.0")));
        assert_eq!(tidy("  green \n tea "), "green tea");
    }

    /// Asks a real Zakki, in SEIKATSU_ZAKKI, about the made-up notes in ZAKKI_NOTES.
    #[test]
    #[ignore]
    fn real_zakki() {
        let exe = PathBuf::from(std::env::var_os("SEIKATSU_ZAKKI").unwrap());
        assert!(std::env::var_os("ZAKKI_NOTES").is_some() && std::env::var_os("ZAKKI_HOME").is_some(), "made-up notes only");
        for words in ["green tea", "\"tea\" & calc", "--uninstall", "nothing like this"] {
            let found = ask(&exe, words).unwrap();
            println!("{words:?}: {:?}", found.iter().map(|n| (&n.title, &n.text, n.line, n.locked)).collect::<Vec<_>>());
            assert_eq!(found.len(), (words == "green tea") as usize);
        }
    }
}
