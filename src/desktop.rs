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
    use slint::Model;
    let keys = ui
        .get_key_labels()
        .iter()
        .map(|s| s.to_string())
        .collect::<String>();
    let result = (|| -> std::io::Result<()> {
        let f = prefs().ok_or(std::io::ErrorKind::NotFound)?;
        std::fs::create_dir_all(f.parent().unwrap())?;
        let json = serde_json::json!({"hideEdge":ui.get_hide_edge(),"keys":keys,"welcome":!ui.get_first_run(),"capacity":ui.get_capacity(),"a":ui.get_group_a().to_string(),"b":ui.get_group_b().to_string(),"c":ui.get_group_c().to_string(),"clipKey":ui.get_clip_key(),"autoCheck":ui.get_auto_check(),"modifier":ui.get_modifier(),"startup":ui.get_startup(),"snap":ui.get_snap(),"autoMini":ui.get_auto_mini(),"remember":ui.get_remember(),"closeTray":ui.get_close_tray(),"follow":ui.get_follow_theme(),"top":ui.get_top(),"encrypted":ui.get_encrypted(),"recovery":ui.get_recovery(),"ignored":ui.get_ignored().to_string(),"expire":ui.get_expire(),"shortcut":ui.get_shortcut(),"motion":ui.get_motion(),"language":LANGUAGES[ui.get_language() as usize],"dark":ui.get_dark(),"hotkey":ui.get_hotkey()});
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
fn keys(raw: &str) -> [u8; 7] {
    let mut seen = [false; 10];
    if raw.len() == 7
        && raw
            .bytes()
            .all(|n| n.is_ascii_digit() && !std::mem::replace(&mut seen[(n - b'0') as usize], true))
    {
        raw.as_bytes().try_into().unwrap()
    } else {
        *b"0123456"
    }
}
fn rebind(map: &mut [u8; 7], idx: usize, key: u8) {
    if let Some(old) = map.iter().position(|&v| v == key) {
        map.swap(idx, old)
    } else {
        map[idx] = key
    }
}
#[test]
fn shortcuts_are_unique() {
    let mut k = keys("0123456");
    rebind(&mut k, 1, b'5');
    assert_eq!(k, *b"0523416");
    assert_eq!(keys("2222222"), *b"0123456");
}
pub fn setup(ui: &AppWindow) {
    let settings: serde_json::Value = prefs()
        .and_then(|f| std::fs::read(f).ok())
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    let settings = if cfg!(debug_assertions) && std::env::var_os("NUVRA_TEST_SNAPSHOTS").is_some() {
        serde_json::Value::Null
    } else {
        settings
    };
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
    let map = std::rc::Rc::new(std::cell::Cell::new(keys(
        settings["keys"].as_str().unwrap_or(""),
    )));
    let labels = |map: [u8; 7]| {
        slint::ModelRc::new(slint::VecModel::from(
            map.into_iter()
                .map(|v| slint::SharedString::from((v as char).to_string()))
                .collect::<Vec<_>>(),
        ))
    };
    ui.set_key_labels(labels(map.get()));
    ui.set_key_choice(i32::from(map.get()[0] - b'0'));
    let hot = map.clone();
    ui.on_destination(move |s| {
        hot.get()
            .iter()
            .position(|key| s.as_bytes() == [*key])
            .map_or(-1, |idx| [0, 1, 2, 3, 4, 5, 8][idx])
    });
    let weak = ui.as_weak();
    ui.on_remap(move |i, key| {
        let Some(w) = weak.upgrade() else { return };
        if !(0..7).contains(&i) {
            return;
        }
        let mut m = map.get();
        w.set_key_action(i);
        if (0..10).contains(&key) {
            rebind(&mut m, i as usize, b'0' + key as u8);
            map.set(m);
            w.set_key_labels(labels(m));
            save(&w);
        }
        w.set_key_choice(i32::from(m[i as usize] - b'0'));
    });
    ui.set_first_run(!testing && settings.is_null());
    ui.set_windows(cfg!(windows));
    ui.set_platform(
        match std::env::consts::OS {
            "windows" => "Windows",
            "macos" => "macOS",
            "linux" => "Linux",
            os => os,
        }
        .into(),
    );
    ui.set_custom_frame(cfg!(windows));
    if testing && std::env::var_os("NUVRA_WELCOME").is_some() {
        ui.set_first_run(true);
    }
    let weak = ui.as_weak();
    ui.on_frame(move |op| {
        if let Some(ui) = weak.upgrade() {
            let w = ui.window();
            match op {
                0 => {
                    let _ = w.with_winit_window(|w| w.drag_window());
                }
                1 => w.set_minimized(true),
                2 => w.set_maximized(!w.is_maximized()),
                _ => {
                    if ui.get_remember() {
                        geometry(&ui, true);
                    }
                    if ui.get_close_tray() && ui.get_tray() {
                        ui.invoke_hide_to_tray();
                        if ui.get_tray() {
                            return;
                        }
                    }
                    ui.invoke_exit_app();
                }
            }
        }
    });
    ui.set_capacity(settings["capacity"].as_u64().unwrap_or(1).min(3) as i32);
    ui.set_group_a(settings["a"].as_str().unwrap_or("A").into());
    ui.set_group_b(settings["b"].as_str().unwrap_or("B").into());
    ui.set_group_c(settings["c"].as_str().unwrap_or("C").into());
    ui.set_clip_key(flag("clipKey"));
    ui.set_auto_check(flag("autoCheck"));
    ui.set_close_tray(flag("closeTray"));
    ui.set_follow_theme(flag("follow"));
    ui.set_top(flag("top"));
    ui.set_snap(flag("snap"));
    ui.set_hide_edge(flag("hideEdge"));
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
            #[cfg(windows)]
            win::watch_drags(&ui);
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
        if ui.get_tucked() {
            reveal(&ui);
        }
        let mini = !ui.get_compact();
        if mini {
            restore.set(w.size().to_logical(w.scale_factor()));
        }
        ui.set_quick(false);
        ui.set_compact(mini);
        if !mini {
            ui.set_clips_only(false);
        }
        w.set_size(if mini {
            slint::LogicalSize::new(414., if ui.get_clips_only() { 480. } else { 314. })
        } else {
            restore.get()
        });
    });
    let sleep = std::rc::Rc::new(slint::Timer::default());
    let last = std::cell::Cell::new(std::time::Instant::now());
    let reset_idle = |ui: &AppWindow, t: &slint::Timer| {
        let weak = ui.as_weak();
        ui.set_sleepy(false);
        t.start(
            slint::TimerMode::SingleShot,
            std::time::Duration::from_secs(30),
            move || {
                if let Some(ui) = weak.upgrade()
                    && ui.get_motion()
                {
                    ui.set_sleepy(true)
                }
            },
        );
    };
    reset_idle(ui, &sleep);
    let tuck = slint::Timer::default();
    ui.window().on_winit_window_event(move |_, e| {
        if let Some(ui) = weak.upgrade() {
            match e {
                WindowEvent::CursorMoved { position, .. } if ui.get_motion() => {
                    if last.get().elapsed().as_millis() >= 30 {
                        let factor = ui.window().scale_factor() as f64;
                        ui.set_gaze_x(((position.x / factor - 56.) / 150.).clamp(-1., 1.) as f32);
                        ui.set_gaze_y(((position.y / factor - 42.) / 100.).clamp(-1., 1.) as f32);
                        reset_idle(&ui, &sleep);
                        last.set(std::time::Instant::now());
                    }
                }
                WindowEvent::KeyboardInput { .. }
                | WindowEvent::MouseInput { .. }
                | WindowEvent::Focused(true)
                    if !ui.get_tucked() =>
                {
                    reset_idle(&ui, &sleep)
                }
                WindowEvent::ThemeChanged(t) if ui.get_follow_theme() => {
                    ui.set_dark(*t == slint::winit_030::winit::window::Theme::Dark)
                }
                WindowEvent::CursorLeft { .. }
                    if ui.get_compact()
                        && ui.get_snap()
                        && ui.get_hide_edge()
                        && !ui.get_clips_only() =>
                {
                    let weak = ui.as_weak();
                    tuck.start(
                        slint::TimerMode::SingleShot,
                        std::time::Duration::from_millis(850),
                        move || {
                            if let Some(ui) = weak.upgrade()
                                && ui.get_compact()
                                && ui.get_snap()
                                && !ui.get_tucked()
                                && !ui.get_clips_only()
                                && ui.get_lift() == 0.
                            {
                                let _ = ui.window().with_winit_window(|w| {
                                    let (Some(m), Ok(p)) =
                                        (w.current_monitor(), w.outer_position())
                                    else {
                                        return;
                                    };
                                    let rect = m.position();
                                    let right = rect.x + m.size().width as i32;
                                    let width = w.outer_size().width as i32;
                                    let left = (p.x - rect.x).abs() < 4;
                                    if !left && (p.x + width - right).abs() >= 4 {
                                        return;
                                    }
                                    // Do not slide onto a neighbouring display.
                                    if w.available_monitors().any(|other| {
                                        let q = other.position();
                                        let size = other.size();
                                        (if left {
                                            q.x + size.width as i32 == rect.x
                                        } else {
                                            q.x == right
                                        }) && p.y < q.y + size.height as i32
                                            && p.y + w.outer_size().height as i32 > q.y
                                    }) {
                                        return;
                                    }
                                    let peek = (34. * w.scale_factor()) as i32;
                                    ui.set_tucked(true);
                                    ui.set_edge_x(p.x);
                                    w.set_outer_position(
                                        slint::winit_030::winit::dpi::PhysicalPosition::new(
                                            if left {
                                                rect.x - width + peek
                                            } else {
                                                right - peek
                                            },
                                            p.y,
                                        ),
                                    );
                                });
                            }
                        },
                    );
                }
                WindowEvent::CursorEntered { .. } | WindowEvent::Focused(true)
                    if ui.get_tucked() =>
                {
                    tuck.stop();
                    reveal(&ui);
                }
                WindowEvent::CursorEntered { .. } => tuck.stop(),
                WindowEvent::Moved(_) if ui.get_compact() && ui.get_snap() && !ui.get_tucked() => {
                    snap(&ui, false)
                }
                WindowEvent::HoveredFile(_) => {
                    tuck.stop();
                    reveal(&ui);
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
                        #[cfg(windows)]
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
fn reveal(ui: &AppWindow) {
    if !ui.get_tucked() {
        return;
    }
    ui.set_tucked(false);
    let _ = ui.window().with_winit_window(|w| {
        if let Ok(p) = w.outer_position() {
            w.set_outer_position(slint::winit_030::winit::dpi::PhysicalPosition::new(
                ui.get_edge_x(),
                p.y,
            ));
        }
    });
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
    use windows_sys::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
    thread_local! {static DRAGS:std::cell::Cell<HWINEVENTHOOK>=const{std::cell::Cell::new(std::ptr::null_mut())};}
    // Only a drag-start notification from Explorer. Never read its data or inputs.
    unsafe extern "system" fn explorer_drag(
        _: HWINEVENTHOOK,
        _: u32,
        hwnd: HWND,
        _: i32,
        _: i32,
        _: u32,
        _: u32,
    ) {
        unsafe {
            let source = if hwnd.is_null() {
                GetForegroundWindow()
            } else {
                GetAncestor(hwnd, GA_ROOT)
            };
            let mut class = [0u16; 64];
            let n = GetClassNameW(source, class.as_mut_ptr(), 64);
            if n <= 0
                || !matches!(
                    String::from_utf16_lossy(&class[..n as usize]).as_str(),
                    "CabinetWClass" | "Progman" | "WorkerW"
                )
            {
                return;
            }
        }
        let _ = slint::invoke_from_event_loop(|| {
            UI.with(|cell| {
                if let Some(app) = cell.borrow().as_ref().and_then(|w| w.upgrade())
                    && app.get_auto_mini()
                    && !app.global::<crate::ToolsBridge>().get_capturing()
                    && !app.get_first_run()
                {
                    reveal(&app);
                    if !app.get_compact() {
                        app.invoke_toggle_compact();
                    }
                    let _ = app.window().with_winit_window(|w| w.set_visible(true));
                }
            })
        });
    }
    pub fn watch_drags(ui: &AppWindow) {
        unsafe {
            if !ui.get_auto_mini() {
                let old = DRAGS.replace(std::ptr::null_mut());
                if !old.is_null() {
                    UnhookWinEvent(old);
                }
            } else if DRAGS.get().is_null() {
                DRAGS.set(SetWinEventHook(
                    EVENT_SYSTEM_DRAGDROPSTART,
                    EVENT_SYSTEM_DRAGDROPSTART,
                    std::ptr::null_mut(),
                    Some(explorer_drag),
                    0,
                    0,
                    WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
                ));
            }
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
            if msg == WM_NCHITTEST && IsZoomed(hwnd) == 0 {
                let mut rect = RECT::default();
                if GetWindowRect(hwnd, &mut rect) != 0 {
                    let x = l as i16 as i32;
                    let y = (l >> 16) as i16 as i32;
                    let edge = match (
                        x < rect.left + 5,
                        x >= rect.right - 5,
                        y < rect.top + 5,
                        y >= rect.bottom - 5,
                    ) {
                        (true, _, true, _) => HTTOPLEFT,
                        (true, _, _, true) => HTBOTTOMLEFT,
                        (_, true, true, _) => HTTOPRIGHT,
                        (_, true, _, true) => HTBOTTOMRIGHT,
                        (true, _, _, _) => HTLEFT,
                        (_, true, _, _) => HTRIGHT,
                        (_, _, true, _) => HTTOP,
                        (_, _, _, true) => HTBOTTOM,
                        _ => 0,
                    };
                    if edge != 0 {
                        return edge as isize;
                    }
                }
            }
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
                                if app.get_clip_key() {
                                    app.invoke_clip_popup();
                                } else {
                                    app.invoke_activate();
                                }
                            }
                        })
                    });
                }
                return 0;
            }
            if msg == WM_NCDESTROY {
                let old = DRAGS.replace(std::ptr::null_mut());
                if !old.is_null() {
                    UnhookWinEvent(old);
                }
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
            watch_drags(ui);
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
