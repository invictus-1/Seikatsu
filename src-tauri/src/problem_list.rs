// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

//! What can go wrong in Seikatsu: a number that never changes, where it was, what happened, what to try.
//! These words are all the problem log ever says (see `problems.rs`).
//!
//! Which apps someone has is their own business, so no entry says which app it was about, and what only
//! happens with one of them is noted as if it could have been any: in the same words, from the same line, and
//! without a number if the others have one it can't have, or the other way round.

pub const APP: &str = "Seikatsu";

/// The app's own source files, the only names an entry may give as its place. A test compares them
/// with the folders in `SOURCES`.
pub const FILES: &[&str] = &[
    "ask.rs", "catalog.rs", "installed.rs", "jobs.rs", "main.rs", "placement.rs", "problem_list.rs", "problems.rs", "problems_test.rs", "releases.rs",
    "setup.rs", "trouble.rs", "webview2.rs", "words.rs", "words_list.rs",
];
#[cfg(test)]
pub const SOURCES: &[&str] = &["src"];

crate::problems! {
    Crash = 1, "Inside Seikatsu", "Something failed that shouldn't have.", "If it keeps happening, copy the report below and send it to whoever helps you with Seikatsu.";
    ClosedUnexpectedly = 2, "The last time Seikatsu was open", "It ended without closing. It crashed, or it was ended from outside, in Task Manager for example.", "If it keeps happening, look for other entries around the same time.";
    Page = 3, "Seikatsu's window", "Part of the window stopped working.", "Close Seikatsu and open it again.";

    Reach = 10, "Asking GitHub", "GitHub couldn't be reached.", "Check the internet connection, then try again.";
    Limit = 11, "Asking GitHub", "GitHub is limiting this PC for now.", "Try again in an hour.";
    Web = 12, "Asking GitHub", "GitHub had a problem.", "It's usually over soon. Try again later.";
    Answer = 13, "Asking GitHub", "The answer wasn't what Seikatsu expected.", "Try again later. If it stays, look for a newer Seikatsu.";
    Secure = 14, "Asking GitHub", "Windows couldn't set up a secure connection.", "Restart your PC and install Windows' updates.";

    Cut = 20, "Downloading", "A download stopped before it was complete.", "Check the internet connection, then try again.";
    Disk = 21, "Downloading", "A download couldn't be saved or read again.", "Check that the disk isn't full, and close a setup that is still open. An antivirus may also have taken the file away.";
    Refused = 22, "Checking a download", "It didn't pass a check, so nothing was run.", "Try it again later. If it stays, don't install it by hand either.";

    SetupStart = 30, "Installing", "A setup couldn't be started.", "Try it again. An antivirus may have stopped it.";
    SetupEnd = 31, "Installing", "A setup ended without finishing.", "Try it again, or get it from the app's page on GitHub.";

    Blocked = 32, "Installing", "An antivirus or Windows stopped a setup, so no others were started.", "Look at what your antivirus says about it. Seikatsu can fetch the setup again later.";

    App = 40, "One of your apps", "It couldn't be started, or didn't answer.", "Open it from the Start menu. If that fails too, install it again.";
    Uninstaller = 41, "Uninstalling an app", "Its uninstaller couldn't be started.", "Use Installed apps in Windows' settings.";
    Shell = 42, "Opening a page or a folder", "Windows couldn't open it.", "Check that Windows has a standard browser.";

    Save = 50, "Saving", "Your preferences, or what Seikatsu knows about new versions, couldn't be saved.", "Check that the disk isn't full.";
    Load = 51, "Starting", "A file of Seikatsu's couldn't be read, so it started with its standard preferences or without the known versions.", "Look at Preferences, then press \"Check for updates\".";
}
