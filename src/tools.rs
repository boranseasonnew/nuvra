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
    preview(img)
}
fn paste_image() -> Result<(DynamicImage, SharedPixelBuffer<Rgba8Pixel>), String> {
    let data = arboard::Clipboard::new()
        .and_then(|mut c| c.get_image())
        .map_err(|_| "Copy an image first.")?;
    let (w, h) = (data.width as u32, data.height as u32);
    dimensions((w, h), &w.to_string()).ok_or("Clipboard image too large.")?;
    preview(DynamicImage::ImageRgba8(
        image::RgbaImage::from_raw(w, h, data.bytes.into_owned())
            .ok_or("Invalid clipboard image.")?,
    ))
}
fn preview(img: DynamicImage) -> Result<(DynamicImage, SharedPixelBuffer<Rgba8Pixel>), String> {
    let rgba = img
        .thumbnail(img.width().min(960), img.height().min(960))
        .into_rgba8();
    let preview = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
        rgba.as_raw(),
        rgba.width(),
        rgba.height(),
    );
    Ok((img, preview))
}

pub(crate) fn export(
    img: &DynamicImage,
    size: (u32, u32),
    format: ImageFormat,
    path: &Path,
    quality: u8,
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
    if format == ImageFormat::Jpeg {
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, quality).encode_image(img)
    } else {
        img.write_to(&mut bytes, format)
    }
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

fn adjust(img: &DynamicImage, op: i32) -> DynamicImage {
    match op {
        0 => img.rotate90(),
        1 => img.fliph(),
        2 => img.grayscale(),
        _ => {
            let side = img.width().min(img.height());
            img.crop_imm(
                (img.width() - side) / 2,
                (img.height() - side) / 2,
                side,
                side,
            )
        }
    }
}

#[test]
fn image_operations() {
    let src = DynamicImage::ImageRgb8(image::RgbImage::from_fn(5, 3, |x, y| {
        image::Rgb([x as u8, y as u8, 255])
    }));
    assert_eq!(adjust(&src, 0).dimensions(), (3, 5));
    assert_eq!(adjust(&src, 1).get_pixel(0, 0), src.get_pixel(4, 0));
    assert_eq!(adjust(&src, 2).color(), image::ColorType::L8);
    assert_eq!(adjust(&src, 3).get_pixel(0, 0), src.get_pixel(1, 0));
}

pub fn setup(window: &AppWindow) {
    let b = window.global::<ToolsBridge>();
    let original = Arc::new(Mutex::new(None::<Arc<DynamicImage>>));
    let backup = original.clone();

    let current = Arc::new(Mutex::new(None::<Arc<DynamicImage>>));
    let state = current.clone();
    let weak = window.as_weak();
    b.on_pick(move |paste| {
        let path = if paste {
            "Clipboard.png".into()
        } else {
            let Some(path) = rfd::FileDialog::new()
                .add_filter("Image", &["png", "jpg", "jpeg", "webp"])
                .pick_file()
            else {
                return;
            };
            path
        };
        let Some(win) = weak.upgrade() else { return };
        let bridge = win.global::<ToolsBridge>();
        bridge.set_busy(true);
        bridge.set_scanned("".into());
        bridge.set_image_note("Opening image…".into());
        let state = state.clone();
        let backup = backup.clone();
        let weak = weak.clone();
        std::thread::spawn(move || {
            let result = if paste { paste_image() } else { load(&path) };
            let _ = weak.upgrade_in_event_loop(move |win| {
                let b = win.global::<ToolsBridge>();
                b.set_busy(false);
                match result {
                    Ok((img, preview)) => {
                        win.react(3);
                        let (w, h) = img.dimensions();
                        *state.lock().unwrap() = Some(Arc::new(img));
                        *backup.lock().unwrap() = None;
                        b.set_modified(false);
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
                            "Exports omit source metadata and keep the first frame only.".into(),
                        );
                    }
                    Err(e) => {
                        win.react(34);
                        b.set_image_note(e.into())
                    }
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
                    "Exports omit source metadata and keep the first frame only."
                } else {
                    "Enter a valid width. Maximum size is 32 MP and 16,384 px per side."
                }
                .into(),
            );
        }
    });
    let weak = window.as_weak();
    let state = current.clone();
    b.on_adjust(move |op| {
        let Some(win) = weak.upgrade() else { return };
        let b = win.global::<ToolsBridge>();
        if b.get_busy() {
            return;
        }
        let Some(img) = state.lock().unwrap().clone() else {
            return;
        };
        let mut backup = original.lock().unwrap();
        let source = if op == 4 {
            let Some(src) = backup.take() else { return };
            src
        } else {
            backup.get_or_insert_with(|| img.clone());
            img
        };
        b.set_busy(true);
        b.set_scanned("".into());
        let weak = weak.clone();
        let state = state.clone();
        std::thread::spawn(move || {
            let result = preview(if op == 4 {
                Arc::unwrap_or_clone(source)
            } else {
                adjust(&source, op)
            });
            let _ = weak.upgrade_in_event_loop(move |win| {
                let b = win.global::<ToolsBridge>();
                b.set_busy(false);
                if let Ok((img, pixels)) = result {
                    let (w, h) = img.dimensions();
                    *state.lock().unwrap() = Some(Arc::new(img));
                    b.set_preview(slint::Image::from_rgba8(pixels));
                    b.set_modified(op != 4);
                    win.react(24 + op);
                    b.set_dimensions(format!("{w} × {h} px").into());
                    b.set_pixels(w.to_string().into());
                    b.set_target_height(h.to_string().into());
                    b.set_image_note("The source file is unchanged.".into());
                }
            });
        });
    });
    let weak = window.as_weak();
    b.on_snip(move || {
        let Some(win) = weak.upgrade() else { return };
        win.set_page(3);
        win.react(6);
        #[cfg(windows)]
        let message = if std::process::Command::new("explorer.exe")
            .arg("ms-screenclip:")
            .spawn()
            .is_ok()
        {
            "Select an area, then click Paste image here."
        } else {
            "Press Win + Shift + S, then click Paste image."
        };
        #[cfg(not(windows))]
        let message = "Copy a screenshot with your system tool, then click Paste image.";
        win.global::<ToolsBridge>().set_image_note(message.into());
    });
    let weak = window.as_weak();
    let state = current.clone();
    b.on_scan(move |op| {
        let Some(win) = weak.upgrade() else { return };
        let b = win.global::<ToolsBridge>();
        let Some(img) = state.lock().unwrap().clone() else {
            return;
        };
        b.set_busy(true);
        b.set_image_note("Processing…".into());
        let weak = weak.clone();
        std::thread::spawn(move || {
            let result = match op {
                0 => crate::scan::ocr(&img),
                1 => crate::scan::read(&img),
                _ => crate::canvas::encode_image(&img),
            };
            let _ = weak.upgrade_in_event_loop(move |win| {
                let b = win.global::<ToolsBridge>();
                b.set_busy(false);
                b.set_image_note("".into());
                match result {
                    Err(e) => {
                        win.react(34);
                        b.set_image_note(e.into())
                    }
                    Ok(s) if op == 2 => win
                        .global::<crate::CanvasBridge>()
                        .invoke_insert_image(s.into()),
                    Ok(s) => {
                        win.react(if op == 0 { 8 } else { 7 });
                        b.set_scanned(s.into());
                    }
                }
            });
        });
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
        let quality = b.get_quality().clamp(1, 100) as u8;
        b.set_busy(true);
        b.set_image_note("Saving a copy…".into());
        let weak = weak.clone();
        std::thread::spawn(move || {
            let message = match export(&img, size, fmt, &path, quality) {
                Ok(()) => format!("Saved · {}", path.display()),
                Err(e) => e,
            };
            let _ = weak.upgrade_in_event_loop(move |win| {
                let b = win.global::<ToolsBridge>();
                b.set_busy(false);
                win.react(if message.starts_with("Saved") { 32 } else { 34 });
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
                    win.react([38, 39, 35, 36, 42, 33, 22, 16, 37, 40][op as usize]);
                    b.set_result_text(s.into());
                    b.set_text_note("Done.".into());
                }
                Err(e) => {
                    b.set_result_text("".into());
                    win.react(34);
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
    b.on_copy_scan(move || {
        if let Some(win) = weak.upgrade() {
            let b = win.global::<ToolsBridge>();
            let ok = arboard::Clipboard::new()
                .and_then(|mut c| c.set_text(b.get_scanned().to_string()))
                .is_ok();
            b.set_image_note(
                if ok {
                    win.react(29);
                    "Copied to clipboard."
                } else {
                    win.react(34);
                    "Clipboard unavailable."
                }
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
                    win.react(29);
                    "Copied to clipboard."
                } else {
                    win.react(34);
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
    fn jpeg_quality_changes_size() {
        let img = DynamicImage::ImageRgb8(image::RgbImage::from_fn(160, 160, |x, y| {
            image::Rgb([(x * y) as u8, x as u8, y as u8])
        }));
        let bytes = |q| {
            let path =
                std::env::temp_dir().join(format!("nuvra-test-{}-{q}.jpg", std::process::id()));
            export(&img, (160, 160), ImageFormat::Jpeg, &path, q).unwrap();
            let len = std::fs::metadata(&path).unwrap().len();
            std::fs::remove_file(path).unwrap();
            len
        };
        assert!(bytes(20) < bytes(95));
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
            export(&img, (2, 2), format, &path, 80).unwrap();
            assert!(export(&img, (3, 3), format, &path, 80).is_err());
            let out = image::open(&path).unwrap();
            std::fs::remove_file(path).unwrap();
            assert_eq!(out.dimensions(), (2, 2));
            if format == ImageFormat::Jpeg {
                assert!(out.get_pixel(0, 0)[0] > 250)
            }
        }
    }
}
