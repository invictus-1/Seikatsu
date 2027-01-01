// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

//! Every app in the suite: what it is, where its releases are and how its setup behaves.

/// How a release proves it came from the app's own signing key, on top of GitHub's SHA-256.
#[derive(Clone, Copy)]
pub enum Signed {
    /// Only GitHub's SHA-256 (the app has no signing key yet).
    No,
    /// `tauri signer sign`: a minisign signature, base64.
    Minisign(&'static str),
    /// Dōga's and Zakki's: ECDSA P-256 over SHA-256, in Windows CNG's layout.
    Ecdsa(&'static [u8]),
}

pub struct App {
    pub id: &'static str,
    pub kanji: &'static str,
    pub name: &'static str,
    /// What it is, in plain English. Shown under the name everywhere.
    pub english: &'static str,
    pub about: &'static str,
    /// `None`: no public releases, so it is only listed where it is already installed.
    pub repo: Option<&'static str>,
    /// The setup's file name in a release starts with this (and never contains "offline").
    pub asset: &'static str,
    pub exe: &'static str,
    /// Its key under ...\CurrentVersion\Uninstall.
    pub key: &'static str,
    /// Usual folders, under %LOCALAPPDATA% (or %ProgramFiles% when `admin`).
    pub dirs: &'static [&'static str],
    /// Makes the setup update without asking. Empty: its window opens as usual.
    pub update: &'static [&'static str],
    /// Updates quietly, but puts a lost entry back only after a click in its window.
    pub repairs_by_click: bool,
    /// Asks a running copy to save and quit, for apps that live in the tray.
    pub quit: Option<&'static str>,
    /// Its setup closes the app by itself.
    pub closes_itself: bool,
    /// What its quiet setup ends with when the app was asked to close and stays open.
    pub still_open: Option<i32>,
    pub admin: bool,
    /// The person starts its setup. These apps start with Windows, count keys or need an administrator, and an antivirus
    /// that objects to one setup removes everything else that the same program has started.
    pub by_hand: bool,
    /// The first version that understands `--settings`.
    pub settings_since: Option<&'static str>,
    /// Megabytes that a new installation downloads by itself, on top of the setup.
    pub later: u64,
    /// Shown before installing.
    pub note: &'static str,
    pub signed: Signed,
    /// Nothing older is ever installed, even if GitHub should offer it again.
    pub least: &'static str,
    pub tray: Tray,
}

/// The tab an app has its place under. Only those under Apps have a petal in the crest.
#[derive(serde::Serialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Tray {
    Apps,
    /// Small tools beside the suite.
    Extras,
    /// In place of Windows' own Explorer, Start menu and taskbar.
    Desktop,
}

const BASE: App = App {
    id: "", kanji: "", name: "", english: "", about: "", repo: None, asset: "", exe: "", key: "", dirs: &[], update: &[], repairs_by_click: false,
    quit: None, closes_itself: false, still_open: None, admin: false, by_hand: false, settings_since: None, later: 0, note: "", signed: Signed::No, least: "0.0.0", tray: Tray::Apps,
};

/// The suite's own signing key, for Seikatsu and the apps without one of their own.
const SUITE: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDhEQjg3RkQwODg3RjVBRUYKUldUdlduK0kwSCs0alUwQUs4a1FsbHlJcU1VUVJYZy9RTDJqd3hoNExDZEg3SkRJeEVSb1JYeUwK";

pub const APPS: &[App] = &[
    App {
        id: "hizou", kanji: "秘蔵", name: "Hizou", english: "Image & Video Library",
        about: "All your pictures and videos in one private place. It tags them, finds duplicates and remembers what you watched.",
        repo: Some("invictus-1/Hizou"), asset: "Hizou-Setup-", exe: "Hizou.exe", key: "Hizou", dirs: &[r"Programs\Hizou"], update: &["--silent"],
        settings_since: Some("0.9.0"), least: "0.9.2",
        signed: Signed::Minisign("dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IEREMjMzQUQwNkFENzc5QzAKUldUQWVkZHEwRG9qM2JVUElSd0g3TTI1ZG5nVEptS1Npc2tsQWFwbk15M2JFSS9SbjZ4MDByZGMK"),
        ..BASE
    },
    App {
        id: "tasogare", kanji: "黄昏", name: "Tasogare", english: "AI Writing Studio",
        about: "Write long stories and text adventures with Claude or any other model, side by side, on your own PC.",
        repo: Some("invictus-1/Tasogare"), asset: "Tasogare-Setup-", exe: "Tasogare.exe", key: "43b1e405-b21c-5bff-a76f-c9c5e9fa88c1",
        dirs: &[r"Programs\Twilight", r"Programs\Tasogare"], update: &["/S", "--updated"],
        settings_since: Some("2.1.4"), least: "2.1.6", signed: Signed::Minisign(SUITE),
        ..BASE
    },
    App {
        id: "doga", kanji: "動画", name: "Dōga", english: "Video Player",
        about: "Plays a video exactly as it was made, with instant seeking previews and your whole series lined up.",
        repo: Some("invictus-1/Doga"), asset: "Doga-Setup-", exe: "doga.exe", key: "Doga", dirs: &[r"Programs\Doga"], update: &["--update", "--no-open"], repairs_by_click: true,
        settings_since: Some("0.11.0"), least: "0.12.0",
        signed: Signed::Ecdsa(include_bytes!("../doga.pub")),
        ..BASE
    },
    App {
        id: "ongaku", kanji: "音楽", name: "Ongaku", english: "Music & Audiobook Player",
        about: "Gapless, bit-perfect music with synced lyrics, audiobooks and twelve themes that move.",
        repo: Some("invictus-1/Ongaku"), asset: "Ongaku-Setup", exe: "Ongaku.exe", key: "Ongaku", dirs: &[r"Programs\Ongaku"], update: &["--quiet"],
        settings_since: Some("0.4.0"), least: "0.4.2", signed: Signed::Minisign(SUITE),
        ..BASE
    },
    App {
        id: "kanade", kanji: "奏", name: "Kanade", english: "Piano Learning",
        about: "Learn any song with falling notes on a real concert grand. It waits for you and scores your playing.",
        repo: Some("invictus-1/Kanade"), asset: "Kanade.Setup.", exe: "kanade.exe", key: "Kanade", dirs: &[r"Programs\Kanade"], update: &["--update"], repairs_by_click: true,
        note: "Its setup downloads the pianos, about 1.5 GB.", later: 1536,
        settings_since: Some("0.3.0"), least: "0.3.1", signed: Signed::Minisign(SUITE),
        ..BASE
    },
    App {
        id: "gazou", kanji: "画像", name: "Gazou", english: "Image Viewer",
        about: "Double-click a photo and it is there. Crop, rotate, mark up and sort through a shoot.",
        repo: Some("invictus-1/gazou"), asset: "Gazou-Setup-", exe: "Gazou.exe", key: "Gazou", dirs: &[r"Programs\Gazou"], update: &["--silent"],
        settings_since: Some("0.6.0"), least: "0.6.3", signed: Signed::Minisign(SUITE),
        ..BASE
    },
    App {
        id: "shorui", kanji: "書類", name: "Shorui", english: "PDF & Book Reader",
        about: "PDFs, ebooks and comics. Edit a PDF, keep your books on a shelf, or turn one kind of file into another.",
        repo: Some("invictus-1/Shorui"), asset: "Shorui-Setup-", exe: "shorui.exe", key: "Shorui", dirs: &[r"Programs\Shorui"], update: &["--silent"],
        settings_since: Some("0.6.0"), least: "0.6.2", signed: Signed::Minisign(SUITE),
        ..BASE
    },
    App {
        id: "shoko", kanji: "書庫", name: "Shoko", english: "File Archiver",
        about: "Opens and makes zip, 7z and more, using every core your PC has.",
        repo: Some("invictus-1/Shoko"), asset: "Shoko-Setup", exe: "Shoko.exe", key: "Shoko", dirs: &[r"Programs\Shoko"], update: &["--quiet"],
        settings_since: Some("0.6.0"), least: "0.6.2", signed: Signed::Minisign(SUITE),
        ..BASE
    },
    App {
        id: "katsudo", kanji: "活動", name: "Katsudō", english: "Activity Tracker",
        about: "See where your days go: apps, keys, clicks and games, in retro eras. Nothing leaves your PC.",
        repo: Some("invictus-1/Katsudo"), asset: "Katsudo-Setup-", exe: "katsudo.exe", key: "Katsudo", dirs: &["Katsudo", r"Programs\Katsudo"], update: &["--update"],
        quit: Some("--quit"), closes_itself: true, by_hand: true, settings_since: Some("1.6.0"), least: "1.7.1",
        signed: Signed::Minisign("dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDVFNzRGOUYyQjAzOTgwMjAKUldRZ2dEbXc4dmwwWHV2cjJRNEp2SVVCcy9ML1plMW1HWjR4My90RG1zSm5xQ3hWRjJRWDUxY04K"),
        ..BASE
    },
    App {
        id: "saihai", kanji: "采配", name: "Saihai", english: "Task Manager",
        about: "See what is slowing your PC down, and end it. It can take Windows Task Manager's place.",
        repo: Some("invictus-1/Saihai"), asset: "Saihai-Setup", exe: "saihai.exe", key: "Saihai", dirs: &["Saihai"], update: &["--quiet"],
        closes_itself: true, admin: true, by_hand: true, settings_since: Some("1.1.0"), least: "1.1.1", signed: Signed::Minisign(SUITE),
        note: "Windows will ask for an administrator. It is new and unsigned, so an antivirus may object.",
        ..BASE
    },
    App {
        id: "zakki", kanji: "雑記", name: "Zakki", english: "Notes & Text Editor",
        about: "Notes that save themselves and code in colour, in one light editor.",
        repo: Some("invictus-1/Zakki"), asset: "Zakki-Setup", exe: "zakki.exe", key: "Zakki", dirs: &[r"Programs\Zakki"], update: &["--update", "--silent"],
        closes_itself: true, by_hand: true, settings_since: Some("1.0.0"), least: "1.10.1",
        note: "It is new and unsigned, so an antivirus may object.",
        signed: Signed::Ecdsa(include_bytes!("../zakki.pub")),
        ..BASE
    },
    App {
        id: "kura", kanji: "蔵", name: "Kura", english: "Game Shelf",
        about: "A beautiful shelf for your games from outside Steam. It finds the covers, starts them and helps you pick one.",
        repo: Some("invictus-1/Kura"), asset: "Kura-Setup-", exe: "kura.exe", key: "Kura", dirs: &[r"Programs\Kura"], update: &["--silent"],
        settings_since: Some("0.2.0"), least: "0.3.1", signed: Signed::Minisign(SUITE),
        ..BASE
    },
    App {
        id: "tenki", kanji: "天気", name: "Tenki", english: "Weather",
        about: "Your weather as a place that follows the real sky, from up to ten forecasts blended into one.",
        repo: Some("invictus-1/Tenki"), asset: "Tenki-Setup-", exe: "tenki.exe", key: "Tenki", dirs: &["Tenki", r"Programs\Tenki"], update: &["--silent"],
        quit: Some("--quit"), closes_itself: true, settings_since: Some("0.3.0"), least: "0.4.0", signed: Signed::Minisign(SUITE),
        ..BASE
    },
    App {
        id: "shimatsu", kanji: "始末", name: "Shimatsu", english: "App Uninstaller",
        about: "Removes programs and cleans up what they leave behind. It says what each thing is and keeps it for 30 days, in case you want it back.",
        repo: Some("invictus-1/Shimatsu"), asset: "Shimatsu-Setup-", exe: "shimatsu.exe", key: "Shimatsu", dirs: &["Shimatsu"], update: &["--quiet"],
        closes_itself: true, admin: true, by_hand: true, settings_since: Some("1.0.0"), least: "1.0.0", signed: Signed::Minisign(SUITE),
        note: "Windows will ask for an administrator. It is new and unsigned, so an antivirus may object.",
        ..BASE
    },
    App {
        id: "honryuu", kanji: "奔流", name: "Honryuu", english: "Torrent Client",
        about: "Downloads torrents through your VPN and pauses if it drops. You can also use it without one.",
        repo: Some("invictus-1/Honryuu"), asset: "Honryuu-Setup-", exe: "Honryuu.exe", key: "Honryuu", dirs: &[r"Programs\Honryuu"], update: &["--silent"],
        quit: Some("--quit"), closes_itself: true, by_hand: true, least: "1.0.0", signed: Signed::Minisign(SUITE),
        note: "Only its optional firewall rules need an administrator.",
        ..BASE
    },
    App {
        id: "akari", kanji: "灯り", name: "Akari", english: "PC Lighting",
        about: "All the lights of your PC in one place: mainboard, fans, keyboard, mouse and more, from nearly all makers. Eight themes light them up.",
        repo: Some("invictus-1/Akari"), asset: "Akari-Setup-", exe: "akari.exe", key: "Akari", dirs: &["Akari"], update: &["--quiet"],
        closes_itself: true, still_open: Some(10), admin: true, by_hand: true, settings_since: Some("1.0.0"), least: "1.0.0", signed: Signed::Minisign(SUITE),
        note: "Windows will ask for an administrator. It is new and unsigned, so an antivirus may object.",
        ..BASE
    },
    App {
        id: "sekisho", kanji: "関所", name: "Sekisho", english: "Camera Lock",
        about: "Keeps your camera and microphone switched off until you open them, and shows which program uses them. Its own camera can lock your pictures with a password.",
        repo: Some("invictus-1/Sekisho"), asset: "Sekisho-Setup-", exe: "sekisho.exe", key: "Sekisho", dirs: &["Sekisho"], update: &["--quiet"],
        closes_itself: true, still_open: Some(10), admin: true, by_hand: true, least: "1.0.0", signed: Signed::Minisign(SUITE),
        note: "Windows will ask for an administrator. It is new and unsigned, so an antivirus may object.",
        ..BASE
    },
    App {
        id: "hikyaku", kanji: "飛脚", name: "Hikyaku", english: "File Copier",
        about: "Copies and moves files, many at once, and reads every copy back to prove that it is right. If something interrupts it, it goes on where it was.",
        repo: Some("invictus-1/Hikyaku"), asset: "Hikyaku-Setup-", exe: "Hikyaku.exe", key: "Hikyaku", dirs: &[r"Programs\Hikyaku"], update: &["--silent"],
        closes_itself: true, still_open: Some(2), settings_since: Some("1.0.0"), least: "1.0.0", signed: Signed::Minisign(SUITE), tray: Tray::Extras,
        ..BASE
    },
    // These two share a page and a version. Each is one of a kind on the PC, so the person starts the setup.
    App {
        id: "kaido", kanji: "街道", name: "Kaidō", english: "File Manager",
        about: "Takes the place of Explorer. Folders open at once, what you delete comes back in a moment, and it finds files on all your drives while you type. You can give Explorer back at any time.",
        repo: Some("invictus-1/Shukuba"), asset: "Kaido-Setup-", exe: "Kaido.exe", key: "Kaido", dirs: &[r"Programs\Kaido"], update: &["--silent"],
        closes_itself: true, still_open: Some(2), by_hand: true, least: "1.0.0", signed: Signed::Minisign(SUITE), tray: Tray::Desktop,
        ..BASE
    },
    App {
        id: "noren", kanji: "暖簾", name: "Noren", english: "Start Menu & Taskbar",
        about: "A Start menu, and a taskbar if you want one. It opens at once, even when the PC is busy, and finds programs, settings and files while you type. You can give Windows' own back at any time.",
        repo: Some("invictus-1/Shukuba"), asset: "Noren-Setup-", exe: "Noren.exe", key: "Noren", dirs: &[r"Programs\Noren"], update: &["--silent"],
        closes_itself: true, still_open: Some(2), by_hand: true, settings_since: Some("1.0.0"), least: "1.0.0", signed: Signed::Minisign(SUITE), tray: Tray::Desktop,
        ..BASE
    },
];

/// Seikatsu itself, for its own updates.
pub const HUB: App = App {
    id: "seikatsu", kanji: "生活", name: "Seikatsu", english: "App Suite", repo: Some("invictus-1/Seikatsu"), asset: "Seikatsu-Setup-",
    exe: "Seikatsu.exe", key: "Seikatsu", dirs: &[r"Programs\Seikatsu"], update: &["--update"], closes_itself: true,
    least: "0.4.2", signed: Signed::Minisign(SUITE),
    ..BASE
};

pub fn find(id: &str) -> Option<&'static App> {
    APPS.iter().chain(std::iter::once(&HUB)).find(|a| a.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As in Honryuu's own setup (installer/src/place.rs and main.rs).
    #[test]
    fn honryuu_is_started_by_hand_and_only_for_this_user() {
        let a = find("honryuu").unwrap();
        assert!(a.by_hand && !a.admin && a.closes_itself && a.settings_since.is_none());
        assert_eq!((a.repo, a.asset, a.exe, a.key), (Some("invictus-1/Honryuu"), "Honryuu-Setup-", "Honryuu.exe", "Honryuu"));
        assert_eq!((a.dirs, a.update, a.quit), (&[r"Programs\Honryuu"][..], &["--silent"][..], Some("--quit")));
        assert!(matches!(a.signed, Signed::Minisign(SUITE)));
    }

    /// As in the setups of Shukuba (宿場/kaido and 宿場/noren), which share one release.
    #[test]
    fn kaido_and_noren_are_told_apart_in_their_one_release() {
        let (k, n) = (find("kaido").unwrap(), find("noren").unwrap());
        assert_eq!((k.asset, k.exe, k.key, k.dirs), ("Kaido-Setup-", "Kaido.exe", "Kaido", &[r"Programs\Kaido"][..]));
        assert_eq!((n.asset, n.exe, n.key, n.dirs), ("Noren-Setup-", "Noren.exe", "Noren", &[r"Programs\Noren"][..]));
        for a in [k, n] {
            assert!(a.repo == Some("invictus-1/Shukuba") && a.by_hand && !a.admin && a.tray == Tray::Desktop && a.still_open == Some(2), "{}", a.id);
        }
        // Only Noren opens its settings from outside.
        assert!(k.settings_since.is_none() && n.settings_since == Some("1.0.0"));
    }

    /// As in their own setups: Saihai and Shimatsu are for everyone on the PC.
    #[test]
    fn the_list_before_a_download_knows_who_asks_for_an_administrator() {
        let of = |yes: fn(&App) -> bool| APPS.iter().filter(|a| yes(a)).map(|a| a.id).collect::<Vec<_>>();
        assert_eq!(of(|a| a.admin), ["saihai", "shimatsu", "akari", "sekisho"]);
        assert_eq!(of(|a| a.later > 0), ["kanade"]);
    }

    /// The setup's crest, the tiles, the brushwork and the README each have a place for every app.
    #[test]
    fn every_app_has_its_petal_and_pictures() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let text = |f: &str| std::fs::read_to_string(root.join(f)).unwrap();
        let petals = APPS.iter().filter(|a| a.tray == Tray::Apps).count();
        assert!(text("ui/setup.js").contains(&format!("const PETALS = {petals};")));
        let (readme, themes) = (text("README.md"), text("ui/themes.js"));
        for a in APPS {
            for f in [format!("ui/icons/{}.png", a.id), format!("ui/royal/{}.svg", a.id), format!("docs/apps/{}.svg", a.id)] {
                assert!(root.join(&f).is_file(), "{f}");
            }
            assert!(readme.contains(&format!("docs/apps/{}.svg", a.id)), "{} isn't in the README", a.id);
            assert!(themes.contains(&format!("{}: '", a.id)), "{} has no meaning in ui/themes.js", a.id);
        }
    }
}
