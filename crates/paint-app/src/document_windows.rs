//! One movable window per document. Only the focused document owns editing tools.
use super::*;

#[derive(Default)]
pub(super) struct Workspace {
    pub enabled: bool,
    pub(super) focus: Option<u64>,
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

impl PaintApp {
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
        let raise = self.windows.focus != Some(active);
        self.windows.focus = Some(active);
        let deadline = Instant::now() + Duration::from_millis(4);
        let (mut select, mut close) = (None, None);
        for i in 0..self.tabs.len() {
            let (id, name, dirty) = if let Some(t) = &self.tabs[i] {
                (t.canvas.id, t.title(), t.dirty)
            } else {
                (active, self.file_name(), self.active_dirty())
            };
            let wid = window_id(id);
            let focused = id == active;
            if focused && (raise || self.live.is_some() || self.deform_stroke.is_some()) {
                let mut state =
                    egui::collapsing_header::CollapsingState::load_with_default_open(&ctx, wid.with("collapsing"), true);
                state.set_open(true);
                state.store(&ctx);
            }
            let mut open = true;
            let name = if name.chars().count() > 24 {
                format!("{}…", name.chars().take(23).collect::<String>())
            } else {
                name
            };
            let title = format!("{}{}{}", if focused { "● " } else { "" }, name, if dirty { " *" } else { "" });
            let size = (bounds.size() * 0.68).max(Vec2::new(165., 108.));
            let pos = bounds.min + Vec2::splat(8. + (i % 6) as f32 * 24.);
            let response = egui::Window::new(title)
                .id(wid)
                .open(&mut open)
                .constrain_to(bounds)
                .default_pos(pos)
                .default_size(size)
                .min_size(Vec2::new(150., 92.))
                .max_size(bounds.size() - Vec2::new(28., 60.))
                .frame(egui::Frame::window(&ctx.style()).inner_margin(11.))
                .show(&ctx, |ui| {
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
            if !open {
                close = Some(i);
            }
            if let Some(r) = response {
                if focused && raise {
                    ctx.move_to_top(r.response.layer_id);
                }
                if !focused && r.response.clicked() {
                    select = Some(i);
                }
            }
        }
        if let Some(i) = close {
            self.request_close_tab(i);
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
        let hit = a.left_center() + Vec2::new(16., 0.);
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
