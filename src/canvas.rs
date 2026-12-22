use crate::{AppWindow, CanvasBridge};
use slint::{ComponentHandle, Image, Rgba8Pixel, SharedPixelBuffer};
use std::{cell::RefCell, rc::Rc};
use tiny_skia::{
    Color, FillRule, LineCap, LineJoin, Paint, PathBuilder, Pixmap, Rect, Stroke, Transform,
};

const W: u32 = 1280;
const H: u32 = 720;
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
struct Mark {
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
                let alpha = u16::from(coverage);
                for (dst, src) in data[offset..offset + 3].iter_mut().zip(channels) {
                    *dst = ((u16::from(src) * alpha + u16::from(*dst) * (255 - alpha) + 127) / 255)
                        as u8;
                }
            }
        }
    }

    fn render(&self, surface: &mut Pixmap) {
        let (x, y) = self.points[0];
        let (a, b) = *self.points.last().unwrap();
        if let Some(bmp) = &self.bitmap {
            let transform =
                Transform::from_scale((a - x) / bmp.width() as f32, (b - y) / bmp.height() as f32)
                    .post_translate(x, y);
            surface.draw_pixmap(
                0,
                0,
                bmp.as_ref().as_ref(),
                &Default::default(),
                transform,
                None,
            );
            return;
        }
        if self.tool == 9 {
            let mut paint = Paint::default();
            paint.set_color_rgba8(255, 228, 130, 255);
            if let Some(rect) = Rect::from_xywh(a, b, self.width * 11., self.width * 7.) {
                surface.fill_rect(rect, &paint, Transform::identity(), None);
            }
            self.render_label(surface, a + self.width * 0.5, b + self.width * 0.5);
            return;
        }
        if self.tool == 6 {
            self.render_label(surface, a, b);
            return;
        }
        let mut paint = Paint::default();
        paint.set_color(if self.tool == 5 {
            Color::WHITE
        } else {
            self.color
        });
        let transform = Transform::identity();
        if self.points.len() == 1 {
            if let Some(dot) = PathBuilder::from_circle(x, y, self.width / 2.) {
                surface.fill_path(&dot, &paint, FillRule::Winding, transform, None);
            }
            return;
        }
        let path = if self.tool == 2 || self.tool == 3 {
            let rect = Rect::from_xywh(
                x.min(a),
                y.min(b),
                (a - x).abs().max(0.1),
                (b - y).abs().max(0.1),
            )
            .unwrap();
            if self.tool == 2 {
                Some(PathBuilder::from_rect(rect))
            } else {
                PathBuilder::from_oval(rect)
            }
        } else {
            let mut path = PathBuilder::new();
            path.move_to(x, y);
            if self.tool == 0 && self.points.len() > 2 {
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
const MAX_DOC: usize = 16 * 1024 * 1024;
impl Drawing {
    fn encode(&self) -> Result<Vec<u8>, String> {
        let mut objects = Vec::new();
        for (_, m) in self.scene() {
            let c = m.color.to_color_u8();
            let points = m
                .points
                .into_iter()
                .map(|p| self.world(p))
                .collect::<Vec<_>>();
            objects.push((
                m.tool,
                [c.red(), c.green(), c.blue()],
                m.width / self.scale(),
                m.hand,
                (*m.label).clone(),
                points,
            ));
        }
        let data = serde_json::to_vec(&("nuvra/1", self.offset, self.zoom_steps, objects))
            .map_err(|e| e.to_string())?;
        Self::decode(&data)?;
        Ok(data)
    }
    fn decode(data: &[u8]) -> Result<Self, String> {
        if data.len() > MAX_DOC {
            return Err("Project exceeds 16 MiB.".into());
        }
        let (format, offset, zoom_steps, objects): Project =
            serde_json::from_slice(data).map_err(|_| "Invalid Nuvra project.")?;
        let valid = |(x, y): Point| x.abs() < 10_000_000. && y.abs() < 10_000_000.;
        if format != "nuvra/1"
            || !valid(offset)
            || !(-6..=6).contains(&zoom_steps)
            || objects.len() > 10_000
        {
            return Err("Unsupported project or view.".into());
        }
        let mut drawing = Self {
            offset,
            zoom_steps,
            ..Default::default()
        };
        let mut images = 0;
        for (tool, [r, g, b], width, hand, label, points) in objects {
            if !matches!(tool, 0..=6 | 9 | 10)
                || !(0.5..=80.).contains(&width)
                || (tool != 10 && label.chars().count() > 512)
                || points.is_empty()
                || !points.iter().copied().all(valid)
            {
                return Err("Invalid drawing object.".into());
            }
            drawing.history.push(Some(Mark {
                target: None,
                tool,
                hand,
                bitmap: if tool == 10 {
                    images += 1;
                    if images > 16 || points.len() != 2 {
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
            if !self.history.is_empty() || !self.future.is_empty() {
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
        let center = self.world((640., 360.));
        if op == 6 {
            self.offset = (0., 0.);
            self.zoom_steps = 0;
        } else {
            self.zoom_steps = (self.zoom_steps + if op == 5 { 1 } else { -1 }).clamp(-6, 6);
            self.offset = (
                640. - center.0 * self.scale(),
                360. - center.1 * self.scale(),
            );
        }
        self.cache = None;
    }
    fn scene(&self) -> Vec<(usize, Mark)> {
        let start = self
            .history
            .iter()
            .rposition(Option::is_none)
            .map_or(0, |i| i + 1);
        let mut items = Vec::new();
        let mut shifts = std::collections::HashMap::new();
        let mut commands = Vec::new();
        let mut updates = std::collections::HashMap::new();
        for (i, m) in self
            .history
            .iter()
            .enumerate()
            .skip(start)
            .filter_map(|(i, m)| m.as_ref().map(|m| (i, m)))
            .chain(self.draft.as_ref().map(|m| (self.history.len(), m)))
        {
            if let Some(idx) = m.target {
                if m.tool >= 12 {
                    commands.push((i, m));
                    continue;
                }
                if m.tool == 11 {
                    updates.insert(idx, m.label.clone());
                    continue;
                }
                let delta = shifts.entry(idx).or_insert((0., 0.));
                let end = m.points.last().unwrap();
                delta.0 += end.0 - m.points[0].0;
                delta.1 += end.1 - m.points[0].1;
            } else {
                items.push((i, m.clone()));
            }
        }
        let z = self.scale();
        for (i, m) in &mut items {
            if let Some(text) = updates.remove(i) {
                m.label = text;
            }
            let d = shifts.get(i).copied().unwrap_or_default();
            for p in &mut m.points {
                *p = (
                    (p.0 + d.0) * z + self.offset.0,
                    (p.1 + d.1) * z + self.offset.1,
                );
            }
            m.width *= z;
        }
        for (id, cmd) in commands {
            Self::apply_command(&mut items, cmd, z);
            if cmd.tool == 17
                && let Some((idx, m)) = items.last_mut()
                && *idx == usize::MAX
            {
                *idx = id;
                if let Some(d) = shifts.get(&id) {
                    for p in &mut m.points {
                        p.0 += d.0 * z;
                        p.1 += d.1 * z;
                    }
                }
            }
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
        if self.draft.is_none()
            && let Some(base) = &self.cache
        {
            return base.clone();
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
                    if !matches!(mark.tool, 0 | 5) {
                        mark.points.truncate(1);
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
        self.selection.clear();
        self.draft = None;
        self.cache = None;
        match op {
            0 => {
                if let Some(item) = self.history.pop() {
                    self.future.push(item);
                }
            }
            1 => {
                if let Some(item) = self.future.pop() {
                    self.history.push(item);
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
pub fn setup(window: &AppWindow) {
    let state = Rc::new(RefCell::new(Drawing::default()));
    let bridge = window.global::<CanvasBridge>();
    let auto = state.clone();
    let timer = slint::Timer::default();
    let weak = window.as_weak();
    window.on_sync_canvas(move || {
        let Some(ui) = weak.upgrade() else { return };
        let Some(file) = crate::desktop::prefs().map(|f| f.with_file_name("Recovery.nuvra")) else {
            return;
        };
        timer.stop();
        if !ui.get_recovery() {
            let _ = std::fs::remove_file(file);
            return;
        }
        if auto.borrow().history.is_empty()
            && file.metadata().is_ok_and(|m| m.len() <= MAX_DOC as u64)
            && let Ok(bytes) = std::fs::read(&file)
            && let Ok(mut d) = Drawing::decode(&bytes)
        {
            d.show(&ui);
            *auto.borrow_mut() = d;
        }
        let auto = auto.clone();
        let weak = ui.as_weak();
        let mut last = Vec::new();
        timer.start(
            slint::TimerMode::Repeated,
            std::time::Duration::from_secs(15),
            move || {
                let Ok(d) = auto.try_borrow() else { return };
                if d.draft.is_some() || d.anchor.is_some() {
                    return;
                }
                let Ok(data) = d.encode() else { return };
                if data == last {
                    return;
                }
                let tmp = file.with_extension("tmp");
                let _ = std::fs::create_dir_all(file.parent().unwrap());
                if std::fs::write(&tmp, &data)
                    .and_then(|_| std::fs::rename(&tmp, &file))
                    .is_ok()
                {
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
    let pen = state.clone();
    let weak = window.as_weak();
    bridge.on_draw(move |phase, x, y, tool, ink, width| {
        let Some(window) = weak.upgrade() else { return };
        let pos = (x.clamp(0., 1.) * W as f32, y.clamp(0., 1.) * H as f32);
        let color = Color::from_rgba8(ink.red(), ink.green(), ink.blue(), 255);
        let mut drawing = pen.borrow_mut();
        let bridge = window.global::<CanvasBridge>();
        if phase == 0 {
            bridge.set_selected(-1);
        }
        if tool == 12 || tool == 5 {
            if phase == 0 {
                if let Some(id) = drawing.hit(pos) {
                    if tool == 5 {
                        drawing.selection = vec![id];
                        drawing.operation(12);
                    } else if drawing.selection.contains(&id) {
                        drawing.selection.retain(|&v| v != id);
                    } else {
                        drawing.selection.push(id);
                    }
                } else {
                    drawing.selection.clear();
                }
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
        drawing.pointer(phase, point, tool, color, width);
        if phase == 2 {
            window.react([2, 19, 20, 21, 22, 23, 4, 16, 17, 18][tool as usize]);
        }
        if phase == 0 && matches!(tool, 6 | 9) {
            if let Some(mark) = drawing.draft.as_mut() {
                mark.label = Rc::new(label.to_string());
                mark.hand = bridge.get_hand();
            }
        }
        drawing.show(&window);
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
            if (12..=17).contains(&op) {
                d.operation(op);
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
}

#[cfg(test)]
mod tests {
    use super::*;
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
