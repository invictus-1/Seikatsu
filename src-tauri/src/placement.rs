// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

//! Windows keeps the normal rectangle even while the hub is minimized or maximized.
use crate::{save, Hub};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Manager, Monitor, WebviewWindow};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

static SHOWN: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Place {
    screen: Option<String>,
    x: i32, y: i32, width: i32, height: i32,
    minimized: bool, maximized: bool,
}

struct Area {
    name: Option<String>,
    x: i32, y: i32, width: i32, height: i32, scale: f64,
}

impl Area {
    fn new(m: &Monitor) -> Self {
        // WINDOWPLACEMENT uses workspace coordinates. Do not add a left or top taskbar twice.
        let size = m.work_area().size;
        Self { name: m.name().cloned(), x: m.position().x, y: m.position().y,
            width: size.width as i32, height: size.height as i32, scale: m.scale_factor() }
    }

    fn usable(&self) -> bool {
        self.width > 0 && self.height > 0 && self.scale.is_finite() && self.scale > 0.0
    }

    fn contains(&self, p: &Place) -> bool {
        self.usable() && p.screen == self.name && p.width > 0 && p.height > 0 &&
            p.x >= self.x && p.y >= self.y &&
            i64::from(p.x) + i64::from(p.width) <= i64::from(self.x) + i64::from(self.width) &&
            i64::from(p.y) + i64::from(p.height) <= i64::from(self.y) + i64::from(self.height)
    }

    fn fit(&self, old: Option<&Place>) -> (Place, f64) {
        let scale = self.scale.min(self.width as f64 / 980.).min(self.height as f64 / 660.);
        let dim = |size: i32, min: f64, limit| size.max((min * scale).ceil() as i32).min(limit);
        let width = dim(old.map_or((1200. * scale) as i32, |p| p.width), 980., self.width);
        let height = dim(old.map_or((780. * scale) as i32, |p| p.height), 660., self.height);
        let pos = old.filter(|p| self.contains(p));
        let x = pos.map_or(self.x + (self.width - width) / 2, |p| p.x.min(self.x + self.width - width));
        let y = pos.map_or(self.y + (self.height - height) / 2, |p| p.y.min(self.y + self.height - height));
        (Place { screen: self.name.clone(), x, y, width, height,
            minimized: old.is_some_and(|p| p.minimized), maximized: old.is_some_and(|p| p.maximized) }, scale)
    }
}

fn current(w: &WebviewWindow) -> Option<WINDOWPLACEMENT> {
    let mut p: WINDOWPLACEMENT = unsafe { std::mem::zeroed() };
    p.length = std::mem::size_of_val(&p) as u32;
    (unsafe { GetWindowPlacement(w.hwnd().ok()?.0.cast(), &mut p) } != 0).then_some(p)
}

pub fn remember(app: &AppHandle) {
    let Some(w) = app.get_webview_window("main") else { return };
    let Some(p) = current(&w) else { return };
    if !SHOWN.load(Ordering::Acquire) || p.showCmd == SW_HIDE as u32 { return; }
    let rect = p.rcNormalPosition;
    let mut saved = Place {
        screen: w.current_monitor().ok().flatten().and_then(|m| m.name().cloned()),
        x: rect.left, y: rect.top, width: rect.right.saturating_sub(rect.left), height: rect.bottom.saturating_sub(rect.top),
        minimized: p.showCmd == SW_SHOWMINIMIZED as u32,
        maximized: p.showCmd == SW_SHOWMAXIMIZED as u32 || p.flags & WPF_RESTORETOMAXIMIZED != 0,
    };
    // A minimized HWND can report the primary screen. Use its normal rectangle.
    for area in w.available_monitors().unwrap_or_default().iter().map(Area::new) {
        let mut candidate = saved.clone();
        candidate.screen = area.name.clone();
        if area.contains(&candidate) {
            saved = candidate;
            break;
        }
    }
    let hub = app.state::<Hub>();
    let mut prefs = hub.prefs.lock().unwrap();
    if prefs.protected || prefs.place.as_ref() == Some(&saved) { return; }
    let on_disk = crate::Prefs::from_file(std::fs::read(crate::data_dir().join("settings.json")));
    if on_disk.protected { return; }
    prefs.place = Some(saved);
    save("settings.json", &*prefs);
}

fn restore(w: &WebviewWindow) -> Option<()> {
    let old = w.state::<Hub>().prefs.lock().unwrap().place.clone();
    let area = w.available_monitors().ok()?.iter().map(Area::new)
        .find(|a| old.as_ref().is_some_and(|p| a.contains(p)))
        .or_else(|| w.primary_monitor().ok().flatten().as_ref().map(Area::new).filter(Area::usable))?;
    let (p, scale) = area.fit(old.as_ref());
    let mut native = current(w)?;
    let hwnd = w.hwnd().ok()?;
    let _ = w.set_min_size(Some(tauri::PhysicalSize::new((980. * scale).round() as u32, (660. * scale).round() as u32)));
    if scale < area.scale { let _ = w.set_zoom(scale / area.scale); }
    native.rcNormalPosition = windows_sys::Win32::Foundation::RECT {
        left: p.x, top: p.y, right: p.x + p.width, bottom: p.y + p.height,
    };
    native.showCmd = opening(&p);
    native.flags = 0;
    if unsafe { SetWindowPlacement(hwnd.0.cast(), &native) } == 0 { return None; }
    // SetWindowPlacement shows the window behind Tauri's back. Without show(), Tauri still counts it as hidden, and
    // the next start's unminimize() hides it again (1.0.0: minimize, start again, the window vanished).
    let _ = w.show();
    let _ = w.set_focus();
    Some(())
}

/// Suite rule (Chris, 2026-12-15): only a start with Windows may bring an app back minimized. Seikatsu never starts
/// with Windows, so it always opens restored, or maximized if it was maximized before it was minimized.
fn opening(p: &Place) -> u32 {
    (if p.maximized { SW_SHOWMAXIMIZED } else { SW_SHOWNORMAL }) as u32
}

/// The page and its slow-start fallback share one reveal. Never unminimize on the timer.
#[tauri::command]
pub fn reveal(window: WebviewWindow, mode: tauri::State<crate::setup::Mode>) {
    if *mode == crate::setup::Mode::Hub { show(&window); }
}

pub fn show(w: &WebviewWindow) {
    if !SHOWN.swap(true, Ordering::AcqRel) && restore(w).is_none() {
        let _ = w.show();
    }
}

/// Another program can hide the window behind Tauri's back. Tauri still counts it as shown then, and its show() does nothing.
pub fn unhide(w: &WebviewWindow) {
    if let Ok(h) = w.hwnd() {
        unsafe { if IsWindowVisible(h.0.cast()) == 0 { ShowWindow(h.0.cast(), SW_SHOW); } }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_two_window_remembers_negative_screen_and_both_states() {
        let left = Area { name: Some("Left".into()), x: -1920, y: 0, width: 1920, height: 1040, scale: 1. };
        let saved = Place { screen: left.name.clone(), x: -1600, y: 100, width: 1200, height: 800, minimized: true, maximized: true };
        assert_eq!(left.fit(Some(&saved)).0, saved);
        let main = Area { name: Some("Main".into()), x: 0, ..left };
        assert!(!main.contains(&saved));
        let (next, _) = main.fit(Some(&saved));
        assert!(main.contains(&next) && next.minimized && next.maximized);
        assert_eq!((next.x, next.y), (360, 120));
    }

    #[test]
    fn a_hub_quit_while_minimized_opens_restored_or_maximized() {
        let area = Area { name: Some("Main".into()), x: 0, y: 0, width: 1920, height: 1040, scale: 1. };
        let mut quit = Place { screen: area.name.clone(), x: 100, y: 80, width: 1200, height: 800, minimized: true, maximized: false };
        let (next, _) = area.fit(Some(&quit));
        assert_eq!(opening(&next), SW_SHOWNORMAL as u32);
        assert_eq!((next.x, next.y, next.width, next.height), (100, 80, 1200, 800));
        quit.maximized = true;
        assert_eq!(opening(&area.fit(Some(&quit)).0), SW_SHOWMAXIMIZED as u32);
        quit.minimized = false;
        assert_eq!(opening(&area.fit(Some(&quit)).0), SW_SHOWMAXIMIZED as u32);
    }

    #[test]
    fn round_two_window_bounds_damaged_data_and_fits_scaled_screens() {
        let mut area = Area { name: None, x: 0, y: 0, width: 1920, height: 1080, scale: 1.5 };
        let mut p = area.fit(None).0;
        p.x = i32::MAX;
        p.height = i32::MIN;
        p.width = i32::MAX;
        assert!(!area.contains(&p));
        let next = area.fit(Some(&p)).0;
        assert!(area.contains(&next));
        assert_eq!((next.width, next.height), (1920, 990));
        area.width = 960;
        area.height = 600;
        let (tiny, scale) = area.fit(Some(&p));
        assert!(area.contains(&tiny) && scale < 1.);
        assert_eq!(tiny.height, 600);
    }
}
