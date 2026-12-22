use crate::{AppWindow, ToolsBridge};
use image::{DynamicImage, GenericImageView, ImageFormat, imageops::FilterType};
use slint::{ComponentHandle, Rgba8Pixel, SharedPixelBuffer};
use std::{
    fs::OpenOptions,
    io::{Cursor, Write},
    path::Path,
    sync::{Arc, Mutex},
};

fn clean_url(s: &str) -> Result<String, String> {
    let s = s.trim();
    if !url::Url::parse(s).is_ok_and(|u| matches!(u.scheme(), "http" | "https") && u.has_host()) {
        return Err("Enter a URL starting with http:// or https://.".into());
    }
    let (body, fragment) = s.split_at(s.find('#').unwrap_or(s.len()));
    let Some((base, query)) = body.split_once('?') else {
        return Ok(s.into());
    };
    let mut removed = false;
    let keep = query
        .split('&')
        .filter(|part| {
            let key = part.split('=').next().unwrap_or("").to_ascii_lowercase();
            let tracking = key.starts_with("utm_")
                || matches!(
                    key.as_str(),
                    "gclid" | "fbclid" | "msclkid" | "dclid" | "mc_eid" | "mc_cid"
                );
            removed |= tracking;
            !tracking
        })
        .collect::<Vec<_>>()
        .join("&");
    if !removed {
        return Ok(s.into());
    }
    let sep = if keep.is_empty() { "" } else { "?" };
    Ok(format!("{base}{sep}{keep}{fragment}"))
}

fn transform(op: i32, s: &str) -> Result<String, String> {
    use base64::{Engine, engine::general_purpose::STANDARD};
    match op {
        0 | 1 => {
            let v: serde_json::Value = serde_json::from_str(s)
                .map_err(|e| format!("Invalid JSON · Line {}, column {}", e.line(), e.column()))?;
            (if op == 0 {
                serde_json::to_string_pretty(&v)
            } else {
                serde_json::to_string(&v)
            })
            .map_err(|e| e.to_string())
        }
        2 => Ok(s.to_uppercase()),
        3 => Ok(s.to_lowercase()),
        4 => Ok(s
            .lines()
            .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
            .collect::<Vec<_>>()
            .join("\n")
            .trim()
            .into()),
        5 => clean_url(s),
        6 => Ok(STANDARD.encode(s)),
        7 => String::from_utf8(
            STANDARD
                .decode(s.trim())
                .map_err(|_| "Invalid Base64 input.")?,
        )
        .map_err(|_| "Decoded bytes are not UTF-8 text.".into()),
        8 => {
            let mut seen = std::collections::HashSet::new();
            Ok(s.lines()
                .filter(|line| seen.insert(*line))
                .collect::<Vec<_>>()
                .join("\n"))
        }
        9 => {
            let mut lines: Vec<_> = s.lines().collect();
            lines.sort_unstable();
            Ok(lines.join("\n"))
        }
        _ => Err("Unknown operation.".into()),
    }
}

#[test]
fn more_text_tools() {
    let s = "🦊 Nuvra";
    assert_eq!(transform(7, &transform(6, s).unwrap()).unwrap(), s);
    assert!(transform(7, "!!").is_err());
    assert_eq!(transform(8, "b\na\nb").unwrap(), "b\na");
    assert_eq!(transform(9, "b\na").unwrap(), "a\nb");
}

fn dimensions((w, h): (u32, u32), text: &str) -> Option<(u32, u32)> {
    let x = text.parse::<u32>().ok()?;
    if w == 0 || h == 0 || !(1..=16384).contains(&x) {
        return None;
    }
    let y = ((x as u64 * h as u64 + w as u64 / 2) / w as u64).max(1);
    (y <= 16384 && x as u64 * y <= 32_000_000).then_some((x, y as u32))
}

fn load(path: &Path) -> Result<(DynamicImage, SharedPixelBuffer<Rgba8Pixel>), String> {
    let reader = image::ImageReader::open(path)
        .and_then(|r| r.with_guessed_format())
        .map_err(|_| "Could not open the file.")?;
    let mut decoder = reader
        .into_decoder()
        .map_err(|_| "Choose a PNG, JPG or WebP image.")?;
    use image::ImageDecoder;
    let (w, h) = decoder.dimensions();
    if dimensions((w, h), &w.to_string()).is_none() {
        return Err("Maximum image size is 32 MP and 16,384 px per side.".into());
    }
    let orientation = decoder.orientation().ok();
    let mut img = DynamicImage::from_decoder(decoder).map_err(|_| "Could not read the image.")?;
    if let Some(o) = orientation {
        img.apply_orientation(o)
    }
    let rgba = img.thumbnail(w.min(960), h.min(960)).into_rgba8();
    let preview = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
        rgba.as_raw(),
        rgba.width(),
        rgba.height(),
    );
    Ok((img, preview))
}

fn export(
    img: &DynamicImage,
    size: (u32, u32),
    format: ImageFormat,
    path: &Path,
) -> Result<(), String> {
    let scaled;
    let img = if img.dimensions() == size {
        img
    } else {
        scaled = img.resize_exact(size.0, size.1, FilterType::Lanczos3);
        &scaled
    };
    let encoded;
    let img = match format {
        ImageFormat::Jpeg => {
            let mut white = image::RgbaImage::from_pixel(size.0, size.1, image::Rgba([255; 4]));
            image::imageops::overlay(&mut white, img, 0, 0);
            encoded = DynamicImage::ImageRgb8(DynamicImage::ImageRgba8(white).into_rgb8());
            &encoded
        }
        ImageFormat::WebP => {
            encoded = DynamicImage::ImageRgba8(img.to_rgba8());
            &encoded
        }
        _ => img,
    };
    let mut bytes = Cursor::new(Vec::new());
    img.write_to(&mut bytes, format)
        .map_err(|_| "Could not convert the image.")?;
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::AlreadyExists {
                "This file already exists. Choose a different name."
            } else {
                "Could not create the file."
            }
        })?;
    if file
        .write_all(bytes.get_ref())
        .and_then(|_| file.sync_all())
        .is_err()
    {
        drop(file);
        let _ = std::fs::remove_file(path);
        return Err("Could not save the file. Check available disk space.".into());
    }
    Ok(())
}

pub fn setup(window: &AppWindow) {
    let b = window.global::<ToolsBridge>();
    let current = Arc::new(Mutex::new(None::<Arc<DynamicImage>>));
    let state = current.clone();
    let weak = window.as_weak();
    b.on_pick(move || {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Image", &["png", "jpg", "jpeg", "webp"])
            .pick_file()
        else {
            return;
        };
        let Some(win) = weak.upgrade() else { return };
        let bridge = win.global::<ToolsBridge>();
        bridge.set_busy(true);
        bridge.set_image_note("Opening image…".into());
        let state = state.clone();
        let weak = weak.clone();
        std::thread::spawn(move || {
            let result = load(&path);
            let _ = weak.upgrade_in_event_loop(move |win| {
                let b = win.global::<ToolsBridge>();
                b.set_busy(false);
                match result {
                    Ok((img, preview)) => {
                        let (w, h) = img.dimensions();
                        *state.lock().unwrap() = Some(Arc::new(img));
                        b.set_preview(slint::Image::from_rgba8(preview));
                        b.set_filename(
                            path.file_name()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .as_ref()
                                .into(),
                        );
                        b.set_dimensions(format!("{w} × {h} px").into());
                        b.set_pixels(w.to_string().into());
                        b.set_target_height(h.to_string().into());
                        b.set_image_note(
                            "Only the first frame is saved. The original stays unchanged.".into(),
                        );
                    }
                    Err(e) => b.set_image_note(e.into()),
                }
            });
        });
    });
    let state = current.clone();
    let weak = window.as_weak();
    b.on_resize_info(move |s| {
        if let Some(win) = weak.upgrade() {
            let b = win.global::<ToolsBridge>();
            let size = state
                .lock()
                .unwrap()
                .as_ref()
                .and_then(|img| dimensions(img.dimensions(), &s));
            b.set_target_height(size.map(|(_, h)| h.to_string()).unwrap_or_default().into());
            b.set_image_note(
                if size.is_some() {
                    "Only the first frame is saved. The original stays unchanged."
                } else {
                    "Enter a valid width. Maximum size is 32 MP and 16,384 px per side."
                }
                .into(),
            );
        }
    });
    let weak = window.as_weak();
    b.on_save(move || {
        let Some(win) = weak.upgrade() else { return };
        let b = win.global::<ToolsBridge>();
        let Some(img) = current.lock().unwrap().clone() else {
            return;
        };
        let Some(size) = dimensions(img.dimensions(), &b.get_pixels()) else {
            return;
        };
        let (ext, fmt) = match b.get_kind() {
            1 => ("jpg", ImageFormat::Jpeg),
            2 => ("webp", ImageFormat::WebP),
            _ => ("png", ImageFormat::Png),
        };
        let name = b.get_filename();
        let stem = Path::new(name.as_str())
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy();
        let Some(mut path) = rfd::FileDialog::new()
            .add_filter(ext, &[ext])
            .set_file_name(format!("{stem}-nuvra.{ext}"))
            .save_file()
        else {
            return;
        };
        path.set_extension(ext);
        b.set_busy(true);
        b.set_image_note("Saving a copy…".into());
        let weak = weak.clone();
        std::thread::spawn(move || {
            let message = match export(&img, size, fmt, &path) {
                Ok(()) => format!("Saved · {}", path.display()),
                Err(e) => e,
            };
            let _ = weak.upgrade_in_event_loop(move |win| {
                let b = win.global::<ToolsBridge>();
                b.set_busy(false);
                b.set_image_note(message.into());
            });
        });
    });
    let weak = window.as_weak();
    b.on_transform(move |op| {
        if let Some(win) = weak.upgrade() {
            let b = win.global::<ToolsBridge>();
            match transform(op, &b.get_source_text()) {
                Ok(s) => {
                    b.set_result_text(s.into());
                    b.set_text_note("Done.".into());
                }
                Err(e) => {
                    b.set_result_text("".into());
                    b.set_text_note(e.into());
                }
            }
        }
    });
    let weak = window.as_weak();
    b.on_count(move |s| {
        if let Some(win) = weak.upgrade() {
            let b = win.global::<ToolsBridge>();
            b.set_result_text("".into());
            b.set_text_note("".into());
            b.set_stats(
                format!(
                    "Characters  {}  ·  Words  {}",
                    s.chars().count(),
                    s.split_whitespace().count()
                )
                .into(),
            );
        }
    });
    let weak = window.as_weak();
    b.on_copy_result(move || {
        if let Some(win) = weak.upgrade() {
            let b = win.global::<ToolsBridge>();
            let ok = arboard::Clipboard::new()
                .and_then(|mut c| c.set_text(b.get_result_text().to_string()))
                .is_ok();
            b.set_text_note(
                if ok {
                    "Copied to clipboard."
                } else {
                    "Could not access the clipboard."
                }
                .into(),
            );
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn url_preserves_encoding_and_fragment() {
        assert_eq!(
            clean_url("https://a.test/?q=a%20b&utm_x=1&flag#f").unwrap(),
            "https://a.test/?q=a%20b&flag#f"
        );
        assert_eq!(
            clean_url("https://a.test/?fbclid=1").unwrap(),
            "https://a.test/"
        );
        assert!(clean_url("file:///c:/foo").is_err());
    }
    #[test]
    fn text_actions() {
        assert_eq!(transform(2, "iced café").unwrap(), "ICED CAFÉ");
        assert_eq!(transform(3, "ICED CAFÉ").unwrap(), "iced café");
        assert_eq!(transform(1, "[ 1, 2 ]").unwrap(), "[1,2]");
        assert!(transform(0, "[").is_err());
        assert_eq!(transform(4, "a  b\n\nc   d").unwrap(), "a b\n\nc d");
    }
    #[test]
    fn resize_boundaries() {
        assert_eq!(dimensions((300, 200), "100"), Some((100, 67)));
        assert_eq!(dimensions((300, 200), "0"), None);
        assert_eq!(dimensions((1, 1), "9000"), None);
    }
    #[test]
    fn round_trip_and_no_overwrite() {
        for format in [ImageFormat::Png, ImageFormat::Jpeg, ImageFormat::WebP] {
            let path = std::env::temp_dir().join(format!(
                "nuvra-{}-{format:?}-{}.{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos(),
                format.extensions_str()[0]
            ));
            let img = DynamicImage::new_rgba8(4, 4);
            export(&img, (2, 2), format, &path).unwrap();
            assert!(export(&img, (3, 3), format, &path).is_err());
            let out = image::open(&path).unwrap();
            std::fs::remove_file(path).unwrap();
            assert_eq!(out.dimensions(), (2, 2));
            if format == ImageFormat::Jpeg {
                assert!(out.get_pixel(0, 0)[0] > 250)
            }
        }
    }
}
