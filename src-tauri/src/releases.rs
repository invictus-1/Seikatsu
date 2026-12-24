// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

//! The newest release of each app, from GitHub, and downloads that are checked before they run.

use crate::catalog::{App, Signed};
use crate::problem_list::Problem;
use crate::problems::Detail;
use crate::trouble::{number, Fault};
use crate::words::{fill, tr};
use base64::Engine;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{Read, Seek, Write};
use std::path::Path;
use std::sync::OnceLock;
use std::time::Duration;

/// Bigger than any setup in the suite.
const LARGEST: u64 = 1 << 30;
pub const CANCELLED: &str = "cancelled";

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Release {
    pub version: String,
    pub notes: String,
    pub date: String,
    pub file: String,
    pub url: String,
    pub size: u64,
    pub sha256: String,
    pub sig: Option<String>,
}

fn agent() -> Result<&'static ureq::Agent, Fault> {
    static AGENT: OnceLock<Option<ureq::Agent>> = OnceLock::new();
    AGENT
        .get_or_init(|| {
            let tls = native_tls::TlsConnector::new().ok()?;
            Some(
                ureq::AgentBuilder::new()
                    .tls_connector(std::sync::Arc::new(tls))
                    .https_only(true)
                    .timeout_connect(Duration::from_secs(15))
                    .timeout_read(Duration::from_secs(30))
                    .user_agent(concat!("Seikatsu/", env!("CARGO_PKG_VERSION")))
                    .build(),
            )
        })
        .as_ref()
        .ok_or_else(|| Fault::new(Problem::Secure, Detail::None, tr("Windows couldn't set up a secure connection.")))
}

fn numbers(v: &str) -> Vec<u64> {
    let mut n: Vec<u64> = v.trim().trim_start_matches('v').split(['.', '-', '+']).take(3).map(|p| p.parse().unwrap_or(0)).collect();
    n.resize(3, 0);
    n
}

/// Only compare stable release numbers at the point where we decide to install.
pub fn stable(v: &str) -> bool {
    let parts = v.split('.');
    parts.clone().count() == 3 && parts.into_iter().all(|p| p.parse::<u32>().is_ok_and(|n| n.to_string() == p))
}

pub fn newer(a: &str, b: &str) -> bool {
    numbers(a) > numbers(b)
}

fn say(e: ureq::Error) -> Fault {
    match e {
        ureq::Error::Status(code @ (403 | 429), _) => Fault::new(Problem::Limit, Detail::Http(code), tr("GitHub is limiting this PC for now. Try again in an hour.")),
        ureq::Error::Status(404, _) => Fault::new(Problem::Answer, Detail::Http(404), tr("There is no release yet.")),
        ureq::Error::Status(code, _) => Fault::new(Problem::Web, Detail::Http(code), fill("GitHub answered with an error ({code}).", &[("code", &code)])),
        ureq::Error::Transport(t) => Fault::new(Problem::Reach, number(&t), tr("Couldn't reach GitHub. Check your internet connection.")),
    }
}

fn odd(text: impl Into<String>) -> Fault {
    Fault::new(Problem::Answer, Detail::None, text)
}

fn refused(text: impl Into<String>) -> Fault {
    Fault::new(Problem::Refused, Detail::None, text)
}

/// Asks GitHub for something, and once more if the connection drops or GitHub stumbles.
fn ask(url: &str) -> Result<ureq::Response, Fault> {
    let go = || agent().map(|a| a.get(url).set("Accept", "application/vnd.github+json, */*").call());
    match go()? {
        Err(ureq::Error::Transport(_) | ureq::Error::Status(500..=599, _)) => {
            std::thread::sleep(Duration::from_millis(700));
            go()?.map_err(say)
        }
        answer => answer.map_err(say),
    }
}

pub fn latest(app: &App) -> Result<Release, Fault> {
    let repo = app.repo.ok_or_else(|| tr("This app has no public releases."))?;
    let json: serde_json::Value = ask(&format!("https://api.github.com/repos/{repo}/releases/latest"))?.into_json().map_err(|_| odd(tr("GitHub's answer couldn't be read.")))?;
    parse(app, repo, &json)
}

fn parse(app: &App, repo: &str, json: &serde_json::Value) -> Result<Release, Fault> {
    let text = |v: &serde_json::Value| v.as_str().unwrap_or_default().to_string();
    let tag = text(&json["tag_name"]);
    let version = tag.strip_prefix('v').unwrap_or(&tag).to_string();
    if !stable(&version) {
        return Err(refused(tr("The release has an unexpected version number.")));
    }
    if newer(app.least, &version) {
        return Err(refused(fill("GitHub offers {version}, which is too old to be safe.", &[("version", &version)])));
    }
    let assets = json["assets"].as_array().ok_or_else(|| odd(tr("The release has no files.")))?;
    let setup = assets
        .iter()
        .find(|a| {
            let n = text(&a["name"]);
            n.starts_with(app.asset) && n.ends_with(".exe") && !n.to_lowercase().contains("offline")
        })
        .ok_or_else(|| odd(tr("The release has no setup file.")))?;
    let file = text(&setup["name"]);
    // The name becomes a file on this PC, and the link is fetched: accept only what GitHub makes.
    if !file.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c)) {
        return Err(odd(tr("The setup file has an unexpected name.")));
    }
    let home = format!("https://github.com/{repo}/releases/download/").to_lowercase();
    let ours = |url: String| url.to_lowercase().starts_with(&home).then_some(url);
    let sig = assets.iter().find(|a| text(&a["name"]) == format!("{file}.sig")).and_then(|a| ours(text(&a["browser_download_url"])));
    Ok(Release {
        version,
        notes: text(&json["body"]).chars().take(6000).collect(),
        date: text(&json["published_at"]),
        url: ours(text(&setup["browser_download_url"])).ok_or_else(|| odd(tr("The setup file isn't on GitHub.")))?,
        size: setup["size"].as_u64().unwrap_or(0),
        sha256: setup["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).unwrap_or_default().to_lowercase(),
        sig,
        file,
    })
}

/// Reserve the name before downloading. A collision belongs to someone else.
pub fn new_download(to: &Path) -> Result<File, Fault> {
    use std::os::windows::fs::OpenOptionsExt;
    File::options().create_new(true).write(true).share_mode(0).open(to)
        .map_err(|e| Fault::new(Problem::Disk, &e, fill("Couldn't start the download. {why}", &[("why", &e)])))
}

fn restart(out: &mut File) -> std::io::Result<()> {
    out.rewind()?;
    out.set_len(0)
}

/// Retry on the same open handle. A moved directory cannot redirect a retry.
pub fn download(r: &Release, mut out: File, mut step: impl FnMut(f64) -> bool) -> Result<(), Fault> {
    stubborn([1, 3], || fetch(r, &mut out, &mut step))
}

/// Tries again only where that can help: a broken connection, or GitHub stumbling. Not with a full disk.
fn stubborn(pauses: [u64; 2], mut attempt: impl FnMut() -> Result<(), Fault>) -> Result<(), Fault> {
    for pause in pauses {
        match attempt() {
            Err(e) if [Problem::Reach, Problem::Web, Problem::Cut].into_iter().any(|p| e.is(p)) => std::thread::sleep(Duration::from_secs(pause)),
            done => return done,
        }
    }
    attempt()
}

/// How many bytes are free for this person on the drive with `dir`. Nothing if Windows doesn't say.
pub fn free_space(dir: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    let dir: Vec<u16> = dir.as_os_str().encode_wide().chain([0]).collect();
    let mut free = 0;
    let said = unsafe { windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(dir.as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut()) };
    (said != 0).then_some(free)
}

/// Said before the download, not in the middle of it. The setup needs about as much again to unpack.
pub fn room(free: Option<u64>, size: u64) -> Result<(), Fault> {
    let mb = |n: u64| n.div_ceil(1 << 20);
    let need = size.saturating_mul(2);
    match free {
        Some(free) if free < need => Err(Fault::new(Problem::Disk, Detail::None,
            fill("There isn't enough room on the disk. This needs about {need} MB, and {free} MB are free. Nothing was downloaded.", &[("need", &mb(need)), ("free", &(free >> 20))]))),
        _ => Ok(()),
    }
}

fn fetch(r: &Release, out: &mut File, step: &mut impl FnMut(f64) -> bool) -> Result<(), Fault> {
    let unsaved = |e: std::io::Error| Fault::new(Problem::Disk, &e, fill("Couldn't save the download. {why}", &[("why", &e)]));
    if r.size == 0 || r.size > LARGEST {
        return Err(odd(tr("The setup file has an unexpected size.")));
    }
    let mut from = agent()?.get(&r.url).call().map_err(say)?.into_reader().take(r.size + 1);
    restart(out).map_err(unsaved)?;
    let (mut buf, mut done) = (vec![0u8; 256 * 1024], 0u64);
    loop {
        if !step(done as f64 / r.size as f64) {
            return Err(CANCELLED.into());
        }
        let n = from.read(&mut buf).map_err(|e| Fault::new(Problem::Cut, number(&e), tr("The download was interrupted.")))?;
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n]).map_err(unsaved)?;
        done += n as u64;
    }
    if done != r.size {
        return Err(Fault::new(Problem::Cut, Detail::None, tr("The download was cut short.")));
    }
    out.sync_all().map_err(unsaved)
}

pub fn signature(r: &Release) -> Result<Vec<u8>, Fault> {
    let url = r.sig.as_ref().ok_or_else(|| refused(tr("The release isn't signed, so nothing was run.")))?;
    let mut sig = Vec::new();
    ask(url)?.into_reader().take(64 * 1024).read_to_end(&mut sig).map_err(|e| Fault::new(Problem::Cut, number(&e), tr("The signature couldn't be read.")))?;
    Ok(sig)
}

/// ECDSA P-256, checked by Windows itself. The key is in its own layout.
fn by_windows(key: &[u8], hash: &[u8], sig: &[u8]) -> bool {
    use windows_sys::Win32::Security::Cryptography::{BCryptDestroyKey, BCryptImportKeyPair, BCryptVerifySignature, BCRYPT_ECCPUBLIC_BLOB, BCRYPT_ECDSA_P256_ALG_HANDLE};
    if key.len() != 72 || hash.len() != 32 || sig.len() != 64 {
        return false;
    }
    unsafe {
        let mut k = std::ptr::null_mut();
        if BCryptImportKeyPair(BCRYPT_ECDSA_P256_ALG_HANDLE, std::ptr::null_mut(), BCRYPT_ECCPUBLIC_BLOB, &mut k, key.as_ptr(), key.len() as u32, 0) != 0 {
            return false;
        }
        let good = BCryptVerifySignature(k, std::ptr::null(), hash.as_ptr(), 32, sig.as_ptr(), 64, 0) == 0;
        BCryptDestroyKey(k);
        good
    }
}

/// The file is exactly the one GitHub lists and, where the app has a signing key, made with it.
pub fn verify(app: &App, r: &Release, data: &[u8], sig: Option<&[u8]>) -> Result<(), Fault> {
    let hash = Sha256::digest(data);
    let hex: String = hash.iter().map(|b| format!("{b:02x}")).collect();
    if r.sha256.len() != 64 || hex != r.sha256 {
        return Err(refused(tr("The download doesn't match GitHub's checksum, so nothing was run.")));
    }
    let bad = || refused(tr("The signature check failed, so nothing was run."));
    match app.signed {
        Signed::No => Err(refused(tr("This app has no signature check, so nothing was run."))),
        Signed::Minisign(key) => {
            let text = |b64: &[u8]| String::from_utf8(base64::engine::general_purpose::STANDARD.decode(b64.trim_ascii()).ok()?).ok();
            let sig = sig.and_then(text).and_then(|s| minisign_verify::Signature::decode(&s).ok()).ok_or_else(bad)?;
            let made_with = |key: &str| {
                text(key.as_bytes()).and_then(|k| minisign_verify::PublicKey::decode(&k).ok()).is_some_and(|k| k.verify(data, &sig, false).is_ok())
            };
            if !made_with(key) {
                return Err(bad());
            }
            // The signature names the file it was made for, so an old setup can't pose as a new one.
            let named = sig.trusted_comment().split('\t').find_map(|p| p.trim().strip_prefix("file:"));
            let name = app.asset.trim_end_matches(['-', '.']);
            if ['-', '.'].iter().any(|c| named == Some(format!("{name}{c}{}.exe", r.version).as_str())) {
                Ok(())
            } else {
                Err(bad())
            }
        }
        Signed::Ecdsa(blob) => {
            let sig = sig.ok_or_else(bad)?;
            if by_windows(blob, &hash, sig) { Ok(()) } else { Err(bad()) }
        }
    }
}

/// Dōga's and Zakki's signatures name no file. The version inside the setup, which they do cover, has
/// to be the one GitHub claims.
pub fn right_version(app: &App, r: &Release, file: &Path) -> Result<(), Fault> {
    if !matches!(app.signed, Signed::Ecdsa(_)) || crate::installed::file_version(file).is_some_and(|v| numbers(&v) == numbers(&r.version)) {
        Ok(())
    } else {
        Err(refused(tr("The setup isn't the version GitHub says it is, so nothing was run.")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::{find, APPS};

    #[test]
    fn stable_releases_need_three_numbers_and_a_signature_policy() {
        assert!(stable("1.10.0"));
        for s in ["v1.2.3", "1.2", "1.02.3", "1.2.3-rc", "1.2.3.4", "1.2.+3", "1.2.99999999999999999"] {
            assert!(!stable(s), "{s}");
        }
        for app in APPS.iter().chain([&crate::catalog::HUB]) {
            assert!(!matches!(app.signed, Signed::No) && stable(app.least), "{}", app.id);
        }
        let unsigned = App { signed: Signed::No, ..crate::catalog::HUB };
        let r = Release { sha256: format!("{:x}", Sha256::digest(b"sample")), ..Default::default() };
        assert!(verify(&unsigned, &r, b"sample", None).is_err());
    }

    #[test]
    fn a_full_disk_is_said_once_and_before_the_download() {
        let mut tries = 0;
        let mut fails = |problem: Problem| { tries = 0; let r = stubborn([0, 0], || { tries += 1; Err(Fault::new(problem, Detail::None, "x")) }); assert!(r.is_err()); tries };
        assert_eq!([Problem::Disk, Problem::Answer, Problem::Limit, Problem::Refused].map(&mut fails), [1; 4]);
        assert_eq!([Problem::Cut, Problem::Reach, Problem::Web].map(&mut fails), [3; 3]);
        let mut tries = 0;
        assert!(stubborn([0, 0], || { tries += 1; Err(CANCELLED.into()) }).is_err() && tries == 1);
        let mb = 1 << 20;
        let e = room(Some(50 * mb), 120 * mb).unwrap_err();
        assert!(e.is(Problem::Disk) && e.text().contains("240 MB") && e.text().contains("50 MB"), "{}", e.text());
        assert!(room(Some(240 * mb), 120 * mb).is_ok() && room(None, 120 * mb).is_ok());
        assert!(free_space(&std::env::temp_dir()).is_some_and(|n| n > 0));
        assert_eq!(free_space(Path::new(r"C:\no such folder\at all")), None);
    }

    #[test]
    fn versions() {
        assert!(newer("0.10.0", "0.9.9") && newer("v1.0", "0.9.9") && newer("2.1.3", "2.1"));
        assert!(!newer("0.5.1", "0.5.1") && !newer("0.5.1", "0.5.1.0") && !newer("junk", "0.0.1"));
    }

    #[test]
    fn only_real_setups_are_taken() {
        let app = find("kanade").unwrap();
        let there = "https://github.com/invictus-1/Kanade/releases/download/v9.2.1/k.exe";
        let make = |name: &str, url: &str| {
            serde_json::json!({"tag_name": "v9.2.1", "assets": [
                {"name": "Kanade.Setup.9.2.1.Offline.exe", "browser_download_url": there, "size": 9},
                {"name": name, "browser_download_url": url, "size": 5, "digest": "sha256:AB"}]})
        };
        let get = |name: &str, url: &str| parse(app, "invictus-1/Kanade", &make(name, url));
        let good = get("Kanade.Setup.9.2.1.exe", there).unwrap();
        assert_eq!((good.version.as_str(), good.size, good.sha256.as_str()), ("9.2.1", 5, "ab"));
        assert!(get("Kanade.Setup.9.2.1.exe", "https://example.com/k.exe").is_err());
        assert!(get(r"Kanade.Setup.\..\x.exe", there).is_err());
        let mut old = make("Kanade.Setup.0.2.1.exe", there);
        old["tag_name"] = "v0.2.1".into();
        assert!(parse(app, "invictus-1/Kanade", &old).unwrap_err().text().contains("too old"));
    }

    /// The setup tools/build.ps1 just made is one Seikatsu would accept. The build runs this.
    #[test]
    #[ignore]
    fn own_setup() {
        let version = env!("CARGO_PKG_VERSION");
        let file = format!("Seikatsu-Setup-{version}.exe");
        let data = std::fs::read(format!("../dist/{file}")).unwrap();
        let sig = std::fs::read(format!("../dist/{file}.sig")).unwrap();
        let sha256 = Sha256::digest(&data).iter().map(|b| format!("{b:02x}")).collect();
        let r = Release { version: version.into(), file, sha256, ..Default::default() };
        verify(&crate::catalog::HUB, &r, &data, Some(&sig)).unwrap();
        assert!(verify(&crate::catalog::HUB, &r, &data, None).is_err());
    }

    #[test]
    fn round_two_download_reserves_a_new_file_and_retries_in_place() {
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let path = std::env::temp_dir().join(format!("seikatsu-{}-{stamp}.test", std::process::id()));
        let mut out = new_download(&path).ok().unwrap();
        out.write_all(b"first attempt").unwrap();
        assert!(new_download(&path).is_err());
        assert_eq!(out.metadata().unwrap().len(), 13);
        restart(&mut out).unwrap();
        out.write_all(b"second").unwrap();
        drop(out);
        assert!(new_download(&path).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"second");
    }

    /// Downloads every app's real setup and checks it, running nothing:
    /// cargo test --release live -- --ignored --nocapture (SEIKATSU_LIVE=honryuu: only that app)
    #[test]
    #[ignore]
    fn live() {
        let dir = std::env::temp_dir().join(format!("seikatsu-live-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut failed = 0;
        let only = std::env::var("SEIKATSU_LIVE").ok();
        for app in APPS.iter().filter(|a| a.repo.is_some() && only.as_deref().is_none_or(|o| o == a.id)) {
            let r = latest(app).unwrap();
            let file = dir.join(&r.file);
            download(&r, new_download(&file).unwrap(), |_| true).unwrap();
            let mut data = std::fs::read(&file).unwrap();
            let sig = if matches!(app.signed, Signed::No) { None } else { Some(signature(&r).unwrap()) };
            let ok = verify(app, &r, &data, sig.as_deref()).and_then(|()| right_version(app, &r, &file));
            // A real setup that is called a newer one.
            let posing = Release { version: "99.0.0".into(), ..r.clone() };
            let caught = verify(app, &posing, &data, sig.as_deref()).and_then(|()| right_version(app, &posing, &file)).is_err();
            data[1000] ^= 1;
            // Even if GitHub's checksum were changed to match, the signature has to catch it.
            let matching = Release { sha256: Sha256::digest(&data).iter().map(|b| format!("{b:02x}")).collect(), ..r.clone() };
            let refused = verify(app, &r, &data, sig.as_deref()).is_err();
            let by_signature = verify(app, &matching, &data, sig.as_deref()).is_err();
            println!("{:9} {:7} {:28} {ok:?}  tampered refused: {refused}, by signature alone: {by_signature}, posing as newer refused: {caught}", app.id, r.version, r.file);
            failed += (ok.is_err() || !refused || (!(by_signature && caught) && !matches!(app.signed, Signed::No))) as i32;
        }
        std::fs::remove_dir_all(dir).unwrap();
        assert_eq!(failed, 0);
    }
}
