#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod canvas;
mod clipboard;
mod desktop;
mod finder;
mod media;
mod motion;
#[cfg(windows)]
mod native;
#[cfg(windows)]
mod signature;
#[cfg(windows)]
mod update;
impl AppWindow {
    fn react(&self, icon: i32) {
        self.invoke_motion_event(10 + icon);
    }
}
mod scan;
mod stash;
mod status;
mod tools;
slint::include_modules!();
use slint::ComponentHandle;

fn main() -> Result<(), slint::PlatformError> {
    #[cfg(windows)]
    let path = std::env::current_exe().ok();
    let window = AppWindow::new()?;
    // On X11 the process must retain ownership after a copy operation.
    #[cfg(target_os = "linux")]
    let _clipboard_owner = arboard::Clipboard::new().ok();
    window.set_version(env!("CARGO_PKG_VERSION").into());
    finder::setup(&window);
    status::setup(&window);
    let flush_canvas = canvas::setup(&window);

    tools::setup(&window);
    scan::setup(&window);
    stash::setup(&window);
    motion::setup(&window);
    desktop::setup(&window);
    if window.get_recovery() {
        window.invoke_sync_canvas();
    }
    clipboard::setup(&window);
    #[cfg(debug_assertions)]
    let _smoke = smoke_test(&window);
    let result = window.run();
    flush_canvas();
    #[cfg(windows)]
    if let Ok(mut closing) = update::INSTALLING.lock() {
        *closing = true;
    }
    #[cfg(windows)]
    if window.get_restarting()
        && window.get_update_state() == 5
        && let Some(path) = path
    {
        drop(window);
        if let Err(e) = update::restart(&path) {
            rfd::MessageDialog::new()
                .set_title("Nuvra")
                .set_description(e.to_string())
                .show();
        }
    }
    result
}

#[cfg(debug_assertions)]
fn smoke_test(window: &AppWindow) -> Option<slint::Timer> {
    let dir = std::env::var_os("NUVRA_TEST_SNAPSHOTS")?;
    if std::env::var_os("NUVRA_TEST_MOTION").is_some() {
        return Some(motion_test(window, dir));
    }
    if std::env::var_os("NUVRA_TEST_LANGS").is_some() {
        return Some(locale_test(window, dir));
    }
    let timer = slint::Timer::default();
    let weak = window.as_weak();
    timer.start(
        slint::TimerMode::Repeated,
        std::time::Duration::from_millis(750),
        move || {
            let Some(ui) = weak.upgrade() else { return };
            let page = ui.get_page();
            let frame = ui.window().take_snapshot().unwrap();
            let path = std::path::Path::new(&dir).join(if ui.get_searching() {
                "finder.png".to_string()
            } else {
                format!("page{page}.png")
            });
            image::save_buffer(
                path,
                frame.as_bytes(),
                frame.width(),
                frame.height(),
                image::ColorType::Rgba8,
            )
            .unwrap();
            if page == 0 {
                ui.set_first_run(false);
                let motion = ui.get_motion();
                ui.set_motion(false);
                ui.invoke_dropped("Cargo.toml".into());
                ui.set_motion(motion);
                use slint::Model;
                assert_eq!(ui.get_files().row_count(), 1);
                ui.invoke_stash(-5);
                assert_eq!(ui.get_files().row_count(), 0);
                ui.set_lift(0.);
                let clips = ui.global::<ClipboardBridge>();
                for t in [
                    "https://github.com/boranseasonnew/nuvra",
                    "#FA935A",
                    "fn main() { println!(\"Nuvra\"); }",
                ] {
                    clips.set_template(t.into());
                    clips.invoke_add_template();
                }
                assert_eq!(clips.get_count(), 3);
                clips.invoke_check(1);
                assert_eq!(clips.get_checked(), 1);
                clips.invoke_bulk(0);
                clips.invoke_inspect(1);
                assert!(clips.get_detail().starts_with("https"));
                clips.invoke_inspect(0);
            }
            if page == 1 {
                ui.set_toast("".into());
                let drawing = ui.global::<CanvasBridge>();
                drawing.set_hand(true);
                let ink = slint::Color::from_rgb_u8(57, 41, 35);
                let accent = slint::Color::from_rgb_u8(213, 86, 69);
                for (tool, x, y, a, b, color, size, label) in [
                    (9, 0.39, 0.08, 0.39, 0.08, ink, 24.0, "A quick idea"),
                    (2, 0.10, 0.39, 0.36, 0.61, ink, 5.0, ""),
                    (4, 0.40, 0.50, 0.60, 0.50, accent, 7.0, ""),
                    (3, 0.64, 0.34, 0.90, 0.66, ink, 5.0, ""),
                    (6, 0.16, 0.45, 0.16, 0.45, ink, 48.0, "Sketch"),
                    (6, 0.71, 0.45, 0.71, 0.45, ink, 48.0, "Share"),
                ] {
                    drawing.set_lettering(label.into());
                    drawing.invoke_draw(0, x, y, tool, color, size);
                    drawing.invoke_draw(2, a, b, tool, color, size);
                }
            }
            if page == 2 {
                // Sample live frames while drawing on both themes. The central
                // band contains paper even on a HiDPI window.
                let drawing = ui.global::<CanvasBridge>();
                for dark in [false, true] {
                    ui.set_dark(dark);
                    let ink = slint::Color::from_rgb_u8(0x42, 0x63, 0xdb);
                    drawing.invoke_draw(0, 0.1, 0.86, 18, ink, 150.);
                    for step in 1..=6 {
                        for i in 0..12 {
                            let x = 0.1 + (step * 12 + i) as f32 / 110.;
                            drawing.invoke_draw(1, x, 0.86 + 0.03 * (x * 20.).sin(), 18, ink, 150.);
                        }
                        let shot = ui.window().take_snapshot().unwrap();
                        let (w, h) = (shot.width() as usize, shot.height() as usize);
                        let white = shot
                            .as_slice()
                            .chunks_exact(w)
                            .skip(h * 4 / 10)
                            .take(h / 5)
                            .flat_map(|row| &row[w / 3..w * 2 / 3])
                            .filter(|p| p.r > 235 && p.g > 235 && p.b > 235)
                            .count();
                        assert!(white > w * h / 60, "paper went dark during stroke");
                        if dark && step == 6 {
                            image::save_buffer(
                                std::path::Path::new(&dir).join("canvas-dark.png"),
                                shot.as_bytes(),
                                shot.width(),
                                shot.height(),
                                image::ColorType::Rgba8,
                            )
                            .unwrap();
                        }
                    }
                    drawing.invoke_draw(3, 0.8, 0.86, 18, ink, 150.);
                }
                ui.set_dark(false);
                let t = ui.global::<ToolsBridge>();
                let logo =
                    slint::Image::load_from_path(std::path::Path::new("assets/nuvra.png")).unwrap();
                t.set_dimensions(
                    format!("{} × {} px", logo.size().width, logo.size().height).into(),
                );
                t.set_filename("nuvra.png".into());
                t.set_pixels(logo.size().width.to_string().into());
                t.set_target_height(logo.size().height.to_string().into());
                t.set_preview(logo);
            }
            if page == 4 {
                let t = ui.global::<ToolsBridge>();
                let original = t.get_source_text();
                let cleaned = t.get_result_text();
                t.invoke_apply_result();
                assert_eq!(t.get_source_text(), cleaned);
                assert!(t.get_result_text().is_empty());
                t.invoke_restore_text();
                assert_eq!(t.get_source_text(), original);
                let motion = ui.get_motion();
                ui.set_motion(false);
                ui.invoke_dropped("assets/nuvra.png".into());
                ui.invoke_dropped("README.md".into());
                ui.invoke_dropped("assets/fonts".into());
                ui.set_motion(motion);
                ui.set_toast("".into());
            }
            if page == 3 {
                let tools = ui.global::<ToolsBridge>();
                tools
                    .set_source_text("https://example.org/ideas?utm_source=share&view=grid".into());
                tools.invoke_count(tools.get_source_text());
                tools.invoke_transform(5);
                assert_eq!(
                    tools.get_result_text().as_str(),
                    "https://example.org/ideas?view=grid"
                );
            }
            if page == 7 {
                let idx = ui.get_section();
                std::fs::copy(
                    std::path::Path::new(&dir).join("page7.png"),
                    std::path::Path::new(&dir).join(format!("section{idx}.png")),
                )
                .unwrap();
                if idx < 5 {
                    ui.set_section(idx + 1);
                    return;
                }
                ui.set_section(0);
                std::fs::copy(
                    std::path::Path::new(&dir).join("section0.png"),
                    std::path::Path::new(&dir).join("page7.png"),
                )
                .unwrap();
                let t = ui.global::<ToolsBridge>();
                t.set_qr_text("https://github.com/boranseasonnew/nuvra".into());
                t.invoke_qr(false);
            }
            if page == 7 {
                for code in [
                    "en", "tr", "de", "fr", "es", "it", "pt-BR", "nl", "pl", "uk", "ru", "cs",
                    "sv", "id", "ar", "hi", "ja", "ko", "zh-CN", "zh-TW", "vi", "th", "en",
                ] {
                    slint::select_bundled_translation(code).unwrap();
                }
            }
            if page == 8 {
                ui.set_quick(true);
            }
            if page == 9 {
                if !ui.get_searching() {
                    ui.invoke_show_finder();
                    return;
                }
                ui.invoke_run_command(13);
                assert_eq!((ui.get_page(), ui.get_section()), (7, 2));
                assert!(!ui.get_searching());
                std::fs::write(
                    std::path::Path::new(&dir).join("desktop-check.txt"),
                    format!(
                        "desktop={} tray={} {}",
                        ui.get_desktop(),
                        ui.get_tray(),
                        ui.get_pref_note()
                    ),
                )
                .unwrap();
                slint::quit_event_loop().unwrap()
            } else {
                if page == 5 {
                    ui.set_dark(true);
                }
                ui.set_page(page + 1)
            }
        },
    );
    Some(timer)
}

#[cfg(debug_assertions)]
fn locale_test(window: &AppWindow, dir: std::ffi::OsString) -> slint::Timer {
    use slint::Model;
    let mut index = 0usize;
    let weak = window.as_weak();
    let timer = slint::Timer::default();
    window.set_page(7);
    window.set_dark(false);
    timer.start(
        slint::TimerMode::Repeated,
        std::time::Duration::from_millis(120),
        move || {
            let Some(ui) = weak.upgrade() else { return };
            if index > 0 {
                let frame = ui.window().take_snapshot().unwrap();
                let code = crate::desktop::LANGUAGES[index - 1];
                let home = ui.get_names().row_data(0).unwrap();
                let po = std::fs::read_to_string(format!("locales/{code}/LC_MESSAGES/nuvra.po"))
                    .unwrap();
                assert!(
                    po.replace("\r\n", "\n")
                        .contains(&format!("msgid \"Home\"\nmsgstr \"{home}\"")),
                    "{code}: {home}"
                );
                image::save_buffer(
                    std::path::Path::new(&dir).join(format!("lang-{code}.png")),
                    frame.as_bytes(),
                    frame.width(),
                    frame.height(),
                    image::ColorType::Rgba8,
                )
                .unwrap();
            }
            if index == 22 {
                slint::quit_event_loop().unwrap();
                return;
            }
            crate::desktop::select_language(&ui, index);
            assert_eq!(ui.get_language(), index as i32);
            index += 1;
        },
    );
    timer
}

// Exercise hover, cancellation, acceptance and the static preference with local fixtures.
#[cfg(debug_assertions)]
fn motion_test(window: &AppWindow, dir: std::ffi::OsString) -> slint::Timer {
    use slint::Model;
    let timer = slint::Timer::default();
    let weak = window.as_weak();
    window.set_dark(false);
    window.set_motion(true);
    let mut tick = 0;
    let mut seen = false;
    timer.start(
        slint::TimerMode::Repeated,
        std::time::Duration::from_millis(42),
        move || {
            let Some(ui) = weak.upgrade() else { return };
            let path = std::path::Path::new(&dir);
            if tick == 2 && std::env::var_os("NUVRA_TEST_FOX").is_some() {
                for (idx, mood) in [29, 30, 8, 34, 12, 13, 15].into_iter().enumerate() {
                    ui.react(mood);
                    assert_eq!(ui.get_mood(), mood);
                    for frame_id in 0..18 {
                        ui.set_beat((frame_id as f32 / 12.).min(1.));
                        let frame = ui.window().take_snapshot().unwrap();
                        let mut crop = Vec::new();
                        for row in frame
                            .as_bytes()
                            .chunks_exact(frame.width() as usize * 4)
                            .take(80)
                        {
                            crop.extend_from_slice(&row[..200 * 4]);
                        }
                        std::fs::write(
                            path.join(format!("fox{:03}.rgba", idx * 18 + frame_id)),
                            crop,
                        )
                        .unwrap();
                    }
                }
                slint::quit_event_loop().unwrap();
                return;
            }
            // Record consistent 30 fps sample times even on slow debug renderers.
            if tick == 2 && std::env::var_os("NUVRA_RENDER_PREVIEW").is_some() {
                for i in 0..84 {
                    if i == 40 {
                        ui.invoke_dropped("Cargo.toml".into());
                    }
                    let seconds = (i as f32 - 40.) / 30.;
                    let entry = ((i as f32 - 8.) / 30.).max(0.);
                    let lift = if seconds > 0.74 {
                        (-19. * (seconds - 0.74)).exp()
                    } else {
                        1. - (-19. * entry).exp()
                    };
                    ui.set_lift(if lift < 0.005 { 0. } else { lift });
                    ui.set_fold((seconds / 0.51).clamp(0., 1.));
                    let frame = ui.window().take_snapshot().unwrap();
                    std::fs::write(path.join(format!("demo{i:03}.rgba")), frame.as_bytes())
                        .unwrap();
                }
                slint::quit_event_loop().unwrap();
                return;
            }
            let frame = ui.window().take_snapshot().unwrap();
            if tick == 70 {
                image::save_buffer(
                    path.join("mini.png"),
                    frame.as_bytes(),
                    frame.width(),
                    frame.height(),
                    image::ColorType::Rgba8,
                )
                .unwrap();
            }
            if ui.get_fold() > 0. && ui.get_fold() < 1. {
                seen = true;
            }
            match tick {
                2 => ui.invoke_motion_event(1),
                12 => {
                    assert!(ui.get_lift() > 0.9);
                    ui.invoke_motion_event(2);
                }
                21 => {
                    assert_eq!(ui.get_lift(), 0.);
                    ui.invoke_motion_event(1);
                }
                34 => ui.invoke_dropped("Cargo.toml".into()),
                62 => {
                    assert!(seen);
                    assert_eq!(ui.get_files().row_count(), 1);
                    ui.invoke_dropped("Cargo.toml".into());
                    assert_eq!(ui.get_files().row_count(), 1);
                    ui.set_motion(false);
                }
                64 => {
                    ui.invoke_motion_event(1);
                    assert_eq!(ui.get_lift(), 1.);
                    ui.invoke_dropped("README.md".into());
                    assert_eq!(ui.get_lift(), 0.);
                    assert_eq!(ui.get_files().row_count(), 2);
                    ui.invoke_toggle_compact();
                }
                70 => {
                    assert!(frame.width() < 800);
                    ui.invoke_toggle_compact();
                }
                76 => {
                    assert!(frame.width() >= 1040);
                    slint::quit_event_loop().unwrap();
                }
                _ => {}
            }
            tick += 1;
        },
    );
    timer
}
