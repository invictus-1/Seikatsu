# 生活 Seikatsu

Install, update and open every app in the 生活 Suite from one place. Windows 10 and 11.

![Seikatsu's window: a gold crest with a petal for each app, beside a tray of black lacquer tiles. Two tiles are red because updates are ready.](docs/hub.png)

- **Update everything at once.** Seikatsu asks GitHub about every app, so you don't have to open each one. Red means an update is ready.
- **Pick what you want.** Choose any apps. They download together and install one by one, and each kanji fills with gold as its app arrives.
- **Open, adjust, remove.** Select an app to open it, read what's new or uninstall it.

## Install

Get `Seikatsu-Setup` from the [latest release](https://github.com/invictus-1/Seikatsu/releases/latest). It installs for your account only and needs no administrator. Removing Seikatsu leaves your apps alone.

It isn't code-signed, so SmartScreen may warn the first time: **More info**, then **Run anyway**.

![Seikatsu's setup window](docs/setup.png)

## The apps

| App | | |
| --- | --- | --- |
| 秘蔵 [Hizou](https://github.com/invictus-1/Hizou) | Image & Video Library | All your pictures and videos in one private place. It tags them, finds duplicates and remembers what you watched. |
| 黄昏 [Tasogare](https://github.com/invictus-1/Tasogare) | AI Writing Studio | Write long stories and text adventures with Claude or any other model, side by side, on your own PC. |
| 動画 [Dōga](https://github.com/invictus-1/Doga) | Video Player | Plays a video exactly as it was made, with instant seeking previews and your whole series lined up. |
| 音楽 [Ongaku](https://github.com/invictus-1/Ongaku) | Music & Audiobook Player | Gapless, bit-perfect music with synced lyrics, audiobooks and twelve themes that move. |
| 奏 [Kanade](https://github.com/invictus-1/Kanade) | Piano Learning | Learn any song with falling notes on a real concert grand. It waits for you and scores your playing. |
| 画像 [Gazou](https://github.com/invictus-1/gazou) | Image Viewer | Double-click a photo and it is there. Crop, rotate, mark up and sort through a shoot. |
| 書類 [Shorui](https://github.com/invictus-1/Shorui) | PDF Reader & Editor | Opens a PDF in an instant. Search it, highlight it, draw on it and rearrange its pages. |
| 書庫 [Shoko](https://github.com/invictus-1/Shoko) | File Archiver | Opens and makes zip, 7z and more, using every core your PC has. |
| 活動 [Katsudō](https://github.com/invictus-1/Katsudo) | Activity Tracker | See where your days go: apps, keys, clicks and games, in retro eras. Nothing leaves your PC. |
| 采配 [Saihai](https://github.com/invictus-1/Saihai) | Task Manager | See what is slowing your PC down, and end it. It can take Windows Task Manager's place. |
| 蔵 Kura | Game Shelf | A shelf for games from outside Steam, with covers, play counts and a picture viewer. |
| 天気 Tenki | Weather | Up to ten forecast models blended into one, with how closely they agree. |

Kura and Tenki have no download yet, so Seikatsu shows them only where they're already installed.

## What it checks before running anything

- Every setup must match the SHA-256 checksum GitHub lists for it.
- Hizou, Dōga, Gazou, Katsudō and Seikatsu itself must also carry a signature from their own key.
- The file is checked on disk and locked before it runs.

Seikatsu talks only to GitHub, to ask for versions and download setups. If Windows is missing WebView2, it gets that from Microsoft. Nothing about you or your PC is collected.

## Build

Needs Rust, Node.js and PowerShell 7.

```powershell
npm install
```
```powershell
pwsh tools/build.ps1
```

This makes `dist/Seikatsu-Setup-<version>.exe`, which is both the setup and the app. To add an app, add one entry to `src-tauri/src/catalog.rs` and its icon to `ui/icons`. For design work, run `python dev/serve.py` and open `http://localhost:4179/ui/index.html`, which uses made-up data.

Updates are signed with `%USERPROFILE%\.seikatsu-release\update.key`. Keep a backup and never commit it: without it, installed copies can't accept updates.

MIT licensed. The fonts, Shippori Mincho and IBM Plex Sans, are under the SIL Open Font License (`ui/fonts`).
