use image::{DynamicImage, GenericImageView, ImageFormat};
use std::io::{Cursor, Write};

pub fn region(img: &DynamicImage, op: i32, coords: [f32; 4]) -> Result<DynamicImage, String> {
    let (w, h) = img.dimensions();
    let [x, y, a, b] = coords.map(|v| v.clamp(0., 1.));
    let (l, t) = ((x.min(a) * w as f32) as u32, (y.min(b) * h as f32) as u32);
    let (r, b) = (
        (x.max(a) * w as f32).ceil() as u32,
        (y.max(b) * h as f32).ceil() as u32,
    );
    if l >= r || t >= b {
        return Err("Invalid selection".into());
    }
    let (w, h) = (r - l, b - t);
    let cut = img.crop_imm(l, t, w, h);
    use image::imageops::FilterType::*;
    let patch = match op {
        5 => return Ok(cut),
        6 => cut.blur(9.),
        7 => cut
            .resize_exact((w / 14).max(1), (h / 14).max(1), Triangle)
            .resize_exact(w, h, Nearest),
        8 => DynamicImage::ImageRgb8(image::RgbImage::new(w, h)),
        _ => return Err("Invalid selection".into()),
    };
    let mut dst = img.to_rgba8();
    image::imageops::replace(&mut dst, &patch.to_rgba8(), l.into(), t.into());
    Ok(DynamicImage::ImageRgba8(dst))
}

pub fn palette(img: &DynamicImage) -> Vec<String> {
    let mut bins = vec![(0u32, 0u32, 0u32, 0u32); 4096];
    let sample = if img.width().max(img.height()) > 180 {
        img.thumbnail(180, 180).to_rgba8()
    } else {
        img.to_rgba8()
    };
    for p in sample.pixels() {
        let [r, g, b, a] = p.0.map(usize::from);
        if a < 128 {
            continue;
        }
        let slot = &mut bins[(r >> 4) * 256 + (g >> 4) * 16 + (b >> 4)];
        slot.0 += 1;
        slot.1 += r as u32;
        slot.2 += g as u32;
        slot.3 += b as u32;
    }
    bins.sort_by_key(|v| std::cmp::Reverse(v.0));
    let mut out: Vec<[i32; 3]> = vec![];
    for (n, r, g, b) in bins {
        if n == 0 || out.len() == 6 {
            break;
        }
        let col = [r, g, b].map(|v| (v / n) as i32);
        if out
            .iter()
            .all(|prev| (0..3).map(|i| (prev[i] - col[i]).pow(2)).sum::<i32>() > 1450)
        {
            out.push(col);
        }
    }
    out.into_iter()
        .map(|[r, g, b]| format!("#{r:02X}{g:02X}{b:02X}"))
        .collect()
}

pub fn pdf(img: &DynamicImage) -> Result<Vec<u8>, String> {
    let (w, h) = img.dimensions();
    let mut jpg = Cursor::new(Vec::new());
    img.to_rgb8()
        .write_to(&mut jpg, ImageFormat::Jpeg)
        .map_err(|e| e.to_string())?;
    let jpg = jpg.into_inner();
    let scale = 842. / w.max(h) as f64;
    let (a, b) = (w as f64 * scale, h as f64 * scale);
    let commands = format!("q {a:.3} 0 0 {b:.3} 0 0 cm /X Do Q\n");
    let mut data = b"%PDF-1.4\n".to_vec();
    let mut offsets = vec![];
    for (i,body) in [
 "<< /Type /Catalog /Pages 2 0 R >>".into(),
 "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
 format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {a:.3} {b:.3}] /Resources << /XObject << /X 4 0 R >> >> /Contents 5 0 R >>"),
 format!("<< /Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream",jpg.len()),
 format!("<< /Length {} >>\nstream\n{commands}endstream",commands.len())
 ].iter().enumerate(){
 offsets.push(data.len());writeln!(data,"{} 0 obj\n{body}",i+1).unwrap();
 if i==3{data.extend(&jpg);data.extend(b"\nendstream\n");}
 data.extend(b"endobj\n");
 }
    let start = data.len();
    data.extend(b"xref\n0 6\n0000000000 65535 f \n");
    for pos in offsets {
        writeln!(data, "{pos:010} 00000 n ").unwrap();
    }
    write!(
        data,
        "trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n"
    )
    .unwrap();
    Ok(data)
}
#[test]
fn redaction_and_pdf() {
    let original =
        DynamicImage::ImageRgb8(image::RgbImage::from_pixel(50, 50, image::Rgb([255, 0, 0])));
    let img = region(&original, 8, [0.5, 0.5, 0., 0.]).unwrap();
    assert_eq!(img.get_pixel(5, 5).0, [0, 0, 0, 255]);
    assert_eq!(img.get_pixel(30, 30), original.get_pixel(30, 30));
    assert_eq!(palette(&original), ["#FF0000"]);
    let bytes = pdf(&img).unwrap();
    assert!(bytes.ends_with(b"%%EOF\n"));
    assert!(bytes.starts_with(b"%PDF-"));
}
