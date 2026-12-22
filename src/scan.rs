use crate::{AppWindow, ToolsBridge};
use image::{DynamicImage, GrayImage, Luma};
use slint::{ComponentHandle, Image, Rgba8Pixel, SharedPixelBuffer};

fn make_qr(text: &str) -> Result<GrayImage, String> {
    if text.is_empty() {
        return Err("Enter some text first.".into());
    }
    let code =
        qrcode::QrCode::new(text.as_bytes()).map_err(|_| "Too much data for one QR code.")?;
    let n = code.width() + 8;
    let scale = 768 / n;
    Ok(GrayImage::from_fn(
        (n * scale) as u32,
        (n * scale) as u32,
        |x, y| {
            let (a, b) = (x as usize / scale, y as usize / scale);
            let black = (4..n - 4).contains(&a)
                && (4..n - 4).contains(&b)
                && code[(a - 4, b - 4)] == qrcode::Color::Dark;
            Luma([if black { 0 } else { 255 }])
        },
    ))
}

pub fn read(img: &DynamicImage) -> Result<String, String> {
    let gray = if img.width().max(img.height()) > 3000 {
        img.thumbnail(3000, 3000).to_luma8()
    } else {
        img.to_luma8()
    };
    let mut prepared = rqrr::PreparedImage::prepare_from_greyscale(
        gray.width() as usize,
        gray.height() as usize,
        |x, y| gray.get_pixel(x as u32, y as u32)[0],
    );
    let values = prepared
        .detect_grids()
        .into_iter()
        .filter_map(|g| g.decode().ok().map(|(_, s)| s))
        .collect::<Vec<_>>();
    if values.is_empty() {
        Err("No readable QR code found.".into())
    } else {
        Ok(values.join("\n"))
    }
}

#[cfg(windows)]
pub fn ocr(img: &DynamicImage, locale: &str) -> Result<String, String> {
    use windows::{
        Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap},
        Media::Ocr::OcrEngine,
        Security::Cryptography::CryptographicBuffer,
    };
    let run = || -> windows::core::Result<String> {
        let engine = if locale.is_empty() || locale == "Auto" {
            OcrEngine::TryCreateFromUserProfileLanguages()?
        } else {
            let lang = windows::Globalization::Language::CreateLanguage(
                &windows::core::HSTRING::from(locale),
            )?;
            OcrEngine::TryCreateFromLanguage(&lang)?
        };
        let limit = OcrEngine::MaxImageDimension()?.min(4096);
        let gray = if img.width().max(img.height()) > limit {
            img.thumbnail(limit, limit).to_luma8()
        } else {
            img.to_luma8()
        };
        let buf = CryptographicBuffer::CreateFromByteArray(gray.as_raw())?;
        let bmp = SoftwareBitmap::CreateCopyFromBuffer(
            &buf,
            BitmapPixelFormat::Gray8,
            gray.width() as _,
            gray.height() as _,
        )?;
        let result = engine.RecognizeAsync(&bmp)?.join()?;
        Ok(result.Text()?.to_string())
    };
    let text = run().map_err(|e| {
        format!(
            "Windows OCR unavailable. Check installed language packs ({:?}).",
            e.code()
        )
    })?;
    if text.trim().is_empty() {
        Err("No text detected.".into())
    } else {
        Ok(text)
    }
}
#[cfg(not(windows))]
pub fn ocr(_: &DynamicImage, _: &str) -> Result<String, String> {
    Err("OCR requires Windows in this preview.".into())
}

pub fn setup(ui: &AppWindow) {
    let weak = ui.as_weak();
    ui.global::<ToolsBridge>().on_copy_qr(move || {
        let Some(ui) = weak.upgrade() else { return };
        let bridge = ui.global::<ToolsBridge>();
        let result = make_qr(&bridge.get_qr_text()).and_then(|gray| {
            let img = DynamicImage::ImageLuma8(gray).into_rgba8();
            let data = arboard::ImageData {
                width: img.width() as usize,
                height: img.height() as usize,
                bytes: img.into_raw().into(),
            };
            arboard::Clipboard::new()
                .and_then(|mut c| {
                    let writer = c.set();
                    #[cfg(windows)]
                    let writer = {
                        use arboard::SetExtWindows;
                        writer.exclude_from_monitoring()
                    };
                    writer.image(data)
                })
                .map_err(|_| String::from("Clipboard unavailable."))
        });
        ui.react(if result.is_ok() { 29 } else { 34 });
        bridge.set_qr_note(
            result
                .err()
                .unwrap_or_else(|| "Copied to clipboard.".into())
                .into(),
        );
    });
    let weak = ui.as_weak();
    ui.global::<ToolsBridge>().on_qr(move |save| {
        let Some(ui) = weak.upgrade() else { return };
        let t = ui.global::<ToolsBridge>();
        let result = (|| -> Result<&str, String> {
            let img = DynamicImage::ImageLuma8(make_qr(t.get_qr_text().as_str())?);
            let rgba = img.to_rgba8();
            t.set_qr_preview(Image::from_rgba8(
                SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
                    rgba.as_raw(),
                    rgba.width(),
                    rgba.height(),
                ),
            ));
            if save {
                let Some(mut path) = rfd::FileDialog::new()
                    .add_filter("PNG", &["png"])
                    .set_file_name("Nuvra-QR.png")
                    .save_file()
                else {
                    return Ok("");
                };
                path.set_extension("png");
                crate::tools::export(
                    &img,
                    (img.width(), img.height()),
                    image::ImageFormat::Png,
                    &path,
                    90,
                )?;
                Ok("QR saved.")
            } else {
                Ok("Ready to scan.")
            }
        })();
        match &result {
            Ok("") => {}
            Ok(_) => ui.react(if save { 32 } else { 7 }),
            Err(_) => ui.react(34),
        }
        if result.is_err() {
            t.set_qr_preview(Image::default());
        }
        t.set_qr_note(result.map(|s| s.to_string()).unwrap_or_else(|e| e).into());
    });
}
#[test]
fn qr_roundtrip() {
    let text = "Nuvra / İstanbul 42";
    assert_eq!(
        read(&DynamicImage::ImageLuma8(make_qr(text).unwrap())).unwrap(),
        text
    );
    assert!(make_qr("").is_err());
    assert!(read(&DynamicImage::new_rgb8(32, 32)).is_err());
}
#[cfg(windows)]
#[test]
#[ignore = "requires a Windows OCR language pack"]
fn windows_ocr() {
    let image = image::open("docs/media/home.png").unwrap();
    let text = ocr(&image, "").unwrap();
    println!("{text}");
    assert!(text.len() > 20);
}
