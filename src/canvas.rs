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

struct Mark {
    label: String,
    tool: i32,
    color: Color,
    width: f32,
    points: Vec<Point>,
}

impl Mark {
    fn render_label(&self, surface: &mut Pixmap, x: f32, y: f32) {
        use fontdue::layout::{CoordinateSystem, Layout, LayoutSettings, TextStyle};
        let Some(font) = system_font() else { return };
        let mut layout = Layout::new(CoordinateSystem::PositiveYDown);
        layout.reset(&LayoutSettings {
            x,
            y,
            max_width: Some((W as f32 - x).max(1.)),
            ..Default::default()
        });
        layout.append(&[font], &TextStyle::new(&self.label, self.width, 0));
        let color = self.color.to_color_u8();
        let channels = [color.red(), color.green(), color.blue()];
        let data = surface.data_mut();
        for glyph in layout.glyphs() {
            if glyph.y >= H as f32 {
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
            for &(px, py) in &self.points[1..] {
                path.line_to(px, py);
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
    history: Vec<Option<Mark>>,
    future: Vec<Option<Mark>>,
    draft: Option<Mark>,
    cache: Option<Pixmap>,
}

impl Drawing {
    fn preview(&mut self) -> Pixmap {
        let base = self.cache.get_or_insert_with(|| {
            let mut surface = Pixmap::new(W, H).unwrap();
            surface.fill(Color::WHITE);
            let start = self
                .history
                .iter()
                .rposition(Option::is_none)
                .map_or(0, |i| i + 1);
            for mark in self.history[start..].iter().flatten() {
                mark.render(&mut surface);
            }
            surface
        });
        let mut surface = base.clone();
        if let Some(mark) = &self.draft {
            mark.render(&mut surface);
        }
        surface
    }

    fn pointer(&mut self, phase: i32, pos: Point, tool: i32, color: Color, width: f32) {
        match phase {
            0 => {
                self.draft = Some(Mark {
                    label: String::new(),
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
        let surface = self.preview();
        let pixels = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(surface.data(), W, H);
        bridge.set_paper(Image::from_rgba8_premultiplied(pixels));
        bridge.set_can_undo(!self.history.is_empty());
        bridge.set_can_redo(!self.future.is_empty());
        bridge.set_notice("".into());
    }
}

pub fn setup(window: &AppWindow) {
    let state = Rc::new(RefCell::new(Drawing::default()));
    let bridge = window.global::<CanvasBridge>();
    let pen = state.clone();
    let weak = window.as_weak();
    bridge.on_draw(move |phase, x, y, tool, ink, width| {
        let Some(window) = weak.upgrade() else { return };
        let pos = (x.clamp(0., 1.) * W as f32, y.clamp(0., 1.) * H as f32);
        let color = Color::from_rgba8(ink.red(), ink.green(), ink.blue(), 255);
        let mut drawing = pen.borrow_mut();
        let bridge = window.global::<CanvasBridge>();
        let label = bridge.get_lettering();
        if phase == 0 && tool == 6 {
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
                bridge.set_notice(error.into());
                return;
            }
        }
        if phase != 0 && drawing.draft.is_none() {
            return;
        }
        drawing.pointer(phase, pos, tool, color, width);
        if phase == 0 && tool == 6 {
            if let Some(mark) = drawing.draft.as_mut() {
                mark.label = label.to_string();
            }
        }
        drawing.show(&window);
    });
    let weak = window.as_weak();
    bridge.on_action(move |op| {
        let Some(window) = weak.upgrade() else { return };
        if op == 3 {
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
            window.global::<CanvasBridge>().set_notice(result.into());
        } else {
            let mut drawing = state.borrow_mut();
            drawing.edit(op);
            drawing.show(&window);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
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
        drawing.draft.as_mut().unwrap().label = label.into();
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
