//! The rotator's own window: open while rotator control is on, and placed
//! where it was last left.

use crate::commands::AppState;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder, Window, WindowEvent};

pub const LABEL: &str = "rotator";
const FILE: &str = "rotator-window.json";
const DEFAULT_SIZE: (f64, f64) = (320.0, 470.0);

/// Window position and inner size, in logical pixels.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Place {
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub width: f64,
    pub height: f64,
}

pub struct Placement {
    path: PathBuf,
    place: Mutex<Option<Place>>,
}

impl Placement {
    pub fn load(files_dir: &Path) -> Self {
        let path = files_dir.join(FILE);
        let place = std::fs::read_to_string(&path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok());
        Placement { path, place: Mutex::new(place) }
    }

    pub fn save(&self) {
        if let Some(p) = *self.place.lock().unwrap()
            && let Ok(text) = serde_json::to_string_pretty(&p)
        {
            let _ = std::fs::write(&self.path, text);
        }
    }

    fn update(&self, f: impl FnOnce(&mut Place)) {
        let mut guard = self.place.lock().unwrap();
        let p = guard.get_or_insert(Place { x: None, y: None, width: DEFAULT_SIZE.0, height: DEFAULT_SIZE.1 });
        f(p);
    }
}

/// Open the window, or bring it forward if `focus` and it is already open.
pub fn open(app: &AppHandle, focus: bool) -> Result<(), String> {
    if let Some(w) = app.get_webview_window(LABEL) {
        if focus {
            let _ = w.unminimize();
            let _ = w.show();
            let _ = w.set_focus();
        }
        return Ok(());
    }
    let place = *app.state::<AppState>().rotator_place.place.lock().unwrap();
    let (width, height) = place.map_or(DEFAULT_SIZE, |p| (p.width, p.height));
    let mut b = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("rotator".into()))
        .title("OpenVKCL Rotator")
        .inner_size(width, height)
        .min_inner_size(240.0, 360.0)
        .focused(focus);
    if let Some(Place { x: Some(x), y: Some(y), .. }) = place {
        b = b.position(x, y);
    }
    if let Some(main) = app.get_webview_window("main") {
        b = b.parent(&main).map_err(|e| e.to_string())?;
    }
    b.build().map_err(|e| e.to_string())?;
    Ok(())
}

pub fn close(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(LABEL) {
        let _ = w.close();
    }
}

/// Remembers where the rotator window is moved and sized to, and ends the
/// app when the main window closes, rather than leaving the rotator open alone.
pub fn on_window_event(window: &Window, event: &WindowEvent) {
    let app = window.app_handle();
    match window.label() {
        "main" => {
            if let WindowEvent::Destroyed = event {
                app.exit(0);
            }
        }
        LABEL => {
            let state = app.state::<AppState>();
            let scale = window.scale_factor().unwrap_or(1.0);
            match event {
                WindowEvent::Moved(p) => {
                    let p = p.to_logical::<f64>(scale);
                    state.rotator_place.update(|place| {
                        place.x = Some(p.x);
                        place.y = Some(p.y);
                    });
                }
                // A minimised window reports a tiny or zero size.
                WindowEvent::Resized(s) if s.width >= 100 && s.height >= 100 => {
                    let s = s.to_logical::<f64>(scale);
                    state.rotator_place.update(|place| {
                        place.width = s.width;
                        place.height = s.height;
                    });
                }
                WindowEvent::Destroyed => state.rotator_place.save(),
                _ => {}
            }
        }
        _ => {}
    }
}
