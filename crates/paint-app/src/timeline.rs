//! Таймлайн и анимация как в Clip Studio Paint: меню «Анимация», окно «Таймлайн» (дорожки папок
//! анимации, кадры, проигрывание, Onion skin), вывод в GIF, APNG, PNG-кадры и видео (ffmpeg).

use crate::FittedWindow as _;
use crate::i18n::{tr, trf};
use crate::{fit_win_w, files, menu_icons, sai_ui, MenuScrollExt, PaintApp};
use eframe::egui::{self, Color32, Pos2, Rect, Vec2};
use paint_core::anim::AnimTrack;
use paint_core::layer::Layer;
use std::path::PathBuf;
use std::time::Instant;

/// Состояние проигрывания и окна.
#[derive(Default)]
pub struct TimelineUi {
    pub show: bool,
    pub floating: bool,
    span: Option<(u64, u64, u32, u32)>,
    /// Идёт проигрывание: с какого мгновения и с какого кадра.
    pub playing: Option<(Instant, u32)>,
    pub onion_settings: bool,
    pub ffmpeg: Option<bool>,
    copied_cel: Option<CopiedCel>,
    /// Скопированный ключ марионетки: положение каждой булавки.
    pub copied_pose: Option<Vec<paint_core::puppet::PinPose>>,
}

struct CopiedCel {
    canvas: u64,
    folder: u64,
    layer: Box<Layer>,
}

/// Что сделать с дорожкой по итогам кадра окна.
enum TrackCmd {
    /// Метка cel: кадр, cel (`Some("")` — пустой кадр) или убрать (`None`).
    Key(Vec<usize>, u32, Option<String>),

    /// Перенести метку папки анимации из кадра в кадр (`true` — копировать).
    MoveKey(Vec<usize>, u32, u32, bool),
    /// Копия cel как новый слой в кадр.
    PasteCel(Vec<usize>, u32),
    /// Марионетка: поставить ключ всех булавок в кадр.
    PoseKey(Vec<usize>, u32),
    PoseRemove(Vec<usize>, u32),
    PoseMove(Vec<usize>, u32, u32, bool),
    PosePaste(Vec<usize>, u32),
}

/// Пути слоёв-марионеток (сверху вниз).
fn puppet_layers(layers: &[Layer], prefix: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
    for (i, l) in layers.iter().enumerate().rev() {
        prefix.push(i);
        if l.puppet.is_some() {
            out.push(prefix.clone());
        } else if let Some(c) = &l.children {
            puppet_layers(c, prefix, out);
        }
        prefix.pop();
    }
}

/// Пути папок анимации (сверху вниз, как в списке слоёв).
fn anim_folders(layers: &[Layer], prefix: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
    for (i, l) in layers.iter().enumerate().rev() {
        prefix.push(i);
        if l.anim.is_some() {
            out.push(prefix.clone());
        } else if let Some(c) = &l.children {
            anim_folders(c, prefix, out);
        }
        prefix.pop();
    }
}

#[test]
fn playback_reaches_the_last_frame_after_render_backlog() {
    let mut app = PaintApp::new(None, crate::pen::new_feed());
    let ctx = egui::Context::default();
    app.doc.timeline.start = 0;
    app.doc.timeline.end = 5;
    app.doc.timeline.frame = 2;
    app.doc.timeline.looped = false;
    app.timeline.playing = Some((Instant::now() - std::time::Duration::from_secs(10), 2));
    app.view_tiles = None;
    app.queue.push_back((0, 0));
    app.timeline_tick(&ctx);
    assert_eq!(app.doc.timeline.frame, 2);
    app.queue.clear();
    app.timeline_tick(&ctx);
    assert_eq!(app.doc.timeline.frame, 5);
    assert!(app.timeline.playing.is_none());
}

fn visible_frames(clip: Rect, origin: f32, cell: f32, frames: u32) -> std::ops::Range<u32> {
    let start = ((clip.left() - origin) / cell).floor() as u32;
    let end = ((clip.right() - origin) / cell).ceil() as u32;
    start.min(frames)..end.min(frames)
}

#[test]
fn scrolled_timeline_includes_partial_and_last_cells() {
    let clip = Rect::from_min_size(Pos2::ZERO, Vec2::new(220., 80.));
    let range = |origin| visible_frames(clip, origin, 22., 100_000);
    assert_eq!(range(110.), 0..5);
    assert_eq!(range(-11.), 0..11);
    assert_eq!(range(-1_100_000.), 50_000..50_010);
    assert_eq!(range(-2_199_989.), 99_999..100_000);
    assert_eq!(range(-2_200_000.), 100_000..100_000);
}

const EXPORTS: [(&str, &str); 5] = [("GIF…", "gif"), ("APNG…", "png"), ("PNG-кадры…", "png"), ("Видео MP4 (ffmpeg)…", "mp4"), ("Спрайт-лист…", "png")];

impl PaintApp {
    /// Папка анимации, в которой выбранный слой (или она сама).
    fn current_anim_folder(&self) -> Option<Vec<usize>> {
        let p = &self.selected;
        if self.doc.layer(p).is_some_and(|l| l.anim.is_some()) {
            return Some(p.clone());
        }
        let parent = &p[..p.len().checked_sub(1)?];
        self.doc.layer(parent).filter(|l| l.anim.is_some()).map(|_| parent.to_vec())
    }

    fn focus_timeline_layer(&mut self, path: Vec<usize>) {
        if self.selected != path {
            self.selected = path;
            self.mask_edit = false;
            self.picked_layers.clear();
        }
    }

    /// Перейти к кадру: показать его, выбрать его cel в папке выбранного слоя.
    pub(crate) fn set_frame(&mut self, f: u32) {
        let t = &mut self.doc.timeline;
        t.frame = f.min(t.frames.saturating_sub(1));
        let f = t.frame;
        if let Some(folder) = self.current_anim_folder() {
            if let Some(l) = self.doc.layer(&folder) {
                let cel = l.anim.as_ref().and_then(|a| a.cel_at(f)).map(str::to_string);
                if let Some(i) = cel.and_then(|c| l.children.as_ref()?.iter().position(|x| x.name == c)) {
                    let mut p = folder.clone();
                    p.push(i);
                    self.focus_timeline_layer(p);
                }
            }
        }
        self.frame_changed();
    }

    /// Кадр сменился: пересчитать только рисунок папок анимации и марионетки, не весь холст.
    pub(super) fn frame_changed(&mut self) {
        match paint_core::document::anim_tiles(&self.doc.layers) {
            Some(keys) => self.invalidate(keys),
            None => self.refresh_all(),
        }
        self.refresh_puppets();
    }

    /// Новая папка анимации с первым cel «1» в кадре 0; таймлайн включается.
    pub(crate) fn new_anim_folder(&mut self) {
        let mut path = self.new_layer_path();
        let mut folder = Layer::folder(tr("Анимация"), vec![Layer::new("1")]);
        let mut track = AnimTrack::default();
        track.keys.insert(self.doc.timeline.frame, "1".into());
        folder.anim = Some(Box::new(track));
        let keys = self.doc.insert_layer(&path, folder);
        path.push(0);
        self.selected = path;
        self.doc.timeline.enabled = true;
        self.after_structure(keys);
        self.refresh_all();
        self.timeline.show = true;
    }

    /// Занятый ключ сохраняется. Явно выбранный пустой кадр можно заполнить.
    pub(crate) fn new_cel(&mut self) {
        self.add_exposure(0, false);
    }

    pub(super) fn follow_animation_layer(&mut self) {
        let Some((_, parent)) = self.selected.split_last() else { return };
        let Some(layer) = self.doc.layer(&self.selected) else { return };
        let Some(track) = self.doc.layer(parent).and_then(|l| l.anim.as_deref()) else { return };
        if track.cel_at(self.doc.timeline.frame) == Some(layer.name.as_str()) { return; }
        if let Some((&f, _)) = track.keys.iter().find(|(_, name)| !name.is_empty() && **name == layer.name) {
            self.timeline.playing = None;
            self.set_frame(f);
        }
    }

    fn extend_exposure(&mut self) {
        let Some((canvas, uid, a, b)) = self.timeline.span.take() else { return };
        let Some(path) = self.current_anim_folder() else { return };
        let Some(l) = self.doc.layer(&path) else { return };
        if canvas != self.canvas.id || uid != l.uid || b >= self.doc.timeline.frames { return; }
        let Some(mut track) = l.anim.as_deref().cloned() else { return };
        let Some((&start, _)) = track.keys.range(..=a).rev().find(|(_, name)| !name.is_empty()) else { return };
        if track.keys.range(start+1..=b).any(|(_, v)| !v.is_empty()) { return; }
        let after = track.cel_at(b+1).unwrap_or_default().to_owned();
        track.keys.retain(|f, _| *f <= start || *f > b);
        if b+1 < self.doc.timeline.frames { track.keys.entry(b+1).or_insert(after); }
        self.apply_track_edit(&path, track, a);
    }

    fn cel_buttons(&mut self, ui: &mut egui::Ui) {
        if ui.button("+").on_hover_text(tr("Новая папка анимации")).clicked() {
            self.new_anim_folder();
        }
        if ui.button(tr("Новый кадр (cel)")).clicked() { self.add_exposure(3, false); }
        if ui.button("∞").on_hover_text(tr("Новый кадр (cel)")).clicked() { self.new_cel(); }
        if ui.button(tr("Ключевой кадр")).clicked() { self.add_exposure(1, false); }
        if ui.button(tr("Промежуточный кадр")).clicked() { self.add_exposure(1, true); }
        if ui.add_enabled(self.timeline.span.is_some(), egui::Button::new(tr("Вставить кадры"))).clicked() {
            self.extend_exposure();
        }
    }

    fn add_exposure(&mut self, duration: u32, between: bool) {
        let Some(folder) = self.current_anim_folder() else {
            self.status = tr("Сначала создайте папку анимации («Анимация → Новая папка анимации»)").to_string();
            return;
        };
        let Some(l) = self.doc.layer(&folder) else { return };
        let Some(mut track) = l.anim.as_deref().cloned() else { return };
        let current = self.doc.timeline.frame;
        let start = if duration != 0 && track.keys.get(&current).is_some_and(|v| !v.is_empty()) {
            track.keys.range(current+1..).next().filter(|(_, v)| v.is_empty())
                .map_or(current+1, |(&f, _)| f)
        } else { current };
        let target = (start..self.doc.timeline.frames).find(|f| {
            track.keys.get(f).is_none_or(|name| (*f == current || duration != 0) && name.is_empty())
                && (duration == 0 || (*f + duration <= self.doc.timeline.frames
                    && !track.keys.range(*f+1..*f+duration).any(|(_, name)| !name.is_empty())))
        });
        let Some(f) = target else {
            self.status = tr("Нет свободного кадра. Увеличьте число кадров на таймлайне.").to_string();
            return;
        };
        let names: Vec<String> = l.children.as_deref().unwrap_or(&[]).iter().map(|c| c.name.clone()).collect();
        let mut n = names.len() + 1;
        let prefix = if between { "◇" } else { "" };
        while names.contains(&format!("{prefix}{n}")) {
            n += 1;
        }
        let name = format!("{prefix}{n}");
        let count = names.len();
        self.doc.begin_history_group();
        let mark = self.doc.history_mark();
        let mut at = folder.clone();
        at.push(count);
        let mut keys = self.doc.insert_layer(&at, Layer::new(&name));
        if duration > 0 {
            track.keys.retain(|k, _| *k <= f || *k >= f + duration);
            if f + duration < self.doc.timeline.frames {
                track.keys.entry(f + duration).or_default();
            }
        }
        track.keys.insert(f, name);
        keys.extend(self.doc.set_cel_track(&folder, track, f));
        // новый слой и метка — одна отмена
        self.doc.squash_since(mark);
        self.doc.end_history_group();
        self.timeline.playing = None;
        self.focus_timeline_layer(at);
        self.after_structure(keys);
        self.frame_changed();
    }

    /// Поставить метку в кадр `f` дорожки `folder`: cel (`Some("")` — пустой кадр) или убрать (`None`).
    fn set_key(&mut self, folder: &[usize], f: u32, cel: Option<String>) {
        let Some(mut track) = self.doc.layer(folder).and_then(|l| l.anim.as_deref().cloned()) else { return };
        match cel {
            Some(c) => {
                track.keys.insert(f, c);
            }
            None => {
                track.keys.remove(&f);
            }
        }
        self.apply_track_edit(folder, track, f);
    }

    /// Перенести метку дорожки `folder` из кадра `a` в `b` (`copy` — оставить и там).
    fn move_key(&mut self, folder: &[usize], a: u32, b: u32, copy: bool) {
        let Some(mut track) = self.doc.layer(folder).and_then(|l| l.anim.as_deref().cloned()) else { return };
        let Some(c) = (if copy { track.keys.get(&a).cloned() } else { track.keys.remove(&a) }) else { return };
        track.keys.insert(b, c);
        self.apply_track_edit(folder, track, b);
    }

    fn apply_track_edit(&mut self, folder: &[usize], track: paint_core::anim::AnimTrack, frame: u32) {
        // Selecting an existing key should move the playhead without clearing redo.
        if self.doc.layer(folder).and_then(|l| l.anim.as_deref()) != Some(&track) {
            let keys = self.doc.set_anim(folder, Some(track));
            self.invalidate(keys);
            self.dirty = true;
        }
        self.set_frame(frame);
    }

    fn copy_cel(&mut self, folder: &[usize], name: &str) {
        let Some(parent) = self.doc.layer(folder) else { return };
        let Some(source) = parent.children.iter().flatten().find(|c| c.name == name) else { return };
        self.timeline.copied_cel = Some(CopiedCel {
            canvas: self.canvas.id,
            folder: parent.uid,
            layer: Box::new(source.clone()),
        });
    }

    fn copied_cel_for(&self, folder: &Layer) -> Option<&Layer> {
        self.timeline.copied_cel.as_ref()
            .filter(|c| c.canvas == self.canvas.id && c.folder == folder.uid)
            .map(|c| c.layer.as_ref())
    }

    /// Paste the snapshot, not the current contents of a similarly named layer.
    fn paste_cel(&mut self, folder: &[usize], f: u32) {
        let Some(parent) = self.doc.layer(folder) else { return };
        let Some(source) = self.copied_cel_for(parent) else { return };
        let Some(children) = parent.children.as_ref() else { return };
        let Some(mut track) = parent.anim.as_deref().cloned() else { return };
        let mut copy = folder.to_vec();
        copy.push(children.iter().position(|c| c.uid == source.uid).map_or(children.len(), |i| i + 1));
        let mut layer = source.clone();
        layer.fresh_uid();
        let names: std::collections::HashSet<_> = children.iter().map(|c| c.name.as_str()).collect();
        let mut suffix = 2;
        while names.contains(layer.name.as_str()) {
            layer.name = format!("{}-{suffix}", source.name);
            suffix += 1;
        }
        let new_name = layer.name.clone();
        self.doc.begin_history_group();
        let mark = self.doc.history_mark();
        let mut keys = self.doc.insert_layer(&copy, layer);
        track.keys.insert(f, new_name);
        keys.extend(self.doc.set_anim(folder, Some(track)));
        // копия слоя и метка — одна отмена
        self.doc.squash_since(mark);
        self.doc.end_history_group();
        self.selected = copy;
        self.after_structure(keys);
        self.dirty = true;
        self.set_frame(f);
    }

    /// Изменить ключи булавок марионетки `path` (одна отмена) и показать кадр заново.
    fn edit_pose(&mut self, path: &[usize], edit: impl FnOnce(&mut Vec<paint_core::puppet::Pin>)) {
        let Some(before) = self.doc.layer(path).and_then(|l| l.puppet.as_deref()).cloned() else { return };
        if let Some(pp) = self.doc.layer_mut(path).and_then(|l| l.puppet.as_deref_mut()) {
            edit(&mut pp.pins);
        }
        self.doc.puppet_edited(path, before);
        self.dirty = true;
        self.refresh_puppets();
    }

    /// Проигрывание: следующий кадр по времени.
    pub(crate) fn timeline_tick(&mut self, ctx: &egui::Context) {
        let Some((t0, f0)) = self.timeline.playing else { return };
        let t = &self.doc.timeline;
        let (start, end, fps, looped) = (t.start, t.end.max(t.start), t.fps.max(1), t.looped);
        let len = u64::from(end - start) + 1;
        let passed = (t0.elapsed().as_secs_f64() * fps as f64) as u64;
        let offset = u64::from(f0.saturating_sub(start)).saturating_add(passed);
        let finished = !looped && offset >= len;
        let f = start + (if looped { offset % len } else { offset.min(len - 1) }) as u32;
        // прошлый кадр ещё не показан целиком — подождать, а потом перескочить по времени:
        // каждый показанный кадр целый, без «волн» (на медленной машине кадры пропускаются)
        if f != self.doc.timeline.frame && self.visible_pending() {
            ctx.request_repaint();
            return;
        }
        if finished {
            self.timeline.playing = None;
        }
        if f != self.doc.timeline.frame {
            let previous = self.doc.timeline.frame;
            self.doc.timeline.frame = f;
            match paint_core::document::playback_tiles(&self.doc.layers, &self.doc.timeline, previous) {
                Some(keys) => self.invalidate(keys),
                None => self.refresh_all(),
            }
            self.refresh_puppets();
        }
        if self.timeline.playing.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(0.5 / fps as f64));
        }
    }

    /// Меню «Анимация».
    pub(crate) fn anim_menu(&mut self, ui: &mut egui::Ui) {
        ui.menu_button_scrolled(tr("Анимация"), |ui| {
            if ui.add(menu_icons::button("Новая папка анимации")).clicked() {
                self.new_anim_folder();
                ui.close_menu();
            }
            if ui.add(menu_icons::button("Новый кадр (cel)")).clicked() {
                self.add_exposure(3, false);
                ui.close_menu();
            }
            ui.separator();
            let mut on = self.doc.timeline.enabled;
            if ui.checkbox(&mut on, tr("Включить таймлайн")).changed() {
                self.doc.timeline.enabled = on;
                self.refresh_all();
                self.dirty = true;
            }
            if ui.checkbox(&mut self.timeline.show, tr("Окно «Таймлайн»")).changed() {
                ui.close_menu();
            }
            let mut onion = self.doc.timeline.onion_on;
            if ui.checkbox(&mut onion, "Onion skin").changed() {
                self.doc.timeline.onion_on = onion;
                self.refresh_all();
            }
            if ui.button(tr("Настройки Onion skin…")).clicked() {
                self.timeline.onion_settings = true;
                ui.close_menu();
            }
            ui.separator();
            ui.menu_button_scrolled(menu_icons::label("Вывод анимации"), |ui| {
                let ffmpeg = *self.timeline.ffmpeg.get_or_insert_with(paint_formats::anim_export::has_ffmpeg);
                for (k, (label, _)) in EXPORTS.iter().enumerate() {
                    let enabled = k != 3 || ffmpeg;
                    let r = ui.add_enabled(enabled, egui::Button::new(tr(label)));
                    let r = if enabled { r } else { r.on_disabled_hover_text(tr("Нужен ffmpeg: установите его и перезапустите программу")) };
                    if r.clicked() {
                        let path = self.anim_export_default(k as u8);
                        if !self.native_dialog(files::Ask::AnimExport(k as u8), &path) {
                            self.export_fallback(files::Ask::AnimExport(k as u8), path);
                        }
                        ui.close_menu();
                    }
                }
            });
        });
    }

    pub(crate) fn anim_export_default(&self, kind: u8) -> PathBuf {
        let ext = EXPORTS[kind.min(4) as usize].1;
        let base = self.file.clone().unwrap_or_else(|| std::env::current_dir().unwrap_or_default().join("animation"));
        if cfg!(target_os = "android") && matches!(kind, 2 | 4) {
            return base.with_extension(if kind == 2 { "frames.zip" } else { "sheet.zip" });
        }
        let suffix = if kind == 1 { "apng.png".to_string() } else { ext.to_string() };
        base.with_extension(suffix)
    }

    pub(crate) fn run_anim_export(&mut self, kind: u8, path: PathBuf) {
        use paint_formats::anim_export as ex;
        if self.too_big_for_whole() {
            return;
        }
        let t = self.doc.timeline.clone();
        let (w, h) = (self.doc.width, self.doc.height);
        let range = t.start..=t.end.max(t.start);
        let n = range.clone().count();
        let keep = self.doc.timeline.frame;
        // Спрайт-лист: размер атласа проверяем до рендера кадров (защита памяти).
        if kind == 4 {
            let cols = ((n as f64).sqrt().ceil() as usize).max(1);
            let rows = n.div_ceil(cols);
            let (aw, ah) = (cols * w as usize, rows * h as usize);
            if (aw as u64) * (ah as u64) > (1u64 << 29) {
                self.status = trf("Спрайт-лист {0}×{1} слишком велик: нужно больше 2 ГБ памяти разом", &[&aw, &ah]);
                return;
            }
        }
        if !self.finish_pending_scene() { return; }
        self.finish_drawing_for_write();
        let doc = &mut self.doc;
        // у марионеток пиксели — кадр таймлайна: пересчитать для каждого кадра
        let frames = range.map(|f| {
            doc.timeline.frame = f;
            doc.update_puppets();
            doc.flatten_frame(f)
        });
        let res = match kind {
            0 => ex::gif(&path, w, h, t.fps, t.looped, frames).map(|_| files::display_path(&path)),
            1 => ex::apng_stream(&path, w, h, t.fps, t.looped, n, frames).map(|_| files::display_path(&path)),
            2 | 4 if cfg!(target_os = "android") => ex::animation_zip(&path, kind == 4, w, h, t.fps, t.start, frames).map(|_| files::display_path(&path)),
            2 => ex::png_sequence(&path, w, h, frames).map(|v| v.first().map_or(String::new(), |p| p.display().to_string())),
            3 => ex::video(&path, w, h, t.fps, frames).map(|_| files::display_path(&path)),
            _ => {
                let json = path.with_extension("json");
                ex::sprite_sheet(&path, &json, w, h, 0, 0, t.fps, t.start, frames).map(|(aw, ah, _)| format!("{aw}×{ah} px: {} + {}", path.display(), json.display()))
            },
        };
        self.doc.timeline.frame = keep;
        let keys = self.doc.update_puppets();
        self.invalidate(keys);
        // Only a successfully encoded single output can be copied to its URI.
        if res.is_ok() && (kind != 2 || cfg!(target_os = "android")) {
            if let Err(e) = files::saf_flush(&path) {
                self.status = trf("Не удалось сохранить {0}: {1}", &[&files::display_path(&path), &e]);
                return;
            }
        }
        self.status = match res {
            Ok(p) if kind == 4 => trf("Спрайт-лист выведен: {0}", &[&p]),
            Ok(p) => trf("Анимация выведена ({0} кадров): {1}", &[&n, &p]),
            Err(e) if kind == 4 => trf("Не удалось вывести спрайт-лист: {0}", &[&e]),
            Err(e) => trf("Не удалось вывести анимацию: {0}", &[&e]),
        };
    }

    /// Окно «Таймлайн» и настройки Onion skin.
    fn timeline_at_bottom(&self, ctx: &egui::Context) -> bool {
        !self.timeline.floating && !self.win.dock && !self.win.panels_hidden
            && crate::layout_class(ctx) != crate::LayoutClass::Phone
    }

    pub(crate) fn timeline_bottom(&mut self, ctx: &egui::Context) {
        if !self.timeline.show || !self.timeline_at_bottom(ctx) { return; }
        let max = (ctx.available_rect().height() * 0.5).max(80.);
        egui::TopBottomPanel::bottom("timeline_bottom")
            .resizable(true).height_range(80. ..=max).default_height(190_f32.min(max))
            .show(ctx, |ui| {
                ui.set_min_height(ui.available_height());
                ui.horizontal_wrapped(|ui| {
                    ui.label(tr("Таймлайн")).on_hover_text(tr("Правый щелчок по клетке — меню кадра; метку можно перетащить, с Alt — копия"));
                    self.cel_buttons(ui);
                    if ui.button(tr("Отделить панель")).clicked() { self.timeline.floating = true; }
                    if ui.button("×").on_hover_text(tr("Закрыть")).clicked() { self.timeline.show = false; }
                });
                if !self.timeline.show || self.timeline.floating { return; }
                egui::ScrollArea::vertical().id_salt("timeline_tracks").auto_shrink([false, false]).show(ui, |ui| self.timeline_body(ui));
            });
    }

    pub(crate) fn timeline_window(&mut self, ctx: &egui::Context) {
        self.timeline_tick(ctx);
        if self.timeline.onion_settings {
            let mut open = true;
            let mut changed = false;
            egui::Window::new(tr("Настройки Onion skin")).open(&mut open).resizable(false).show_fitted(ctx, |ui| {
                let o = &mut self.doc.timeline.onion;
                changed |= ui.add(egui::Slider::new(&mut o.before, 0..=10).text(tr("кадров до"))).changed();
                changed |= ui.add(egui::Slider::new(&mut o.after, 0..=10).text(tr("кадров после"))).changed();
                changed |= ui.add(egui::Slider::new(&mut o.opacity, 0.0..=1.0).text(tr("непрозрачность"))).changed();
                changed |= ui.add(egui::Slider::new(&mut o.step, 0.0..=0.5).text(tr("ослабление на кадр"))).changed();
                changed |= ui.checkbox(&mut o.tint, tr("Окрашивать")).changed();
                ui.horizontal(|ui| {
                    ui.label(tr("до"));
                    changed |= ui.color_edit_button_srgb(&mut o.color_before).changed();
                    ui.label(tr("после"));
                    changed |= ui.color_edit_button_srgb(&mut o.color_after).changed();
                });
            });
            if !open {
                self.timeline.onion_settings = false;
            }
            if changed {
                self.refresh_all();
                self.dirty = true;
            }
        }
        if !self.timeline.show || self.timeline_at_bottom(ctx) {
            return;
        }
        // во вкладке стыкуемых панелей — там и рисуется
        if self.win.dock && !self.win.panels_hidden && self.dock.find_tab(&crate::dock::Tab::Timeline).is_some() {
            return;
        }
        let mut open = true;
        egui::Window::new(tr("Таймлайн")).id(egui::Id::new("timeline")).open(&mut open).default_width(fit_win_w(ctx, 640.0)).pivot(egui::Align2::CENTER_CENTER).default_pos(crate::safe_ui_rect(ctx).center()).resizable(true).show_fitted(ctx, |ui| {
            if !self.win.dock && !self.win.panels_hidden && crate::layout_class(ctx) != crate::LayoutClass::Phone
                && ui.button(tr("Закрепить внизу")).clicked() {
                self.timeline.floating = false;
            }
            self.timeline_panel(ui);
        });
        if !open {
            self.timeline.show = false;
        }
    }

    /// Содержимое таймлайна: в своём окне или во вкладке.
    pub(crate) fn timeline_panel(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| self.cel_buttons(ui));
        self.timeline_body(ui);
    }

    fn timeline_body(&mut self, ui: &mut egui::Ui) {
        let mut folders = Vec::new();
        anim_folders(&self.doc.layers, &mut Vec::new(), &mut folders);
        let mut go: Option<u32> = None;
        let mut puppets = Vec::new();
        puppet_layers(&self.doc.layers, &mut Vec::new(), &mut puppets);
        let mut cmd: Option<TrackCmd> = None;
        let mut copy_cel = None;
        let mut copy_pose = None;
        let mut select: Option<Vec<usize>> = None;
        let mut settings_changed = false;
        let mut play_toggle = false;
        let mut body = |ui: &mut egui::Ui| {
            let t = &mut self.doc.timeline;
            let playing = self.timeline.playing.is_some();
            ui.horizontal(|ui| {
                if ui.button("⏮").on_hover_text(tr("В начало")).clicked() {
                    go = Some(t.start);
                }
                if ui.button("◀").on_hover_text(tr("Предыдущий кадр")).clicked() {
                    go = Some(t.frame.saturating_sub(1));
                }
                if ui.button(if playing { "⏸" } else { "▶" }).on_hover_text(tr("Проиграть / стоп")).clicked() {
                    play_toggle = true;
                }
                if ui.button("▶|").on_hover_text(tr("Следующий кадр")).clicked() {
                    go = Some((t.frame + 1).min(t.frames - 1));
                }
                if ui.button("⏭").on_hover_text(tr("В конец")).clicked() {
                    go = Some(t.end);
                }
                settings_changed |= ui.checkbox(&mut t.looped, tr("По кругу")).changed();
                settings_changed |= ui.checkbox(&mut t.onion_on, "Onion skin").changed();
                settings_changed |= ui.checkbox(&mut t.enabled, tr("Таймлайн")).changed();
            });
            ui.horizontal(|ui| {
                ui.label(trf("Кадр {0} из {1}", &[&(t.frame + 1), &t.frames]));
                settings_changed |= ui.add(egui::DragValue::new(&mut t.fps).range(1..=120).suffix(" fps")).changed();
                ui.label(tr("кадров:"));
                settings_changed |= ui.add(egui::DragValue::new(&mut t.frames).range(1..=100_000)).changed();
                ui.label(tr("проигрывать:"));
                let (mut s, mut e) = (t.start + 1, t.end + 1);
                settings_changed |= ui.add(egui::DragValue::new(&mut s).range(1..=t.frames)).changed();
                ui.label("–");
                settings_changed |= ui.add(egui::DragValue::new(&mut e).range(1..=t.frames)).changed();
                t.start = s.saturating_sub(1);
                t.end = e.saturating_sub(1);
                t.clamp();
            });
            ui.separator();
            if folders.is_empty() && puppets.is_empty() {
                ui.label(tr("Нет папок анимации: «Анимация → Новая папка анимации»"));
                return;
            }
            let cell = 22.0f32;
            let name_w = 110.0f32;
            let frames = t.frames;
            let cur = t.frame;
            let (r0, r1) = (t.start, t.end);
            let alt = ui.input(|i| i.modifiers.alt);
            egui::ScrollArea::horizontal().show(ui, |ui| {
                // Keep full scroll geometry but paint only intersecting cells.
                let clip = ui.clip_rect();
                let visible = |rect: Rect| visible_frames(clip, rect.left() + name_w, cell, frames);
                // шкала с номерами
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(name_w + cell * frames as f32, 18.0), egui::Sense::click_and_drag());
                let p = ui.painter();
                for f in visible(rect) {
                    let x = rect.left() + name_w + cell * f as f32;
                    let r = Rect::from_min_size(Pos2::new(x, rect.top()), Vec2::new(cell, 18.0));
                    if f == cur {
                        p.rect_filled(r, 0.0, Color32::from_rgb(120, 150, 230));
                    } else if f < r0 || f > r1 {
                        p.rect_filled(r, 0.0, sai_ui::gray(200));
                    }
                    if (f + 1) % 5 == 0 || f == 0 {
                        p.text(r.center(), egui::Align2::CENTER_CENTER, (f + 1).to_string(), egui::FontId::proportional(10.0), sai_ui::gray(40));
                    }
                }
                if let Some(pos) = resp.interact_pointer_pos().filter(|_| resp.clicked() || resp.dragged()) {
                    let f = ((pos.x - rect.left() - name_w) / cell).floor();
                    if f >= 0.0 {
                        go = Some((f as u32).min(frames - 1));
                    }
                }
                let frame_at = |x: f32, rect: Rect| -> Option<u32> {
                    let f = ((x - rect.left() - name_w) / cell).floor();
                    (f >= 0.0).then(|| (f as u32).min(frames - 1))
                };
                // строка дорожки: имя слева, клетки кадров; щелчок, перетаскивание метки, меню
                let row = |ui: &mut egui::Ui, path: &Vec<usize>, name: &str, has_key: &dyn Fn(u32) -> bool| {
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(name_w + cell * frames as f32, cell), egui::Sense::click_and_drag());
                    let sel = self.selected.starts_with(path);
                    let p = ui.painter();
                    p.rect_filled(Rect::from_min_size(rect.min, Vec2::new(name_w - 2.0, cell)), 0.0, if sel { sai_ui::select_bg() } else { sai_ui::gray(230) });
                    p.text(rect.min + Vec2::new(4.0, cell / 2.0), egui::Align2::LEFT_CENTER, name, egui::FontId::proportional(12.0), sai_ui::ink());
                    // перетаскивание метки: откуда (кадр с меткой) — запоминается при начале
                    let drag_id = resp.id.with("drag_from");
                    if resp.drag_started() {
                        // The first drag event may already be over a different key.
                        let from = ui.input(|i| i.pointer.press_origin())
                            .and_then(|q| frame_at(q.x, rect)).filter(|f| has_key(*f));
                        ui.ctx().data_mut(|d| d.insert_temp(drag_id, from));
                    }
                    let from = ui.ctx().data(|d| d.get_temp::<Option<u32>>(drag_id)).flatten();
                    // Hover motion after release can arrive in the same frame.
                    let release = if resp.drag_stopped() {
                        ui.input(|i| i.events.iter().rev().find_map(|event| match event {
                            egui::Event::PointerButton { pos, pressed: false, button: egui::PointerButton::Primary, .. } => Some(*pos),
                            _ => None,
                        }))
                    } else { None };
                    let hover = release.or_else(|| resp.interact_pointer_pos()).and_then(|q| frame_at(q.x, rect));
                    let mut drop = None;
                    if let (Some(a), true) = (from, resp.dragged() || resp.drag_stopped()) {
                        if let Some(b) = hover {
                            let x = rect.left() + name_w + cell * b as f32;
                            ui.painter().rect_stroke(Rect::from_min_size(Pos2::new(x, rect.top()), Vec2::new(cell, cell)).shrink(1.0), 2.0, egui::Stroke::new(2.0_f32, Color32::from_rgb(230, 120, 40)));
                            if resp.drag_stopped() && a != b {
                                drop = Some((a, b));
                            }
                        }
                        if resp.drag_stopped() {
                            ui.ctx().data_mut(|d| d.remove::<Option<u32>>(drag_id));
                        }
                    }
                    let clicked = resp.clicked().then(|| resp.interact_pointer_pos().and_then(|q| frame_at(q.x, rect)));
                    let menu_id = resp.id.with("menu_frame");
                    if resp.secondary_clicked() {
                        let f = resp.interact_pointer_pos().and_then(|q| frame_at(q.x, rect));
                        ui.ctx().data_mut(|d| d.insert_temp(menu_id, f));
                    }
                    let menu = ui.ctx().data(|d| d.get_temp::<Option<u32>>(menu_id)).flatten();
                    (rect, resp, clicked, drop, menu)
                };
                for path in &folders {
                    let Some(layer) = self.doc.layer(path) else { continue };
                    let Some(track) = layer.anim.as_deref() else { continue };
                    let cels: Vec<String> = layer.children.as_deref().unwrap_or(&[]).iter().map(|c| c.name.clone()).collect();
                    let (rect, resp, clicked, drop, menu) = row(ui, path, &layer.name, &|f| track.keys.contains_key(&f));
                    let p = ui.painter();
                    for f in visible(rect) {
                        let x = rect.left() + name_w + cell * f as f32;
                        let r = Rect::from_min_size(Pos2::new(x, rect.top()), Vec2::new(cell, cell)).shrink(1.0);
                        let key = track.keys.get(&f);
                        let shown = track.cel_at(f);
                        let fill = match (key, shown) {
                            (Some(n), Some(_)) if n.starts_with('◇') => Color32::from_rgb(152, 225, 176),
                            (Some(_), Some(_)) => Color32::from_rgb(250, 220, 150),
                            (None, Some(_)) => Color32::from_rgb(252, 238, 205),
                            _ => sai_ui::gray(245),
                        };
                        p.rect_filled(r, 2.0, fill);
                        let selected = self.selected.starts_with(path);
                        if selected {
                            p.rect_stroke(r, 1., egui::Stroke::new(1_f32, Color32::from_rgb(108, 190, 250)));
                        }
                        if self.timeline.span.is_some_and(|(id, uid, a, b)| id == self.canvas.id && uid == layer.uid && (a..=b).contains(&f)) {
                            p.rect_filled(r, 1., Color32::from_rgba_unmultiplied(50, 130, 230, 75));
                        }
                        if f == cur && selected {
                            p.rect_stroke(r, 2.0, egui::Stroke::new(2_f32, Color32::from_rgb(60, 90, 200)));
                        }
                        match key {
                            Some(c) if !c.is_empty() => {
                                p.text(r.center(), egui::Align2::CENTER_CENTER, c, egui::FontId::proportional(10.0), Color32::from_gray(20));
                            }
                            Some(_) => {
                                p.text(r.center(), egui::Align2::CENTER_CENTER, "×", egui::FontId::proportional(11.0), Color32::from_gray(120));
                            }
                            None if shown.is_some() => {
                                p.hline(r.x_range().shrink(3.), r.center().y, egui::Stroke::new(1_f32, Color32::from_gray(110)));
                            }
                            None => {}
                        }
                    }
                    match clicked {
                        Some(Some(f)) => {
                            self.timeline.span = ui.input(|i| i.modifiers.shift)
                                .then_some((self.canvas.id, layer.uid, cur.min(f), cur.max(f)));
                            select = Some(path.clone());
                            go = Some(f);
                        },
                        Some(None) => select = Some(path.clone()),
                        None => {}
                    }
                    if let Some((a, b)) = drop {
                        cmd = Some(TrackCmd::MoveKey(path.clone(), a, b, alt));
                    }
                    if let Some(f) = menu {
                        let shown = track.cel_at(f).map(str::to_string);
                        resp.context_menu(|ui| {
                            ui.label(trf("Кадр {0}", &[&(f + 1)]));
                            for c in &cels {
                                if ui.button(trf("Показать «{0}»", &[c])).clicked() {
                                    cmd = Some(TrackCmd::Key(path.clone(), f, Some(c.clone())));
                                    ui.close_menu();
                                }
                            }
                            ui.separator();
                            if ui.button(tr("Пустой кадр")).clicked() {
                                cmd = Some(TrackCmd::Key(path.clone(), f, Some(String::new())));
                                ui.close_menu();
                            }
                            if ui.add_enabled(track.keys.contains_key(&f), egui::Button::new(tr("Убрать метку"))).clicked() {
                                cmd = Some(TrackCmd::Key(path.clone(), f, None));
                                ui.close_menu();
                            }
                            ui.separator();
                            if ui.add_enabled(shown.is_some(), egui::Button::new(tr("Копировать cel"))).clicked() {
                                copy_cel = shown.clone().map(|c| (path.clone(), c));
                                ui.close_menu();
                            }
                            let can_paste = self.copied_cel_for(layer).is_some();
                            if ui.add_enabled(can_paste, egui::Button::new(tr("Вставить cel"))).on_hover_text(tr("Копия слоя — новым cel в этот кадр")).clicked() {
                                cmd = Some(TrackCmd::PasteCel(path.clone(), f));
                                ui.close_menu();
                            }
                        });
                    }
                }
                for path in &puppets {
                    let Some(layer) = self.doc.layer(path) else { continue };
                    let Some(pp) = layer.puppet.as_deref() else { continue };
                    let keyed = |f: u32| pp.pins.iter().any(|pin| pin.keys.contains_key(&f));
                    let (rect, resp, clicked, drop, menu) = row(ui, path, &layer.name, &keyed);
                    let p = ui.painter();
                    for f in visible(rect) {
                        let x = rect.left() + name_w + cell * f as f32;
                        let r = Rect::from_min_size(Pos2::new(x, rect.top()), Vec2::new(cell, cell)).shrink(1.0);
                        p.rect_filled(r, 2.0, sai_ui::gray(245));
                        if f == cur {
                            p.rect_stroke(r, 2.0, egui::Stroke::new(1.5_f32, Color32::from_rgb(60, 90, 200)));
                        }
                        if keyed(f) {
                            // ромбик ключа, как в After Effects
                            let c = r.center();
                            let d = 5.0;
                            p.add(egui::Shape::convex_polygon(vec![c + Vec2::new(0.0, -d), c + Vec2::new(d, 0.0), c + Vec2::new(0.0, d), c + Vec2::new(-d, 0.0)], Color32::from_rgb(230, 170, 40), egui::Stroke::new(1.0_f32, Color32::from_gray(60))));
                        }
                    }
                    match clicked {
                        Some(Some(f)) => {
                            go = Some(f);
                            select = Some(path.clone());
                        }
                        Some(None) => select = Some(path.clone()),
                        None => {}
                    }
                    if let Some((a, b)) = drop {
                        cmd = Some(TrackCmd::PoseMove(path.clone(), a, b, alt));
                    }
                    if let Some(f) = menu {
                        resp.context_menu(|ui| {
                            ui.label(trf("Кадр {0}", &[&(f + 1)]));
                            if ui.button(tr("Поставить ключ")).on_hover_text(tr("Запомнить положение всех булавок в этом кадре")).clicked() {
                                cmd = Some(TrackCmd::PoseKey(path.clone(), f));
                                ui.close_menu();
                            }
                            if ui.add_enabled(keyed(f), egui::Button::new(tr("Убрать ключ"))).clicked() {
                                cmd = Some(TrackCmd::PoseRemove(path.clone(), f));
                                ui.close_menu();
                            }
                            ui.separator();
                            if ui.button(tr("Копировать ключ")).clicked() {
                                copy_pose = Some(pp.pins.iter().map(|pin| pin.pose(f)).collect());
                                ui.close_menu();
                            }
                            let can_paste = self.timeline.copied_pose.as_ref().is_some_and(|v| v.len() == pp.pins.len());
                            if ui.add_enabled(can_paste, egui::Button::new(tr("Вставить ключ"))).clicked() {
                                cmd = Some(TrackCmd::PosePaste(path.clone(), f));
                                ui.close_menu();
                            }
                        });
                    }
                }
            });
        };
        body(ui);
        if play_toggle {
            self.timeline.playing = match self.timeline.playing {
                Some(_) => None,
                None => {
                    let t = &self.doc.timeline;
                    let f = if t.frame < t.start || t.frame >= t.end { t.start } else { t.frame };
                    // Even if the playhead stays put, switching from all layers
                    // to a single exposure changes what is visible.
                    settings_changed |= !t.enabled;
                    self.doc.timeline.enabled = true;
                    Some((Instant::now(), f))
                }
            };
        }
        if settings_changed {
            self.refresh_all();
            self.dirty = true;
        }
        if let Some(p) = select {
            self.focus_timeline_layer(p);
        }
        if let Some((folder, name)) = copy_cel {
            self.copy_cel(&folder, &name);
        }
        if copy_pose.is_some() {
            self.timeline.copied_pose = copy_pose;
        }
        match cmd {

            Some(TrackCmd::Key(path, f, cel)) => self.set_key(&path, f, cel),
            Some(TrackCmd::MoveKey(path, a, b, copy)) => self.move_key(&path, a, b, copy),
            Some(TrackCmd::PasteCel(path, f)) => self.paste_cel(&path, f),
            Some(TrackCmd::PoseKey(path, f)) => self.edit_pose(&path, |pins| {
                for pin in pins {
                    let pose = pin.pose(f);
                    pin.keys.insert(f, pose);
                }
            }),
            Some(TrackCmd::PoseRemove(path, f)) => self.edit_pose(&path, |pins| {
                for pin in pins {
                    pin.keys.remove(&f);
                }
            }),
            Some(TrackCmd::PoseMove(path, a, b, copy)) => self.edit_pose(&path, |pins| {
                for pin in pins {
                    let k = if copy { pin.keys.get(&a).copied() } else { pin.keys.remove(&a) };
                    if let Some(k) = k {
                        pin.keys.insert(b, k);
                    }
                }
            }),
            Some(TrackCmd::PosePaste(path, f)) => {
                let poses = self.timeline.copied_pose.clone().unwrap_or_default();
                self.edit_pose(&path, |pins| {
                    for (pin, pose) in pins.iter_mut().zip(poses) {
                        pin.keys.insert(f, pose);
                    }
                })
            }
            None => {}
        }
        if let Some(f) = go {
            self.timeline.playing = None;
            self.set_frame(f);
        }
    }
}

#[test]
fn paste_cel_uses_the_copied_pixels_even_after_source_edits() {
    let mut app = PaintApp::new(None, crate::pen::new_feed());
    app.doc = paint_core::Document::new(32, 32);
    app.doc.layers.clear();
    app.selected.clear();
    app.new_anim_folder();
    let red = paint_core::pixel::from_rgba8([255, 0, 0, 255]);
    app.doc.layer_mut(&[0, 0]).unwrap().pixels.set(4, 4, red);
    app.copy_cel(&[0], "1");
    app.doc.layer_mut(&[0, 0]).unwrap().pixels.set(4, 4, [0; 4]);
    app.paste_cel(&[0], 1);
    assert_eq!(app.doc.layer(&[0, 1]).unwrap().pixels.get(4, 4), red);
    let original = app.doc.layer(&[0, 0]).unwrap().uid;
    assert_ne!(app.doc.layer(&[0, 1]).unwrap().uid, original);
    app.undo();
    assert_eq!(app.doc.layers[0].children.as_ref().unwrap().len(), 1);
    assert_eq!(app.doc.layers[0].anim.as_ref().unwrap().cel_at(1), Some("1"));
    app.redo();
    assert_eq!(app.doc.layer(&[0, 1]).unwrap().pixels.get(4, 4), red);
}

#[test]
fn paste_cel_rejects_a_different_canvas_with_the_same_track_names() {
    let mut app = PaintApp::new(None, crate::pen::new_feed());
    app.doc = paint_core::Document::new(32, 32);
    app.doc.layers.clear();
    app.selected.clear();
    app.new_anim_folder();
    app.copy_cel(&[0], "1");
    app.new_canvas(32, 32);
    app.doc.layers.clear();
    app.selected.clear();
    app.new_anim_folder();
    app.paste_cel(&[0], 1);
    assert_eq!(app.doc.layers[0].children.as_ref().unwrap().len(), 1);
}

#[test]
fn creating_and_pasting_cels_preserve_full_undo_depth() {
    use paint_core::document::HISTORY_STEPS;
    let mut app = PaintApp::new(None, crate::pen::new_feed());
    app.doc = paint_core::Document::new(32, 32);
    app.doc.layers.clear();
    app.selected.clear();
    app.new_anim_folder();
    for _ in 0..HISTORY_STEPS {
        app.doc.insert_layer(&[1], Layer::new("previous"));
    }
    app.copy_cel(&[0], "1");
    app.doc.timeline.frame = 1;
    app.new_cel();
    assert_eq!(app.doc.undo_depth(), HISTORY_STEPS);
    assert!(app.doc.layer(&[0, 1]).is_some());
    app.paste_cel(&[0], 2);
    assert_eq!(app.doc.undo_depth(), HISTORY_STEPS);
    assert!(app.doc.layer(&[0, 2]).is_some());
    app.undo();
    assert!(app.doc.layer(&[0, 2]).is_none());
    assert!(app.doc.layer(&[0, 1]).is_some());
    app.undo();
    assert!(app.doc.layer(&[0, 1]).is_none());
    assert_eq!(app.doc.layers[0].anim.as_ref().unwrap().cel_at(2), Some("1"));
}

#[test]
fn unchanged_animation_keys_preserve_redo_and_clean_state() {
    let mut app = PaintApp::new(None, crate::pen::new_feed());
    app.doc = paint_core::Document::new(32, 32);
    app.doc.layers.clear();
    app.selected.clear();
    app.new_anim_folder();
    app.set_key(&[0], 2, Some(String::new()));
    app.undo();
    assert!(app.doc.can_redo());
    app.dirty = false;
    let mark = app.doc.history_mark();
    app.set_key(&[0], 2, None);
    assert_eq!(app.doc.timeline.frame, 2);
    app.set_key(&[0], 0, Some("1".into()));
    app.move_key(&[0], 0, 0, false);
    assert_eq!(app.doc.history_mark(), mark);
    assert!(!app.dirty);
    app.redo();
    assert_eq!(app.doc.layers[0].anim.as_ref().unwrap().keys.get(&2).map(String::as_str), Some(""));
}

#[test]
fn new_cel_advances_without_replacing_keys_and_restores_playhead() {
    let mut app = PaintApp::new(None, crate::pen::new_feed());
    app.doc = paint_core::Document::new(32, 32);
    app.doc.layers.clear();
    app.selected.clear();
    app.new_anim_folder();
    app.new_cel();
    assert_eq!(app.doc.timeline.frame, 1);
    assert_eq!(app.selected, [0, 1]);
    app.set_frame(0);
    app.new_cel();
    assert_eq!(app.doc.timeline.frame, 2);
    let track = app.doc.layers[0].anim.as_ref().unwrap();
    for (i, name) in ["1", "2", "3"].iter().enumerate() {
        assert_eq!(track.cel_at(i as u32), Some(*name));
    }
    app.undo();
    assert_eq!(app.doc.timeline.frame, 0);
    assert_eq!(app.selected, [0, 0]);
    assert!(app.doc.layer(&[0, 2]).is_none());
    app.redo();
    assert_eq!(app.doc.timeline.frame, 2);
    assert_eq!(app.selected, [0, 2]);
    app.doc.timeline.frames = 3;
    app.doc.timeline.end = 2;
    let mark = app.doc.history_mark();
    app.new_cel();
    assert_eq!(app.doc.history_mark(), mark);
    assert_eq!(app.doc.timeline.frame, 2);
    assert!(app.doc.layer(&[0, 3]).is_none());
}

#[test]
fn new_cel_respects_blank_keys_and_round_trips_in_sai2() {
    let mut app = PaintApp::new(None, crate::pen::new_feed());
    app.doc = paint_core::Document::new(32, 32);
    app.doc.layers.clear();
    app.selected.clear();
    app.new_anim_folder();
    app.set_key(&[0], 1, Some(String::new()));
    app.set_frame(0);
    app.new_cel();
    assert_eq!(app.doc.timeline.frame, 2);
    let path = std::env::temp_dir().join(format!("gs-new-cels-{}.sai2", std::process::id()));
    app.save_to(path.clone());
    let saved = paint_formats::sai2_doc::load(&path).unwrap().document;
    std::fs::remove_file(path).unwrap();
    let track = saved.layers[0].anim.as_ref().unwrap();
    assert_eq!(track.cel_at(0), Some("1"));
    assert_eq!(track.cel_at(1), None);
    assert_eq!(track.cel_at(2), Some("2"));
    app.set_frame(1);
    app.new_cel();
    assert_eq!(app.doc.timeline.frame, 1);
    assert_eq!(app.doc.layers[0].anim.as_ref().unwrap().cel_at(1), Some("3"));
    app.undo();
    assert_eq!(app.doc.layers[0].anim.as_ref().unwrap().cel_at(1), None);
}

#[test]
fn playback_repaints_only_changed_exposures_on_8k() {
    let mut app = PaintApp::new(None, crate::pen::new_feed());
    app.doc = paint_core::Document::new(7680, 4320);
    let mut cels = Vec::new();
    let mut track = AnimTrack::default();
    for i in 0..64 {
        let mut cel = Layer::new(&i.to_string());
        cel.pixels.set(i * 64, 10, paint_core::pixel::from_rgba8([200, 0, 0, 255]));
        track.keys.insert((i * 2) as u32, cel.name.clone());
        cels.push(cel);
    }
    track.keys.insert(5, String::new());
    let mut folder = Layer::folder("anim", cels);
    folder.anim = Some(Box::new(track));
    app.doc.layers = vec![folder];
    app.doc.timeline.enabled = true;
    app.doc.timeline.frames = 128;
    app.doc.timeline.end = 127;
    app.doc.timeline.fps = 1;
    let ctx = egui::Context::default();
    let render = |app: &PaintApp| (0..6).map(|x| app.doc.render_tile((x, 0))).collect::<Vec<_>>();
    for onion in [false, true] {
        app.doc.timeline.frame = 0;
        app.doc.timeline.onion_on = onion;
        let mut cached = render(&app);
        for target in [1, 2, 4, 5, 6, 0] {
            app.queue.clear();
            app.queued.clear();
            app.timeline.playing = Some((Instant::now(), target));
            app.timeline_tick(&ctx);
            assert_eq!(app.doc.timeline.frame, target);
            if target == 1 {
                assert!(app.queue.is_empty(), "held frame queued {} tiles", app.queue.len());
            }
            assert!(app.queue.len() <= if onion { 6 } else { 2 });
            for &(x, y) in &app.queue {
                cached[x as usize] = app.doc.render_tile((x, y));
            }
            assert!(cached == render(&app), "frame {target}, onion {onion}");
        }
    }
}

#[test]
fn long_timeline_paints_only_viewport_cells() {
    let mut app = PaintApp::new(None, crate::pen::new_feed());
    app.new_anim_folder();
    app.doc.timeline.frames = 20_000;
    app.doc.timeline.end = 19_999;
    let ctx = egui::Context::default();
    let mut samples = Vec::new();
    let mut count = 0;
    for _ in 0..8 {
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(700., 360.))),
            ..Default::default()
        };
        let start = Instant::now();
        let output = ctx.run(raw, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| app.timeline_panel(ui));
        });
        samples.push(start.elapsed());
        count = output.shapes.len();
    }
    samples.sort_unstable();
    eprintln!("timeline 20k: {:?}, {count} shapes", samples[4]);
    assert!(count < 500, "{count} shapes");
}

#[test]
fn feedback_bottom_timeline_releases_space_when_detached() {
    let mut app = PaintApp::new(None, crate::pen::new_feed());
    app.win.dock = false;
    app.timeline.show = true;
    let ctx = egui::Context::default();
    for floating in [false, true, false] {
        app.timeline.floating = floating;
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280., 800.))),
            ..Default::default()
        };
        let _ = ctx.run(raw, |ctx| {
            app.timeline_bottom(ctx);
            assert_eq!(ctx.available_rect().bottom() == 800., floating);
        });
    }
}

#[test]
fn pointer_regression_floating_timeline_moves_by_title() {
    let mut app = PaintApp::new(None, crate::pen::new_feed());
    app.win.dock = false;
    app.timeline.floating = true;
    app.timeline.show = true;
    let ctx = egui::Context::default();
    let mut frame = |events| {
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1400., 900.))),
            events, ..Default::default()
        };
        let _ = ctx.run(raw, |ctx| app.timeline_window(ctx));
        ctx.memory(|m| m.area_rect(egui::Id::new("timeline")).unwrap())
    };
    frame(vec![]);
    frame(vec![]);
    let before = frame(vec![]);
    let start = before.min + Vec2::new(100., 14.);
    let end = start + Vec2::new(80., 40.);
    let button = |pos, pressed| egui::Event::PointerButton {
        pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default(),
    };
    frame(vec![egui::Event::PointerMoved(start)]);
    frame(vec![button(start, true)]);
    frame(vec![egui::Event::PointerMoved(end)]);
    frame(vec![button(end, false)]);
    let after = frame(vec![]);
    assert!(after.left() > before.left() + 50., "{before:?} -> {after:?}");
}

#[test]
fn exposure_duration_layer_sync_and_extension() {
    let mut app = PaintApp::new(None, crate::pen::new_feed());
    app.doc.layers.clear();
    app.selected.clear();
    app.new_anim_folder();
    app.add_exposure(3, false);
    app.add_exposure(1, true);
    assert_eq!(app.doc.timeline.frame, 4);
    let track = app.doc.layers[0].anim.as_ref().unwrap();
    for f in 1..=3 { assert_eq!(track.cel_at(f), Some("2")); }
    assert_eq!(track.cel_at(4), Some("◇3"));
    assert_eq!(track.cel_at(5), None);
    app.timeline.span = Some((app.canvas.id, app.doc.layers[0].uid, 5, 7));
    app.extend_exposure();
    let track = app.doc.layers[0].anim.as_ref().unwrap();
    assert_eq!(track.cel_at(7), Some("◇3"));
    assert_eq!(track.cel_at(8), None);
    app.selected = vec![0, 1];
    app.follow_animation_layer();
    assert_eq!(app.doc.timeline.frame, 1);
}
