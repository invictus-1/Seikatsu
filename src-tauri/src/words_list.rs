// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

//! Finds every text that goes through `words`, in Rust and in the pages, and holds the translations against them.
//! After a text was added or changed, the test here names what is missing in which language.

use crate::words::Lang;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::path::Path;

/// Where a key is used, and whether it's a counted one.
#[derive(Default)]
struct Use {
    counted: bool,
    at: String,
}

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap()
}

fn read(path: &str) -> String {
    std::fs::read_to_string(root().join(path)).unwrap().replace("\r\n", "\n")
}

/// A quoted text at the start of `s`, and where it ends.
fn quoted(s: &str) -> Option<(String, usize)> {
    let quote = s.chars().next().filter(|c| "\"'`".contains(*c))?;
    let mut out = String::new();
    let mut signs = s.char_indices().skip(1).peekable();
    while let Some((at, c)) = signs.next() {
        match c {
            _ if c == quote => return Some((out, at + 1)),
            '\\' => match signs.next()?.1 {
                'n' => out.push('\n'),
                // Rust: the line goes on after the spaces of the next one.
                '\n' => while signs.next_if(|(_, c)| c.is_whitespace()).is_some() {},
                other => out.push(other),
            },
            _ => out.push(c),
        }
    }
    None
}

/// The texts in calls of these names: `name("text"`. A call with anything else is given back as well, as it stands:
/// what it's given has to be marked where it comes from.
fn calls(code: &str, names: &[(&str, bool)], mut found: impl FnMut(Result<String, &str>, bool)) {
    for (name, counted) in names {
        let call = format!("{name}(");
        for (at, _) in code.match_indices(&call) {
            let before = code[..at].chars().next_back();
            let line = &code[code[..at].rfind('\n').map_or(0, |n| n + 1)..at];
            // Another function that only ends like it, or one of its own name on something else.
            if before.is_some_and(|c| c.is_alphanumeric() || "_.$".contains(c)) || line.trim_start().starts_with("//") || ["fn", "function"].iter().any(|f| line.trim_end().ends_with(f)) {
                continue;
            }
            let rest = code[at + call.len()..].trim_start();
            match quoted(rest).filter(|(t, _)| !(rest.starts_with('`') && t.contains("${"))) {
                Some((text, _)) => found(Ok(text), *counted),
                None => found(Err(rest.split([')', '\n']).next().unwrap()), *counted),
            }
        }
    }
}

/// Every quoted text between two marks, for lists whose form others read too.
fn listed(code: &str, from: &str, to: &str) -> Vec<String> {
    let start = code.find(from).unwrap_or_else(|| panic!("{from}")) + from.len();
    let part = &code[start..start + code[start..].find(to).unwrap()];
    let (mut all, mut at) = (Vec::new(), 0);
    while let Some(next) = part[at..].find(['"', '\'']) {
        let (text, len) = quoted(&part[at + next..]).unwrap();
        all.push(text);
        at += next + len;
    }
    all
}

/// Everything that is said, and the calls that aren't given a text.
fn used() -> (BTreeMap<String, Use>, Vec<String>) {
    let (mut all, mut others) = (BTreeMap::<String, Use>::new(), Vec::new());
    let mut put = |text: String, counted: bool, at: &str| {
        let u = all.entry(text).or_default();
        u.counted |= counted;
        u.at = at.to_string();
    };
    for dir in ["src-tauri/src", "ui"] {
        for e in std::fs::read_dir(root().join(dir)).unwrap().flatten() {
            let path = format!("{dir}/{}", e.file_name().to_string_lossy());
            let rust = path.ends_with(".rs");
            if path.ends_with(".html") {
                let page = read(&path);
                for part in page.split("data-t=\"").skip(1).chain(page.split("data-label=\"").skip(1)).chain(page.split("data-title=\"").skip(1)).chain(page.split("data-hint=\"").skip(1)) {
                    put(part.split('"').next().unwrap().to_string(), false, &path);
                }
            } else if (rust || path.ends_with(".js")) && !["/words.rs", "/words_list.rs"].iter().any(|f| path.ends_with(f)) {
                let whole = read(&path);
                // The tests of a file stand in a part of their own, with made-up texts. In jobs.rs more follows them.
                let code = match whole.split_once("#[cfg(test)]\nmod tests {") {
                    Some((before, rest)) => format!("{before}{}", rest.split_once("\n}\n").map_or("", |r| r.1)),
                    None => whole,
                };
                let names: &[_] = if rust { &[("tr", false), ("fill", false)] } else { &[("tr", false), ("count", true)] };
                calls(&code, names, |text, counted| match text {
                    Ok(text) => put(text, counted, &path),
                    Err(other) => others.push(format!("{path}: {other}")),
                });
            }
        }
    }
    for text in listed(&read("src-tauri/src/problem_list.rs"), "problems! {", "\n}") {
        put(text, false, "problem_list.rs");
    }
    for text in listed(&read("ui/themes.js"), "export const MEANS = {", "};") {
        put(text, false, "themes.js");
    }
    // Every other one is its id, its name in English and its kanji.
    for text in listed(&read("ui/themes.js"), "export const THEMES = [", "].map(").into_iter().skip(1).step_by(3) {
        put(text, false, "themes.js");
    }
    for app in crate::catalog::APPS {
        for text in [app.english, app.about, app.note] {
            if !text.is_empty() {
                put(text.to_string(), false, "catalog.rs");
            }
        }
    }
    (all, others)
}

fn table(l: Lang) -> Map<String, Value> {
    serde_json::from_str(&read(&format!("src-tauri/lang/{}.json", l.tag()))).unwrap_or_else(|e| panic!("lang/{}.json: {e}", l.tag()))
}

/// `{n}` and the like, in order.
fn places(text: &str) -> Vec<&str> {
    let mut all: Vec<_> = text.split('{').skip(1).filter_map(|p| p.split_once('}')).map(|p| p.0).collect();
    all.sort_unstable();
    all
}

/// How many forms a counted thing has. Which one belongs to a number is in ui/words.js.
fn forms(l: Lang) -> usize {
    match l {
        Lang::Ru => 3,
        Lang::Zh | Lang::Ja | Lang::Ko => 1,
        _ => 2,
    }
}

/// What is wrong in one language's file.
fn faults(l: Lang, table: &Map<String, Value>, used: &BTreeMap<String, Use>) -> Vec<String> {
    let mut wrong = Vec::new();
    for (key, value) in table {
        let mut say = |what: &str| wrong.push(format!("{}: {key:?} {what}", l.tag()));
        let Some(u) = used.get(key) else {
            say("isn't used anywhere");
            continue;
        };
        let texts: Vec<&str> = match value {
            Value::String(s) if !u.counted => vec![s],
            Value::Array(a) if u.counted && a.len() == forms(l) => a.iter().filter_map(Value::as_str).collect(),
            _ => {
                say(&if u.counted { format!("needs {} forms", forms(l)) } else { "needs one text".into() });
                continue;
            }
        };
        for text in texts {
            // "One app" may leave out the number.
            let of = |s: &str| places(s).into_iter().filter(|p| !u.counted || *p != "n").map(String::from).collect::<Vec<_>>();
            if text.trim().is_empty() {
                say("is empty");
            }
            if of(key) != of(text) {
                say(&format!("has other places in {text:?}"));
            }
            if text.contains("||") {
                say("still has the hint");
            }
        }
    }
    wrong
}

#[test]
fn every_text_has_its_translations() {
    let (used, _) = used();
    assert!(used.len() > 200, "only {} texts found", used.len());
    let mut wrong = Vec::new();
    for l in Lang::ALL {
        let table = table(l);
        wrong.extend(faults(l, &table, &used));
        // English only has the forms of what is counted.
        wrong.extend(used.iter().filter(|(k, u)| (u.counted || l != Lang::En) && !table.contains_key(*k)).map(|(k, u)| format!("{}: {k:?} is missing ({})", l.tag(), u.at)));
        // In the order of the file, which a table forgets.
        let file = read(&format!("src-tauri/lang/{}.json", l.tag()));
        let keys: Vec<_> = file.lines().filter_map(|line| quoted(line.strip_prefix("  ")?)).map(|k| k.0).collect();
        if !keys.is_sorted_by(|a, b| a < b) {
            wrong.push(format!("{}: not sorted by key, or one is there twice", l.tag()));
        }
    }
    assert!(wrong.is_empty(), "{} faults in {} texts\n{}", wrong.len(), used.len(), wrong.join("\n"));
}

/// A text that is put together before it is translated would never be found, so each such call is looked at once.
#[test]
fn only_marked_texts_are_translated() {
    let known = ["app.english", "app.about", "app.note", "p.place", "p.what", "p.fix", "t.name", "MEANS[a.id]", "e.dataset[from]"];
    let (_, others) = used();
    let unknown: Vec<_> = others.iter().filter(|o| !known.iter().any(|k| o.ends_with(&format!(": {k}")))).collect();
    assert!(unknown.is_empty(), "{unknown:?}");
}

#[test]
fn faults_are_seen() {
    let used: BTreeMap<String, Use> = [("Save {file}", false), ("{n} pages", true), ("Open", false)].map(|(k, counted)| (k.to_string(), Use { counted, at: String::new() })).into();
    let count = |l, v: Value| faults(l, v.as_object().unwrap(), &used).len();
    assert_eq!(count(Lang::De, json!({ "Open": "Öffnen", "Save {file}": "{file} speichern", "{n} pages": ["Eine Seite", "{n} Seiten"] })), 0);
    assert_eq!(count(Lang::De, json!({ "Open": "", "Save {file}": "{name} speichern", "{n} pages": ["{n} Seiten"], "Gone": "Weg" })), 4);
    assert_eq!(count(Lang::Ru, json!({ "{n} pages": ["{n} a", "{n} b", "{n} c"] })) + count(Lang::Ja, json!({ "{n} pages": ["{n} a"] })), 0);
}

#[test]
fn calls_are_found() {
    let mut got = Vec::new();
    calls("tr(\"One\") x.tr(\"No\") str(\"No\") fill(\n  \"Two \\\"{a}\\\" \\\n   goes on\", x) tr(name)\n// tr(\"No\")\nfn tr(\"No\")", &[("tr", false), ("fill", false)], |t, _| got.push(t.map_err(str::to_string)));
    assert_eq!(got, [Ok("One".to_string()), Err("name".into()), Ok("Two \"{a}\" goes on".into())]);
    got.clear();
    calls("${tr('It\\'s')} tr(`a ${b}`) tr(`c`)", &[("tr", false)], |t, _| got.push(t.map_err(str::to_string)));
    assert_eq!(got, [Ok("It's".to_string()), Err("`a ${b}`".into()), Ok("c".into())]);
}
