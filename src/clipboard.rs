use crate::{AppWindow, ClipboardBridge, ClipboardRow};
use arboard::{Clipboard, ImageData};
use slint::{ComponentHandle, Image, Rgba8Pixel, SharedPixelBuffer, Timer, TimerMode, VecModel};
use std::{cell::RefCell, rc::Rc, time::Duration};
use url::Url;

const LIMIT: usize = 40;
const MAX_BYTES: usize = 32 * 1024 * 1024;
const MAX_TEXT: usize = 64 * 1024;

#[cfg(windows)]
fn sequence() -> u32 {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetClipboardSequenceNumber() -> u32;
    }
    // SAFETY: no arguments, pointers, or caller-side resource ownership.
    unsafe { GetClipboardSequenceNumber() }
}

#[cfg(windows)]
fn excluded_from_history() -> bool {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn RegisterClipboardFormatA(name: *const u8) -> u32;
        fn IsClipboardFormatAvailable(format: u32) -> i32;
    }
    // Conservatively skip even explicit opt-in values of the second marker.
    [
        c"ExcludeClipboardContentFromMonitorProcessing",
        c"CanIncludeInClipboardHistory",
    ]
    .iter()
    .any(|name| {
        // SAFETY: both names are NUL-terminated static ASCII strings. The
        // second call accepts a registered integer identifier.
        unsafe {
            let format = RegisterClipboardFormatA(name.as_ptr().cast());
            format == 0 || IsClipboardFormatAvailable(format) != 0
        }
    })
}

fn sensitive(text: &str) -> bool {
    let s = text.trim();
    let lower = s.to_ascii_lowercase();
    let digits = s.chars().filter(char::is_ascii_digit).count();
    (digits >= 4
        && s.chars()
            .all(|c| c.is_ascii_digit() || c == '-' || c.is_whitespace()))
        || [
            "password",
            "passphrase",
            "one-time",
            "otp:",
            "otp=",
            "x-api-key",
            "sessionid=",
            "access_token",
            "refresh_token",
            "client_secret",
            "xoxb-",
            "xoxp-",
            "aws_secret",
            "basic ",
            "verification code",
            "doğrulama kodu",
            "passwd",
            "parola",
            "şifre",
            "token=",
            "token:",
            "secret",
            "bearer ",
            "private key",
            "api_key",
            "api-key",
            "ghp_",
            "github_pat_",
            "sk-",
            "eyj",
            "authorization:",
            "code=",
        ]
        .iter()
        .any(|m| lower.contains(m))
        || Url::parse(s).is_ok_and(|u| u.password().is_some() || !u.username().is_empty())
        || (!s.contains(char::is_whitespace)
            && !lower.starts_with("http://")
            && !lower.starts_with("https://")
            && s.len() >= 8
            && digits > 0
            && s.contains(char::is_alphabetic)
            && (s.len() >= 24
                || s.contains(char::is_uppercase)
                || s.contains(|c: char| !c.is_alphanumeric())))
}

#[derive(Default)]
struct History {
    capacity: usize,
    entries: Vec<Entry>,
    next: i32,
    #[cfg(windows)]
    sequence: u32,
    #[cfg(not(windows))]
    last_hash: Option<u64>,
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn swatch(text: &str) -> Option<slint::Color> {
    let h = text.trim().strip_prefix('#')?;
    if !h.is_ascii() || !matches!(h.len(), 3 | 6) {
        return None;
    }
    let h = if h.len() == 3 {
        h.chars().flat_map(|c| [c, c]).collect::<String>()
    } else {
        h.into()
    };
    let n = u32::from_str_radix(&h, 16).ok()?;
    Some(slint::Color::from_argb_encoded(0xff000000 | n))
}
fn looks_like_code(s: &str) -> bool {
    let s = s.trim();
    [
        "fn ",
        "const ",
        "let ",
        "def ",
        "class ",
        "import ",
        "function ",
        "SELECT ",
        "use ",
        "<html",
    ]
    .iter()
    .any(|v| s.starts_with(v))
        || s.contains("=>")
        || s.contains("();")
        || (s.starts_with('{') && s.ends_with('}'))
}
struct Entry {
    created: u64,
    selected: bool,
    owner: String,
    group: i32,
    key: i32,
    pinned: bool,
    text: String,
    image: Option<ImageData<'static>>,
    preview: Image,
    kind: &'static str,
}

impl Entry {
    fn text(text: String) -> Result<Self, &'static str> {
        if text.len() > MAX_TEXT {
            return Err("Text exceeds the 64 KiB limit.");
        }
        if text.trim().is_empty() {
            return Err("The clipboard is empty.");
        }
        if sensitive(&text) {
            return Err("Skipped potentially sensitive content.");
        }
        let link = Url::parse(text.trim()).is_ok_and(|u| matches!(u.scheme(), "http" | "https"));
        Ok(Self {
            created: now(),
            selected: false,
            owner: String::new(),
            group: 0,
            key: 0,
            pinned: false,
            text,
            image: None,
            preview: Image::default(),
            kind: if link { "Link" } else { "Text" },
        })
    }

    fn picture(raw: ImageData<'_>) -> Result<Self, &'static str> {
        let (w, h) = (raw.width, raw.height);
        if w == 0
            || h == 0
            || w > 8192
            || h > 8192
            || w * h * 4 > MAX_BYTES
            || raw.bytes.len() != w * h * 4
        {
            return Err("Images must fit within 8192 × 8192 pixels and 32 MiB uncompressed.");
        }
        let rgba = image::RgbaImage::from_raw(w as u32, h as u32, raw.bytes.into_owned())
            .ok_or("Could not read the image.")?;
        let scale = 96. / w.max(h) as f64;
        let thumb = image::imageops::thumbnail(
            &rgba,
            ((w as f64 * scale) as u32).max(1),
            ((h as f64 * scale) as u32).max(1),
        );
        let preview = Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
            thumb.as_raw(),
            thumb.width(),
            thumb.height(),
        ));
        Ok(Self {
            created: now(),
            selected: false,
            owner: String::new(),
            group: 0,
            key: 0,
            pinned: false,
            text: format!("{w} × {h} px"),
            image: Some(ImageData {
                width: w,
                height: h,
                bytes: rgba.into_raw().into(),
            }),
            preview,
            kind: "Image",
        })
    }

    fn size(&self) -> usize {
        self.image
            .as_ref()
            .map_or(self.text.len(), |v| v.bytes.len())
    }

    fn copy(&self) -> Result<(), arboard::Error> {
        let mut cb = Clipboard::new()?;
        let writer = cb.set();
        #[cfg(windows)]
        let writer = {
            use arboard::SetExtWindows;
            writer.exclude_from_monitoring()
        };
        if let Some(raw) = &self.image {
            writer.image(ImageData {
                width: raw.width,
                height: raw.height,
                bytes: raw.bytes.as_ref().into(),
            })
        } else {
            writer.text(self.text.as_str())
        }
    }
}

impl History {
    fn insert(&mut self, mut entry: Entry) -> &'static str {
        let limit = if self.capacity == 0 {
            LIMIT
        } else {
            self.capacity
        };
        let items = &mut self.entries;
        if let Some(idx) = items.iter().position(|e| {
            e.text == entry.text
                && e.image.as_ref().map(|im| &im.bytes) == entry.image.as_ref().map(|im| &im.bytes)
        }) {
            let mut old = items.remove(idx);
            old.created = now();
            old.owner = entry.owner;
            items.insert(0, old);
            return "This item is already in your history.";
        }
        if items.iter().all(|e| e.pinned) && items.len() >= limit
            || items
                .iter()
                .filter(|e| e.pinned)
                .map(Entry::size)
                .sum::<usize>()
                + entry.size()
                > MAX_BYTES
        {
            return "Unpin an item to make room.";
        }
        while items.len() >= limit
            || items.iter().map(Entry::size).sum::<usize>() + entry.size() > MAX_BYTES
        {
            if let Some(idx) = items.iter().rposition(|e| !e.pinned) {
                items.remove(idx);
            } else {
                return "History is full.";
            }
        }
        self.next = self.next.wrapping_add(1);
        entry.key = self.next;
        items.insert(0, entry);
        "Added from the clipboard."
    }

    fn expire(&mut self, index: i32) -> bool {
        let before = self.entries.len();
        let secs = [0, 300, 3600, 86400, 604800][index as usize];
        let n = now();
        if secs != 0 {
            self.entries
                .retain(|e| e.pinned || n.saturating_sub(e.created) < secs);
        }
        self.entries.len() != before
    }
    #[cfg(windows)]
    fn persist(&self, enabled: bool) -> std::io::Result<()> {
        let file = crate::desktop::prefs()
            .ok_or(std::io::ErrorKind::NotFound)?
            .with_file_name("history.dpapi");
        if !enabled {
            if file.exists() {
                std::fs::remove_file(file)?;
            }
            return Ok(());
        }
        let rows: Vec<_> = self
            .entries
            .iter()
            .filter(|e| e.image.is_none())
            .map(|e| (&e.text, e.pinned, e.group, e.created))
            .collect();
        let bytes = crate::native::protect(&serde_json::to_vec(&rows)?, true)?;
        std::fs::create_dir_all(file.parent().unwrap())?;
        let tmp = file.with_extension("tmp");
        std::fs::write(&tmp, bytes)?;
        std::fs::rename(tmp, file)
    }
    #[cfg(windows)]
    fn restore(&mut self) -> std::io::Result<()> {
        let file = crate::desktop::prefs()
            .ok_or(std::io::ErrorKind::NotFound)?
            .with_file_name("history.dpapi");
        if !file.exists() {
            return Ok(());
        }
        if file.metadata()?.len() > 80 * 1024 * 1024 {
            return Err(std::io::ErrorKind::InvalidData.into());
        }
        let bytes = crate::native::protect(&std::fs::read(file)?, false)?;
        let rows: Vec<(String, bool, i32, u64)> = serde_json::from_slice(&bytes)?;
        for (s, p, g, t) in rows.into_iter().take(200).rev() {
            if let Ok(mut e) = Entry::text(s) {
                e.created = t;
                e.group = g.clamp(0, 3);
                e.pinned = p;
                self.insert(e);
            }
        }
        Ok(())
    }
    fn render(&self, win: &AppWindow) {
        let ui = win.global::<ClipboardBridge>();
        let q = ui.get_query().trim().to_lowercase();
        let mut rows: Vec<_> = self
            .entries
            .iter()
            .filter(|e| {
                let show = match ui.get_filter_index() {
                    1 => e.kind == "Text",
                    2 => e.kind == "Link",
                    3 => e.image.is_some(),
                    4 => e.pinned,
                    5 => swatch(&e.text).is_some(),
                    6 => looks_like_code(&e.text),
                    7..=9 => e.group == ui.get_filter_index() - 6,
                    _ => true,
                };
                show && (q.is_empty() || e.text.to_lowercase().contains(&q))
            })
            .map(|e| ClipboardRow {
                checked: e.selected,
                meta: metadata(e).into(),
                key: e.key,
                group: e.group,
                swatch: swatch(&e.text).unwrap_or_default(),
                code: looks_like_code(&e.text),
                pinned: e.pinned,
                kind: e.kind.into(),
                sample: e
                    .text
                    .chars()
                    .take(160)
                    .map(|c| if c.is_control() { ' ' } else { c })
                    .collect::<String>()
                    .into(),
                picture: e.preview.clone(),
            })
            .collect();
        rows.sort_by_key(|r| !r.pinned);
        if !self.entries.iter().any(|e| e.key == ui.get_inspected()) {
            ui.set_inspected(0);
            ui.set_detail("".into());
            ui.set_large(Image::default());
            ui.set_detail_meta("".into());
        }
        ui.set_checked(self.entries.iter().filter(|e| e.selected).count() as i32);
        ui.set_count(self.entries.len() as i32);
        ui.set_rows(Rc::new(VecModel::from(rows)).into());
    }

    fn capture(&mut self, manual: bool) -> Result<&'static str, &'static str> {
        #[cfg(windows)]
        let stamp = sequence();
        #[cfg(windows)]
        if !manual && stamp == self.sequence {
            return Ok("");
        }
        #[cfg(windows)]
        if !manual && excluded_from_history() {
            self.sequence = stamp;
            return Err("Skipped an item marked private by its source app.");
        }
        let mut clipboard = Clipboard::new().map_err(|_| "Could not access the clipboard.")?;
        let value = clipboard.get_text();
        #[cfg(windows)]
        if !manual && stamp != sequence() {
            return Ok("");
        }
        #[cfg(windows)]
        if matches!(&value, Ok(_) | Err(arboard::Error::ContentNotAvailable)) {
            self.sequence = stamp;
        }
        let entry = match value {
            Ok(text) => {
                #[cfg(not(windows))]
                {
                    use std::hash::{DefaultHasher, Hash, Hasher};
                    let mut hash = DefaultHasher::new();
                    text.hash(&mut hash);
                    let tag = hash.finish();
                    if self.last_hash.replace(tag) == Some(tag) && !manual {
                        return Ok("");
                    }
                }
                Entry::text(text)?
            }
            Err(arboard::Error::ContentNotAvailable) if manual => Entry::picture(
                clipboard
                    .get_image()
                    .map_err(|_| "No supported text or image on the clipboard.")?,
            )?,
            Err(arboard::Error::ContentNotAvailable) => return Ok(""),
            Err(_) => return Err("Could not read the clipboard. Try again."),
        };
        #[cfg(windows)]
        let entry = {
            let mut e = entry;
            e.owner = crate::native::clipboard_owner().unwrap_or_default();
            e
        };
        Ok(self.insert(entry))
    }
}

fn metadata(e: &Entry) -> String {
    let date = chrono::DateTime::from_timestamp(e.created as i64, 0)
        .map(|t| t.format("%d.%m.%Y  %H:%M UTC").to_string())
        .unwrap_or_default();
    let host = if e.kind == "Link" {
        Url::parse(e.text.trim())
            .ok()
            .and_then(|u| u.host_str().map(str::to_owned))
            .unwrap_or_default()
    } else {
        String::new()
    };
    [date, e.owner.clone(), host]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("   ·   ")
}
fn capacity(win: &AppWindow) -> usize {
    [20, 40, 100, 200][win.get_capacity().clamp(0, 3) as usize]
}
impl History {
    fn trim_to(&mut self, limit: usize) {
        self.capacity = limit;
        while self.entries.len() > limit {
            let Some(i) = self.entries.iter().rposition(|e| !e.pinned) else {
                break;
            };
            self.entries.remove(i);
        }
    }
}
pub fn setup(window: &AppWindow) {
    let state = Rc::new(RefCell::new(History::default()));
    let ui = window.global::<ClipboardBridge>();
    state.borrow_mut().capacity = capacity(window);
    let inspect = state.clone();
    let owner = window.as_weak();
    ui.on_inspect(move |key| {
        let Some(w) = owner.upgrade() else { return };
        let b = w.global::<ClipboardBridge>();
        let h = inspect.borrow();
        b.set_large(Image::default());
        b.set_detail("".into());
        if let Some(e) = h.entries.iter().find(|e| e.key == key) {
            if let Some(im) = &e.image {
                b.set_large(Image::from_rgba8(
                    SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
                        im.bytes.as_ref(),
                        im.width as u32,
                        im.height as u32,
                    ),
                ));
            }
            b.set_detail(e.text.as_str().into());
            b.set_detail_meta(metadata(e).into());
            b.set_inspected(key);
        } else {
            b.set_inspected(0);
            b.set_detail_meta("".into());
        }
    });
    #[cfg(windows)]
    if window.get_encrypted() {
        let mut h = state.borrow_mut();
        if h.restore().is_err() {
            window.set_encrypted(false);
            ui.set_message("Could not open the file.".into());
        } else if h.expire(window.get_expire()) {
            let _ = h.persist(true);
        }
        h.render(window);
    }
    let persistence = state.clone();
    let weak = window.as_weak();
    let sweep = Timer::default();
    let sweep_data = state.clone();
    let owner = window.as_weak();
    sweep.start(TimerMode::Repeated, Duration::from_secs(30), move || {
        if let Some(win) = owner.upgrade() {
            let mut h = sweep_data.borrow_mut();
            if h.expire(win.get_expire()) {
                h.render(&win);
                #[cfg(windows)]
                if win.get_encrypted() {
                    let _ = h.persist(true);
                }
            }
        }
    });
    window.on_sync_history(move || {
        let _keep = &sweep;
        if let Some(win) = weak.upgrade() {
            let mut h = persistence.borrow_mut();
            h.trim_to(capacity(&win));
            h.expire(win.get_expire());
            h.render(&win);
            #[cfg(windows)]
            if (win.get_encrypted() || win.get_clear_disk())
                && h.persist(win.get_encrypted()).is_err()
            {
                win.set_pref_note("Could not save preferences.".into());
                win.react(34);
            }
        }
    });
    let other = state.clone();
    let edit_window = window.as_weak();
    ui.on_to_text(move |key| {
        if let Some(win) = edit_window.upgrade() {
            if let Some(item) = other
                .borrow()
                .entries
                .iter()
                .find(|e| e.key == key && e.kind != "Image")
            {
                let text = win.global::<crate::ToolsBridge>();
                text.set_previous(Default::default());
                text.set_source_text(item.text.clone().into());
                text.invoke_count(item.text.clone().into());
                text.set_result_text("".into());
                win.set_page(4);
            }
        }
    });
    let timer = Timer::default();
    let run = move |window: &AppWindow, action: &str, key: i32| {
        let mut data = state.borrow_mut();
        let message = match action {
            "template" => {
                let input = window
                    .global::<ClipboardBridge>()
                    .get_template()
                    .to_string();
                match Entry::text(input) {
                    Ok(mut e) => {
                        e.pinned = true;
                        e.group = 3;
                        let text = e.text.clone();
                        let outcome = data.insert(e);
                        if let Some(row) = data
                            .entries
                            .iter_mut()
                            .find(|v| v.text == text && v.image.is_none())
                        {
                            row.pinned = true;
                            row.group = 3;
                            window.global::<ClipboardBridge>().set_template("".into());
                        }
                        outcome
                    }
                    Err(err) => err,
                }
            }
            "bulk" => match key {
                0 => {
                    for e in &mut data.entries {
                        e.selected = false;
                    }
                    ""
                }
                1 => {
                    for e in &mut data.entries {
                        if e.selected {
                            e.pinned = true;
                            e.selected = false;
                        }
                    }
                    "Item pinned."
                }
                2 => {
                    data.entries.retain(|e| !e.selected);
                    "Item deleted."
                }
                3 => {
                    let lines = data
                        .entries
                        .iter()
                        .filter(|e| e.selected)
                        .collect::<Vec<_>>();
                    if lines.is_empty() || lines.iter().any(|e| e.image.is_some()) {
                        return "Invalid selection";
                    }
                    let text = lines
                        .iter()
                        .map(|e| e.text.as_str())
                        .collect::<Vec<_>>()
                        .join("\n");
                    if Clipboard::new()
                        .and_then(|mut c| {
                            let writer = c.set();
                            #[cfg(windows)]
                            let writer = {
                                use arboard::SetExtWindows;
                                writer.exclude_from_monitoring()
                            };
                            writer.text(text)
                        })
                        .is_err()
                    {
                        return "Could not copy to the clipboard.";
                    }
                    "Copied to clipboard."
                }
                _ => "",
            },
            "start" => {
                #[cfg(windows)]
                {
                    data.sequence = sequence();
                }
                #[cfg(not(windows))]
                {
                    let mut baseline = History::default();
                    let _ = baseline.capture(false);
                    data.last_hash = baseline.last_hash;
                }
                if window.get_encrypted() {
                    "Encrypted text history"
                } else {
                    "New clips are kept until you close Nuvra."
                }
            }
            "capture" | "tick" => {
                #[cfg(windows)]
                if crate::native::excluded(&window.get_ignored()) {
                    data.sequence = sequence();
                    return if action == "tick" {
                        ""
                    } else {
                        "Skipped potentially sensitive content."
                    };
                }
                data.capture(action == "capture").unwrap_or_else(|e| e)
            }
            "clear" => {
                data.entries.clear();
                "History cleared. Your system clipboard is unchanged."
            }
            "prune" => {
                data.entries.retain(|e| e.pinned);
                "Unpinned clips removed."
            }
            "refresh" => {
                // A filter change must never leave invisible items queued for deletion.
                for e in &mut data.entries {
                    e.selected = false;
                }
                ""
            }
            _ => {
                let Some(i) = data.entries.iter().position(|e| e.key == key) else {
                    return "";
                };
                match action {
                    "check" => {
                        data.entries[i].selected = !data.entries[i].selected;
                        ""
                    }
                    "pin" => {
                        let e = &mut data.entries[i];
                        e.pinned = !e.pinned;
                        if !e.pinned {
                            e.group = 0;
                        }
                        if e.pinned {
                            "Item pinned."
                        } else {
                            "Item unpinned."
                        }
                    }
                    "group" => {
                        let e = &mut data.entries[i];
                        e.group = (e.group + 1) % 4;
                        e.pinned = e.group != 0;
                        if e.pinned {
                            "Item pinned."
                        } else {
                            "Item unpinned."
                        }
                    }
                    "copy" | "paste" => {
                        if data.entries[i].copy().is_ok() {
                            #[cfg(windows)]
                            {
                                data.sequence = sequence();
                            }
                            "Copied to clipboard."
                        } else {
                            "Could not copy to the clipboard."
                        }
                    }
                    "remove" => {
                        data.entries.remove(i);
                        "Item deleted."
                    }
                    _ => return "",
                }
            }
        };
        if action != "tick" || !message.is_empty() {
            data.render(window);
            #[cfg(windows)]
            if !matches!(action, "refresh" | "check" | "start" | "copy" | "paste")
                && window.get_encrypted()
                && data.persist(true).is_err()
            {
                return "Could not save preferences.";
            }
        }
        message
    };
    let dispatch = Rc::new(run);
    let weak = window.as_weak();
    let handle = move |action: &str, key: i32| {
        if let Some(win) = weak.upgrade() {
            let msg = dispatch(&win, action, key);
            #[cfg(windows)]
            let msg =
                if action == "paste" && msg == "Copied to clipboard." && !crate::native::paste() {
                    "Could not copy this selection."
                } else {
                    msg
                };
            if !msg.is_empty() {
                if action != "tick" {
                    win.react(match msg {
                        "Copied to clipboard." => 29,
                        "Item pinned." => 30,
                        "Item unpinned." => 31,
                        "Added from the clipboard." => 1,
                        _ if matches!(action, "clear" | "prune" | "remove") => 14,
                        _ if action == "start" => 35,
                        _ => 34,
                    });
                }
                win.global::<ClipboardBridge>().set_message(msg.into());
            }
        }
    };
    let h = handle.clone();
    let weak = window.as_weak();
    ui.on_monitor(move || {
        let Some(win) = weak.upgrade() else { return };
        let bridge = win.global::<ClipboardBridge>();
        let on = !bridge.get_monitoring();
        bridge.set_monitoring(on);
        if on {
            h("start", 0);
            let tick = h.clone();
            timer.start(TimerMode::Repeated, Duration::from_millis(750), move || {
                tick("tick", 0)
            });
        } else {
            timer.stop();
            win.react(36);
            bridge.set_message("Auto-save is off.".into());
        }
    });
    let h = handle.clone();
    ui.on_refresh(move || h("refresh", 0));
    let h = handle.clone();
    ui.on_capture(move || h("capture", 0));
    let h = handle.clone();
    let h2 = handle.clone();
    ui.on_prune(move || h2("prune", 0));
    ui.on_clear_history(move || h("clear", 0));
    let h = handle.clone();
    ui.on_pin(move |k| h("pin", k));
    let h = handle.clone();
    ui.on_copy_entry(move |k| h("copy", k));
    let h = handle.clone();
    ui.on_group(move |k| h("group", k));
    let h = handle.clone();
    ui.on_paste_entry(move |k| h("paste", k));
    let h = handle.clone();
    ui.on_check(move |k| h("check", k));
    let h = handle.clone();
    ui.on_bulk(move |k| h("bulk", k));
    let h = handle.clone();
    ui.on_add_template(move || h("template", 0));
    ui.on_remove_entry(move |k| handle("remove", k));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn link_preview_is_local() {
        let mut e = Entry::text("https://example.org/a".into()).unwrap();
        e.created = 0;
        assert_eq!(metadata(&e), "01.01.1970  00:00 UTC   ·   example.org");
    }
    #[test]
    fn capacity_preserves_pins() {
        let mut h = History::default();
        for i in 0..35 {
            h.insert(Entry::text(format!("text {i}")).unwrap());
        }
        h.entries[34].pinned = true;
        h.trim_to(20);
        assert_eq!(h.entries.len(), 20);
        assert!(h.entries.last().unwrap().pinned);
        assert!(sensitive("verification code 1234"));
    }
    #[test]
    fn colors_code_and_expiration() {
        assert_eq!(swatch("#aB1").unwrap().green(), 187);
        assert!(swatch("#1234").is_none() && looks_like_code("fn run() {}"));
        let mut h = History::default();
        h.insert(Entry::text("example".into()).unwrap());
        h.entries[0].created = 0;
        assert!(h.expire(1));
        assert!(h.entries.is_empty());
    }
    #[test]
    fn rejects_common_secrets() {
        for s in [
            "123 456",
            "https://user:pw@example.org",
            "Bearer foo",
            "password=123",
            "https://example.org/?token=abc",
        ] {
            assert!(Entry::text(s.into()).is_err());
        }
        assert_eq!(
            Entry::text("https://example.org".into()).unwrap().kind,
            "Link"
        );
        assert!(Entry::text("a".repeat(MAX_TEXT + 1)).is_err());
    }
    #[test]
    fn pins_survive_eviction_and_deduplication() {
        let mut h = History::default();
        h.insert(Entry::text("first".into()).unwrap());
        h.entries[0].pinned = true;
        for i in 0..LIMIT {
            h.insert(Entry::text(format!("example {i}")).unwrap());
        }
        assert_eq!(h.entries.len(), LIMIT);
        assert!(!h.entries.iter().any(|e| e.text == "example 0"));
        h.insert(Entry::text("first".into()).unwrap());
        assert!(h.entries[0].pinned);
        assert_eq!(h.entries.len(), LIMIT);
    }
}
