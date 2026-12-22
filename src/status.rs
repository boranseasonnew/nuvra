use crate::{AppWindow, Theme};
use slint::{ComponentHandle, Model};

#[test]
fn all_catalogs_cover_the_interface() {
    use std::{collections::BTreeSet, fs};
    let mut expected = BTreeSet::new();
    for entry in fs::read_dir("ui").unwrap() {
        let file = entry.unwrap().path();
        if !file.extension().is_some_and(|v| v == "slint") {
            continue;
        }
        let text = fs::read_to_string(file).unwrap();
        for call in text.split("@tr(").skip(1) {
            let key = call
                .strip_prefix(r#""Nuvra" => ""#)
                .unwrap()
                .split('"')
                .next()
                .unwrap();
            expected.insert(key.to_owned());
        }
    }
    assert!(!expected.is_empty());
    for code in crate::desktop::LANGUAGES {
        let po = fs::read_to_string(format!("locales/{code}/LC_MESSAGES/nuvra.po"))
            .unwrap()
            .replace("\r\n", "\n");
        let mut translated = BTreeSet::new();
        for entry in po.split("\n\n").skip(1).filter(|e| !e.trim().is_empty()) {
            let mut lines = entry.lines();
            assert_eq!(lines.next(), Some(r#"msgctxt "Nuvra""#));
            let key = lines
                .next()
                .unwrap()
                .strip_prefix("msgid ")
                .unwrap()
                .trim_matches('"');
            let value = lines
                .next()
                .unwrap()
                .strip_prefix("msgstr ")
                .unwrap()
                .trim_matches('"');
            assert!(
                !value.trim().is_empty() && translated.insert(key.to_owned()),
                "{code} {key}"
            );
        }
        assert_eq!(expected, translated, "{code}");
    }
}

pub fn setup(ui: &AppWindow) {
    ui.global::<Theme>().on_translate(|s, terms| {
        let t = |i: usize| terms.row_data(i).unwrap_or_default().to_string();
        let text = s.as_str();
        if text.contains("✓") || text.ends_with(" KB") || text.ends_with("!") {
            return s;
        }
        let value = match text {
            "" => String::new(),
            "Preferences saved." | "QR saved." | "Saved editable project." => t(0),
            "Copied to clipboard."
            | "Files copied. Paste them into a folder."
            | "Paths copied." => t(1),
            "Already in Stash." | "This item is already in your history." => t(3),
            "The clipboard is empty." => t(4),
            "Enter your text first" | "Enter some text first." | "No text detected." => {
                format!("{} · {}", t(11), t(4))
            }
            "No readable QR code found." => format!("QR · {}", t(12)),
            "Use up to 512 characters" => format!("{} · 512 {}", t(7), t(9)),
            "Copy an image first." => format!("{} → {}", t(13), t(14)),
            "Choose a PNG, JPG or WebP image." => format!("{} · PNG, JPG, WebP", t(5)),
            "Use a .nuvra filename." => format!("{} · .nuvra", t(5)),
            "The filename must end in .png" => format!("{} · .png", t(5)),
            "Enter a URL starting with http:// or https://." => {
                format!("{} · http://, https://", t(5))
            }
            "Invalid Base64 input." => format!("Base64 · {}", t(5)),
            "Decoded bytes are not UTF-8 text." => format!("UTF-8 · {}", t(5)),
            "Project exceeds 16 MiB." => format!("{} · 16 MiB", t(7)),
            "Text exceeds the 64 KiB limit." => format!("{} · 64 KiB", t(7)),
            "Skipped potentially sensitive content."
            | "Skipped an item marked private by its source app." => t(8),
            "Item pinned." => t(15),
            "Item unpinned." => t(16),
            "New clips are kept until you close Nuvra." => t(17),
            "Encrypted text history" => t(26),
            "Auto-save is off." => t(18),
            "Opening image…" | "Saving a copy…" | "Processing…" => "…".into(),
            "Exports omit source metadata and keep the first frame only." => t(19),
            "The source file is unchanged."
            | "Done."
            | "Ready to scan."
            | "Project opened."
            | "Added from the clipboard."
            | "Item deleted."
            | "Unpinned clips removed."
            | "History cleared. Your system clipboard is unchanged." => "✓".into(),
            "Stash is full (256 files)." => "256 / 256".into(),
            "History is full." | "Unpin an item to make room." => format!("40 / 40 · {}", t(16)),
            "This file already exists. Choose a different name." => t(20),
            "Only individual files are supported." => t(21),
            "Copy files from your file manager first." => format!("{} · {}", t(22), t(4)),
            "Check the list for missing files before copying." => format!("{} · {}", t(22), t(6)),
            "Clipboard unavailable."
            | "Could not access the clipboard."
            | "Could not read the clipboard. Try again." => format!("{} · {}", t(23), t(6)),
            "Select an area, then click Paste image here."
            | "Press Win + Shift + S, then click Paste image."
            | "Copy a screenshot with your system tool, then click Paste image." => {
                format!("{} → {}", t(24), t(14))
            }
            _ if text.starts_with("Saved · ") => {
                format!("{} · {}", t(0), &text["Saved · ".len()..])
            }
            _ if text.starts_with("Characters  ") => {
                text.replace("Characters", &t(9)).replace("Words", &t(10))
            }
            _ if text.contains(" / 256") => format!(
                "{} / 256 · {}",
                text.split_whitespace().next().unwrap_or("0"),
                t(17)
            ),
            _ if text.contains("OCR") => format!("Windows OCR · {} · {}", t(6), t(25)),
            _ if text.starts_with("Shortcut unavailable") => format!("Ctrl + Alt · {}", t(6)),
            _ if text.contains("32 MP") => format!("{} · 32 MP / 16384 px", t(5)),
            _ if text.contains("too large")
                || text.starts_with("Too much")
                || text.contains("32 MiB") =>
            {
                t(7)
            }
            _ if text.starts_with("Invalid JSON") => format!(
                "JSON · {} · {}",
                t(5),
                text.split(|c: char| !c.is_ascii_digit())
                    .filter(|p| !p.is_empty())
                    .collect::<Vec<_>>()
                    .join(":")
            ),
            _ if text.starts_with("Invalid") || text.starts_with("Unsupported") => t(5),
            _ => t(2),
        };
        value.into()
    });
}
