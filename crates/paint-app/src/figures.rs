use super::*;
use kurbo::{BezPath, PathEl, Point, Shape as KShape};
use paint_core::vector::Node;
use paint_formats::linework as lw;

#[derive(Clone, Copy, PartialEq, Default)]
enum Kind {
    Line,
    #[default]
    Rect,
    Oval,
    Triangle,
    Regular,
    Star,
    Polygon,
    Polyline,
    Bezier,
}
impl Kind {
    fn plotted(self) -> bool {
        matches!(self, Self::Polygon | Self::Polyline | Self::Bezier)
    }
    fn closed(self) -> bool {
        !matches!(self, Self::Line | Self::Polyline | Self::Bezier)
    }
}
pub(super) struct Figures {
    kind: Kind,
    sides: usize,
    inner: f64,
    radius: f64,
    width: f32,
    fill: bool,
    border: bool,
    fill_color: [u8; 3],
    ink: Option<[u8; 3]>,
    square: bool,
    center: bool,
    mods: egui::Modifiers,
    handles: Vec<Vec2>,
    pulling: Option<(usize, f32)>,
    target: Option<u64>,
}
impl Default for Figures {
    fn default() -> Self {
        Self {
            kind: Kind::Rect,
            sides: 5,
            inner: 0.45,
            radius: 0.,
            width: 3.,
            fill: false,
            border: true,
            fill_color: [255; 3],
            ink: None,
            square: false,
            center: false,
            mods: Default::default(),
            handles: vec![],
            pulling: None,
            target: None,
        }
    }
}
fn point(p: Vec2) -> Point {
    Point::new(p.x as f64, p.y as f64)
}
fn xy(p: Point) -> [f64; 2] {
    [p.x, p.y]
}
impl Figures {
    fn drag(&self, a: Vec2, b: Vec2) -> BezPath {
        let mut d = b - a;
        if self.square || self.mods.shift {
            if self.kind == Kind::Line {
                let step = std::f32::consts::FRAC_PI_4;
                d = Vec2::angled((d.angle() / step).round() * step) * d.length();
            } else {
                let side = d.x.abs().max(d.y.abs());
                let height = if self.kind == Kind::Triangle {
                    side * 3f32.sqrt() / 2.
                } else {
                    side
                };
                d = Vec2::new(side.copysign(d.x), height.copysign(d.y));
            }
        }
        let (a, b) = (
            point(if self.center || self.mods.ctrl || self.mods.command {
                a - d
            } else {
                a
            }),
            point(a + d),
        );
        let mut p = BezPath::new();
        if self.kind == Kind::Line {
            if a.distance(b) >= 0.5 {
                p.move_to(a);
                p.line_to(b);
            }
            return p;
        }
        let r = kurbo::Rect::from_points(a, b);
        if r.width() < 0.5 || r.height() < 0.5 {
            return p;
        }
        match self.kind {
            Kind::Rect if self.radius > 0. => {
                kurbo::RoundedRect::from_rect(r, self.radius).to_path(0.1)
            }
            Kind::Rect => r.to_path(0.1),
            Kind::Oval => kurbo::Ellipse::from_rect(r).to_path(0.1),
            Kind::Triangle => {
                p.move_to((r.center().x, r.y0));
                p.line_to((r.x1, r.y1));
                p.line_to((r.x0, r.y1));
                p.close_path();
                p
            }
            Kind::Regular | Kind::Star => {
                let star = self.kind == Kind::Star;
                let n = self.sides * if star { 2 } else { 1 };
                for i in 0..n {
                    let t = std::f64::consts::TAU * i as f64 / n as f64;
                    let scale = if star && i % 2 == 1 { self.inner } else { 1. } * 0.5;
                    let q = (
                        r.center().x + r.width() * scale * t.sin(),
                        r.center().y - r.height() * scale * t.cos(),
                    );
                    if i == 0 {
                        p.move_to(q)
                    } else {
                        p.line_to(q)
                    }
                }
                p.close_path();
                p
            }
            _ => p,
        }
    }
    fn plot(&self, pts: &[[f64; 2]]) -> BezPath {
        let mut path = BezPath::new();
        let h = |i: usize| point(self.handles.get(i).copied().unwrap_or_default()).to_vec2();
        for (i, &q) in pts.iter().enumerate() {
            let b = Point::new(q[0], q[1]);
            if i == 0 {
                path.move_to(b);
            } else if self.kind == Kind::Bezier {
                let a = Point::new(pts[i - 1][0], pts[i - 1][1]);
                path.curve_to(a + h(i - 1), b - h(i), b);
            } else {
                path.line_to(b);
            }
        }
        if self.kind.closed() {
            path.close_path();
        }
        path
    }
}

type Contour = (Vec<Node>, bool);
fn contours(path: &BezPath) -> Vec<Contour> {
    let mut out = vec![];
    // Keep subpaths separate even when their endpoints coincide.
    for part in path
        .elements()
        .split_inclusive(|e| matches!(e, PathEl::ClosePath))
    {
        let mut nodes = Vec::<Node>::new();
        let closed = matches!(part.last(), Some(PathEl::ClosePath));
        for seg in kurbo::segments(part.iter().copied()) {
            let c = seg.to_cubic();
            if nodes.is_empty() {
                nodes.push(Node {
                    point: xy(c.p0),
                    handle_in: xy(c.p0),
                    handle_out: xy(c.p1),
                });
            }
            nodes.last_mut().unwrap().handle_out = xy(c.p1);
            nodes.push(Node {
                point: xy(c.p3),
                handle_in: xy(c.p2),
                handle_out: xy(c.p3),
            });
        }
        if closed && nodes.len() > 1 && nodes.first().unwrap().point == nodes.last().unwrap().point
        {
            nodes[0].handle_in = nodes.pop().unwrap().handle_in;
        }
        if nodes.len() >= 2 {
            out.push((nodes, closed));
        }
    }
    out
}
impl PaintApp {
    fn figure_ink(&self) -> [u8; 3] {
        let c = self.color();
        self.figures.ink.unwrap_or([c.r(), c.g(), c.b()])
    }
    pub(super) fn figure_menu(&mut self, ui: &mut egui::Ui) {
        let label = if self.tool == Tool::Figures {
            format!("● {}", tr("Фигуры"))
        } else {
            tr("Фигуры").to_owned()
        };
        ui.menu_button(label, |ui| {
            egui::ScrollArea::vertical()
                .max_height((ui.ctx().screen_rect().height() - 100.).clamp(100., 480.))
                .show(ui, |ui| {
                    for (k, name) in [
                        (Kind::Line, tr("Линия")),
                        (Kind::Rect, tr("Прямоугольник")),
                        (Kind::Oval, tr("Эллипс")),
                        (Kind::Triangle, tr("Треугольник")),
                        (Kind::Regular, tr("Правильный многоугольник")),
                        (Kind::Star, tr("Звезда")),
                        (Kind::Polygon, tr("Произвольный многоугольник")),
                        (Kind::Polyline, tr("Ломаная")),
                        (Kind::Bezier, tr("Кривая Безье")),
                    ] {
                        if ui
                            .selectable_label(
                                self.tool == Tool::Figures && self.figures.kind == k,
                                name,
                            )
                            .clicked()
                        {
                            self.line_plot = None;
                            self.shape_drag = None;
                            self.figures.pulling = None;
                            self.tool = Tool::Figures;
                            self.figures.kind = k;
                            ui.close_menu();
                        }
                    }
                    ui.separator();
                    self.figure_options(ui);
                });
        });
    }
    pub(super) fn figure_options(&mut self, ui: &mut egui::Ui) {
        let linework = self
            .doc
            .layer(&self.selected)
            .and_then(|l| l.vector.as_ref())
            .is_some_and(|v| v.kind == *b"liwk");
        let mut ink = self.figure_ink();
        let f = &mut self.figures;
        let closed = f.kind.closed() && !linework;
        if closed {
            ui.horizontal_wrapped(|ui| {
                if ui.checkbox(&mut f.fill, tr("Залить")).changed() && !f.fill {
                    f.border = true;
                }
                ui.color_edit_button_srgb(&mut f.fill_color);
            });
        }
        ui.horizontal_wrapped(|ui| {
            if closed {
                if ui.checkbox(&mut f.border, tr("Обводка")).changed() && !f.border {
                    f.fill = true;
                }
            } else {
                ui.label(tr("Обводка"));
            }
            if ui.color_edit_button_srgb(&mut ink).changed() {
                f.ink = Some(ink);
            }
            if ui
                .small_button("↺")
                .on_hover_text(tr("Основной цвет"))
                .clicked()
            {
                f.ink = None;
            }
        });
        if !closed || f.border {
            ui.label(tr("Толщина"));
            ui.add(
                egui::DragValue::new(&mut f.width)
                    .range(0.5..=512.)
                    .speed(0.2)
                    .suffix(" px"),
            );
        }
        if f.kind == Kind::Rect {
            ui.horizontal_wrapped(|ui| {
                ui.label(tr("Скругление"));
                ui.add(
                    egui::DragValue::new(&mut f.radius)
                        .range(0.0..=10000.)
                        .suffix(" px"),
                );
            });
        }
        if matches!(f.kind, Kind::Regular | Kind::Star) {
            ui.horizontal_wrapped(|ui| {
                ui.label(tr("Вершины"));
                ui.add(egui::DragValue::new(&mut f.sides).range(3..=64));
            });
            if f.kind == Kind::Star {
                ui.horizontal_wrapped(|ui| {
                    ui.label(tr("Внутренний радиус"));
                    ui.add(
                        egui::DragValue::new(&mut f.inner)
                            .range(0.05..=0.95)
                            .speed(0.01),
                    );
                });
            }
        }
        if !f.kind.plotted() {
            ui.checkbox(
                &mut f.square,
                if f.kind == Kind::Line {
                    "45° (Shift)"
                } else {
                    tr("Равные стороны (Shift)")
                },
            );
            ui.checkbox(&mut f.center, tr("От центра (Ctrl)"));
        } else {
            if f.kind == Kind::Bezier {
                ui.label(tr("Тяните узел для настройки ручек"));
            }
            ui.label(tr("Щелчками поставить точки; двойной щелчок или Enter — закончить, Esc — отменить, Ctrl+Z — убрать точку"));
            if self.line_plot.is_some() {
                ui.horizontal_wrapped(|ui| {
                    if ui.button("OK").clicked() {
                        self.finish_plot();
                    }
                    if ui.button(tr("Отмена")).clicked() {
                        self.line_plot = None;
                    }
                });
            }
        }
    }
}
impl PaintApp {
    pub(super) fn sync_figure(&mut self) {
        if self.figures.target.is_none() {
            return;
        }
        if self.tool != Tool::Figures
            || self.figures.target != self.selected_uid()
            || !self.figure_allowed()
        {
            self.cancel_figure();
        }
    }
    pub(super) fn cancel_figure(&mut self) {
        if self.tool == Tool::Figures || self.figures.target.is_some() {
            self.line_plot = None;
            self.shape_drag = None;
        }
        self.figures.pulling = None;
        self.figures.handles.clear();
        self.figures.target = None;
    }
    pub(super) fn begin_figure(&mut self, p: InputPoint) {
        if !self.figure_allowed() {
            self.status = tr("Рисование на этом слое недоступно").into();
            return;
        }
        self.sync_figure();
        self.figures.target = self.selected_uid();
        let f = &mut self.figures;
        if f.kind.plotted() {
            let old = self.line_plot.as_ref().map_or(0, |(_, pts)| pts.len());
            f.handles.truncate(old);
            if f.kind == Kind::Bezier {
                if let Some((_, pts)) = &self.line_plot {
                    let mouse = Vec2::new(p.x, p.y);
                    for (i, (&[x, y], &h)) in pts.iter().zip(&f.handles).enumerate().rev() {
                        if h.length_sq() == 0. {
                            continue;
                        }
                        for sign in [1., -1.] {
                            if (mouse - Vec2::new(x as f32, y as f32) - h * sign).length()
                                * self.zoom
                                <= 5.
                            {
                                f.pulling = Some((i, sign));
                                return;
                            }
                        }
                    }
                }
            }
            self.plot_point(p);
            let n = self.line_plot.as_ref().unwrap().1.len();
            self.figures.handles.resize(n, Vec2::ZERO);
            self.figures.pulling =
                (n > old && self.figures.kind == Kind::Bezier).then_some((n - 1, 1.));
        } else {
            let a = Vec2::new(p.x, p.y);
            self.shape_drag = Some((a, a));
        }
    }
    fn figure_allowed(&self) -> bool {
        !self.doc.parent_locked(&self.selected)
            && !self.mask_edit
            && self.filter.is_none()
            && self.doc.layer(&self.selected).is_some_and(|l| {
                l.visible
                    && !l.lock_all
                    && !l.lock_paint
                    && l.children.is_none()
                    && (l.paintable()
                        || l.vector
                            .as_ref()
                            .is_some_and(|v| matches!(&v.kind, b"shap" | b"liwk")))
            })
    }
    pub(super) fn update_figure(&mut self, at: Vec2) {
        if let Some((_, b)) = &mut self.shape_drag {
            *b = at;
        }
        if let Some((i, sign)) = self.figures.pulling {
            if let Some((_, pts)) = &self.line_plot {
                if let Some(&[x, y]) = pts.get(i) {
                    self.figures.handles[i] = (at - Vec2::new(x as f32, y as f32)) * sign;
                }
            }
        }
    }
    pub(super) fn figure_mods(&mut self, m: egui::Modifiers) {
        self.figures.mods = m;
    }
    pub(super) fn release_figure(&mut self) {
        self.figures.pulling = None;
    }
    pub(super) fn finish_figure_plot(&mut self, uid: u64, pts: Vec<[f64; 2]>) {
        if pts.len() < if self.figures.kind.closed() { 3 } else { 2 } {
            self.status = tr("Нужно больше точек").into();
            self.line_plot = Some((uid, pts));
            return;
        }
        self.apply_figure(self.figures.plot(&pts));
    }
    pub(super) fn finish_figure_drag(&mut self, a: Vec2, b: Vec2) {
        self.apply_figure(self.figures.drag(a, b));
    }
    fn apply_figure(&mut self, path: BezPath) {
        if self.selected_uid() != self.figures.target || !self.figure_allowed() || path.is_empty() {
            return;
        }
        self.figures.target = None;
        if let Err(e) = self.write_figure(path) {
            self.status = trf("Не удалось добавить фигуру: {0}", &[&e]);
        }
    }
    fn write_figure(&mut self, path: BezPath) -> std::io::Result<()> {
        use paint_formats::sai2_vector as sv;
        let f = &self.figures;
        let ink = self.figure_ink();
        let v = self
            .doc
            .layer(&self.selected)
            .and_then(|l| l.vector.as_ref());
        let base = contours(&path);
        if base.is_empty() {
            return Ok(());
        }
        if let Some(v) = v.filter(|v| v.kind == *b"liwk") {
            let (nodes, closed) = &base[0];
            let nodes: Vec<_> = nodes
                .iter()
                .map(|&node| paint_core::vectorize::PathNode {
                    node,
                    pointed: node.handle_in == node.point || node.handle_out == node.point,
                    weight: 1.,
                    pressure: vec![],
                })
                .collect();
            let st = lw::LineStyle {
                rgb: ink,
                size: f.width,
                density: 1.,
                hardness: 4,
            };
            let raw = lw::append_bezier(&v.raw, nodes, *closed, &st)?;
            let pixels = lw::render_shapes(&sv::parse(&raw, true)?);
            let keys = self.doc.set_vector_layer(
                &self.selected,
                paint_core::layer::VectorData {
                    kind: *b"liwk",
                    raw,
                },
                pixels,
            );
            self.invalidate(keys);
        } else {
            let mut parts = vec![];
            if f.kind.closed() && f.fill {
                parts.push((base, f.fill_color));
            }
            if !f.kind.closed() || f.border {
                let outline = kurbo::stroke(
                    path.iter(),
                    &kurbo::Stroke::new(f.width as f64),
                    &Default::default(),
                    0.1,
                );
                parts.push((contours(&outline), ink));
            }
            if parts
                .iter()
                .any(|(paths, _)| !paint_core::vector::shape_fits(paths))
            {
                self.status = tr("Слишком большая область заливки").into();
                return Ok(());
            }
            if let Some(v) = v {
                let mut shapes = sv::parse(&v.raw, false)?;
                for (paths, rgb) in parts {
                    lw::append_compound(&mut shapes, &paths, rgb)?;
                }
                self.store_shapes(shapes);
            } else {
                let mark = self.doc.history_mark();
                self.doc.begin_history_group();
                for (paths, rgb) in parts {
                    let area = mask(&paths, self.doc.width as i32, self.doc.height as i32);
                    let keys = self.doc.fill(&self.selected, &area, rgb);
                    self.invalidate(keys);
                }
                self.doc.squash_since(mark);
                self.doc.end_history_group();
                if self.doc.history_mark() == mark {
                    return Ok(());
                }
            }
        }
        self.thumbs.clear();
        self.dirty = true;
        Ok(())
    }
    pub(super) fn preview_figure(
        &self,
        painter: &egui::Painter,
        hover: Option<Vec2>,
        screen: impl Fn(f32, f32) -> Pos2,
    ) {
        let f = &self.figures;
        let path = if let Some((a, b)) = self.shape_drag {
            f.drag(a, b)
        } else if let Some((_, pts)) = &self.line_plot {
            let mut points = pts.clone();
            let guide = egui::Stroke::new(1.0_f32, Color32::from_rgb(50, 160, 250));
            for (i, &[x, y]) in pts.iter().enumerate() {
                let p = Vec2::new(x as f32, y as f32);
                painter.circle_filled(screen(p.x, p.y), 3., guide.color);
                if let Some(&h) = f.handles.get(i).filter(|h| h.length_sq() > 0.) {
                    let ends = [p - h, p + h].map(|q| screen(q.x, q.y));
                    painter.line_segment(ends, guide);
                    for end in ends {
                        painter.circle_filled(end, 3., guide.color);
                    }
                }
            }
            if f.pulling.is_none() {
                if let Some(h) = hover {
                    points.push(xy(point(h)));
                }
            }
            f.plot(&points)
        } else {
            return;
        };
        let linework = self
            .doc
            .layer(&self.selected)
            .and_then(|l| l.vector.as_ref())
            .is_some_and(|v| v.kind == *b"liwk");
        let filled = f.kind.closed() && f.fill && !linework;
        let rgb = if filled && !f.border {
            f.fill_color
        } else {
            self.figure_ink()
        };
        let color = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
        let width = if filled && !f.border {
            1.
        } else {
            (f.width * self.zoom).max(1.)
        };
        // Screen tolerance keeps long straight edges at two vertices.
        let mut line = Vec::new();
        kurbo::flatten(
            path.iter(),
            0.35 / self.zoom.max(0.001) as f64,
            |el| match el {
                PathEl::MoveTo(p) | PathEl::LineTo(p) => line.push(screen(p.x as f32, p.y as f32)),
                PathEl::ClosePath if !line.is_empty() => line.push(line[0]),
                _ => {}
            },
        );
        if line.len() < 2 {
            return;
        }
        if filled && f.kind == Kind::Star && line.len() > 3 {
            let [r, g, b] = f.fill_color;
            let tint = Color32::from_rgba_unmultiplied(r, g, b, 140);
            let mut mesh = egui::Mesh::default();
            // A star's alternating vertices average to the center, also after mirroring.
            let vertices = &line[..line.len() - 1];
            let center = vertices.iter().fold(Vec2::ZERO, |sum, p| sum + p.to_vec2())
                / vertices.len() as f32;
            mesh.colored_vertex(center.to_pos2(), tint);
            for &p in &line {
                mesh.colored_vertex(p, tint);
            }
            for i in 1..line.len() as u32 {
                mesh.add_triangle(0, i, i + 1);
            }
            painter.add(egui::Shape::mesh(mesh));
        } else if filled && line.len() > 3 && f.kind != Kind::Polygon {
            let [r, g, b] = f.fill_color;
            let mut poly = line.clone();
            if poly.last() == poly.first() {
                poly.pop();
            }
            painter.add(egui::Shape::convex_polygon(
                poly,
                Color32::from_rgba_unmultiplied(r, g, b, 140),
                egui::Stroke::NONE,
            ));
        }
        painter.add(egui::Shape::line(
            line.clone(),
            egui::Stroke::new(width + 2., Color32::from_white_alpha(155)),
        ));
        painter.add(egui::Shape::line(line, egui::Stroke::new(width, color)));
    }
}

fn mask(paths: &[Contour], w: i32, h: i32) -> paint_core::tile::MaskMap {
    use paint_core::tile::{index_of, key_of, MaskMap, TILE};
    let mut area = MaskMap::new();
    paint_core::vector::shape_runs(paths, |left, y, n, c| {
        if y < 0 || y >= h {
            return;
        }
        let mut x = left.max(0);
        let end = (left + n as i32).min(w);
        let value = (c * paint_core::pixel::ONE as f32).round() as u16;
        while x < end {
            let i = index_of(x, y);
            let count = (end - x).min(TILE - x % TILE);
            area.tile_mut(key_of(x, y)).0[i..i + count as usize].fill(value);
            x += count;
        }
    });
    area
}

#[cfg(test)]
mod tests {
    use super::*;
    fn app() -> PaintApp {
        let mut a = PaintApp::new(None, pen::new_feed());
        a.doc = Document::new(128, 128);
        a.selected = vec![0];
        a.tool = Tool::Figures;
        a.zoom = 1.;
        a.figures.ink = Some([255, 0, 0]);
        a.figures.fill_color = [0, 0, 255];
        a
    }
    fn press(a: &mut PaintApp, x: f32, y: f32) {
        a.begin_stroke(InputPoint { x, y, pressure: 1. }, false);
    }
    fn draw(a: &mut PaintApp, k: Kind) {
        a.figures.kind = k;
        press(a, 10., 10.);
        if k.plotted() {
            a.update_figure(Vec2::new(28., 8.));
            a.release_figure();
            press(a, 90., 10.);
            a.release_figure();
            press(a, 90., 90.);
            a.release_figure();
            a.finish_plot();
        } else {
            a.update_figure(Vec2::new(90., 90.));
            a.end_stroke();
        }
    }
    #[test]
    fn all_shapes_on_three_layer_types() {
        for layer in 0..3 {
            let mut a = app();
            if layer == 1 {
                a.add_shape_layer();
            } else if layer == 2 {
                a.add_linework_layer();
            }
            for k in [
                Kind::Rect,
                Kind::Line,
                Kind::Oval,
                Kind::Triangle,
                Kind::Regular,
                Kind::Star,
                Kind::Polygon,
                Kind::Polyline,
                Kind::Bezier,
            ] {
                let steps = a.doc.undo_steps();
                draw(&mut a, k);
                let l = a.doc.layer(&a.selected).unwrap();
                assert!(
                    l.pixels
                        .tiles
                        .values()
                        .any(|t| t.0.iter().any(|p| p[3] > 0)),
                    "{layer} {}",
                    k as u8
                );
                assert_eq!(steps + 1, a.doc.undo_steps());
                if let Some(v) = &l.vector {
                    let shapes = paint_formats::sai2_vector::parse(&v.raw, layer == 2).unwrap();
                    assert_eq!(lw::render_layer_shapes(&shapes, layer == 2), l.pixels);
                    if layer == 2 && k == Kind::Bezier {
                        let c = &shapes[0].paths[0].points[0];
                        assert_ne!(c.point, c.handle_out);
                    }
                }
                a.doc.undo().unwrap();
                assert!(a.doc.layer(&a.selected).unwrap().pixels.tiles.is_empty());
            }
        }
    }
    #[test]
    fn combined_colors_undo_clipping_and_lock() {
        for vector in [false, true] {
            let mut a = app();
            if vector {
                a.add_shape_layer();
            }
            a.figures.fill = true;
            a.figures.radius = 14.;
            draw(&mut a, Kind::Rect);
            let px = &a.doc.layer(&a.selected).unwrap().pixels;
            assert_eq!(px.get(10, 10)[3], 0);
            assert_eq!(
                paint_core::pixel::to_rgba8(px.get(50, 50)),
                [0, 0, 255, 255]
            );
            assert_eq!(
                paint_core::pixel::to_rgba8(px.get(50, 10)),
                [255, 0, 0, 255]
            );
            a.doc.undo().unwrap();
            assert!(a.doc.layer(&a.selected).unwrap().pixels.tiles.is_empty());
            a.doc.layer_mut(&a.selected).unwrap().lock_paint = true;
            draw(&mut a, Kind::Rect);
            assert!(a.doc.layer(&a.selected).unwrap().pixels.tiles.is_empty());
        }
        let mut a = app();
        a.doc.selection.mask.set(10, 10, 32768);
        draw(&mut a, Kind::Line);
        assert!(a.doc.layer(&a.selected).unwrap().pixels.get(10, 10)[3] > 0);
        assert_eq!(a.doc.layer(&a.selected).unwrap().pixels.get(20, 20)[3], 0);
    }
    #[test]
    fn centered_constrained_and_hollow() {
        let mut a = app();
        a.figure_mods(egui::Modifiers {
            command: true,
            shift: true,
            ..Default::default()
        });
        press(&mut a, 50., 50.);
        a.update_figure(Vec2::new(60., 80.));
        a.end_stroke();
        let px = &a.doc.layer(&a.selected).unwrap().pixels;
        for (x, y) in [(20, 50), (80, 50), (50, 20), (50, 80)] {
            assert!(px.get(x, y)[3] > 0);
        }
        assert_eq!(px.get(50, 50)[3], 0);
    }
    #[test]
    fn large_canvas_preview() {
        let mut a = app();
        let ctx = egui::Context::default();
        for side in [1024, 2048, 8192, 16384, 100000] {
            a.doc = Document::new(side, side);
            a.zoom = 900. / side as f32;
            a.figures.sides = 64;
            let mut times = vec![];
            for fill in [false, true] {
                a.figures.fill = fill;
                for k in [
                    Kind::Line,
                    Kind::Rect,
                    Kind::Oval,
                    Kind::Triangle,
                    Kind::Regular,
                    Kind::Star,
                    Kind::Polygon,
                    Kind::Polyline,
                    Kind::Bezier,
                ] {
                    a.figures.kind = k;
                    press(&mut a, 0., 0.);
                    if k.plotted() {
                        a.release_figure();
                        press(&mut a, side as f32, 1.);
                        a.release_figure();
                    }
                    for i in 0..24 {
                        let q = Vec2::new(side as f32 * (0.75 + i as f32 / 100.), side as f32);
                        let start = Instant::now();
                        let out = ctx.run(Default::default(), |ctx| {
                            a.update_figure(q);
                            a.preview_figure(&ctx.debug_painter(), Some(q), |x, y| {
                                Pos2::new(x * a.zoom, y * a.zoom)
                            });
                        });
                        assert!(!ctx.tessellate(out.shapes, 1.).is_empty());
                        times.push(start.elapsed().as_micros());
                    }
                    a.cancel_figure();
                }
            }
            times.sort_unstable();
            eprintln!(
                "preview {side} median {} p95 {} us",
                times[times.len() / 2],
                times[times.len() * 95 / 100]
            );
            assert!(!a.doc.can_undo());
            assert!(a.doc.layer(&a.selected).unwrap().pixels.tiles.is_empty());
        }
    }
    #[test]
    fn sparse_diagonal() {
        let mut a = app();
        a.doc = Document::new(16384, 16384);
        a.figures.kind = Kind::Line;
        press(&mut a, 0., 0.);
        a.update_figure(Vec2::splat(16384.));
        let t = Instant::now();
        a.end_stroke();
        let px = &a.doc.layer(&a.selected).unwrap().pixels;
        eprintln!("16K diagonal {:?}, tiles {}", t.elapsed(), px.tiles.len());
        assert!(px.tiles.len() < 800);
        assert!(px.get(8192, 8192)[3] > 0);
    }

    #[test]
    fn canvas_ctrl_shift_does_not_move_layer() {
        let mut a = app();
        let ctx = egui::Context::default();
        let mods = egui::Modifiers {
            ctrl: true,
            command: true,
            shift: true,
            ..Default::default()
        };
        let mut frame = |xy: f32, y: f32, button: Option<bool>| {
            let pos = Pos2::new(xy, y);
            let mut events = vec![egui::Event::PointerMoved(pos)];
            if let Some(pressed) = button {
                events.push(egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: mods,
                });
            }
            let raw = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1024., 768.))),
                events,
                modifiers: mods,
                ..Default::default()
            };
            let _ = ctx.run(raw, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    a.zoom = 1.;
                    a.offset = Vec2::ZERO;
                    a.canvas(ui);
                });
            });
        };
        frame(58., 58., None);
        frame(58., 58., Some(true));
        frame(68., 88., None);
        frame(68., 88., Some(false));
        assert!(a.move_drag.is_none());
        let px = &a.doc.layer(&a.selected).unwrap().pixels;
        assert!(
            px.get(20, 50)[3] > 0 && px.get(80, 50)[3] > 0,
            "{:?} {:?}",
            a.view,
            a.offset
        );
    }

    #[test]
    fn shape_runs_match_dense_reference() {
        use paint_core::vector::{coverage, flatten, shape_opacity, shape_runs};
        for k in [Kind::Rect, Kind::Star, Kind::Oval, Kind::Line] {
            let f = Figures {
                kind: k,
                radius: 8.,
                ..Default::default()
            };
            let p = f.drag(Vec2::new(-20.3, 2.1), Vec2::new(80.1, 75.));
            let paths = contours(&kurbo::stroke(
                p.iter(),
                &kurbo::Stroke::new(3.5),
                &Default::default(),
                0.1,
            ));
            let polys: Vec<_> = paths
                .iter()
                .map(|(nodes, c)| flatten(nodes, *c, 16))
                .collect();
            let (x0, y0, w, h, cov) = coverage(&polys);
            let mut actual = vec![0.; w * h];
            shape_runs(&paths, |x, y, n, c| {
                let i = (y - y0) as usize * w + (x - x0) as usize;
                actual[i..i + n].fill(c);
            });
            for (v, c) in actual.iter().zip(cov) {
                assert!((v - shape_opacity(c.min(1.))).abs() < 1e-5);
            }
        }
    }

    #[test]
    fn drag_existing_bezier_handle() {
        let mut a = app();
        a.figures.kind = Kind::Bezier;
        press(&mut a, 20., 20.);
        a.update_figure(Vec2::new(32., 21.));
        a.release_figure();
        press(&mut a, 80., 80.);
        a.release_figure();
        press(&mut a, 8., 19.);
        a.update_figure(Vec2::new(10., 5.));
        a.release_figure();
        assert_eq!(a.figures.handles, vec![Vec2::new(10., 15.), Vec2::ZERO]);
        assert_eq!(a.line_plot.as_ref().unwrap().1.len(), 2);
        a.finish_plot();
        assert_eq!(a.doc.undo_steps(), 1);
    }

    #[test]
    #[cfg(not(debug_assertions))]
    fn filled_4k_on_100k_canvas() {
        let mut a = app();
        a.doc = Document::new(100000, 100000);
        a.figures.kind = Kind::Rect;
        a.figures.fill = true;
        a.figures.border = false;
        press(&mut a, 32768., 32768.);
        a.update_figure(Vec2::splat(36864.));
        assert!(a.doc.layer(&a.selected).unwrap().pixels.tiles.is_empty());
        let start = Instant::now();
        a.end_stroke();
        let px = &a.doc.layer(&a.selected).unwrap().pixels;
        eprintln!("4K fill {:?}, tiles {}", start.elapsed(), px.tiles.len());
        assert_eq!(px.tiles.len(), 4096);
        assert_eq!(px.get(34000, 34000)[3], 32768);
        a.doc.undo().unwrap();
        assert!(a.doc.layer(&a.selected).unwrap().pixels.tiles.is_empty());
    }
    #[test]
    fn audit_compound_outline_hit() {
        let mut a = app();
        a.add_shape_layer();
        for fill in [false, true] {
            a.figures.fill = fill;
            draw(&mut a, Kind::Rect);
            let v = a.doc.layer(&a.selected).unwrap().vector.as_ref().unwrap();
            let shapes = paint_formats::sai2_vector::parse(&v.raw, false).unwrap();
            assert_eq!(lw::hit_fill(&shapes, 10., 50.), Some(usize::from(fill)));
            assert_eq!(lw::hit_fill(&shapes, 50., 50.), fill.then_some(0));
            a.doc.undo().unwrap();
        }
    }
    #[test]
    fn audit_replaced_layer_cannot_receive_pending_drag() {
        let mut a = app();
        press(&mut a, 10., 10.);
        a.update_figure(Vec2::splat(80.));
        a.doc.layers[0] = Layer::new("replacement");
        a.end_stroke();
        assert!(!a.doc.can_undo());
    }
    #[test]
    fn audit_partial_polygon_survives_early_enter() {
        let mut a = app();
        a.figures.kind = Kind::Polygon;
        press(&mut a, 10., 10.);
        press(&mut a, 90., 10.);
        a.finish_plot();
        assert!(a.line_plot.is_some());
        press(&mut a, 90., 90.);
        a.finish_plot();
        assert_eq!(a.doc.undo_steps(), 1);
    }
    #[test]
    fn audit_cancel_restores_moved_linework() {
        let mut a = app();
        a.tool = Tool::Brush;
        a.add_linework_layer();
        a.commit_nodes(
            &lw::plot_nodes(&[[15., 15.], [90., 15.]], false, false),
            false,
        );
        let original = a.doc.layers[1].pixels.clone();
        a.line_tool = LineTool::Edit;
        press(&mut a, 15., 15.);
        a.continue_stroke(InputPoint {
            x: 15.,
            y: 80.,
            pressure: 1.,
        });
        a.render_line_edit();
        assert!(a.doc.layers[1].pixels != original);
        a.doc.layers.swap(0, 1);
        a.cancel_palette_stroke();
        a.end_stroke();
        assert!(a.doc.layers[0].pixels == original);
        assert!(a.doc.layers[1].vector.is_none() && a.doc.layers[1].pixels.tiles.is_empty());
    }
    #[test]
    fn audit_cancel_legacy_template() {
        let mut a = app();
        a.tool = Tool::Brush;
        a.add_shape_layer();
        let mark = a.doc.undo_steps();
        press(&mut a, 10., 10.);
        a.continue_stroke(InputPoint {
            x: 90.,
            y: 90.,
            pressure: 1.,
        });
        a.cancel_palette_stroke();
        a.end_stroke();
        assert_eq!(a.doc.undo_steps(), mark);
    }
    #[test]
    fn audit_bezier_handles_survive_node_move() {
        let mut a = app();
        a.add_linework_layer();
        draw(&mut a, Kind::Bezier);
        let v = a.doc.layer(&a.selected).unwrap().vector.as_ref().unwrap();
        let mut shapes = paint_formats::sai2_vector::parse(&v.raw, true).unwrap();
        let before = shapes[0].paths[0].points[0].handle_out;
        lw::move_node(&mut shapes, (0, 0, 0), 11., 20.);
        let c = &shapes[0].paths[0].points[0];
        assert_eq!(c.handle_out, [before[0] + 1., before[1] + 10.]);
    }
    #[test]
    fn audit_undo_during_drag_preserves_last_step() {
        let mut a = app();
        draw(&mut a, Kind::Rect);
        let original = a.doc.layers[0].pixels.clone();
        press(&mut a, 30., 30.);
        a.update_figure(Vec2::splat(60.));
        a.undo();
        assert!(!a.can_redo_edit());
        a.end_stroke();
        assert!(a.doc.layers[0].pixels == original);
        assert_eq!(a.doc.undo_steps(), 1);
    }
    #[test]
    fn audit_raster_stroke_follows_layer_before_first_dab() {
        let mut a = app();
        a.tool = Tool::Brush;
        a.straight = true;
        press(&mut a, 10., 10.);
        a.doc.layers.insert(0, Layer::new("replacement"));
        a.continue_stroke(InputPoint {
            x: 60.,
            y: 60.,
            pressure: 1.,
        });
        a.end_stroke();
        assert!(a.doc.layers[0].pixels.tiles.is_empty());
        assert!(!a.doc.layers[1].pixels.tiles.is_empty());
        a.doc.undo().unwrap();
        assert!(a.doc.layers[1].pixels.tiles.is_empty());
    }
    #[test]
    fn audit_cancel_brush_after_insertion() {
        let mut a = app();
        a.tool = Tool::Brush;
        press(&mut a, 10., 10.);
        a.continue_stroke(InputPoint {
            x: 60.,
            y: 60.,
            pressure: 1.,
        });
        a.drain_points(None);
        assert!(!a.doc.layers[0].pixels.tiles.is_empty());
        let mut replacement = Layer::new("replacement");
        replacement.pixels.set(10, 10, [32768; 4]);
        a.doc.layers.insert(0, replacement);
        a.cancel_palette_stroke();
        assert_eq!(a.doc.layers[0].pixels.get(10, 10), [32768; 4]);
        assert!(a.doc.layers[1].pixels.tiles.is_empty());
    }
    #[test]
    fn audit_empty_stroke_preserves_redo_and_clean_state() {
        let mut a = app();
        draw(&mut a, Kind::Rect);
        a.doc.undo().unwrap();
        a.dirty = false;
        a.tool = Tool::Brush;
        a.doc.selection.mask.set(126, 126, 32768);
        press(&mut a, 15., 15.);
        a.end_stroke();
        assert!(a.doc.can_redo());
        assert!(!a.dirty);
        assert!(a.doc.layers[0].pixels.tiles.is_empty());
    }
    #[test]
    fn audit_close_during_stroke_prompts_without_committing() {
        let mut a = app();
        a.tool = Tool::Brush;
        press(&mut a, 15., 15.);
        a.request_close_tab(a.active_tab);
        assert_eq!(a.close_ask, Some(a.active_tab));
        assert!(a.live.is_some());
    }
    #[test]
    #[ignore = "manual sparse canvas linework benchmark"]
    fn sparse_vector_plot_probe() {
        for side in [2048, 8192, 16384] {
            for tool in [LineTool::Line, LineTool::Curve] {
                for length in [200, side - 200] {
                    let mut a = app();
                    a.doc = Document::new(side, side);
                    a.tool = Tool::Brush;
                    a.add_linework_layer();
                    a.line_tool = tool;
                    a.brushes[a.brush].params.size = 8.;
                    let mark = a.doc.undo_steps();
                    let start = Instant::now();
                    press(&mut a, 100., 100.);
                    press(&mut a, 100. + length as f32 * 0.5, 180.);
                    press(&mut a, 100. + length as f32, 100.);
                    let placement = start.elapsed();
                    assert!(a.doc.layer(&a.selected).unwrap().pixels.tiles.is_empty());
                    let start = Instant::now();
                    a.finish_plot();
                    let elapsed = start.elapsed();
                    assert_eq!(a.doc.undo_steps(), mark + 1);
                    let l = a.doc.layer(&a.selected).unwrap();
                    let pixels = l.pixels.clone();
                    let raw = l.vector.as_ref().unwrap().raw.clone();
                    assert!(!pixels.tiles.is_empty());
                    eprintln!("side {side} curve {} length {length} placement {placement:?} commit {elapsed:?} tiles {}", tool == LineTool::Curve, pixels.tiles.len());
                    a.doc.undo().unwrap();
                    assert!(a.doc.layer(&a.selected).unwrap().pixels.tiles.is_empty());
                    a.doc.redo().unwrap();
                    let l = a.doc.layer(&a.selected).unwrap();
                    assert!(l.pixels == pixels && l.vector.as_ref().unwrap().raw == raw);
                }
            }
        }
    }

    fn grouped_vector(shape: bool) -> PaintApp {
        let mut a = app();
        a.tool = Tool::Brush;
        if shape {
            a.add_shape_layer();
        } else {
            a.add_linework_layer();
        }
        let child = a.doc.layers.pop().unwrap();
        a.doc.layers.push(paint_core::layer::Layer::folder("outer", vec![
            paint_core::layer::Layer::folder("inner", vec![child]),
        ]));
        a.selected = vec![1, 0, 0];
        a.dirty = false;
        a
    }

    #[test]
    fn vector_parent_lock_blocks_start_and_finish() {
        for shape in [false, true] {
            for tool in [LineTool::Line, LineTool::Curve, LineTool::Pen] {
                let mut a = grouped_vector(shape);
                a.line_tool = tool;
                a.shape_tool = if tool == LineTool::Pen { ShapeTool::Template } else { ShapeTool::Curve };
                let mark = a.doc.undo_steps();
                let raw = a.doc.layer(&a.selected).unwrap().vector.as_ref().unwrap().raw.clone();
                press(&mut a, 10., 10.);
                if tool == LineTool::Pen {
                    a.continue_stroke(InputPoint { x: 80., y: 80., pressure: 1. });
                } else {
                    press(&mut a, 80., 10.);
                    press(&mut a, 80., 80.);
                    assert!(a.line_plot.is_some());
                }
                a.doc.layers[1].lock_all = true;
                a.end_stroke();
                a.finish_plot();
                assert_eq!(a.doc.undo_steps(), mark);
                assert!(!a.dirty);
                let layer = a.doc.layer(&a.selected).unwrap();
                assert!(layer.vector.as_ref().unwrap().raw == raw && layer.pixels.tiles.is_empty());
                press(&mut a, 20., 20.);
                assert!(a.line_plot.is_none() && !a.stroke_in_progress());
            }
        }
    }

    #[test]
    fn vector_parent_lock_restores_node_preview() {
        let mut a = grouped_vector(false);
        a.commit_nodes(&lw::plot_nodes(&[[15., 15.], [90., 15.]], false, false), false);
        let mark = a.doc.undo_steps();
        a.dirty = false;
        let original = a.doc.layer(&a.selected).unwrap().pixels.clone();
        a.line_tool = LineTool::Edit;
        press(&mut a, 15., 15.);
        a.continue_stroke(InputPoint { x: 15., y: 80., pressure: 1. });
        a.render_line_edit();
        assert!(a.doc.layer(&a.selected).unwrap().pixels != original);
        a.doc.layers[1].lock_all = true;
        a.end_stroke();
        assert!(a.doc.layer(&a.selected).unwrap().pixels == original);
        assert_eq!(a.doc.undo_steps(), mark);
        assert!(!a.dirty);
    }

    #[test]
    fn audit_replaced_layer_never_receives_old_plot() {
        let mut a = app();
        a.tool = Tool::Brush;
        a.add_linework_layer();
        a.line_tool = LineTool::Line;
        press(&mut a, 10., 10.);
        press(&mut a, 80., 80.);
        a.doc.layer_mut(&a.selected).unwrap().fresh_uid();
        let mark = a.doc.undo_steps();
        a.finish_plot();
        assert_eq!(a.doc.undo_steps(), mark);
    }

    #[test]
    fn audit_save_and_export_during_drag() {
        for vector in [true, false] {
            let mut a = app();
            if vector {
                a.add_shape_layer();
            }
            a.watermark_on = false;
            a.figures.fill = true;
            press(&mut a, 10., 10.);
            a.update_figure(Vec2::splat(80.));
            let ext = if vector { "sai2" } else { "png" };
            let path = std::env::temp_dir()
                .join(format!("gs-pending-figure-{}.{ext}", std::process::id()));
            if vector {
                a.save_to(path.clone());
                let saved = paint_formats::sai2_doc::load(&path).unwrap().document;
                std::fs::remove_file(path).unwrap();
                assert!(saved.layers[1].pixels.get(40, 40)[3] > 0);
                assert!(!a.dirty);
            } else {
                a.export_to(path.clone(), "png");
                let (_, _, pixels) = paint_core::io::load_png(&path).unwrap();
                std::fs::remove_file(path).unwrap();
                assert_eq!(&pixels[(40 * 128 + 40) * 4..][..4], &[0, 0, 255, 255]);
                assert!(a.dirty);
            }
            assert!(a.shape_drag.is_none());
            let mark = a.doc.undo_steps();
            a.end_stroke();
            assert_eq!(a.doc.undo_steps(), mark);
        }
    }

    #[test]
    fn audit_rotated_vector_survives_reload_and_history() {
        let mut a = app();
        a.doc = Document::new(128, 96);
        a.add_shape_layer();
        a.figures.fill = true;
        a.figures.border = false;
        press(&mut a, 10., 20.);
        a.update_figure(Vec2::new(30., 40.));
        a.end_stroke();
        let original = a.doc.layers[1].vector.clone();
        a.canvas_op(crate::CanvasEdit::Turn(3));
        assert!(a.doc.layers[1].pixels.get(66, 20)[3] > 0);
        let path =
            std::env::temp_dir().join(format!("gs-vector-rotation-{}.sai2", std::process::id()));
        a.save_to(path.clone());
        let saved = paint_formats::sai2_doc::load(&path).unwrap().document;
        std::fs::remove_file(path).unwrap();
        assert!(saved.layers[1].pixels.get(66, 20)[3] > 0);
        assert_eq!(saved.layers[1].pixels.get(20, 30)[3], 0);
        let raw = a.doc.layers[1].vector.as_ref().unwrap().raw.clone();
        a.undo();
        assert_eq!(
            a.doc.layers[1].vector.as_ref().unwrap().raw,
            original.unwrap().raw
        );
        a.redo();
        assert_eq!(a.doc.layers[1].vector.as_ref().unwrap().raw, raw);
    }
}
