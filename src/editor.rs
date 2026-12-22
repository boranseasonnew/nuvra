#[derive(Default)]
struct Edits {
    undo: Vec<Arc<DynamicImage>>,
    redo: Vec<Arc<DynamicImage>>,
}
impl Edits {
    fn push(&mut self, image: Arc<DynamicImage>) {
        self.redo.clear();
        self.undo.push(image);
        while self.undo.len() > 1
            && (self.undo.len() > 12
                || self.undo.iter().map(|i| i.as_bytes().len()).sum::<usize>() > 96 * 1024 * 1024)
        {
            self.undo.remove(0);
        }
    }
    fn step(&mut self, current: Arc<DynamicImage>, undo: bool) -> Option<Arc<DynamicImage>> {
        let (from, to) = if undo {
            (&mut self.undo, &mut self.redo)
        } else {
            (&mut self.redo, &mut self.undo)
        };
        let result = from.pop()?;
        to.push(current);
        Some(result)
    }
}
fn budget_encode(
    img: &DynamicImage,
    size: (u32, u32),
    fmt: ImageFormat,
    quality: u8,
    target: usize,
) -> Result<Vec<u8>, String> {
    if fmt != ImageFormat::Jpeg || target == 0 {
        return encode(img, size, fmt, quality);
    }
    let scaled;
    let source = if img.dimensions() == size {
        img
    } else {
        scaled = img.resize_exact(size.0, size.1, FilterType::Lanczos3);
        &scaled
    };
    let (mut low, mut high) = (1, quality);
    let mut best = None;
    while low <= high {
        let q = low + (high - low) / 2;
        let bytes = encode(source, size, fmt, q)?;
        if bytes.len() <= target {
            best = Some(bytes);
            low = q + 1;
        } else {
            high = q - 1;
        }
    }
    best.ok_or("Target too small. Reduce the width or increase KB.".into())
}
fn watermark(img: &DynamicImage, text: &str) -> Result<DynamicImage, String> {
    use image::{Pixel, Rgba};
    let font = fontdue::Font::from_bytes(
        &include_bytes!("../assets/fonts/Inter.ttf")[..],
        Default::default(),
    )
    .map_err(str::to_owned)?;
    let text = text.trim();
    if text.is_empty() || text.chars().count() > 120 {
        return Err("Invalid watermark".into());
    }
    let mut dst = img.to_rgba8();
    let size = (img.width() as f32 / (text.chars().count() as f32 + 2.))
        .min(img.height() as f32 * 0.06)
        .clamp(6., 120.);
    let length: f32 = text
        .chars()
        .map(|c| font.metrics(c, size).advance_width)
        .sum();
    let mut x = img.width() as f32 - length - size * 0.5;
    if x < 0. || (img.height() as f32) < size * 1.6 {
        return Err("Invalid watermark size".into());
    }
    for c in text.chars() {
        if font.lookup_glyph_index(c) == 0 {
            return Err("Unsupported character".into());
        }
        let (m, mask) = font.rasterize(c, size);
        for (delta, color) in [(1, 0u8), (0, 255)] {
            for (i, a) in mask.iter().enumerate() {
                let col = x as i32 + m.xmin + (i % m.width) as i32 + delta;
                let row = img.height() as i32 - (size * 0.55) as i32 - m.ymin - m.height as i32
                    + (i / m.width) as i32
                    + delta;
                if let Some(p) = dst.get_pixel_mut_checked(col as u32, row as u32) {
                    p.blend(&Rgba([color, color, color, (*a as f32 * 0.82) as u8]));
                }
            }
        }
        x += m.advance_width;
    }
    Ok(DynamicImage::ImageRgba8(dst))
}

#[cfg(windows)]
fn windows_decode(path: &Path) -> Result<DynamicImage, String> {
    use windows::{
        Graphics::Imaging::*, Security::Cryptography::CryptographicBuffer,
        Storage::Streams::InMemoryRandomAccessStream,
    };
    let fail = || "Unsupported image or missing Windows image codec.".to_string();
    if std::fs::metadata(path).map_err(|_| fail())?.len() > 64 * 1024 * 1024 {
        return Err("Image too large".into());
    }
    let src = std::fs::read(path).map_err(|_| fail())?;
    let decode = || -> windows::core::Result<_> {
        let stream = InMemoryRandomAccessStream::new()?;
        let buf = CryptographicBuffer::CreateFromByteArray(&src)?;
        stream.WriteAsync(&buf)?.join()?;
        stream.Seek(0)?;
        let decoder = BitmapDecoder::CreateAsync(&stream)?.join()?;
        let (w, h) = (
            decoder.OrientedPixelWidth()?,
            decoder.OrientedPixelHeight()?,
        );
        if dimensions((w, h), &w.to_string()).is_none() {
            return Ok(None);
        }
        let pixels = decoder
            .GetPixelDataTransformedAsync(
                BitmapPixelFormat::Rgba8,
                BitmapAlphaMode::Straight,
                &BitmapTransform::new()?,
                ExifOrientationMode::RespectExifOrientation,
                ColorManagementMode::ColorManageToSRgb,
            )?
            .join()?
            .DetachPixelData()?;
        Ok(image::RgbaImage::from_raw(w, h, pixels.to_vec()).map(DynamicImage::ImageRgba8))
    };
    decode().map_err(|_| fail())?.ok_or_else(fail)
}

#[test]
fn editor_history_and_size() {
    let img = Arc::new(DynamicImage::new_rgb8(320, 180));
    let marked = Arc::new(watermark(&img, "Nuvra").unwrap());
    assert_ne!(marked.as_bytes(), img.as_bytes());
    let mut edits = Edits::default();
    edits.push(img.clone());
    let undo = edits.step(marked.clone(), true).unwrap();
    assert!(Arc::ptr_eq(&undo, &img));
    assert!(Arc::ptr_eq(&edits.step(undo, false).unwrap(), &marked));
    assert!(
        budget_encode(&marked, (160, 90), ImageFormat::Jpeg, 95, 4096)
            .unwrap()
            .len()
            <= 4096
    );
    assert!(budget_encode(&img, (160, 90), ImageFormat::Jpeg, 95, 10).is_err());
}
