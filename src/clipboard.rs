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
    entries: Vec<Entry>,
    next: i32,
    #[cfg(windows)]
    sequence: u32,
    #[cfg(not(windows))]
    last_hash: Option<u64>,
}

struct Entry {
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
        let items = &mut self.entries;
        if let Some(idx) = items.iter().position(|e| {
            e.text == entry.text
                && e.image.as_ref().map(|im| &im.bytes) == entry.image.as_ref().map(|im| &im.bytes)
        }) {
            let old = items.remove(idx);
            items.insert(0, old);
            return "This item is already in your history.";
        }
        if items.iter().all(|e| e.pinned) && items.len() == LIMIT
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
        while items.len() >= LIMIT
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
                    _ => true,
                };
                show && (q.is_empty() || e.text.to_lowercase().contains(&q))
            })
            .map(|e| ClipboardRow {
                key: e.key,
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
        Ok(self.insert(entry))
    }
}

pub fn setup(window: &AppWindow) {
    let state = Rc::new(RefCell::new(History::default()));
    let ui = window.global::<ClipboardBridge>();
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
                "New clips are kept until you close Nuvra."
            }
            "capture" | "tick" => data.capture(action == "capture").unwrap_or_else(|e| e),
            "clear" => {
                data.entries.clear();
                "History cleared. Your system clipboard is unchanged."
            }
            "prune" => {
                data.entries.retain(|e| e.pinned);
                "Unpinned clips removed."
            }
            "refresh" => "",
            _ => {
                let Some(i) = data.entries.iter().position(|e| e.key == key) else {
                    return "";
                };
                match action {
                    "pin" => {
                        let e = &mut data.entries[i];
                        e.pinned = !e.pinned;
                        if e.pinned {
                            "Item pinned."
                        } else {
                            "Item unpinned."
                        }
                    }
                    "copy" => {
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
        }
        message
    };
    let dispatch = Rc::new(run);
    let weak = window.as_weak();
    let handle = move |action: &str, key: i32| {
        if let Some(win) = weak.upgrade() {
            let msg = dispatch(&win, action, key);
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
    ui.on_remove_entry(move |k| handle("remove", k));
}

#[cfg(test)]
mod tests {
    use super::*;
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
