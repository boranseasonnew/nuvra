// Included by canvas.rs so all output formats use the same resolved scene.
impl Mark {
    fn bounds(&self) -> (f32, f32, f32, f32) {
        let (x, y) = self.points[0];
        let (mut l, mut t, mut r, mut b) = (x, y, x, y);
        for &(u, v) in &self.points {
            l = l.min(u);
            t = t.min(v);
            r = r.max(u);
            b = b.max(v);
        }
        if self.tool == 9 {
            r += 11. * self.width;
            b += 7. * self.width;
        }
        if self.tool == 6 {
            r += self.width * 0.65 * self.label.chars().count() as f32;
            b += self.width * 1.4;
        }
        (l, t, r, b)
    }
    fn center(&self) -> Point {
        let (l, t, r, b) = self.bounds();
        ((l + r) / 2., (t + b) / 2.)
    }
    fn accurate_hit(&self, (x, y): Point) -> bool {
        let (l, t, r, b) = self.bounds();
        let fuzz = 7. + self.width.min(12.) * 0.5;
        if x < l - fuzz || y < t - fuzz || x > r + fuzz || y > b + fuzz {
            return false;
        }
        if matches!(self.tool, 0 | 1 | 4) && self.points.len() > 1 {
            return self.points.windows(2).any(|line| {
                let (a, b) = line[0];
                let (u, v) = (line[1].0 - a, line[1].1 - b);
                let q = (((x - a) * u + (y - b) * v) / (u * u + v * v).max(0.001)).clamp(0., 1.);
                (x - a - q * u).hypot(y - b - q * v) <= fuzz
            });
        }
        if self.tool == 3 {
            return ((x - (l + r) * 0.5) / ((r - l) * 0.5 + fuzz)).powi(2)
                + ((y - (b + t) * 0.5) / ((b - t) * 0.5 + fuzz)).powi(2)
                <= 1.;
        }
        self.tool != 5
    }
}
impl Drawing {
    fn operation(&mut self, op: i32) {
        if self.selection.is_empty() {
            return;
        }
        let objects = self.scene();
        let ids: Vec<_> = objects
            .iter()
            .filter(|(i, _)| self.selection.contains(i))
            .map(|x| x.0)
            .collect();
        if ids.is_empty() {
            self.selection.clear();
            return;
        }
        let mut cmd = self.history[ids[0]].as_ref().unwrap().clone();
        cmd.target = Some(ids[0]);
        cmd.tool = op;
        cmd.bitmap = None;
        cmd.label = Rc::default();
        cmd.points = ids.iter().map(|&i| (i as f32, 0.)).collect();
        self.history.push(Some(cmd));
        self.future.clear();
        self.cache = None;
        if op == 12 {
            self.selection.clear();
        }
    }
    fn apply_command(items: &mut Vec<(usize, Mark)>, cmd: &Mark, z: f32) {
        let selected = |id: usize| cmd.points.iter().any(|p| p.0 as usize == id);
        match cmd.tool {
            12 => items.retain(|(id, _)| !selected(*id)),
            13 | 14 => items.sort_by_key(|(id, _)| selected(*id) == (cmd.tool == 13)),
            15 | 16 => {
                let scale = if cmd.tool == 15 { 1.15 } else { 1. / 1.15 };
                for (_, m) in items.iter_mut().filter(|(id, _)| selected(*id)) {
                    let c = m.center();
                    let width = m.width * scale;
                    if !(0.51..=79.99).contains(&(width / z)) {
                        continue;
                    }
                    m.width = width;
                    for p in &mut m.points {
                        p.0 = c.0 + (p.0 - c.0) * scale;
                        p.1 = c.1 + (p.1 - c.1) * scale;
                    }
                }
            }
            17 => {
                let centers: Vec<_> = items
                    .iter()
                    .filter(|(id, _)| selected(*id))
                    .map(|(_, m)| m.center())
                    .collect();
                if centers.len() == 2 {
                    let mut link = cmd.clone();
                    link.tool = 4;
                    link.target = None;
                    link.width = 3. * z;
                    link.points = centers;
                    items.push((usize::MAX, link));
                }
            }
            _ => {}
        }
    }
    fn decorated(&mut self, grid: bool) -> Pixmap {
        let mut surface = self.preview();
        let mut paint = Paint::default();
        if grid {
            let step = 32. * self.scale().clamp(0.5, 2.);
            let mut y = self.offset.1.rem_euclid(step);
            while y < H as f32 {
                let mut x = self.offset.0.rem_euclid(step);
                while x < W as f32 {
                    if surface
                        .pixel(x as u32, y as u32)
                        .is_some_and(|c| c.red() == 255 && c.blue() == 255 && c.green() == 255)
                    {
                        paint.set_color_rgba8(212, 216, 222, 255);
                        surface.fill_rect(
                            Rect::from_xywh(x, y, 2., 2.).unwrap(),
                            &paint,
                            Transform::identity(),
                            None,
                        );
                    }
                    x += step;
                }
                y += step;
            }
        }
        paint.set_color_rgba8(37, 115, 222, 255);
        for (id, m) in self.scene() {
            if self.selection.contains(&id) {
                let (l, t, r, b) = m.bounds();
                if let Some(rect) = Rect::from_xywh(l - 6., t - 6., r - l + 12., b - t + 12.) {
                    surface.stroke_path(
                        &PathBuilder::from_rect(rect),
                        &paint,
                        &Stroke {
                            width: 2.,
                            ..Default::default()
                        },
                        Transform::identity(),
                        None,
                    );
                }
            }
        }
        for (x, y) in self.guides.iter().copied() {
            let rect = if x.is_nan() {
                Rect::from_xywh(0., y, W as f32, 1.)
            } else {
                Rect::from_xywh(x, 0., 1., H as f32)
            };
            if let Some(r) = rect {
                surface.fill_rect(r, &paint, Transform::identity(), None);
            }
        }
        surface
    }
    fn svg(&self) -> String {
        use base64::Engine;
        let mut s = String::from(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="1280" height="720" viewBox="0 0 1280 720"><rect width="100%" height="100%" fill="white"/>"#,
        );
        for (_, m) in self.scene() {
            let c = m.color.to_color_u8();
            let color = format!("#{:02x}{:02x}{:02x}", c.red(), c.green(), c.blue());
            let (l, t, r, b) = m.bounds();
            let (w, h) = (r - l, b - t);
            let path = match m.tool {
                2 => format!("<rect x='{l}' y='{t}' width='{w}' height='{h}'/>"),
                3 => format!(
                    "<ellipse cx='{}' cy='{}' rx='{}' ry='{}'/>",
                    (r + l) / 2.,
                    (t + b) / 2.,
                    w / 2.,
                    h / 2.
                ),
                0 | 1 if m.points.len() > 1 => format!(
                    "<polyline points='{}'/>",
                    m.points
                        .iter()
                        .map(|(x, y)| format!("{x},{y}"))
                        .collect::<Vec<_>>()
                        .join(" ")
                ),
                _ => {
                    let mut layer = Pixmap::new(W, H).unwrap();
                    m.render(&mut layer);
                    let png = base64::engine::general_purpose::STANDARD
                        .encode(layer.encode_png().unwrap());
                    format!("<image width='1280' height='720' href='data:image/png;base64,{png}'/>")
                }
            };
            s += &format!(
                "<g fill='none' stroke='{color}' stroke-width='{}' stroke-linecap='round' stroke-linejoin='round'>{path}</g>",
                m.width
            );
        }
        s + "</svg>"
    }
    fn export_doc(&mut self, pdf: bool) -> Result<String, String> {
        let ext = if pdf { "pdf" } else { "svg" };
        let Some(mut path) = rfd::FileDialog::new()
            .add_filter(ext, &[ext])
            .set_file_name(format!("Canvas.{ext}"))
            .save_file()
        else {
            return Ok(String::new());
        };
        path.set_extension(ext);
        let bytes = if pdf {
            crate::media::pdf(&image::DynamicImage::ImageRgba8(
                image::RgbaImage::from_raw(W, H, self.preview().take()).unwrap(),
            ))?
        } else {
            self.svg().into_bytes()
        };
        crate::tools::save_new(&path, &bytes)?;
        Ok(format!("Saved · {}", path.display()))
    }
}
#[test]
fn board_history() {
    let mut d = Drawing::default();
    for phase in [0, 2] {
        d.pointer(
            phase,
            (phase as f32 * 50., phase as f32 * 50.),
            1,
            Color::BLACK,
            3.,
        );
    }
    assert!(d.hit((45., 5.)).is_none());
    d.selection.push(0);
    d.operation(15);
    assert!(d.scene()[0].1.width > 3.);
    assert!(d.svg().contains("polyline"));
    d.operation(12);
    assert!(d.scene().is_empty());
    d.edit(0);
    assert_eq!(d.scene().len(), 1);
}
