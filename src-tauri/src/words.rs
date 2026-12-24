// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

//! What Seikatsu says, in the language of whoever reads it. The English text is the key; a missing translation stays
//! English. `lang/*.json` hold the rest, `words_list.rs` finds every key and checks them. The page has its own half
//! in ui/words.js, with the same files.
//!
//! In a key, `{name}` is a place to fill, and what follows `||` is a hint for translators that nobody sees.

use std::collections::HashMap;
use std::fmt::Display;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lang {
    #[default]
    En,
    De,
    Es,
    Ru,
    Zh,
    Ja,
    Ko,
}

impl Lang {
    pub const ALL: [Lang; 7] = [Lang::En, Lang::De, Lang::Es, Lang::Ru, Lang::Zh, Lang::Ja, Lang::Ko];

    pub fn tag(self) -> &'static str {
        ["en", "de", "es", "ru", "zh", "ja", "ko"][self as usize]
    }

    /// `de`, `de-AT` or `zh_Hans_CN`. None if Seikatsu doesn't speak it.
    pub fn from_tag(tag: &str) -> Option<Lang> {
        let first = tag.split(['-', '_', '.']).next().unwrap_or("");
        Lang::ALL.into_iter().find(|l| l.tag().eq_ignore_ascii_case(first))
    }

    /// The language Windows itself is shown in.
    pub fn from_windows() -> Lang {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetUserDefaultUILanguage() -> u16;
        }
        Lang::from_id(unsafe { GetUserDefaultUILanguage() })
    }

    fn from_id(id: u16) -> Lang {
        // The lower ten bits are the language, the others where it's spoken.
        match id & 0x3ff {
            0x07 => Lang::De,
            0x0a => Lang::Es,
            0x19 => Lang::Ru,
            0x04 => Lang::Zh,
            0x11 => Lang::Ja,
            0x12 => Lang::Ko,
            _ => Lang::En,
        }
    }

    /// The file with its texts, and of English the one with its two forms for counting.
    pub fn file(self) -> &'static str {
        match self {
            Lang::En => include_str!("../lang/en.json"),
            Lang::De => include_str!("../lang/de.json"),
            Lang::Es => include_str!("../lang/es.json"),
            Lang::Ru => include_str!("../lang/ru.json"),
            Lang::Zh => include_str!("../lang/zh.json"),
            Lang::Ja => include_str!("../lang/ja.json"),
            Lang::Ko => include_str!("../lang/ko.json"),
        }
    }
}

#[cfg(not(test))]
mod now {
    use super::Lang;
    use std::sync::atomic::{AtomicU8, Ordering::Relaxed};

    static NOW: AtomicU8 = AtomicU8::new(0);

    pub fn set(l: Lang) {
        NOW.store(l as u8, Relaxed);
    }

    pub fn lang() -> Lang {
        Lang::ALL[NOW.load(Relaxed) as usize]
    }
}

/// Tests run side by side, so each has its own, and begins in English whatever this PC speaks.
#[cfg(test)]
mod now {
    use super::Lang;
    use std::cell::Cell;

    thread_local!(static NOW: Cell<Lang> = const { Cell::new(Lang::En) });

    pub fn set(l: Lang) {
        NOW.set(l);
    }

    pub fn lang() -> Lang {
        NOW.get()
    }
}

pub use now::{lang, set};

/// The language that was chosen in Preferences, or else the one of Windows.
pub fn speak(chosen: Option<Lang>) {
    set(chosen.unwrap_or_else(Lang::from_windows));
}

/// Each read once, when its language is first used, and then kept. The counted ones are only the page's.
fn table(l: Lang) -> &'static HashMap<String, String> {
    static TABLES: [OnceLock<HashMap<String, String>>; Lang::ALL.len()] = [const { OnceLock::new() }; Lang::ALL.len()];
    TABLES[l as usize].get_or_init(|| {
        let all: HashMap<String, serde_json::Value> = serde_json::from_str(l.file()).unwrap_or_default();
        all.into_iter().filter_map(|(k, v)| Some((k, v.as_str()?.to_string()))).collect()
    })
}

pub fn tr(key: &'static str) -> &'static str {
    match table(lang()).get(key) {
        Some(text) => text,
        None => key.split_once("||").map_or(key, |(text, _)| text),
    }
}

/// `fill("Couldn't open {app}. {why}", &[("app", &name), ("why", &e)])`
pub fn fill(key: &'static str, with: &[(&str, &dyn Display)]) -> String {
    put(tr(key), with)
}

/// Fills the places of a text. What is put in is never looked at again, a folder may be called `{n}`.
fn put(text: &str, with: &[(&str, &dyn Display)]) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(text.len() + 32);
    let mut rest = text;
    while let Some(at) = rest.find('{') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let place = rest.find('}').and_then(|end| Some((end, with.iter().find(|w| w.0 == &rest[1..end])?)));
        match place {
            Some((end, w)) => {
                let _ = write!(out, "{}", w.1);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('{');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Whole sentences, one after the other. Those left empty don't count.
pub fn sentences(all: &[&str]) -> String {
    let all: Vec<_> = all.iter().copied().filter(|s| !s.is_empty()).collect();
    all.join(if matches!(lang(), Lang::Zh | Lang::Ja) { "" } else { " " })
}

/// For the page: the language, its texts, and English's forms for counting.
#[tauri::command]
pub fn words() -> serde_json::Value {
    let of = |l: Lang| serde_json::from_str::<serde_json::Value>(l.file()).unwrap_or_default();
    serde_json::json!({ "lang": lang().tag(), "table": if lang() == Lang::En { serde_json::json!({}) } else { of(lang()) }, "en": of(Lang::En) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn languages_are_found() {
        for (tag, l) in [("de-AT", Some(Lang::De)), ("zh_Hans_CN", Some(Lang::Zh)), ("zh-TW", Some(Lang::Zh)), ("KO", Some(Lang::Ko)), ("en-GB", Some(Lang::En)), ("pt-BR", None), ("fr", None), ("", None), ("deu", None)] {
            assert_eq!(Lang::from_tag(tag), l, "{tag}");
        }
        // German in Austria, Spanish in Mexico, Chinese in Taiwan, Portuguese in Brazil, French
        for (id, l) in [(0x0409, Lang::En), (0x0c07, Lang::De), (0x080a, Lang::Es), (0x0419, Lang::Ru), (0x0804, Lang::Zh), (0x0404, Lang::Zh), (0x0411, Lang::Ja), (0x0412, Lang::Ko), (0x0416, Lang::En), (0x040c, Lang::En)] {
            assert_eq!(Lang::from_id(id), l, "{id:x}");
        }
    }

    #[test]
    fn places_are_filled_once() {
        assert_eq!(put("{a} of {b}, {c}", &[("a", &"{b}"), ("b", &2)]), "{b} of 2, {c}");
        assert_eq!(put("100 { {}", &[]), "100 { {}");
        assert_eq!(tr("Made up||a hint"), "Made up");
    }

    #[test]
    fn it_speaks_the_language_that_was_chosen() {
        speak(Some(Lang::De));
        assert_eq!(tr("Language"), "Sprache");
        assert_eq!(sentences(&["A.", "", "B."]), "A. B.");
        speak(Some(Lang::Ja));
        assert_eq!(sentences(&["A。", "B。"]), "A。B。");
        let page = words();
        assert!(page["lang"] == "ja" && page["table"]["Language"] == "言語" && page["en"]["{n} notes"][0] == "{n} note");
        speak(None);
        assert_eq!(lang(), Lang::from_windows());
    }
}
