// Included by canvas.rs so all output formats use the same resolved scene.
impl Mark {
    fn shift(&mut self, d: Point) {
        for p in &mut self.points {
            p.0 += d.0;
            p.1 += d.1;
        }
    }
    fn corners(&self) -> [Point; 4] {
        let (l, t, r, b) = self.bounds();
        [(l, t), (r, t), (r, b), (l, b)].map(|p| rotate(p, self.center(), self.style.angle))
    }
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
    fn accurate_hit(&self, p: Point) -> bool {
        let (x, y) = rotate(p, self.center(), -self.style.angle);
        let (l, t, r, b) = self.bounds();
        let fuzz = 7. + if matches!(self.tool, 6|9|10) {0.} else {self.width * 0.5};
        if x < l - fuzz || y < t - fuzz || x > r + fuzz || y > b + fuzz {
            return false;
        }
        if matches!(self.tool, 0 | 1 | 4 | 18 | 19) && self.points.len() > 1 {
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
fn rotate(p: Point, c: Point, deg: f32) -> Point {
    let (s, k) = deg.to_radians().sin_cos();
    (
        c.0 + (p.0 - c.0) * k - (p.1 - c.1) * s,
        c.1 + (p.0 - c.0) * s + (p.1 - c.1) * k,
    )
}
impl Drawing {
    fn switch(&mut self, next: usize) {
        if next > self.pages.len() + 1 || next >= 64 || next == self.page {
            return;
        }
        self.cache = None;
        self.gesture = None;
        self.marquee = None;
        self.draft = None;
        self.anchor = None;
        let mut pages = std::mem::take(&mut self.pages);
        let clip = std::mem::take(&mut self.clipboard);
        let old = self.page;
        pages.insert(old, std::mem::take(self));
        *self = if next == pages.len() {
            Self::default()
        } else {
            pages.remove(next)
        };
        self.pages = pages;
        self.page = next;
        self.clipboard = clip;
    }
    fn copy_selection(&mut self) {
        self.clipboard = self
            .scene()
            .into_iter()
            .filter(|(id, _)| self.selection.contains(id))
            .collect();
    }
    fn paste(&mut self) -> Result<(), String> {
        if self.clipboard.is_empty() {
            return Ok(());
        }
        let start = self.history.len();
        let map: std::collections::HashMap<_, _> = self
            .clipboard
            .iter()
            .enumerate()
            .map(|(i, (id, _))| (*id, start + i))
            .collect();
        let mut groups = std::collections::HashMap::new();
        for (_, mut m) in self.clipboard.clone() {
            m.style.group = m
                .style
                .group
                .map(|g| *groups.entry(g).or_insert(self.history.len()));
            m.style.link = m
                .style
                .link
                .and_then(|[a, b]| Some([*map.get(&a)?, *map.get(&b)?]));
            m.batch = Some(start);
            m.width = (m.width / self.scale()).clamp(0.5, MAX_WIDTH);
            for p in &mut m.points {
                *p = self.world((p.0 + 20., p.1 + 20.));
            }
            self.history.push(Some(m));
        }
        if let Err(e) = self.encode() {
            self.history.truncate(start);
            return Err(e);
        }
        self.selection = (start..self.history.len()).collect();
        self.copy_selection();
        self.future.clear();
        self.cache = None;
        Ok(())
    }
    fn select(&mut self, id: usize, add: bool) {
        let scene = self.scene();
        let group = scene
            .iter()
            .find(|(i, _)| *i == id)
            .and_then(|(_, m)| m.style.group);
        if !add {
            self.selection.clear();
        }
        let remove = self.selection.contains(&id);
        for (i, m) in scene {
            if i == id || group.is_some() && m.style.group == group {
                self.selection.retain(|x| *x != i);
                if !remove {
                    self.selection.push(i);
                }
            }
        }
    }
    fn pick(&mut self, phase: i32, pos: Point, add: bool) {
        if phase == 0 {
            self.toggle = None;
            self.gesture = None;
            self.marquee = None;
            for (id, m) in self.scene().into_iter().rev() {
                if self.selection.contains(&id) && m.style.link.is_none() {
                    let corners = m.corners();
                    if let Some(i) = corners
                        .iter()
                        .position(|q| (q.0 - pos.0).hypot(q.1 - pos.1) < 14.)
                    {
                        self.gesture = Some((
                            self.world(corners[i]),
                            Some(self.world(corners[(i + 2) % 4])),
                        ));
                        return;
                    }
                }
            }
            if let Some(id) = self.hit(pos) {
                if !self.selection.contains(&id) {
                    self.select(id, add);
                } else if add {
                    self.toggle = Some(id);
                }
                if self.selection.contains(&id) {
                    self.gesture = Some((self.world(pos), None));
                }
            } else {
                self.selection.clear();
                self.marquee = Some((pos, pos));
            }
            return;
        }
        self.draft = None;
        if phase == 3 {
            self.toggle = None;
            self.gesture = None;
            self.marquee = None;
            return;
        }
        if let Some((start, _)) = self.marquee {
            self.marquee = (phase != 2).then_some((start, pos));
            let mut groups = std::collections::HashSet::new();
            let items = self.scene();
            self.selection.clear();
            for (id, m) in &items {
                let corners = m.corners();
                if corners.iter().all(|&(x, y)| {
                    x >= start.0.min(pos.0)
                        && x <= start.0.max(pos.0)
                        && y >= start.1.min(pos.1)
                        && y <= start.1.max(pos.1)
                }) {
                    self.selection.push(*id);
                    if let Some(g) = m.style.group {
                        groups.insert(g);
                    }
                }
            }
            for (id, m) in items {
                if m.style.group.is_some_and(|g| groups.contains(&g))
                    && !self.selection.contains(&id)
                {
                    self.selection.push(id);
                }
            }
        }
        if let Some((from, corner)) = self.gesture {
            let to = self.world(pos);
            if phase == 2 {
                self.gesture = None;
            }
            if (from.0 - to.0).hypot(from.1 - to.1) * self.scale() < 1. {
                if phase == 2
                    && let Some(id) = self.toggle.take()
                {
                    self.select(id, true);
                }
                return;
            }
            self.toggle = None;
            let mut cmd = self.command(if corner.is_some() { 27 } else { 26 });
            cmd.points.extend([from, to, corner.unwrap_or_default()]);
            if phase == 2 {
                self.history.push(Some(cmd));
                self.cache = None;
                self.future.clear();
            } else {
                self.draft = Some(cmd);
            }
        }
    }
    fn command(&self, op: i32) -> Mark {
        Mark {
            style: Style::default(),
            batch: None,
            bitmap: None,
            hand: false,
            target: self.selection.first().copied(),
            tool: op,
            color: Color::BLACK,
            label: Rc::default(),
            width: 3.,
            points: self.selection.iter().map(|&id| (id as f32, 0.)).collect(),
        }
    }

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
        let mut cmd = self.command(op);
        if op == 17 {
            if ids.len() != 2
                || objects
                    .iter()
                    .any(|(i, m)| ids.contains(i) && m.style.link.is_some())
            {
                return;
            }
            cmd.tool = 4;
            cmd.target = None;
            cmd.style.link = Some([ids[0], ids[1]]);
            cmd.points = vec![(0., 0.); 2];
        }
        self.history.push(Some(cmd));
        self.future.clear();
        self.cache = None;
        if op == 12 {
            self.selection.clear();
        }
    }
    fn apply_command(items: &mut Vec<(usize, Mark)>, cmd: &Mark, id: usize) {
        let n = cmd.points.len() - if matches!(cmd.tool, 26 | 27) { 3 } else { 0 };
        let ids: std::collections::HashSet<_> =
            cmd.points[..n].iter().map(|p| p.0 as usize).collect();
        match cmd.tool {
            12 => items.retain(|(i, m)| {
                !ids.contains(i)
                    && !m
                        .style
                        .link
                        .is_some_and(|[a, b]| ids.contains(&a) || ids.contains(&b))
            }),
            13 | 14 => items.sort_by_key(|(i, _)| ids.contains(i) == (cmd.tool == 13)),
            _ => {
                for (i, m) in items {
                    if !ids.contains(i) {
                        continue;
                    }
                    match cmd.tool {
                        18 => m.style.group = Some(id),
                        19 => m.style.group = None,
                        23 if m.style.link.is_none() => {
                            m.style.angle = (m.style.angle + 15.) % 360.
                        }
                        28 if m.tool != 10 => m.color = cmd.color,
                        24 => m.style.fill = cmd.style.fill,
                        25 => m.style.opacity = cmd.style.opacity,
                        26 if m.style.link.is_none() => m.shift((
                            cmd.points[n + 1].0 - cmd.points[n].0,
                            cmd.points[n + 1].1 - cmd.points[n].1,
                        )),
                        15 | 16 | 27 if m.style.link.is_none() => {
                            let (c, scale) = if cmd.tool == 27 {
                                let (a, b, c) =
                                    (cmd.points[n], cmd.points[n + 1], cmd.points[n + 2]);
                                (
                                    c,
                                    ((b.0 - c.0).hypot(b.1 - c.1)
                                        / (a.0 - c.0).hypot(a.1 - c.1).max(1.))
                                    .clamp(0.05, 20.),
                                )
                            } else {
                                (m.center(), if cmd.tool == 15 { 1.15 } else { 1. / 1.15 })
                            };
                            if matches!(m.tool, 6 | 9)
                                && !(0.5..=MAX_WIDTH).contains(&(m.width * scale))
                            {
                                continue;
                            }
                            m.width = (m.width * scale).clamp(0.5, MAX_WIDTH);
                            for p in &mut m.points {
                                p.0 = c.0 + (p.0 - c.0) * scale;
                                p.1 = c.1 + (p.1 - c.1) * scale;
                            }
                        }
                        _ => {}
                    }
                }
            }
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
        if self.selection.is_empty() && self.marquee.is_none() && self.guides.is_empty() {
            return surface;
        }
        for (id, m) in self.scene() {
            if !self.selection.contains(&id) {
                continue;
            }
            let corners = m.corners();
            let mut path = PathBuilder::new();
            path.move_to(corners[3].0, corners[3].1);
            for (x, y) in corners {
                path.line_to(x, y);
                if m.style.link.is_none()
                    && let Some(r) = Rect::from_xywh(x - 6., y - 6., 12., 12.)
                {
                    surface.fill_rect(r, &paint, Transform::identity(), None);
                }
            }
            if let Some(p) = path.finish() {
                surface.stroke_path(
                    &p,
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
        if let Some(((x, y), (u, v))) = self.marquee
            && let Some(r) = Rect::from_xywh(x.min(u), y.min(v), (x - u).abs(), (y - v).abs())
        {
            surface.stroke_path(
                &PathBuilder::from_rect(r),
                &paint,
                &Stroke {
                    width: 2.,
                    ..Default::default()
                },
                Transform::identity(),
                None,
            );
            paint.set_color_rgba8(37, 115, 222, 32);
            surface.fill_rect(r, &paint, Transform::identity(), None);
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
        use std::fmt::Write;
        let mut s = String::from(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="1280" height="720" viewBox="0 0 1280 720"><rect width="100%" height="100%" fill="white"/>"#,
        );
        for (_, m) in self.scene() {
            let c = m.color.to_color_u8();
            let color = format!("#{:02x}{:02x}{:02x}", c.red(), c.green(), c.blue());
            let (l, t, r, b) = m.bounds();
            let (w, h) = (r - l, b - t);
            let (cx, cy) = m.center();
            let (x, y) = m.points[0];
            let (u, v) = *m.points.last().unwrap();
            let width = m.width;
            let color = if m.tool == 5 { "white" } else { &color };
            let fill = if m.style.fill && matches!(m.tool, 2 | 3) {
                color
            } else {
                "none"
            };
            let _ = write!(
                s,
                "<g transform='rotate({} {cx} {cy})' opacity='{}' fill='{fill}' stroke='{color}' stroke-width='{width}' stroke-linecap='round' stroke-linejoin='round'>",
                m.style.angle,
                m.style.opacity as f32 / 255.
            );
            match m.tool {
                10 => {
                    let _ = write!(
                        s,
                        "<image x='{l}' y='{t}' width='{w}' height='{h}' preserveAspectRatio='none' href='data:image/png;base64,{}'/>",
                        m.label
                    );
                }
                6 | 9 => {
                    let font = if m.hand {
                        "Comic Sans MS, cursive"
                    } else {
                        "Segoe UI, Arial, sans-serif"
                    };
                    let pad = if m.tool == 9 {
                        let _ = write!(
                            s,
                            "<rect x='{u}' y='{v}' width='{}' height='{}' fill='#ffe482' stroke='none'/>",
                            width * 11.,
                            width * 7.
                        );
                        width * 0.5
                    } else {
                        0.
                    };
                    let _ = write!(
                        s,
                        "<text fill='{color}' stroke='none' font-size='{width}' font-family='{font}' xml:space='preserve'>"
                    );
                    let mut row = 0;
                    let mut advance = 0.;
                    let mut line = String::new();
                    let mut flush = |line: &mut String, row: i32| {
                        let _ = write!(
                            s,
                            "<tspan x='{}' y='{}'>{}</tspan>",
                            u + pad,
                            v + pad + width * (1. + 1.25 * row as f32),
                            line
                        );
                        line.clear();
                    };
                    for ch in m.label.chars() {
                        let dx = typeface(m.hand)
                            .map_or(0.6 * width, |font| font.metrics(ch, width).advance_width);
                        if ch == '\n' || (m.tool == 9 && advance + dx > 10. * width) {
                            flush(&mut line, row);
                            advance = 0.;
                            row += 1;
                            if m.tool == 9 && row >= 5 {
                                break;
                            }
                        }
                        if ch.is_control() || matches!(ch, '\u{fffe}' | '\u{ffff}') {
                            continue;
                        }
                        advance += dx;
                        match ch {
                            '&' => line.push_str("&amp;"),
                            '<' => line.push_str("&lt;"),
                            '>' => line.push_str("&gt;"),
                            _ => line.push(ch),
                        }
                    }
                    if !line.is_empty() {
                        flush(&mut line, row)
                    }
                    s.push_str("</text>");
                }
                _ if m.points.len() == 1 => {
                    let _ = write!(
                        s,
                        "<circle cx='{x}' cy='{y}' r='{}' fill='{color}' stroke='none'/>",
                        width / 2.
                    );
                }
                2 => {
                    let _ = write!(s, "<rect x='{l}' y='{t}' width='{w}' height='{h}'/>");
                }
                3 => {
                    let _ = write!(
                        s,
                        "<ellipse cx='{cx}' cy='{cy}' rx='{}' ry='{}'/>",
                        w / 2.,
                        h / 2.
                    );
                }
                0 | 18 | 19 if m.points.len() > 2 => {
                    let _ = write!(s, "<path d='M{x} {y}");
                    for pair in m.points[1..].windows(2) {
                        let [(a, b), (c, d)] = [pair[0], pair[1]];
                        let _ = write!(s, " Q{a} {b} {} {}", (a + c) / 2., (b + d) / 2.);
                    }
                    let _ = write!(s, " L{u} {v}'/>");
                }
                _ => {
                    s.push_str("<polyline points='");
                    for (a, b) in &m.points {
                        let _ = write!(s, "{a},{b} ");
                    }
                    s.push_str("'/>");
                    if m.tool == 4 {
                        let angle = (v - y).atan2(u - x);
                        let len = (12. + 2. * width).min((v - y).hypot(u - x) * 0.45);
                        for theta in [angle - 0.52, angle + 0.52] {
                            let _ = write!(
                                s,
                                "<path d='M{u} {v} L{} {}'/>",
                                u - len * theta.cos(),
                                v - len * theta.sin()
                            );
                        }
                    }
                }
            }
            s.push_str("</g>");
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

#[test]
fn pages_and_links() {
    let mut d=Drawing::decode(br#"["nuvra/1",[0,0],0,[[2,[1,2,3],3,false,"",[[20,20],[100,100]]],[3,[1,2,3],3,false,"",[[200,20],[300,100]]]]]"#).unwrap();
    d.pick(0, (0., 0.), true);
    d.pick(2, (310., 110.), true);
    assert_eq!(d.selection, vec![0, 1]);
    d.operation(17);
    d.operation(18);
    d.selection.clear();
    d.select(1, false);
    assert_eq!(d.selection.len(), 2);
    d.operation(19);
    d.operation(13);
    d.switch(1);
    let mut d = Drawing::decode(&d.encode().unwrap()).unwrap();
    assert_eq!(d.page, 1);
    d.switch(0);
    d.pick(0, (60., 60.), false);
    d.pick(2, (110., 160.), false);
    let items = d.scene();
    assert_eq!(items[0].1.points, vec![(110., 160.), (250., 60.)]);
    d.pick(0, (150., 200.), false);
    d.pick(2, (230., 280.), false);
    assert_eq!(d.scene()[1].1.bounds(), (70., 120., 230., 280.));
    d.selection = vec![0, 1, 2];
    d.copy_selection();
    d.paste().unwrap();
    let pasted = d.scene();
    assert_eq!(pasted[3].1.style.link, Some([pasted[4].0, pasted[5].0]));
    d.edit(0);
    assert_eq!(d.scene().len(), 3);
    d.edit(1);
    assert_eq!(d.scene().len(), 6);
    let p = (257., 123.);
    d.zoom_at(5, p);
    assert_eq!(d.world(p), p);
}
#[test]
fn vector_text() {
    let d =
        Drawing::decode(br#"["nuvra/1",[0,0],0,[[6,[1,2,3],15,false,"<a&>",[[10,15]]]]]"#).unwrap();
    let svg = d.svg();
    assert!(svg.contains("<text") && svg.contains("&lt;a&amp;&gt;") && !svg.contains("base64"));
}

#[test]
fn brush_style_and_transform_round_trip() {
    let mut d = Drawing::default();
    for tool in [2, 18, 19] {
        d.pointer(0, (100., 100.), tool, Color::BLACK, 8.);
        let mark = d.draft.as_mut().unwrap();
        mark.style.opacity = 128;
        mark.style.fill = true;
        d.pointer(2, (200., 200.), tool, Color::BLACK, 8.);
    }
    d.selection = vec![0];
    d.operation(23);
    let mut loaded = Drawing::decode(&d.encode().unwrap()).unwrap();
    assert_eq!(loaded.preview(), d.preview());
    assert_eq!(loaded.scene()[0].1.style.angle, 15.);
    assert!((125..=129).contains(&loaded.preview().pixel(150, 125).unwrap().red()));
    assert!(loaded.svg().contains("rotate(15 "));
}
