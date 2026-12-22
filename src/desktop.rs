use crate::AppWindow;
use slint::{
    ComponentHandle,
    winit_030::{EventResult, WinitWindowAccessor, winit::event::WindowEvent},
};
use std::path::PathBuf;

pub(crate) fn prefs() -> Option<PathBuf> {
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
        let json = serde_json::json!({"modifier":ui.get_modifier(),"startup":ui.get_startup(),"snap":ui.get_snap(),"autoMini":ui.get_auto_mini(),"remember":ui.get_remember(),"closeTray":ui.get_close_tray(),"follow":ui.get_follow_theme(),"top":ui.get_top(),"encrypted":ui.get_encrypted(),"recovery":ui.get_recovery(),"ignored":ui.get_ignored().to_string(),"expire":ui.get_expire(),"shortcut":ui.get_shortcut(),"motion":ui.get_motion(),"language":LANGUAGES[ui.get_language() as usize],"dark":ui.get_dark(),"hotkey":ui.get_hotkey()});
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
    let testing = cfg!(debug_assertions) && std::env::var_os("NUVRA_TEST_SNAPSHOTS").is_some();
    let flag = |key: &str| !testing && settings[key].as_bool().unwrap_or(false);
    ui.set_close_tray(flag("closeTray"));
    ui.set_follow_theme(flag("follow"));
    ui.set_top(flag("top"));
    ui.set_snap(flag("snap"));
    ui.set_auto_mini(flag("autoMini"));
    ui.set_remember(flag("remember"));
    ui.set_encrypted(flag("encrypted"));
    ui.set_recovery(flag("recovery"));
    ui.set_ignored(settings["ignored"].as_str().unwrap_or("").into());
    ui.set_expire(settings["expire"].as_u64().unwrap_or(0).min(4) as i32);
    ui.set_modifier(settings["modifier"].as_u64().unwrap_or(0).min(2) as i32);
    ui.set_shortcut(settings["shortcut"].as_u64().unwrap_or(0).min(35) as i32);
    let weak = ui.as_weak();
    ui.on_exit_app(move || {
        if let Some(ui) = weak.upgrade()
            && ui.get_remember()
            && !ui.get_compact()
        {
            geometry(&ui, true);
        }
        let _ = slint::quit_event_loop();
    });
    #[cfg(windows)]
    crate::update::setup(ui);
    let weak = ui.as_weak();
    ui.on_snap_edge(move || {
        if let Some(ui) = weak.upgrade() {
            snap(&ui, true);
        }
    });
    let weak = ui.as_weak();
    ui.window().on_close_requested(move || {
        if let Some(ui) = weak.upgrade() {
            let tools = ui.global::<crate::ToolsBridge>();
            if tools.get_capturing() {
                tools.invoke_finish_snip(false);
                return slint::CloseRequestResponse::KeepWindowShown;
            }
            if ui.get_remember() && !ui.get_compact() {
                geometry(&ui, true);
            }
            if ui.get_close_tray() && ui.get_tray() {
                ui.invoke_hide_to_tray();
                if ui.get_tray() {
                    return slint::CloseRequestResponse::KeepWindowShown;
                }
            }
        }
        slint::CloseRequestResponse::HideWindow
    });
    ui.set_motion(settings["motion"].as_bool().unwrap_or(true));
    ui.set_dark(settings["dark"].as_bool().unwrap_or(false));
    let weak = ui.as_weak();
    ui.on_save_theme(move || {
        if let Some(ui) = weak.upgrade() {
            if ui.get_follow_theme() {
                system_theme(&ui);
            }
            if !ui.get_remember() {
                if let Some(file) = prefs() {
                    let _ = std::fs::remove_file(file.with_file_name("window.json"));
                }
            }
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
                WindowEvent::ThemeChanged(t) if ui.get_follow_theme() => {
                    ui.set_dark(*t == slint::winit_030::winit::window::Theme::Dark)
                }
                WindowEvent::Moved(_) if ui.get_compact() && ui.get_snap() => snap(&ui, false),
                WindowEvent::HoveredFile(_) => {
                    if ui.get_auto_mini() && !ui.get_compact() {
                        ui.invoke_toggle_compact();
                    }
                    ui.invoke_motion_event(1);
                }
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
                    Ok(_) => {
                        if ui.get_follow_theme() {
                            system_theme(&ui);
                        }
                        if ui.get_remember() {
                            geometry(&ui, false);
                        }
                        win::install(
                            &ui,
                            !testing && settings["hotkey"].as_bool().unwrap_or(false),
                        );
                    }
                    Err(e) => ui.set_pref_note(e.to_string().into()),
                }
            }
        });
    }
}

fn system_theme(ui: &AppWindow) {
    if let Some(Some(t)) = ui.window().with_winit_window(|w| w.theme()) {
        ui.set_dark(t == slint::winit_030::winit::window::Theme::Dark)
    }
}
fn snap(ui: &AppWindow, force: bool) {
    let _ = ui.window().with_winit_window(|w| {
        let (Some(m), Ok(p)) = (w.current_monitor(), w.outer_position()) else {
            return;
        };
        let a = m.position();
        let b = a.x + m.size().width as i32 - w.outer_size().width as i32;
        let x = if (p.x - a.x).abs() < (p.x - b).abs() {
            a.x
        } else {
            b
        };
        if x != p.x && (force || (x - p.x).abs() < 18) {
            w.set_outer_position(slint::winit_030::winit::dpi::PhysicalPosition::new(x, p.y));
        }
    });
}
fn geometry(ui: &AppWindow, write: bool) {
    let Some(path) = prefs().map(|p| p.with_file_name("window.json")) else {
        return;
    };
    let _ = ui.window().with_winit_window(|w| {
        if write {
            if let Ok(p) = w.outer_position()
                && !w.is_minimized().unwrap_or(false)
                && !w.is_maximized()
            {
                let s = w.inner_size();
                let _ = std::fs::write(
                    path,
                    serde_json::json!([p.x, p.y, s.width, s.height]).to_string(),
                );
            }
        } else if let Ok(bytes) = std::fs::read(path)
            && let Ok([x, y, a, b]) = serde_json::from_slice::<[i32; 4]>(&bytes)
        {
            for m in w.available_monitors() {
                let p = m.position();
                let s = m.size();
                if x >= p.x
                    && y >= p.y
                    && x < p.x + s.width as i32 - 100
                    && y < p.y + s.height as i32 - 60
                    && a > 0
                    && b > 0
                {
                    w.set_outer_position(slint::winit_030::winit::dpi::PhysicalPosition::new(x, y));
                    let _ = w.request_inner_size(slint::winit_030::winit::dpi::PhysicalSize::new(
                        (a as u32).min(s.width),
                        (b as u32).min(s.height),
                    ));
                    break;
                }
            }
        }
    });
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
    fn startup(change: Option<bool>) -> Result<bool, ()> {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::System::Registry::*;
        let path = windows_sys::core::w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
        let name = windows_sys::core::w!("Nuvra");
        let exe = std::env::current_exe().map_err(|_| ())?;
        let value: Vec<u16> = std::ffi::OsStr::new(&format!("\"{}\"", exe.display()))
            .encode_wide()
            .chain([0])
            .collect();
        let mut buf = [0u16; 1024];
        let mut n = 2048u32;
        unsafe {
            let rc = RegGetValueW(
                HKEY_CURRENT_USER,
                path,
                name,
                RRF_RT_REG_SZ,
                std::ptr::null_mut(),
                buf.as_mut_ptr().cast(),
                &mut n,
            );
            let ours = rc == 0 && buf.get(..n as usize / 2) == Some(value.as_slice());
            let Some(on) = change else { return Ok(ours) };
            if ours == on {
                return Ok(on);
            }
            if rc != 2 && !ours {
                return Err(());
            }
            let mut key = std::ptr::null_mut();
            if RegOpenKeyExW(HKEY_CURRENT_USER, path, 0, KEY_SET_VALUE, &mut key) != 0 {
                return Err(());
            }
            let rc = if on {
                RegSetValueExW(
                    key,
                    name,
                    0,
                    REG_SZ,
                    value.as_ptr().cast(),
                    (value.len() * 2) as u32,
                )
            } else {
                RegDeleteValueW(key, name)
            };
            RegCloseKey(key);
            if rc == 0 { Ok(on) } else { Err(()) }
        }
    }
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
            if msg == WM_ACTIVATE && w & 0xffff != 0 {
                crate::native::previous(l);
            }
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
                    [
                        MOD_CONTROL | MOD_ALT,
                        MOD_CONTROL | MOD_SHIFT,
                        MOD_ALT | MOD_SHIFT,
                    ][ui.get_modifier() as usize]
                        | MOD_NOREPEAT,
                    b"NQJKVXABCDEFGHILMOPRSTUWYZ0123456789"[ui.get_shortcut() as usize] as u32,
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
        let weak = ui.as_weak();
        ui.set_startup(startup(None).unwrap_or(false));
        ui.on_set_startup(move |value| {
            if let Some(ui) = weak.upgrade() {
                if let Ok(v) = startup(Some(value)) {
                    ui.set_startup(v);
                    save(&ui)
                } else {
                    ui.set_pref_note("Could not save preferences.".into());
                    ui.react(34);
                }
            }
        });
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
        let weak = ui.as_weak();
        ui.on_hide_to_tray(move || unsafe {
            // Never hide if Explorer restarted and discarded our restore icon.
            if Shell_NotifyIconW(NIM_MODIFY, &data(hwnd)) != 0 {
                ShowWindow(hwnd, SW_HIDE);
            } else if let Some(ui) = weak.upgrade() {
                ui.set_tray(false);
            }
        });
    }
}
