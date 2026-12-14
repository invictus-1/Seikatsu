<div align="center">

<img src="docs/banner.svg" width="100%" alt="White marble under wisteria: a crest with one petal for each app, which turn gold one by one, beside the name Seikatsu. One home for every app. Pick them, install them, keep them new.">

**Pick your apps. Install them together. Keep them all up to date from one window.**

### [⬇ Download for Windows](https://github.com/invictus-1/Seikatsu/releases/latest)

Free · No account · Seikatsu installs for your Windows user

[Install](#install) · [Build from source](#build) · [The suite](#the-suite)

<img src="docs/hub.png" width="900" alt="Fourteen apps in Royal Wisteria, with two updates ready. Katsudō needs a manual setup.">

</div>

## One window for everything

- 🔴 **See available updates.** Look for the word **Update**. Use **Update all** to fetch them together. For Katsudō, Saihai, Zakki and Shimatsu you open the downloaded setup yourself. Antivirus software may block automatic installs. Saihai and Shimatsu also require administrator approval.
- 🏮 **Choose what you want.** Take one app or the whole set. They download together and install one by one.
- 🌸 **Watch the crest fill.** Every app is a petal, and it lights up once the app is yours.
- 🗝️ **Open, read, remove.** Select an installed app to open it or its settings and see what's new. **Remove in Windows…** opens the Apps list. Check the name there before choosing **Uninstall**.
- 🖋️ **Find a note.** With Zakki 1.6.0 or newer installed, press **Ctrl+F** to search your notes. Use the arrows to pick a result and **Enter** to open it. The search stays on your PC.
- 🩹 **See what went wrong.** Open **Preferences**, then **Problems**. The report includes times, error numbers and places in the code. Review it before copying. Seikatsu does not send it.

## Nine themes

Seikatsu opens in **Royal Wisteria**, with white marble, purple lacquer and a hanging scroll for every app. Choose another crest and landscape in **Preferences**, or turn movement off. The pictures use sample apps, versions and download sizes.

<div align="center"><img src="docs/nine.png" width="100%" alt="Royal Wisteria, Lacquer, Night Blossom, Indigo, Fireflies, Snow Country, Neon Rain, Kintsugi, and Ink and Paper"></div>

## The suite

Every app has its own page, with its own download and a place to report problems. Click one to visit it.

<div align="center">

<a href="https://github.com/invictus-1/Hizou"><img src="docs/apps/hizou.svg" width="32%" alt="Hizou: Image &amp; Video Library"></a> <a href="https://github.com/invictus-1/Tasogare"><img src="docs/apps/tasogare.svg" width="32%" alt="Tasogare: AI Writing Studio"></a> <a href="https://github.com/invictus-1/Doga"><img src="docs/apps/doga.svg" width="32%" alt="Dōga: Video Player"></a><br>
<a href="https://github.com/invictus-1/Ongaku"><img src="docs/apps/ongaku.svg" width="32%" alt="Ongaku: Music &amp; Audiobook Player"></a> <a href="https://github.com/invictus-1/Kanade"><img src="docs/apps/kanade.svg" width="32%" alt="Kanade: Piano Learning"></a> <a href="https://github.com/invictus-1/gazou"><img src="docs/apps/gazou.svg" width="32%" alt="Gazou: Image Viewer"></a><br>
<a href="https://github.com/invictus-1/Shorui"><img src="docs/apps/shorui.svg" width="32%" alt="Shorui: PDF &amp; Book Reader"></a> <a href="https://github.com/invictus-1/Shoko"><img src="docs/apps/shoko.svg" width="32%" alt="Shoko: File Archiver"></a> <a href="https://github.com/invictus-1/Katsudo"><img src="docs/apps/katsudo.svg" width="32%" alt="Katsudō: Activity Tracker"></a><br>
<a href="https://github.com/invictus-1/Saihai"><img src="docs/apps/saihai.svg" width="32%" alt="Saihai: Task Manager"></a> <a href="https://github.com/invictus-1/Zakki"><img src="docs/apps/zakki.svg" width="32%" alt="Zakki: Notes &amp; Text Editor"></a> <a href="https://github.com/invictus-1/Kura"><img src="docs/apps/kura.svg" width="32%" alt="Kura: Game Shelf"></a><br>
<a href="https://github.com/invictus-1/Tenki"><img src="docs/apps/tenki.svg" width="32%" alt="Tenki: Weather"></a> <a href="https://github.com/invictus-1/Shimatsu"><img src="docs/apps/shimatsu.svg" width="32%" alt="Shimatsu: App Uninstaller"></a>

</div>

## Install

1. Download `Seikatsu-Setup` from the [latest release](https://github.com/invictus-1/Seikatsu/releases/latest) and run it.
2. Open it normally. Seikatsu does not need elevation. If Windows or your antivirus blocks it, stop and check the source and release before continuing.
3. Choose your apps. Kanade's piano samples add about 1.5 GB to the setup downloads.

Made for Windows 10 and 11, 64-bit. Removing Seikatsu leaves your apps alone.

<div align="center"><img src="docs/setup.png" width="640" alt="Seikatsu's setup window, white marble under wisteria, with a dark crest waiting to bloom"></div>

## What the hub checks when downloading suite setups

- Every setup must match the SHA-256 checksum GitHub lists for it.
- The hub checks the release signature with the key listed for that app and verifies the version. These checks are separate from Windows publisher signing.
- The catalog sets a minimum version for each app. The hub compares the release with the installed version when it finds an installed copy.
- For automatic starts the hub checks the file on disk and holds it open while launching. For manual setups the check ends before the file is handed over. If the file changes or disappears, get a fresh copy.

Seikatsu asks GitHub for versions and downloads. If Microsoft WebView2 is missing, Seikatsu offers to download it from Microsoft separately. The suite checks above do not cover that download or a setup obtained outside the hub.

## Build

For a local Windows build, use Rust with the MSVC toolchain, Visual Studio C++ build tools and Windows SDK, Node.js and PowerShell 7. From the project folder run

```powershell
npm ci
```
```powershell
cargo build --locked --release --manifest-path src-tauri/Cargo.toml
```

This builds the app under `src-tauri/target/release`. The separate maintainer script `tools/build.ps1` packages the setup and can sign releases. For a design preview with sample data, use Python 3, run `python dev/serve.py` and open `http://127.0.0.1:4179/ui/index.html`. Add `?fresh` or `?all` for the empty or complete set.

The catalog lives in `src-tauri/src/catalog.rs`, the window in `ui/`, and the mock and page tests in `dev/`. Adding a tile also requires the icon and brush artwork. Both `tools/page.py` and `tools/royal.py` need the profile tools folder as an argument and additional fonts. See the requirements at the top of each script.

Updates are signed with `%USERPROFILE%\.seikatsu-release\update.key`. Keep a backup and never commit it: without it, installed copies can't accept updates.

## Licence

Seikatsu is free software under the [GPLv3](LICENSE) with [additional terms](ADDITIONAL-TERMS.md). Use it, change it and share it. If you share it, include the source code, keep the credits, and don't pass it off as your own.

**Every app in the suite is free.** If you paid someone for one, the money didn't go to the people who made it.

The fonts, Shippori Mincho and IBM Plex Sans, are under the SIL Open Font License (`ui/fonts`).

<a href="https://github.com/invictus-1/Seikatsu"><img src="docs/banner.svg" width="100%" alt="Seikatsu · One home for the suite"></a>
