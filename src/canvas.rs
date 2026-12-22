use crate::{AppWindow, CanvasBridge};
use slint::{ComponentHandle, Image, Rgba8Pixel, SharedPixelBuffer};
use std::{cell::RefCell, rc::Rc};
use tiny_skia::{
    Color, FillRule, LineCap, LineJoin, Paint, PathBuilder, Pixmap, Rect, Stroke, Transform,
};

const W: u32 = 1280;
const H: u32 = 720;
const MAX_WIDTH: f32 = 150.;
type Point = (f32, f32);

fn system_font() -> Option<&'static fontdue::Font> {
    static FONT: std::sync::OnceLock<Option<fontdue::Font>> = std::sync::OnceLock::new();
    FONT.get_or_init(|| {
        let windows = std::path::PathBuf::from(
            std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into()),
        );
        [
            windows.join("Fonts/segoeui.ttf"),
            windows.join("Fonts/arial.ttf"),
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf".into(),
            "/usr/share/fonts/truetype/liberation2/LiberationSans-Regular.ttf".into(),
            "/System/Library/Fonts/Supplemental/Arial.ttf".into(),
        ]
        .into_iter()
        .find_map(|p| {
            let bytes = std::fs::read(p).ok()?;
            fontdue::Font::from_bytes(bytes, Default::default()).ok()
        })
    })
    .as_ref()
}

fn typeface(hand: bool) -> Option<&'static fontdue::Font> {
    static HAND: std::sync::OnceLock<Option<fontdue::Font>> = std::sync::OnceLock::new();
    if !hand {
        return system_font();
    }
    HAND.get_or_init(|| {
        let dir = std::path::PathBuf::from(std::env::var_os("WINDIR")?).join("Fonts");
        ["comic.ttf", "LHANDW.TTF"].iter().find_map(|p| {
            fontdue::Font::from_bytes(std::fs::read(dir.join(p)).ok()?, Default::default()).ok()
        })
    })
    .as_ref()
    .or_else(system_font)
}
#[derive(Clone)]
struct Style {
    angle: f32,
    fill: bool,
    opacity: u8,
    group: Option<usize>,
    link: Option<[usize; 2]>,
}
impl Default for Style {
    fn default() -> Self {
        Self {
            angle: 0.,
            fill: false,
            opacity: 255,
            group: None,
            link: None,
        }
    }
}
#[derive(Clone)]
struct Mark {
    style: Style,
    batch: Option<usize>,
    hand: bool,
    target: Option<usize>,
    bitmap: Option<Rc<Pixmap>>,
    label: Rc<String>,
    tool: i32,
    color: Color,
    width: f32,
    points: Vec<Point>,
}

impl Mark {
    fn render_label(&self, surface: &mut Pixmap, x: f32, y: f32) {
        use fontdue::layout::{CoordinateSystem, Layout, LayoutSettings, TextStyle};
        let Some(font) = typeface(self.hand) else {
            return;
        };
        let mut layout = Layout::new(CoordinateSystem::PositiveYDown);
        layout.reset(&LayoutSettings {
            x,
            y,
            max_width: (self.tool == 9).then_some(self.width * 10.),
            ..Default::default()
        });
        layout.append(&[font], &TextStyle::new(&self.label, self.width, 0));
        let color = self.color.to_color_u8();
        let channels = [color.red(), color.green(), color.blue()];
        let data = surface.data_mut();
        for glyph in layout.glyphs() {
            if self.tool == 9 && glyph.y + glyph.height as f32 > y + self.width * 6. {
                continue;
            }
            if glyph.y >= H as f32
                || glyph.y + (glyph.height as f32) < 0.
                || glyph.x >= W as f32
                || glyph.x + (glyph.width as f32) < 0.
            {
                continue;
            }
            let (metrics, mask) = font.rasterize_config(glyph.key);
            for (i, coverage) in mask.into_iter().enumerate() {
                let col = glyph.x as i32 + (i % metrics.width) as i32;
                let row = glyph.y as i32 + (i / metrics.width) as i32;
                if !(0..W as i32).contains(&col) || !(0..H as i32).contains(&row) {
                    continue;
                }
                let offset = (row as usize * W as usize + col as usize) * 4;
                let alpha = u16::from(coverage) * u16::from(self.style.opacity) / 255;
                data[offset + 3] =
                    (alpha + u16::from(data[offset + 3]) * (255 - alpha) / 255) as u8;
                for (dst, src) in data[offset..offset + 3].iter_mut().zip(channels) {
                    *dst = ((u16::from(src) * alpha + u16::from(*dst) * (255 - alpha) + 127) / 255)
                        as u8;
                }
            }
        }
    }

    fn render(&self, surface: &mut Pixmap) {
        let (cx, cy) = self.center();
        let transform = Transform::identity().post_rotate_at(self.style.angle, cx, cy);
        let (x, y) = self.points[0];
        let (a, b) = *self.points.last().unwrap();
        if let Some(bmp) = &self.bitmap {
            let transform =
                Transform::from_scale((a - x) / bmp.width() as f32, (b - y) / bmp.height() as f32)
                    .post_translate(x, y)
                    .post_rotate_at(self.style.angle, cx, cy);
            surface.draw_pixmap(
                0,
                0,
                bmp.as_ref().as_ref(),
                &tiny_skia::PixmapPaint {
                    opacity: self.style.opacity as f32 / 255.,
                    ..Default::default()
                },
                transform,
                None,
            );
            return;
        }
        if matches!(self.tool, 6 | 9) {
            let draw = |dst: &mut Pixmap| {
                if self.tool == 9 {
                    let mut paint = Paint::default();
                    paint.set_color_rgba8(255, 228, 130, self.style.opacity);
                    if let Some(rect) = Rect::from_xywh(a, b, self.width * 11., self.width * 7.) {
                        dst.fill_rect(rect, &paint, Transform::identity(), None);
                    }
                    self.render_label(dst, a + self.width * 0.5, b + self.width * 0.5);
                } else {
                    self.render_label(dst, a, b);
                }
            };
            if self.style.angle == 0. {
                draw(surface);
            } else {
                let mut layer = Pixmap::new(W, H).unwrap();
                draw(&mut layer);
                surface.draw_pixmap(0, 0, layer.as_ref(), &Default::default(), transform, None);
            }
            return;
        }
        let mut paint = Paint::default();
        paint.set_color(if self.tool == 5 {
            Color::WHITE
        } else {
            let c = self.color.to_color_u8();
            Color::from_rgba8(c.red(), c.green(), c.blue(), self.style.opacity)
        });
        if self.points.len() == 1 {
            if let Some(dot) = PathBuilder::from_circle(x, y, self.width / 2.) {
                surface.fill_path(&dot, &paint, FillRule::Winding, transform, None);
            }
            return;
        }
        let path = if self.tool == 2 || self.tool == 3 {
            let Some(rect) = Rect::from_xywh(
                x.min(a),
                y.min(b),
                (a - x).abs().max(0.1),
                (b - y).abs().max(0.1),
            ) else {
                return;
            };
            if self.tool == 2 {
                Some(PathBuilder::from_rect(rect))
            } else {
                PathBuilder::from_oval(rect)
            }
        } else {
            let mut path = PathBuilder::new();
            path.move_to(x, y);
            if matches!(self.tool, 0 | 18 | 19) && self.points.len() > 2 {
                for pair in self.points[1..].windows(2) {
                    let (p, q) = (pair[0], pair[1]);
                    path.quad_to(p.0, p.1, (p.0 + q.0) / 2., (p.1 + q.1) / 2.);
                }
                path.line_to(a, b);
            } else {
                for &(px, py) in &self.points[1..] {
                    path.line_to(px, py);
                }
            }
            if self.tool == 4 {
                let angle = (b - y).atan2(a - x);
                let len = (12. + 2. * self.width).min((b - y).hypot(a - x) * 0.45);
                for theta in [angle - 0.52, angle + 0.52] {
                    path.move_to(a, b);
                    path.line_to(a - len * theta.cos(), b - len * theta.sin());
                }
            }
            path.finish()
        };
        if let Some(path) = path {
            if self.style.fill && matches!(self.tool, 2 | 3) {
                surface.fill_path(&path, &paint, FillRule::Winding, transform, None);
            }
            let stroke = Stroke {
                width: self.width,
                line_cap: LineCap::Round,
                line_join: LineJoin::Round,
                ..Default::default()
            };
            surface.stroke_path(&path, &paint, &stroke, transform, None);
        }
    }
}

// Keep vector commands for undo. None represents a reversible clear.
#[derive(Default)]
struct Drawing {
    pages: Vec<Drawing>,
    page: usize,
    clipboard: Vec<(usize, Mark)>,
    marquee: Option<(Point, Point)>,
    toggle: Option<usize>,
    gesture: Option<(Point, Option<Point>)>,
    selection: Vec<usize>,
    guides: Vec<Point>,
    offset: Point,
    zoom_steps: i32,
    anchor: Option<Point>,
    history: Vec<Option<Mark>>,
    future: Vec<Option<Mark>>,
    draft: Option<Mark>,
    cache: Option<Pixmap>,
}

// The project stores the current vector scene, never undone or cleared marks.
type StoredMark = (i32, [u8; 3], f32, bool, String, Vec<Point>);
type Project = (String, Point, i32, Vec<StoredMark>);
type Extra = (f32, bool, u8, Option<usize>, Option<[usize; 2]>);
type Sheet = (Point, i32, Vec<(StoredMark, Extra)>);
type Notebook = (String, usize, Vec<Sheet>);
const MAX_DOC: usize = 16 * 1024 * 1024;
impl Drawing {
    fn sheet(&self) -> Sheet {
        let items = self.scene();
        let ids: std::collections::HashMap<_, _> = items
            .iter()
            .enumerate()
            .map(|(idx, (id, _))| (*id, idx))
            .collect();
        let objects = items
            .into_iter()
            .map(|(_, m)| {
                let c = m.color.to_color_u8();
                let points = m.points.into_iter().map(|p| self.world(p)).collect();
                let style = m.style;
                let link = style
                    .link
                    .and_then(|[a, b]| Some([*ids.get(&a)?, *ids.get(&b)?]));
                (
                    (
                        m.tool,
                        [c.red(), c.green(), c.blue()],
                        (m.width / self.scale()).clamp(0.5, MAX_WIDTH),
                        m.hand,
                        (*m.label).clone(),
                        points,
                    ),
                    (style.angle, style.fill, style.opacity, style.group, link),
                )
            })
            .collect();
        (self.offset, self.zoom_steps, objects)
    }
    fn encode(&self) -> Result<Vec<u8>, String> {
        let mut sheets: Vec<_> = self.pages.iter().map(Self::sheet).collect();
        sheets.insert(self.page, self.sheet());
        let data =
            serde_json::to_vec(&("nuvra/2", self.page, sheets)).map_err(|e| e.to_string())?;
        Self::decode(&data)?;
        Ok(data)
    }
    fn decode(data: &[u8]) -> Result<Self, String> {
        if data.len() > MAX_DOC {
            return Err("Project exceeds 16 MiB.".into());
        }
        let (page, sheets) = match serde_json::from_slice::<Notebook>(data) {
            Ok((v, page, sheets)) if v == "nuvra/2" => (page, sheets),
            _ => {
                let (v, offset, z, objects): Project =
                    serde_json::from_slice(data).map_err(|_| "Invalid Nuvra project.")?;
                if v != "nuvra/1" {
                    return Err("Unsupported project or view.".into());
                }
                (
                    0,
                    vec![(
                        offset,
                        z,
                        objects
                            .into_iter()
                            .map(|m| (m, (0., false, 255, None, None)))
                            .collect(),
                    )],
                )
            }
        };
        if page >= sheets.len() || sheets.len() > 64 {
            return Err("Invalid Nuvra project.".into());
        }
        let mut images = 0;
        let mut pages = sheets
            .into_iter()
            .map(|sheet| Self::decode_sheet(sheet, &mut images))
            .collect::<Result<Vec<_>, _>>()?;
        let mut d = pages.remove(page);
        d.page = page;
        d.pages = pages;
        Ok(d)
    }
    fn decode_sheet(
        (offset, zoom_steps, objects): Sheet,
        images: &mut usize,
    ) -> Result<Self, String> {
        let valid = |(x, y): Point| x.abs() < 10_000_000. && y.abs() < 10_000_000.;
        if !valid(offset) || !(-6..=6).contains(&zoom_steps) || objects.len() > 10_000 {
            return Err("Unsupported project or view.".into());
        }
        let mut drawing = Self {
            offset,
            zoom_steps,
            ..Default::default()
        };
        let count = objects.len();
        let mut groups = std::collections::HashMap::new();
        let linked: Vec<_> = objects.iter().map(|(_, e)| e.4.is_some()).collect();
        for ((tool, [r, g, b], width, hand, label, points), (angle, fill, opacity, group, link)) in
            objects
        {
            if !matches!(tool, 0..=6 | 9 | 10 | 18 | 19)
                || !(0. ..360.).contains(&angle)
                || link.is_some_and(|[a, b]| {
                    tool != 4 || a == b || a >= count || b >= count || linked[a] || linked[b]
                })
                || !(0.5..=MAX_WIDTH).contains(&width)
                || (tool != 10 && label.chars().count() > 512)
                || points.is_empty()
                || !points.iter().copied().all(valid)
            {
                return Err("Invalid drawing object.".into());
            }
            drawing.history.push(Some(Mark {
                style: Style {
                    angle,
                    fill,
                    opacity,
                    group: group.map(|g| *groups.entry(g).or_insert(drawing.history.len())),
                    link,
                },
                batch: None,
                target: None,
                tool,
                hand,
                bitmap: if tool == 10 {
                    *images += 1;
                    if *images > 16 || points.len() != 2 {
                        return Err("Invalid image count or bounds.".into());
                    }
                    Some(decode_image(&label)?)
                } else {
                    None
                },
                label: Rc::new(label),
                color: Color::from_rgba8(r, g, b, 255),
                width,
                points,
            }));
        }
        Ok(drawing)
    }
    fn file_action(&mut self, save: bool, warning: &str) -> Result<String, String> {
        use std::io::{Read, Write};
        let dialog = rfd::FileDialog::new().add_filter("Nuvra Canvas", &["nuvra"]);
        if save {
            let Some(file) = dialog.set_file_name("Sketch.nuvra").save_file() else {
                return Ok(String::new());
            };
            if !file
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("nuvra"))
            {
                return Err("Use a .nuvra filename.".into());
            }
            let data = self.encode()?;
            let mut f = std::fs::File::create_new(&file)
                .map_err(|_| "Choose a new file name in a writable folder.")?;
            f.write_all(&data)
                .and_then(|_| f.sync_all())
                .map_err(|_| "Saving failed. Check disk space.")?;
            Ok("Saved editable project.".into())
        } else {
            let Some(file) = dialog.pick_file() else {
                return Ok(String::new());
            };
            let mut bytes = Vec::new();
            std::fs::File::open(file)
                .and_then(|f| f.take(MAX_DOC as u64 + 1).read_to_end(&mut bytes))
                .map_err(|_| "Could not read the project.")?;
            let incoming = Self::decode(&bytes)?;
            if !self.pages.is_empty() || !self.history.is_empty() || !self.future.is_empty() {
                let choice = rfd::MessageDialog::new()
                    .set_title("Nuvra")
                    .set_description(warning)
                    .set_buttons(rfd::MessageButtons::OkCancel)
                    .show();
                if choice != rfd::MessageDialogResult::Ok {
                    return Ok(String::new());
                }
            }
            *self = incoming;
            Ok("Project opened.".into())
        }
    }

    fn scale(&self) -> f32 {
        1.25_f32.powi(self.zoom_steps)
    }
    fn world(&self, p: Point) -> Point {
        (
            (p.0 - self.offset.0) / self.scale(),
            (p.1 - self.offset.1) / self.scale(),
        )
    }
    fn zoom(&mut self, op: i32) {
        self.zoom_at(op, (640., 360.));
    }
    fn zoom_at(&mut self, op: i32, p: Point) {
        let center = self.world(p);
        if op == 6 {
            self.offset = (0., 0.);
            self.zoom_steps = 0;
        } else {
            self.zoom_steps = (self.zoom_steps + if op == 5 { 1 } else { -1 }).clamp(-6, 6);
            self.offset = (p.0 - center.0 * self.scale(), p.1 - center.1 * self.scale());
        }
        self.cache = None;
    }
    fn scene(&self) -> Vec<(usize, Mark)> {
        let start = self
            .history
            .iter()
            .rposition(Option::is_none)
            .map_or(0, |i| i + 1);
        let mut items: Vec<(usize, Mark)> = Vec::new();
        for (id, m) in self
            .history
            .iter()
            .enumerate()
            .skip(start)
            .filter_map(|(i, m)| m.as_ref().map(|m| (i, m)))
            .chain(self.draft.as_ref().map(|m| (self.history.len(), m)))
        {
            if let Some(idx) = m.target {
                if m.tool == 11 {
                    if let Some((_, item)) = items.iter_mut().find(|(i, _)| *i == idx) {
                        item.label = m.label.clone();
                    }
                } else if m.tool == 7 {
                    if let Some((_, item)) = items.iter_mut().find(|(i, _)| *i == idx) {
                        let end = m.points.last().unwrap();
                        item.shift((end.0 - m.points[0].0, end.1 - m.points[0].1));
                    }
                } else {
                    Self::apply_command(&mut items, m, id);
                }
            } else {
                items.push((id, m.clone()));
            }
        }
        let z = self.scale();
        let centers: std::collections::HashMap<_, _> = items
            .iter()
            .filter(|(_, m)| m.style.link.is_none())
            .map(|(id, m)| (*id, m.center()))
            .collect();
        for (_, m) in &mut items {
            if let Some([a, b]) = m.style.link
                && let (Some(x), Some(y)) = (centers.get(&a), centers.get(&b))
            {
                m.points = vec![*x, *y];
            }
            for p in &mut m.points {
                *p = (p.0 * z + self.offset.0, p.1 * z + self.offset.1);
            }
            m.width *= z;
        }
        items
    }
    fn hit(&self, p: Point) -> Option<usize> {
        self.scene()
            .into_iter()
            .rev()
            .find_map(|(i, m)| m.accurate_hit(p).then_some(i))
    }
    fn revise(&mut self, index: usize, text: &str) -> bool {
        if text.trim().is_empty() || text.chars().count() > 512 {
            return false;
        }
        let Some(mut item) = self.history.get(index).cloned().flatten() else {
            return false;
        };
        if !matches!(item.tool, 6 | 9) {
            return false;
        }
        item.target = Some(index);
        item.tool = 11;
        item.label = Rc::new(text.to_owned());
        self.history.push(Some(item));
        self.future.clear();
        self.cache = None;
        true
    }
    fn preview(&mut self) -> Pixmap {
        // Keep the committed white page intact. An in-progress stroke can
        // be composited once over it without replaying every existing layer.
        if let Some(base) = &self.cache {
            let Some(draft) = &self.draft else {
                return base.clone();
            };
            if draft.target.is_none() && draft.style.link.is_none() {
                let mut surface = base.clone();
                let mut mark = draft.clone();
                let z = self.scale();
                for point in &mut mark.points {
                    *point = (point.0 * z + self.offset.0, point.1 * z + self.offset.1);
                }
                mark.width *= z;
                mark.render(&mut surface);
                return surface;
            }
        }
        let mut surface = Pixmap::new(W, H).unwrap();
        surface.fill(Color::WHITE);
        for (_, m) in self.scene() {
            m.render(&mut surface);
        }
        if self.draft.is_none() {
            self.cache = Some(surface.clone());
        }
        surface
    }
    fn pointer(&mut self, phase: i32, pos: Point, tool: i32, color: Color, width: f32) {
        if tool == 8 {
            if phase == 0 {
                self.anchor = Some(pos);
            }
            if let Some(last) = self.anchor {
                self.offset.0 += pos.0 - last.0;
                self.offset.1 += pos.1 - last.1;
                self.cache = None;
                self.anchor = if phase <= 1 { Some(pos) } else { None };
            }
            return;
        }
        let target = if tool == 7 && phase == 0 {
            let Some(i) = self.hit(pos) else { return };
            Some(i)
        } else {
            None
        };
        let pos = self.world(pos);
        match phase {
            0 => {
                self.draft = Some(Mark {
                    style: Style::default(),
                    batch: None,
                    bitmap: None,
                    label: Rc::default(),
                    hand: false,
                    target,
                    tool,
                    color,
                    width,
                    points: vec![pos],
                })
            }
            1 | 2 => {
                if let Some(mark) = self.draft.as_mut() {
                    if !matches!(mark.tool, 0 | 5 | 18 | 19) {
                        mark.points.truncate(1);
                    }
                    if matches!(mark.tool, 6 | 9) {
                        mark.points.clear();
                    }
                    if mark.points.last() != Some(&pos) {
                        mark.points.push(pos);
                    }
                    if phase == 2 {
                        self.cache = Some(self.preview());
                        self.history.push(self.draft.take());
                        self.future.clear();
                    }
                }
            }
            _ => self.draft = None,
        }
    }

    fn edit(&mut self, op: i32) {
        self.gesture = None;
        self.marquee = None;
        self.selection.clear();
        self.draft = None;
        self.cache = None;
        match op {
            0 => {
                if let Some(item) = self.history.pop() {
                    let batch = item.as_ref().and_then(|m| m.batch);
                    self.future.push(item);
                    while batch.is_some()
                        && self.history.last().and_then(|m| m.as_ref()?.batch) == batch
                    {
                        self.future.push(self.history.pop().unwrap());
                    }
                }
            }
            1 => {
                if let Some(item) = self.future.pop() {
                    let batch = item.as_ref().and_then(|m| m.batch);
                    self.history.push(item);
                    while batch.is_some()
                        && self.future.last().and_then(|m| m.as_ref()?.batch) == batch
                    {
                        self.history.push(self.future.pop().unwrap());
                    }
                }
            }
            2 if matches!(self.history.last(), Some(Some(_))) => {
                self.history.push(None);
                self.future.clear();
            }
            _ => {}
        }
    }

    fn show(&mut self, window: &AppWindow) {
        let bridge = window.global::<CanvasBridge>();
        let surface = self.decorated(bridge.get_grid());
        bridge.set_page((self.page + 1) as i32);
        bridge.set_pages((self.pages.len() + 1) as i32);
        bridge.set_copied(!self.clipboard.is_empty());
        if self.draft.is_none() {
            let layers = self
                .scene()
                .into_iter()
                .rev()
                .map(|(i, m)| {
                    if self.selection.contains(&i) {
                        -1 - m.tool
                    } else {
                        1 + m.tool
                    }
                })
                .collect::<Vec<_>>();
            bridge.set_layers(Rc::new(slint::VecModel::from(layers)).into());
        }
        if self.selection.len() == 1
            && self.draft.is_none()
            && let Some((_, m)) = self
                .scene()
                .into_iter()
                .find(|(id, _)| *id == self.selection[0])
        {
            bridge.set_filled(m.style.fill);
        }
        bridge.set_count(self.selection.len() as i32);
        let pixels = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(surface.data(), W, H);
        bridge.set_paper(Image::from_rgba8_premultiplied(pixels));
        bridge.set_zoom((self.scale() * 100.).round() as i32);
        bridge.set_can_undo(!self.history.is_empty());
        bridge.set_can_redo(!self.future.is_empty());
        bridge.set_notice("".into());
    }
}

pub fn encode_image(img: &image::DynamicImage) -> Result<String, String> {
    use base64::Engine;
    let img = img
        .thumbnail(img.width().min(1080), img.height().min(620))
        .to_rgba8();
    let mut data = std::io::Cursor::new(Vec::new());
    img.write_to(&mut data, image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    Ok(base64::engine::general_purpose::STANDARD.encode(data.into_inner()))
}
fn decode_image(label: &str) -> Result<Rc<Pixmap>, String> {
    use base64::Engine;
    let data = base64::engine::general_purpose::STANDARD
        .decode(label)
        .map_err(|e| e.to_string())?;
    let (w, h) =
        image::ImageReader::with_format(std::io::Cursor::new(&data), image::ImageFormat::Png)
            .into_dimensions()
            .map_err(|e| e.to_string())?;
    if w > 1080 || h > 620 {
        return Err("Canvas image too large.".into());
    }
    Pixmap::decode_png(&data)
        .map(Rc::new)
        .map_err(|e| e.to_string())
}
include!("board.rs");
fn write_recovery(file: &std::path::Path, data: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let tmp = file.with_extension("tmp");
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut f = std::fs::File::create(&tmp)?;
    f.write_all(data)?;
    f.sync_all()?;
    drop(f);
    std::fs::rename(tmp, file)
}
fn parse_ink(input: &str) -> Option<slint::Color> {
    let value = input.trim();
    let value = value.strip_prefix('#').unwrap_or(value);
    if value.len() != 6 || !value.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let [_, r, g, b] = u32::from_str_radix(value, 16).ok()?.to_be_bytes();
    Some(slint::Color::from_rgb_u8(r, g, b))
}

pub fn setup(window: &AppWindow) -> impl FnOnce() {
    let state = Rc::new(RefCell::new(Drawing::default()));
    let recovery_active = Rc::new(std::cell::Cell::new(false));
    let active = recovery_active.clone();
    let closing = state.clone();
    let win = window.as_weak();
    let bridge = window.global::<CanvasBridge>();
    bridge.on_hex(|ink| format!("#{:02X}{:02X}{:02X}", ink.red(), ink.green(), ink.blue()).into());
    bridge.on_parse_ink(|s| parse_ink(&s).unwrap_or_default());
    let paint_state = state.clone();
    let target = window.as_weak();
    bridge.on_recolor(move |ink| {
        let Some(window) = target.upgrade() else {
            return;
        };
        let mut d = paint_state.borrow_mut();
        if d.selection.is_empty() {
            return;
        }
        let mut cmd = d.command(28);
        cmd.color = Color::from_rgba8(ink.red(), ink.green(), ink.blue(), 255);
        d.history.push(Some(cmd));
        d.future.clear();
        d.cache = None;
        d.show(&window);
    });
    let auto = state.clone();
    let timer = slint::Timer::default();
    let weak = window.as_weak();
    window.on_sync_canvas(move || {
        let Some(ui) = weak.upgrade() else { return };
        let Some(file) = crate::desktop::prefs().map(|f| f.with_file_name("Recovery.nuvra")) else {
            return;
        };
        timer.stop();
        active.set(false);
        if !ui.get_recovery() {
            let _ = std::fs::remove_file(file);
            return;
        }
        if auto.borrow().history.is_empty() && auto.borrow().pages.is_empty() && file.exists() {
            let restored = file
                .metadata()
                .ok()
                .filter(|m| m.len() <= MAX_DOC as u64)
                .and_then(|_| std::fs::read(&file).ok())
                .and_then(|bytes| Drawing::decode(&bytes).ok());
            if let Some(mut d) = restored {
                d.show(&ui);
                *auto.borrow_mut() = d;
            } else {
                ui.global::<CanvasBridge>()
                    .set_notice("Invalid Nuvra project.".into());
                return;
            }
        }
        active.set(true);
        let auto = auto.clone();
        let weak = ui.as_weak();
        let mut last = Vec::new();
        timer.start(
            slint::TimerMode::Repeated,
            std::time::Duration::from_secs(15),
            move || {
                let Ok(d) = auto.try_borrow() else { return };
                if d.draft.is_some() || d.anchor.is_some() || d.gesture.is_some() {
                    return;
                }
                let data = match d.encode() {
                    Ok(bytes) => bytes,
                    Err(e) => {
                        if let Some(ui) = weak.upgrade() {
                            ui.global::<CanvasBridge>().set_notice(e.into());
                        }
                        return;
                    }
                };
                if data == last {
                    return;
                }
                if write_recovery(&file, &data).is_ok() {
                    last = data;
                } else if let Some(ui) = weak.upgrade() {
                    ui.global::<CanvasBridge>()
                        .set_notice("Saving failed. Check disk space.".into());
                }
            },
        );
    });
    let insert = state.clone();
    let weak = window.as_weak();
    bridge.on_insert_image(move |label| {
        let Some(win) = weak.upgrade() else { return };
        let mut d = insert.borrow_mut();
        let Ok(bmp) = decode_image(&label) else {
            return;
        };
        let x = (W - bmp.width()) as f32 / 2.;
        let y = (H - bmp.height()) as f32 / 2.;
        let points = vec![d.world((x, y)), d.world((W as f32 - x, H as f32 - y))];
        d.history.push(Some(Mark {
            style: Style::default(),
            batch: None,
            bitmap: Some(bmp),
            hand: false,
            target: None,
            label: Rc::new(label.to_string()),
            tool: 10,
            color: Color::BLACK,
            width: 1.,
            points,
        }));
        if let Err(e) = d.encode() {
            d.history.pop();
            win.global::<crate::ToolsBridge>().set_image_note(e.into());
            return;
        }
        d.cache = None;
        d.future.clear();
        d.show(&win);
        win.set_page(2);
    });
    let editor = state.clone();
    let weak = window.as_weak();
    bridge.on_revise(move || {
        let Some(window) = weak.upgrade() else { return };
        let bridge = window.global::<CanvasBridge>();
        let mut drawing = editor.borrow_mut();
        if drawing.revise(bridge.get_selected() as usize, &bridge.get_lettering()) {
            drawing.show(&window);
            window.react(33);
            bridge.set_selected(-1);
        } else {
            window.react(34);
            bridge.set_notice("Use up to 512 characters".into());
        }
    });
    let zoom = state.clone();
    let weak = window.as_weak();
    bridge.on_wheel(move |x, y, up| {
        if let Some(window) = weak.upgrade() {
            let mut d = zoom.borrow_mut();
            if d.draft.is_none() && d.anchor.is_none() && d.gesture.is_none() && d.marquee.is_none()
            {
                d.zoom_at(if up { 5 } else { 4 }, (x * W as f32, y * H as f32));
                d.show(&window);
            }
        }
    });
    let pen = state.clone();
    let weak = window.as_weak();
    let last_frame = std::cell::Cell::new(std::time::Instant::now());
    bridge.on_draw(move |phase, x, y, tool, ink, width| {
        let Some(window) = weak.upgrade() else { return };
        let pos = (x.clamp(0., 1.) * W as f32, y.clamp(0., 1.) * H as f32);
        let color = Color::from_rgba8(ink.red(), ink.green(), ink.blue(), 255);
        let mut drawing = pen.borrow_mut();
        let bridge = window.global::<CanvasBridge>();
        if phase == 0 {
            bridge.set_selected(-1);
        }
        if matches!(tool, 7 | 12) {
            drawing.pick(phase, pos, tool == 12);
            drawing.show(&window);
            return;
        }
        if tool == 5 {
            if phase <= 1
                && let Some(id) = drawing.hit(pos)
            {
                drawing.selection = vec![id];
                drawing.operation(12);
                drawing.show(&window);
            }
            return;
        }
        if phase == 0 {
            drawing.selection.clear();
        }
        if tool == 11 {
            if phase == 0 {
                if let Some(index) = drawing.hit(pos)
                    && let Some((_, m)) = drawing
                        .scene()
                        .into_iter()
                        .find(|(id, m)| *id == index && matches!(m.tool, 6 | 9))
                {
                    bridge.set_lettering(m.label.as_str().into());
                    bridge.set_selected(index as i32);
                    window.react(4);
                } else {
                    window.react(34);
                }
            }
            return;
        }
        let label = bridge.get_lettering();
        if phase == 0 && matches!(tool, 6 | 9) {
            let error = if label.trim().is_empty() {
                "Enter your text first"
            } else if label.chars().count() > 512 {
                "Use up to 512 characters"
            } else if system_font().is_none() {
                "No supported system font found"
            } else {
                ""
            };
            if !error.is_empty() {
                window.react(34);
                bridge.set_notice(error.into());
                return;
            }
        }
        if phase != 0 && tool != 8 && drawing.draft.is_none() {
            return;
        }
        drawing.guides.clear();
        let mut point = pos;
        if matches!(tool, 1..=4) && phase != 0 && bridge.get_align() {
            for (_, m) in drawing
                .scene()
                .into_iter()
                .filter(|(i, _)| *i < drawing.history.len())
                .collect::<Vec<_>>()
            {
                let c = m.center();
                if (c.0 - pos.0).abs() < 7. {
                    point.0 = c.0;
                    if phase == 1 {
                        drawing.guides.push((c.0, f32::NAN));
                    }
                }
                if (c.1 - pos.1).abs() < 7. {
                    point.1 = c.1;
                    if phase == 1 {
                        drawing.guides.push((f32::NAN, c.1));
                    }
                }
            }
        }
        let width = width.clamp(1., MAX_WIDTH);
        drawing.pointer(phase, point, tool, color, width);
        if phase == 0
            && let Some(m) = drawing.draft.as_mut()
        {
            m.style.fill = bridge.get_filled();
            m.style.opacity = (bridge.get_alpha() * if tool == 19 { 88 } else { 255 } / 100) as u8;
        }
        if phase == 2 {
            window.react(
                [2, 19, 20, 21, 22, 23, 4, 16, 17, 18]
                    .get(tool as usize)
                    .copied()
                    .unwrap_or(2),
            );
        }
        if phase == 0 && matches!(tool, 6 | 9) {
            if let Some(mark) = drawing.draft.as_mut() {
                mark.label = Rc::new(label.to_string());
                mark.hand = bridge.get_hand();
            }
        }
        // Keep every point. Only limit expensive intermediate repaints.
        if phase != 1 || last_frame.get().elapsed() >= std::time::Duration::from_millis(12) {
            drawing.show(&window);
            last_frame.set(std::time::Instant::now());
        }
    });
    let weak = window.as_weak();
    bridge.on_action(move |op| {
        let Some(window) = weak.upgrade() else { return };
        window.global::<CanvasBridge>().set_selected(-1);
        if op >= 9 {
            let mut d = state.borrow_mut();
            if op == 9 || op == 10 {
                let result = d.export_doc(op == 10).unwrap_or_else(|e| e);
                window.global::<CanvasBridge>().set_notice(result.into());
                return;
            }
            let bridge = window.global::<CanvasBridge>();
            let page = d.page;
            match op {
                12..=19 | 23 => d.operation(op),
                20 => d.copy_selection(),
                21 | 22 => {
                    if op == 22 {
                        d.copy_selection();
                    }
                    if let Err(e) = d.paste() {
                        bridge.set_notice(e.into());
                        return;
                    }
                }
                24 | 25 if !d.selection.is_empty() => {
                    let mut cmd = d.command(op);
                    cmd.style.fill = bridge.get_filled();
                    cmd.style.opacity = (bridge.get_alpha() * 255 / 100) as u8;
                    d.history.push(Some(cmd));
                    d.future.clear();
                    d.cache = None;
                }
                30 if page > 0 => d.switch(page - 1),
                31 if page < d.pages.len() => d.switch(page + 1),
                32 => {
                    let next = d.pages.len() + 1;
                    d.switch(next);
                }
                100.. => {
                    if let Some((id, _)) = d.scene().into_iter().rev().nth((op - 100) as usize) {
                        d.select(id, false);
                    }
                }
                _ => {}
            }
            d.show(&window);
            return;
        }
        if op == 7 || op == 8 {
            let Ok(mut drawing) = state.try_borrow_mut() else {
                return;
            };
            let message = match drawing.file_action(
                op == 7,
                &window.global::<CanvasBridge>().get_replace_warning(),
            ) {
                Ok(msg) => {
                    if !msg.is_empty() {
                        window.react(if op == 7 { 15 } else { 5 });
                    }
                    msg
                }
                Err(e) => {
                    window.react(34);
                    e
                }
            };
            drawing.show(&window);
            window.global::<CanvasBridge>().set_notice(message.into());
        } else if op == 3 {
            let Some(path) = rfd::FileDialog::new()
                .add_filter("PNG", &["png"])
                .set_file_name("Nuvra.png")
                .save_file()
            else {
                return;
            };
            let result = if !path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("png"))
            {
                "The filename must end in .png".to_string()
            } else {
                match state.borrow_mut().preview().save_png(&path) {
                    Ok(()) => format!("Saved · {}", path.display()),
                    Err(error) => format!("Could not save · {error}"),
                }
            };
            window.react(if result.starts_with("Saved") { 32 } else { 34 });
            window.global::<CanvasBridge>().set_notice(result.into());
        } else {
            let mut drawing = state.borrow_mut();
            window.react([12, 13, 14, 32, 36, 35, 28][op as usize]);
            if op >= 4 {
                drawing.zoom(op);
            } else {
                drawing.edit(op);
            }
            drawing.show(&window);
        }
    });
    move || {
        if recovery_active.get()
            && win.upgrade().is_some_and(|ui| ui.get_recovery())
            && let Some(file) = crate::desktop::prefs().map(|f| f.with_file_name("Recovery.nuvra"))
            && let Ok(mut d) = closing.try_borrow_mut()
        {
            d.draft = None;
            if let Ok(data) = d.encode() {
                let _ = write_recovery(&file, &data);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn custom_ink_is_reversible() {
        assert!(parse_ink("#bad").is_none());
        assert!(parse_ink("12345g").is_none());
        assert_eq!(parse_ink(" #Ff6601 ").unwrap().green(), 102);
        let mut d = Drawing::default();
        drag(&mut d, 2);
        let old = d.preview();
        d.selection = vec![0];
        let mut cmd = d.command(28);
        cmd.color = Color::from_rgba8(90, 171, 234, 255);
        d.history.push(Some(cmd));
        d.cache = None;
        let changed = d.preview();
        assert_ne!(changed, old);
        assert_eq!(
            Drawing::decode(&d.encode().unwrap()).unwrap().preview(),
            changed
        );
        d.edit(0);
        assert_eq!(d.preview(), old);
    }
    #[test]
    fn wide_strokes_keep_opaque_white_paper_and_roundtrip() {
        for tool in [0, 18, 19] {
            let mut d = Drawing::default();
            let blank = d.preview();
            d.pointer(0, (230., 360.), tool, Color::BLACK, 150.);
            d.draft.as_mut().unwrap().style.opacity = if tool == 19 { 88 } else { 255 };
            for i in 1..=8 {
                d.pointer(1, (230. + i as f32 * 80., 360.), tool, Color::BLACK, 150.);
                let frame = d.decorated(true);
                assert_eq!(frame.pixel(10, 10), blank.pixel(10, 10));
                assert_eq!(frame.pixel(270, 360).unwrap().alpha(), 255);
            }
            d.pointer(2, (960., 360.), tool, Color::BLACK, 150.);
            assert!(d.hit((450., 424.)).is_some());
            let saved = d.encode().unwrap();
            let mut loaded = Drawing::decode(&saved).unwrap();
            assert_eq!(loaded.scene()[0].1.width, 150.);
            assert_eq!(loaded.preview(), d.preview());
            assert_eq!(loaded.preview().pixel(450, 436), blank.pixel(450, 436));
            d.edit(0);
            assert_eq!(d.preview(), blank);
        }
    }
    #[test]
    fn cancelled_overlay_keeps_previous_strokes() {
        let mut d = Drawing::default();
        drag(&mut d, 2);
        d.zoom(5);
        let before = d.preview();
        d.pointer(0, (100., 120.), 0, Color::BLACK, 1.);
        d.pointer(1, (480., 320.), 0, Color::BLACK, 1.);
        let fast = d.preview();
        d.cache = None;
        assert_eq!(fast, d.preview());
        d.pointer(3, (0., 0.), 0, Color::BLACK, 1.);
        assert_eq!(before, d.preview());
    }
    #[test]
    fn move_undo_pan_zoom() {
        let mut d = Drawing::default();
        drag(&mut d, 2);
        let orig = d.preview();
        d.pointer(0, (60., 60.), 7, Color::BLACK, 1.);
        d.pointer(2, (160., 60.), 7, Color::BLACK, 1.);
        assert!(d.preview() != orig);
        d.edit(0);
        assert!(d.preview() == orig);
        d.zoom(5);
        assert_eq!(d.world((640., 360.)), (640., 360.));
        d.pointer(0, (10., 10.), 8, Color::BLACK, 1.);
        d.pointer(2, (30., 10.), 8, Color::BLACK, 1.);
        assert!(d.preview() != orig);
        d.zoom(6);
        assert!(d.preview() == orig);
    }
    #[test]
    fn bitmap_and_note_roundtrip() {
        let mut d = Drawing::default();
        let label = encode_image(&image::DynamicImage::ImageRgb8(
            image::RgbImage::from_pixel(32, 32, image::Rgb([210, 30, 30])),
        ))
        .unwrap();
        d.history.push(Some(Mark {
            style: Style::default(),
            batch: None,
            tool: 10,
            bitmap: Some(decode_image(&label).unwrap()),
            label: Rc::new(label),
            width: 1.,
            color: Color::BLACK,
            hand: false,
            points: vec![(20., 20.), (52., 52.)],
            target: None,
        }));
        drag(&mut d, 9);
        let mut restored = Drawing::decode(&d.encode().unwrap()).unwrap();
        assert_eq!(restored.preview(), d.preview());
        assert_eq!(restored.preview().pixel(30, 30).unwrap().red(), 210);
        assert!(decode_image("bad-data").is_err());
    }
    #[test]
    fn edit_text_undo_and_reopen() {
        let mut d = Drawing::default();
        drag(&mut d, 9);
        assert!(d.revise(0, "Nuvra"));
        assert!(!d.revise(0, ""));
        assert_eq!(
            Drawing::decode(&d.encode().unwrap()).unwrap().scene()[0]
                .1
                .label
                .as_str(),
            "Nuvra"
        );
        d.edit(0);
        assert!(d.scene()[0].1.label.is_empty());
        d.edit(1);
        assert_eq!(d.scene()[0].1.label.as_str(), "Nuvra");
    }
    #[test]
    fn project_round_trip() {
        let mut d = Drawing::default();
        drag(&mut d, 1);
        d.edit(2);
        drag(&mut d, 2);
        d.zoom(5);
        let mut loaded = Drawing::decode(&d.encode().unwrap()).unwrap();
        assert_eq!(loaded.history.len(), 1);
        assert!(d.preview() == loaded.preview());
        assert!(Drawing::decode(br#"["nuvra/1",[0,0],0,[[0,[0,0,0],1,false,"",[]]]]"#).is_err());
    }
    fn drag(d: &mut Drawing, tool: i32) {
        for phase in 0..3 {
            d.pointer(
                phase,
                (30. + 50. * phase as f32, 30. + 35. * phase as f32),
                tool,
                Color::BLACK,
                6.,
            );
        }
    }

    #[test]
    fn turkish_label_is_rasterized() {
        let Some(font) = system_font() else { return };
        let label = "Text sample İğ ÇŞÖÜ ı";
        assert!(label.chars().all(|c| font.lookup_glyph_index(c) != 0));
        let mut drawing = Drawing::default();
        let blank = drawing.preview();
        drawing.pointer(0, (50., 30.), 6, Color::BLACK, 32.);
        drawing.draft.as_mut().unwrap().label = Rc::new(label.into());
        drawing.pointer(2, (50., 30.), 6, Color::BLACK, 32.);
        assert!(drawing.preview() != blank);
        drawing.edit(0);
        assert!(drawing.preview() == blank);
    }

    #[test]
    fn clear_undo_and_branch() {
        let mut d = Drawing::default();
        let blank = d.preview();
        for tool in 0..5 {
            drag(&mut d, tool);
            let drawn = d.preview();
            assert!(drawn != blank);
            d.edit(2);
            assert!(d.preview() == blank);
            d.edit(0);
            assert!(d.preview() == drawn);
            d.edit(1);
            assert!(d.preview() == blank);
            d.edit(0);
            d.edit(0);
            assert!(d.preview() == blank);
        }
        drag(&mut d, 0);
        assert!(d.future.is_empty());
        drag(&mut d, 5);
        assert_eq!(d.preview().pixel(80, 65).unwrap().red(), 255);
        d.edit(0);
        assert_eq!(d.preview().pixel(80, 65).unwrap().red(), 0);
    }
}
