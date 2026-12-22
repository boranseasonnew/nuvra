use crate::AppWindow;
use slint::{
    ComponentHandle,
    winit_030::{EventResult, WinitWindowAccessor, winit::event::WindowEvent},
};
use std::path::PathBuf;

fn prefs() -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA")
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME"))
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("Nuvra").join("preferences.json"))
}
fn save(ui: &AppWindow) {
    let result = (|| -> std::io::Result<()> {
        let f = prefs().ok_or(std::io::ErrorKind::NotFound)?;
        std::fs::create_dir_all(f.parent().unwrap())?;
        let json = serde_json::json!({"shortcut":ui.get_shortcut(),"motion":ui.get_motion(),"language":LANGUAGES[ui.get_language() as usize],"dark":ui.get_dark(),"hotkey":ui.get_hotkey()});
        std::fs::write(f, json.to_string())
    })();
    ui.react(if result.is_err() { 34 } else { 33 });
    ui.set_pref_note(
        if result.is_err() {
            "Could not save preferences."
        } else {
            "Preferences saved."
        }
        .into(),
    );
}
pub(crate) const LANGUAGES: [&str; 22] = [
    "en", "tr", "de", "fr", "es", "it", "pt-BR", "nl", "pl", "uk", "ru", "cs", "sv", "id", "ar",
    "hi", "ja", "ko", "zh-CN", "zh-TW", "vi", "th",
];
pub(crate) fn select_language(ui: &AppWindow, index: usize) {
    if let Some(code) = LANGUAGES.get(index) {
        if slint::select_bundled_translation(code).is_ok() {
            ui.set_language(index as i32)
        } else {
            ui.set_pref_note("Translation unavailable.".into())
        }
    }
}
pub fn setup(ui: &AppWindow) {
    let settings: serde_json::Value = prefs()
        .and_then(|f| std::fs::read(f).ok())
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    let index = LANGUAGES
        .iter()
        .position(|s| Some(*s) == settings["language"].as_str())
        .unwrap_or(0);
    select_language(ui, index);
    let weak = ui.as_weak();
    ui.on_switch_language(move |index| {
        if let Some(ui) = weak.upgrade() {
            select_language(&ui, index as usize);
            save(&ui)
        }
    });
    ui.set_shortcut(settings["shortcut"].as_u64().unwrap_or(0).min(5) as i32);
    ui.set_motion(settings["motion"].as_bool().unwrap_or(true));
    ui.set_dark(settings["dark"].as_bool().unwrap_or(false));
    let weak = ui.as_weak();
    ui.on_save_theme(move || {
        if let Some(ui) = weak.upgrade() {
            save(&ui)
        }
    });
    let weak = ui.as_weak();
    let restore = std::cell::Cell::new(slint::LogicalSize::new(1130., 710.));
    let small = ui.as_weak();
    ui.on_toggle_compact(move || {
        let Some(ui) = small.upgrade() else { return };
        let w = ui.window();
        let mini = !ui.get_compact();
        if mini {
            restore.set(w.size().to_logical(w.scale_factor()));
        }
        ui.set_quick(false);
        ui.set_compact(mini);
        w.set_size(if mini {
            slint::LogicalSize::new(414., 314.)
        } else {
            restore.get()
        });
    });
    ui.window().on_winit_window_event(move |_, e| {
        if let Some(ui) = weak.upgrade() {
            match e {
                WindowEvent::HoveredFile(_) => ui.invoke_motion_event(1),
                WindowEvent::HoveredFileCancelled => ui.invoke_motion_event(2),
                WindowEvent::DroppedFile(file) => {
                    ui.invoke_dropped(file.to_string_lossy().as_ref().into())
                }
                _ => {}
            }
        }
        EventResult::Propagate
    });
    #[cfg(windows)]
    {
        let weak = ui.as_weak();
        let _ = slint::spawn_local(async move {
            if let Some(ui) = weak.upgrade() {
                match ui.window().winit_window().await {
                    Ok(_) => win::install(&ui, settings["hotkey"].as_bool().unwrap_or(false)),
                    Err(e) => ui.set_pref_note(e.to_string().into()),
                }
            }
        });
    }
}

#[cfg(windows)]
mod win {
    use super::*;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use std::cell::RefCell;
    use windows_sys::Win32::{
        Foundation::*,
        UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    };
    const TRAY: u32 = WM_APP + 170;
    const KEY: i32 = 0x4e56;
    thread_local! {static UI:RefCell<Option<slint::Weak<AppWindow>>>=const{RefCell::new(None)};}
    fn data(hwnd: HWND) -> NOTIFYICONDATAW {
        NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as _,
            hWnd: hwnd,
            uID: 1,
            ..Default::default()
        }
    }
    // Windows invokes this subclass only on the window's UI thread. No borrowed
    // Rust pointer crosses the native boundary. Defer Slint changes until dispatch ends.
    unsafe extern "system" fn proc(
        hwnd: HWND,
        msg: u32,
        w: WPARAM,
        l: LPARAM,
        id: usize,
        icon: usize,
    ) -> LRESULT {
        unsafe {
            if (msg == WM_HOTKEY && w == KEY as usize) || (msg == TRAY && l as u32 == WM_LBUTTONUP)
            {
                ShowWindow(hwnd, SW_RESTORE);
                SetForegroundWindow(hwnd);
                if msg == WM_HOTKEY {
                    let _ = slint::invoke_from_event_loop(|| {
                        UI.with(|cell| {
                            if let Some(app) = cell.borrow().as_ref().and_then(|x| x.upgrade()) {
                                app.invoke_activate();
                            }
                        })
                    });
                }
                return 0;
            }
            if msg == WM_NCDESTROY {
                Shell_NotifyIconW(NIM_DELETE, &data(hwnd));
                UnregisterHotKey(hwnd, KEY);
                if icon != 0 {
                    DestroyIcon(icon as _);
                }
                RemoveWindowSubclass(hwnd, Some(proc), id);
            }
            DefSubclassProc(hwnd, msg, w, l)
        }
    }
    fn set_key(ui: &AppWindow, hwnd: HWND, enabled: bool) -> bool {
        // HWND belongs to this UI thread for the lifetime of the Slint window.
        let ok = unsafe {
            if enabled {
                RegisterHotKey(
                    hwnd,
                    KEY,
                    MOD_CONTROL | MOD_ALT | MOD_NOREPEAT,
                    b"NQJKVX"[ui.get_shortcut() as usize] as u32,
                )
            } else {
                UnregisterHotKey(hwnd, KEY)
            }
        };
        if ok == 0 {
            ui.react(34);
            ui.set_pref_note("Shortcut unavailable. Another app may already be using it.".into());
            return false;
        }
        ui.set_hotkey(enabled);
        true
    }
    pub fn install(ui: &AppWindow, enabled: bool) {
        let Some(Some(hwnd)) =
            ui.window()
                .with_winit_window(|w| match w.window_handle().ok()?.as_raw() {
                    RawWindowHandle::Win32(h) => Some(h.hwnd.get() as HWND),
                    _ => None,
                })
        else {
            return;
        };
        UI.with(|c| *c.borrow_mut() = Some(ui.as_weak()));
        let bytes = include_bytes!("../assets/nuvra.png");
        // Icon bytes are embedded and live for the entire process.
        unsafe {
            let icon =
                CreateIconFromResourceEx(bytes.as_ptr(), bytes.len() as _, 1, 0x30000, 32, 32, 0);
            if SetWindowSubclass(hwnd, Some(proc), KEY as usize, icon as usize) == 0 {
                ui.set_pref_note(
                    format!(
                        "Windows integration failed: {}",
                        std::io::Error::last_os_error()
                    )
                    .into(),
                );
                if !icon.is_null() {
                    DestroyIcon(icon);
                }
                return;
            }
            ui.set_desktop(true);
            let mut d = data(hwnd);
            d.uFlags = NIF_MESSAGE | NIF_TIP | NIF_ICON;
            d.uCallbackMessage = TRAY;
            d.hIcon = if icon.is_null() {
                LoadIconW(std::ptr::null_mut(), IDI_APPLICATION)
            } else {
                icon
            };
            for (t, c) in d.szTip.iter_mut().zip("Nuvra".encode_utf16()) {
                *t = c;
            }
            ui.set_tray(Shell_NotifyIconW(NIM_ADD, &d) != 0);
        }
        if enabled {
            set_key(ui, hwnd, true);
        }
        let weak = ui.as_weak();
        ui.on_toggle_hotkey(move || {
            if let Some(ui) = weak.upgrade() {
                if set_key(&ui, hwnd, !ui.get_hotkey()) {
                    save(&ui);
                }
            }
        });
        ui.on_hide_to_tray(move || unsafe {
            // Never hide if Explorer restarted and discarded our restore icon.
            if Shell_NotifyIconW(NIM_MODIFY, &data(hwnd)) != 0 {
                ShowWindow(hwnd, SW_HIDE);
            }
        });
    }
}
