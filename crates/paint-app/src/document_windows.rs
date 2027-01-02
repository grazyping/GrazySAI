//! One movable window per document. Only the focused document owns editing tools.
use super::*;

#[derive(Default)]
pub(super) struct Workspace {
    pub enabled: bool,
    pub(super) drop_at: Option<Pos2>,
    pub(super) focus: Option<u64>,
    minimized: HashSet<u64>,
    sizes: HashMap<u64, Vec2>,
    previews: HashMap<u64, Preview>,
}

// Build inactive views incrementally, without flattening a large document.
struct Preview {
    image: egui::ColorImage,
    texture: Option<egui::TextureHandle>,
    next: usize,
    stride: usize,
}

impl Preview {
    fn new(doc: &Document) -> Self {
        let stride = (doc.width.max(doc.height) as usize).div_ceil(768).max(1);
        let size = [doc.width, doc.height].map(|v| (v as usize).div_ceil(stride).max(1));
        Self {
            image: egui::ColorImage::new(size, Color32::TRANSPARENT),
            texture: None,
            next: 0,
            stride,
        }
    }

    fn show(&mut self, ui: &mut egui::Ui, doc: &Document, rect: Rect, deadline: Instant, transform: ViewXf) {
        let [w, h] = self.image.size;
        let tile = TILE as usize;
        let cols = (doc.width as usize).div_ceil(tile);
        let total = cols * (doc.height as usize).div_ceil(tile);
        if self.next < total && Instant::now() < deadline {
            let mut buf = vec![0; TILE_LEN * 4];
            while self.next < total {
                let (tx, ty) = (self.next % cols, self.next / cols);
                let key = (tx as i32, ty as i32);
                let flat = doc.uniform_display_tile(key);
                if flat.is_none() {
                    doc.render_tile_into(key, &mut buf);
                }
                let (x0, y0) = (tx * tile, ty * tile);
                for y in y0.div_ceil(self.stride)..(y0 + tile).div_ceil(self.stride).min(h) {
                    for x in x0.div_ceil(self.stride)..(x0 + tile).div_ceil(self.stride).min(w) {
                        let i = ((y * self.stride - y0) * tile + x * self.stride - x0) * 4;
                        let [r, g, b, a] = flat.unwrap_or_else(|| [buf[i], buf[i + 1], buf[i + 2], buf[i + 3]]);
                        self.image[(x, y)] = Color32::from_rgba_unmultiplied(r, g, b, a);
                    }
                }
                self.next += 1;
                if self.next.is_multiple_of(8) && Instant::now() >= deadline {
                    break;
                }
            }
            if let Some(tex) = self.texture.as_mut() {
                tex.set(self.image.clone(), egui::TextureOptions::LINEAR);
            } else {
                self.texture = Some(ui.ctx().load_texture(
                    "document_preview",
                    self.image.clone(),
                    egui::TextureOptions::LINEAR,
                ));
            }
        }
        if self.next < total {
            ui.ctx().request_repaint();
        }
        if let Some(tex) = &self.texture {
            let mut mesh = egui::Mesh::with_texture(tex.id());
            for (u, v) in [(0., 0.), (1., 0.), (1., 1.), (0., 1.)] {
                let pos = transform.to_screen(Vec2::new(u * doc.width as f32, v * doc.height as f32));
                mesh.vertices.push(egui::epaint::Vertex {
                    pos,
                    uv: Pos2::new(u, v),
                    color: Color32::WHITE,
                });
            }
            mesh.add_triangle(0, 1, 2);
            mesh.add_triangle(0, 2, 3);
            ui.painter_at(rect).add(egui::Shape::mesh(mesh));
        }
    }
}

fn window_id(id: u64) -> egui::Id {
    egui::Id::new(("canvas_document", id))
}

pub(super) fn drop_id() -> egui::Id {
    egui::Id::new("canvas_tab_drop")
}

#[derive(Clone, Copy)]
enum Action { Minimize, Toggle, Close }

fn buttons(ui: &mut egui::Ui, enabled: bool, side: f32) -> Option<Action> {
        let size = Vec2::splat(side);
    if sai_ui::icon_button(ui, size, false, true, tr("Свернуть холст"), |p, r, c| {
        p.line_segment([r.left_bottom(), r.right_bottom()], egui::Stroke::new(1.5_f32, c));
    })
    .clicked()
    {
        return Some(Action::Minimize);
    }
    let hint = if enabled {
        tr("Развернуть холст")
    } else {
        tr("Холсты в отдельных окнах")
    };
    if sai_ui::icon_button(ui, size, false, true, hint, |p, r, c| {
        let stroke = egui::Stroke::new(1.0_f32, c);
        if enabled {
            p.rect_stroke(r, 0., stroke);
        } else {
            p.rect_stroke(Rect::from_min_max(r.min, r.max - Vec2::splat(3.)), 0., stroke);
            p.rect_stroke(Rect::from_min_max(r.min + Vec2::splat(3.), r.max), 0., stroke);
        }
    })
    .clicked()
    {
        return Some(Action::Toggle);
    }
    if sai_ui::icon_button(ui, size, false, true, tr("Закрыть холст"), |p, r, c| {
        let stroke = egui::Stroke::new(1.5_f32, c);
        p.line_segment([r.left_top(), r.right_bottom()], stroke);
        p.line_segment([r.left_bottom(), r.right_top()], stroke);
    })
    .clicked()
    {
        return Some(Action::Close);
    }
    None
}

impl PaintApp {
    pub(super) fn handle_last_closed_window(&mut self) {
        self.windows.focus = Some(self.canvas.id);
        self.windows.minimized.insert(self.canvas.id);
    }
    fn handle_window(&mut self, tab: usize, action: Action) {
        if self.live.is_some() || self.deform_stroke.is_some() { return; }
        let id = self.tabs[tab].as_ref().map_or(self.canvas.id, |t| t.canvas.id);
        match action {
            Action::Minimize => {
                self.windows.enabled = true;
                self.windows.minimized.insert(id);
                self.windows.focus = Some(self.canvas.id);
                if tab == self.active_tab {
                    if let Some(i) = self.views.iter().position(|v| self.tabs[v.canvas].as_ref()
                        .is_some_and(|t| !self.windows.minimized.contains(&t.canvas.id))) {
                        self.switch_view(i);
                    }
                }
            }
            Action::Toggle => {
                if let Some(i) = self.views.iter().position(|v| v.canvas == tab) {
                    if tab != self.active_tab { self.switch_view(i); }
                }
                self.windows.enabled = !self.windows.enabled;
                self.windows.focus = None;
                self.fit_pending = true;
            }
            Action::Close => self.request_close_tab(tab),
        }
    }

    pub(super) fn activate_document_tab(&mut self, ctx: &egui::Context, i: usize) {
        let drop = ctx.data_mut(|d| d.remove_temp::<Pos2>(drop_id()));
        if drop.is_none() && self.windows.enabled && i == self.active_view
            && !self.windows.minimized.contains(&self.canvas.id) {
            self.handle_window(self.active_tab, Action::Minimize);
            return;
        }
        self.switch_view(i);
        if self.active_view == i {
            self.windows.focus = None;
            self.windows.minimized.remove(&self.canvas.id);
            if let Some(pos) = drop {
                self.windows.enabled = true;
                self.windows.drop_at = Some(pos);
            }
        }
    }

    pub(super) fn window_controls(&mut self, ui: &mut egui::Ui) {
        if let Some(action) = buttons(ui, self.windows.enabled, 20.) {
            self.handle_window(self.active_tab, action);
        }
    }

    pub(super) fn canvas_workspace(&mut self, ui: &mut egui::Ui) {
        if !self.windows.enabled {
            self.windows = Workspace::default();
            self.canvas(ui);
            return;
        }
        let bounds = ui.available_rect_before_wrap();
        if bounds.width() < 200. || bounds.height() < 160. {
            self.canvas(ui);
            return;
        }
        ui.painter().rect_filled(bounds, 0., sai_ui::field());
        ui.allocate_rect(bounds, egui::Sense::hover());
        let ctx = ui.ctx().clone();
        let active = self.canvas.id;
        let mut ids: HashSet<_> = self.tabs.iter().flatten().map(|t| t.canvas.id).collect();
        self.windows.previews.retain(|id, _| ids.contains(id));
        ids.insert(active);
        self.windows.sizes.retain(|id, _| ids.contains(id));
        self.windows.minimized.retain(|id| ids.contains(id));
        let mut command = None;
        let raise = self.windows.focus != Some(active);
        self.windows.focus = Some(active);
        let deadline = Instant::now() + Duration::from_millis(4);
        let mut select = None;
        for i in 0..self.tabs.len() {
            let (id, name, dirty) = if let Some(t) = &self.tabs[i] {
                (t.canvas.id, t.title(), t.dirty)
            } else {
                (active, self.file_name(), self.active_dirty())
            };
            let wid = window_id(id);
            let focused = id == active;
            if focused && (raise || self.live.is_some() || self.deform_stroke.is_some()) {
                self.windows.minimized.remove(&id);
            }
            if self.windows.minimized.contains(&id) { continue; }
            let name = if name.chars().count() > 24 {
                format!("{}…", name.chars().take(23).collect::<String>())
            } else {
                name
            };
            let title = format!("{}{}{}", if focused { "● " } else { "" }, name, if dirty { " *" } else { "" });
            let size = (bounds.size() * 0.68).max(Vec2::new(165., 108.));
            let pos = bounds.min + Vec2::splat(8. + (i % 6) as f32 * 24.);
            let accent = if sai_ui::is_dark() { Color32::from_rgb(85, 67, 121) } else { Color32::from_rgb(204, 192, 240) };
            let mut frame = egui::Frame::window(&ctx.style()).inner_margin(11.);
            if focused { frame.stroke.color = sai_ui::select_edge(); }
            let mut window = egui::Window::new(&title)
                .id(wid)
                .title_bar(false).collapsible(false)
                .constrain_to(bounds)
                .default_pos(pos)
                .default_size(size)
                .min_size(Vec2::new(150., 92.))
                .max_size(bounds.size() - Vec2::new(28., 60.))
                .frame(frame);
            if focused {
                if let Some(pos) = self.windows.drop_at.take() {
                    window = window.current_pos(pos - Vec2::new(size.x * 0.5, 15.));
                }
            }
            let response = window.show(&ctx, |ui| {
                    let (header, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 22.), egui::Sense::hover());
                    let controls = 48. + ui.spacing().item_spacing.x * 2.;
                    ui.painter().rect_filled(header.expand2(Vec2::new(9., 2.)), 2., if focused { accent } else { sai_ui::panel() });
                    sai_ui::fit_text(ui.painter(), header.left_center() + Vec2::new(3., 0.),
                        egui::Align2::LEFT_CENTER, &title, (header.width() - controls - 6.).max(1.), 12., sai_ui::ink());
                    let rect = Rect::from_min_size(header.right_top() - Vec2::new(controls, 0.), Vec2::new(controls, 22.));
                    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
                        ui.spacing_mut().interact_size.y = 16.;
                        if let Some(action) = buttons(ui, true, 16.) { command = Some((i, action)); }
                    });
                    if focused {
                        if let Some(old) = self.windows.sizes.insert(id, ui.available_size()) {
                            self.view = Rect::from_min_size(self.view.min, old);
                            self.resize_mobile_view(ui.available_rect_before_wrap());
                        } else {
                            self.fit_pending = true;
                        }
                        self.canvas(ui);
                    } else if let Some(t) = &self.tabs[i] {
                        let (rect, r) = ui.allocate_exact_size(ui.available_size(), egui::Sense::click());
                        ui.painter().rect_filled(rect, 0., sai_ui::field());
                        let size = Vec2::new(t.doc.width as f32, t.doc.height as f32);
                        let (zoom, center) = if let Some(old) = self.windows.sizes.get(&id) {
                            (t.zoom, t.offset + *old * (0.5 / t.zoom))
                        } else {
                            (ViewXf::fit_zoom(rect.size(), size, t.view_angle), size * 0.5)
                        };
                        let xf = ViewXf::new(rect, zoom, center - rect.size() * (0.5 / zoom), t.view_angle, t.view_flip);
                        self.windows
                            .previews
                            .entry(id)
                            .or_insert_with(|| Preview::new(&t.doc))
                            .show(ui, &t.doc, rect, deadline, xf);
                        if r.clicked() {
                            select = Some(i);
                        }
                    }
                });
            if let Some(r) = response {
                if focused && raise {
                    ctx.move_to_top(r.response.layer_id);
                }
                let pressed = ctx.input(|input| input.pointer.primary_pressed()
                    .then(|| input.pointer.interact_pos()).flatten());
                if !focused && pressed.is_some_and(|pos| r.response.rect.contains(pos)
                    && ctx.layer_id_at(pos) == Some(r.response.layer_id)) {
                    select = Some(i);
                }
            }
        }
        if let Some((tab, action)) = command {
            self.handle_window(tab, action);
            ctx.request_repaint();
        } else if let Some(i) = select {
            if let Some(j) = self.views.iter().position(|v| v.canvas == i) {
                self.switch_view(j);
                ctx.request_repaint();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dragging_inactive_tab_up_selects_it_without_closing() {
        let mut app = PaintApp::new(None, pen::new_feed());
        app.dirty = true;
        app.new_canvas(256, 256);
        let ctx = egui::Context::default();
        let frame = |events| {
            let mut result = (None, None);
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(960., 720.))),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::TopBottomPanel::bottom("tabs").show(ctx, |ui| {
                        result = app.document_tabs(ui).inner;
                    });
                },
            );
            result
        };
        let start = Pos2::new(70., 709.);
        let end = Pos2::new(360., 250.);
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            pressed,
            button: egui::PointerButton::Primary,
            modifiers: Default::default(),
        };
        frame(vec![]);
        frame(vec![egui::Event::PointerMoved(start)]);
        frame(vec![button(start, true)]);
        frame(vec![egui::Event::PointerMoved(end)]);
        let (selected, close) = frame(vec![button(end, false)]);
        assert_eq!((selected, close), (Some(0), None));
        app.activate_document_tab(&ctx, selected.unwrap());
        assert_eq!(app.active_view, 0);
        assert!(app.windows.enabled);
        assert_eq!(app.windows.drop_at, Some(end));
        for _ in 0..3 {
            let _ = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| app.canvas_workspace(ui));
            });
        }
        let rect = ctx.memory(|m| m.area_rect(window_id(app.canvas.id)).unwrap());
        assert!(rect.contains(end), "{rect:?}");
        assert!(app.windows.drop_at.is_none());
    }

    #[test]
    fn toolbar_minimizes_restores_and_confirms_dirty_close() {
        let mut app = PaintApp::new(None, pen::new_feed());
        app.dirty = true;
        let ctx = egui::Context::default();
        app.ctx = Some(ctx.clone());
        let frame = |app: &mut PaintApp, events| {
            let mut right = Pos2::ZERO;
            let _ = ctx.run(egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(960., 720.))),
                events, ..Default::default()
            }, |ctx| {
                egui::TopBottomPanel::top("quick").show(ctx, |ui| {
                    right = ui.max_rect().right_top() + Vec2::new(-10., 10.);
                    app.quick_bar(ui);
                });
                egui::CentralPanel::default().show(ctx, |ui| app.canvas_workspace(ui));
            });
            right
        };
        let close = frame(&mut app, vec![]);
        let click = |app: &mut PaintApp, index: f32| {
            let pos = close - Vec2::new(index * (20. + ctx.style().spacing.item_spacing.x), 0.);
            frame(app, vec![egui::Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                frame(app, vec![egui::Event::PointerButton {
                    pos, pressed, button: egui::PointerButton::Primary, modifiers: Default::default()
                }]);
            }
        };
        click(&mut app, 2.);
        assert!(app.windows.enabled);
        assert!(app.windows.minimized.contains(&app.canvas.id));
        app.activate_document_tab(&ctx, app.active_view);
        assert!(app.windows.minimized.is_empty());
        app.activate_document_tab(&ctx, app.active_view);
        assert!(app.windows.minimized.contains(&app.canvas.id));
        click(&mut app, 1.);
        assert!(app.windows.enabled, "no duplicate toolbar controls");
        app.activate_document_tab(&ctx, app.active_view);
        app.handle_window(app.active_tab, Action::Toggle);
        assert!(!app.windows.enabled);
        click(&mut app, 1.);
        assert!(app.windows.enabled);
        assert!(app.windows.minimized.is_empty());
        click(&mut app, 0.);
        assert_eq!(app.close_ask, None);
        app.handle_window(app.active_tab, Action::Toggle);
        frame(&mut app, vec![]);
        click(&mut app, 0.);
        assert_eq!(app.close_ask, Some(app.active_tab));
    }

    #[test]
    fn window_click_switches_document_then_draws_only_on_active_layer() {
        let mut app = PaintApp::new(None, pen::new_feed());
        app.doc = Document::new(128, 128);
        app.dirty = true;
        let first = app.canvas.id;
        app.new_canvas(256, 256);
        let second = app.canvas.id;
        assert_eq!(app.tabs.len(), 2);
        app.windows.enabled = true;
        app.tool = Tool::Brush;
        app.straight = false;
        let ctx = egui::Context::default();
        app.ctx = Some(ctx.clone());
        let frame = |app: &mut PaintApp, events| {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(960., 720.))),
                events,
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| app.canvas_workspace(ui));
            });
        };
        let click = |app: &mut PaintApp, pos| {
            frame(app, vec![egui::Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                frame(
                    app,
                    vec![egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: Default::default(),
                    }],
                );
            }
            frame(app, vec![]);
        };
        for _ in 0..5 {
            frame(&mut app, vec![]);
        }
        let rect = |id| ctx.memory(|m| m.area_rect(window_id(id)).unwrap());
        let a = rect(first);
        let button = |index: f32| rect(second).right_top()
            + Vec2::new(-19. - index * (16. + ctx.style().spacing.item_spacing.x), 22.);
        app.dirty = true;
        click(&mut app, button(0.));
        assert_eq!(app.close_ask, Some(1));
        app.cancel_close_tab();
        click(&mut app, button(2.));
        assert!(app.windows.minimized.contains(&second));
        assert_eq!(app.canvas.id, first);
        app.activate_document_tab(&ctx, 1);
        for _ in 0..4 { frame(&mut app, vec![]); }
        assert_eq!(app.canvas.id, second);
        assert!(app.windows.minimized.is_empty());
        click(&mut app, button(1.));
        assert!(!app.windows.enabled);
        app.windows.enabled = true;
        for _ in 0..4 { frame(&mut app, vec![]); }
        let b = rect(second);
        let corner = b.max - Vec2::splat(5.);
        assert!(!app.view.contains(corner));
        frame(&mut app, vec![egui::Event::PointerMoved(corner)]);
        frame(
            &mut app,
            vec![egui::Event::PointerButton {
                pos: corner,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: Default::default(),
            }],
        );
        let moved = corner - Vec2::new(90., 60.);
        frame(&mut app, vec![egui::Event::PointerMoved(moved)]);
        frame(
            &mut app,
            vec![egui::Event::PointerButton {
                pos: moved,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: Default::default(),
            }],
        );
        frame(&mut app, vec![]);
        assert!(rect(second).width() < b.width() - 40.);
        assert!(!app.doc.can_undo());
        let hit = a.left_top() + Vec2::new(30., 22.);
        assert!(!b.contains(hit), "{a:?} {b:?}");
        click(&mut app, hit);
        assert_eq!(app.canvas.id, first);
        assert!(!app.doc.can_undo());
        let center = app.view.center();
        click(&mut app, center);
        assert!(app.doc.can_undo());
        assert!(!app.tabs[1].as_ref().unwrap().doc.can_undo());
        app.switch_view(1);
        frame(&mut app, vec![]);
        assert_eq!(app.canvas.id, second);
        app.request_close_tab(0);
        assert_eq!(app.close_ask, Some(0));
        app.cancel_close_tab();
        app.windows.enabled = false;
        frame(&mut app, vec![]);
        assert!(app.windows.previews.is_empty());
        assert_eq!(app.tabs.len(), 2);
    }
}
