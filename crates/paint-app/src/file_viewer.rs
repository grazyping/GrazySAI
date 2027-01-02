//! Свой обозреватель файлов, как FileViewer в SAI («Файл → Открыть/Сохранить через
//! обозреватель», «Всегда использовать обозреватель файлов»): путь цепочкой папок, слева
//! «Проводник» (дерево папок) и «Закладки», справа миниатюры рисунков; кнопки «вверх»,
//! «обновить», «новая папка», «переименовать», «удалить», «в закладки»; вид, порядок, тип файлов.
//!
//! Миниатюры считаются в фоне (`paint_formats::preview`) и кэшируются на диске в папке
//! настроек (`thumbnails/`), как у SAI. Удаление в Linux — в корзину рабочего стола
//! (freedesktop.org Trash), в Windows — навсегда, после вопроса.

use crate::FittedWindow as _;
use eframe::egui::{self, Color32, Pos2, Rect, Vec2};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Condvar, Mutex};
use std::time::SystemTime;

use crate::files;
use crate::i18n::{tr, trf};
use crate::sai_ui;

#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Open,
    Save,
    Browse,
}

pub enum Outcome {
    Open(PathBuf),
    Save(PathBuf),
    Cancel,
}

struct Item {
    path: PathBuf,
    name: String,
    dir: bool,
    size: u64,
    modified: SystemTime,
}

#[derive(Clone)]
struct FileClipboard {
    path: PathBuf,
    cut: bool,
}

enum Thumb {
    Loading,
    Ready(egui::TextureHandle),
    Failed,
}

/// Сторона миниатюры, точек.
const THUMB: u32 = 112;
const CELL: Vec2 = Vec2::new(132.0, 150.0);

/// Форматы сохранения: расширение и подпись.
const SAVE_FORMATS: [(&str, &str); 4] = [("sai2", "SAI 2 (.sai2)"), ("ora", "OpenRaster (.ora)"), ("psd", "Photoshop (.psd)"), ("psb", "Photoshop (.psb)")];

fn save_format(name: &str) -> Option<usize> {
    let (_, ext) = name.trim().rsplit_once('.')?;
    SAVE_FORMATS.iter().position(|(e, _)| ext.eq_ignore_ascii_case(e))
}

fn save_name(name: &str, format: usize) -> String {
    let ext = SAVE_FORMATS[format].0;
    match save_format(name) {
        Some(i) if i == format => name.to_owned(),
        Some(_) => format!("{}.{ext}", name.rsplit_once('.').unwrap().0),
        None => format!("{name}.{ext}"),
    }
}


pub struct FileViewer {
    pub mode: Mode,
    pub dir: PathBuf,
    pub bookmarks: Vec<PathBuf>,
    /// Android: граница навигации; на десктопе не задана.
    root: Option<PathBuf>,
    /// Просмотр приватного SAF-кэша (обычный FileViewer его скрывает).
    private_cache: bool,
    /// Внутренний файловый буфер: копировать/переместить → вставить.
    clipboard: Option<FileClipboard>,
    /// SAF/системный диалог импорта из внешнего хранилища (только Browse).
    import: Option<files::Pending>,
    /// SAF/системный диалог экспорта файла (Android).
    #[cfg(target_os = "android")]
    export: Option<(PathBuf, files::Pending)>,
    pub view: u8,
    pub sort: u8,
    items: Vec<Item>,
    selected: Option<usize>,
    left_tab: u8,
    expanded: HashSet<PathBuf>,
    subdirs: HashMap<PathBuf, Vec<PathBuf>>,
    scroll_tree: bool,
    all_files: bool,
    thumbs: HashMap<PathBuf, Thumb>,
    /// Очередь миниатюр и сигнал «появилась работа или обозреватель закрыт».
    queue: Arc<ThumbQueue>,
    generation: u64,
    rx: mpsc::Receiver<(u64, PathBuf, Option<egui::ColorImage>)>,
    alive: Arc<AtomicBool>,
    name: String,
    save_fmt: usize,
    status: String,
    rename: Option<(PathBuf, String)>,
    new_folder: Option<String>,
    delete_ask: Option<PathBuf>,
    overwrite_ask: Option<PathBuf>,
    /// Папка, в которую перейти в конце кадра (двойной щелчок приходит посреди отрисовки сетки).
    pending_dir: Option<PathBuf>,
}

/// Файлы, ждущие миниатюры (путь, время изменения, размер), и сигнал для потоков.
type ThumbTask = (u64, PathBuf, SystemTime, u64);
type ThumbQueue = (Mutex<VecDeque<ThumbTask>>, Condvar);

impl Drop for FileViewer {
    fn drop(&mut self) {
        // под замком очереди: поток между проверкой и ожиданием держит его, сигнал не потеряется
        let g = self.queue.0.lock().unwrap_or_else(|e| e.into_inner());
        self.alive.store(false, Ordering::Relaxed);
        drop(g);
        self.queue.1.notify_all();
    }
}

/// Папка кэша миниатюр (`None` — настройки выключены: без кэша на диске).
fn cache_dir() -> Option<PathBuf> {
    crate::settings::dir().map(|d| d.join("thumbnails"))
}

fn cache_file(path: &Path, mtime: SystemTime, size: u64) -> Option<PathBuf> {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (path, mtime, size).hash(&mut h);
    cache_dir().map(|d| d.join(format!("{:016x}.png", h.finish())))
}

fn load_thumb(path: &Path, mtime: SystemTime, size: u64) -> Option<egui::ColorImage> {
    let cached = cache_file(path, mtime, size);
    let img = cached
        .as_ref()
        .and_then(|c| paint_core::io::load_png(c).ok())
        .or_else(|| {
            let t = paint_formats::preview::thumbnail(path, THUMB)?;
            if let Some(c) = &cached {
                let _ = std::fs::create_dir_all(c.parent()?);
                let _ = paint_core::io::save_png(c, t.0, t.1, &t.2);
            }
            Some(t)
        })?;
    Some(egui::ColorImage::from_rgba_unmultiplied([img.0 as usize, img.1 as usize], &img.2))
}

impl FileViewer {
    pub fn new(mode: Mode, dir: PathBuf, name: String, bookmarks: Vec<PathBuf>) -> Self {
        Self::new_scoped(mode, dir, name, bookmarks, false)
    }

    #[cfg(target_os = "android")]
    pub fn new_private_cache(mode: Mode, dir: PathBuf, name: String, bookmarks: Vec<PathBuf>) -> Self {
        Self::new_scoped(mode, dir, name, bookmarks, true)
    }

    fn new_scoped(mode: Mode, dir: PathBuf, name: String, bookmarks: Vec<PathBuf>, private_cache: bool) -> Self {
        let queue: Arc<ThumbQueue> = Arc::default();
        let alive = Arc::new(AtomicBool::new(true));
        let (tx, rx) = mpsc::channel();
        // миниатюры считаются в фоне, в несколько потоков
        let workers = paint_core::threads().clamp(2, 6);
        for _ in 0..workers {
            let (q, a, tx) = (queue.clone(), alive.clone(), tx.clone());
            std::thread::spawn(move || {
                loop {
                    // ждать работу, не опрашивая очередь
                    let job = {
                        let mut g = q.0.lock().unwrap_or_else(|e| e.into_inner());
                        loop {
                            if !a.load(Ordering::Relaxed) {
                                return;
                            }
                            if let Some(j) = g.pop_front() {
                                break j;
                            }
                            g = q.1.wait(g).unwrap_or_else(|e| e.into_inner());
                        }
                    };
                    let (generation, p, mtime, size) = job;
                    // битый файл не должен останавливать поток: у него просто нет миниатюры
                    let img = std::panic::catch_unwind(|| load_thumb(&p, mtime, size)).ok().flatten();
                    if tx.send((generation, p, img)).is_err() {
                        break;
                    }
                }
            });
        }
        let root = viewer_root();
        let saf_cache = saf_cache_dir();
        let mut dir = if dir.is_dir() { dir } else { home() };
        if let Some(root) = &root {
            dir = dir
                .canonicalize()
                .ok()
                .filter(|p| p.starts_with(root))
                .unwrap_or_else(|| root.clone());
        }
        if is_hidden_cache(private_cache, saf_cache.as_deref(), &dir) {
            dir = root.clone().unwrap_or_else(home);
        }
        let mut bookmarks = bookmarks;
        if let Some(root) = &root {
            bookmarks.retain(|b| in_scope(Some(root), b) && (private_cache || !is_hidden_cache(false, saf_cache.as_deref(), b)));
        }
        let save_fmt = save_format(&name).unwrap_or(0);
        let mut v = Self {
            mode,
            dir: dir.clone(),
            bookmarks,
            root,
            private_cache,
            clipboard: None,
            import: None,
            #[cfg(target_os = "android")]
            export: None,
            view: 0,
            sort: 0,
            items: Vec::new(),
            selected: None,
            left_tab: 0,
            expanded: HashSet::new(),
            subdirs: HashMap::new(),
            scroll_tree: true,
            all_files: mode == Mode::Browse,
            thumbs: HashMap::new(),
            queue,
            generation: 0,
            rx,
            alive,
            name,
            save_fmt,
            status: String::new(),
            rename: None,
            new_folder: None,
            delete_ask: None,
            overwrite_ask: None,
            pending_dir: None,
        };
        v.go(dir);
        v
    }

    /// Перейти в папку: перечитать, раскрыть дерево до неё.
    fn go(&mut self, dir: PathBuf) {
        let dir = if let Some(root) = &self.root {
            let Ok(root) = root.canonicalize() else { return };
            let Ok(dir) = dir.canonicalize() else { return };
            if !dir.starts_with(root) {
                return;
            }
            dir
        } else {
            dir
        };
        if is_hidden_cache(self.private_cache, saf_cache_dir().as_deref(), &dir) {
            return;
        }
        self.dir = dir.clone();
        self.selected = None;
        self.status.clear();
        let mut p = Some(dir.as_path());
        while let Some(d) = p {
            self.expanded.insert(d.to_path_buf());
            if self.root.as_deref() == Some(d) {
                break;
            }
            p = d.parent();
        }
        self.scroll_tree = true;
        self.reload();
    }

    fn in_root(&self, path: &Path) -> bool {
        in_scope(self.root.as_deref(), path)
    }

    fn parent_dir(&self) -> Option<PathBuf> {
        self.dir.parent().filter(|p| self.in_root(p)).map(Path::to_path_buf)
    }

    fn reload(&mut self) {
        let selected = self.selected.take().and_then(|i| self.items.get(i)).map(|it| it.path.clone());
        self.items.clear();
        // In-flight thumbnail decodes may finish after a refresh, even for the same path.
        self.generation = self.generation.wrapping_add(1);
        self.thumbs.clear();
        self.subdirs.remove(&self.dir);
        self.queue.0.lock().unwrap_or_else(|e| e.into_inner()).clear();
        let Ok(rd) = std::fs::read_dir(&self.dir) else {
            self.status = trf("Папка недоступна: {0}", &[&self.dir.display()]);
            return;
        };
        let saf_cache = saf_cache_dir();
        for e in rd.flatten() {
            let path = e.path();
            if is_hidden_cache(self.private_cache, saf_cache.as_deref(), &path) {
                continue;
            }
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                continue;
            }
            let Ok(meta) = e.metadata() else { continue };
            let dir = meta.is_dir();
            if !dir && !self.all_files && !paint_formats::preview::supported(&path) {
                continue;
            }
            self.items.push(Item { path, name, dir, size: meta.len(), modified: meta.modified().unwrap_or(SystemTime::UNIX_EPOCH) });
        }
        self.sort_items();
        self.selected = selected.and_then(|path| self.items.iter().position(|it| it.path == path));
    }

    pub(crate) fn restore_view(&mut self, (view, sort): (u8, u8)) {
        self.view = view;
        if self.sort != sort {
            self.sort = sort;
            self.sort_items();
        }
    }

    fn sort_items(&mut self) {
        let selected = self.selected.take().and_then(|i| self.items.get(i)).map(|it| it.path.clone());
        let sort = self.sort;
        self.items.sort_by(|a, b| {
            b.dir.cmp(&a.dir).then_with(|| match sort {
                1 => b.modified.cmp(&a.modified),
                2 => b.size.cmp(&a.size),
                _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            }).then_with(|| a.path.cmp(&b.path))
        });
        self.selected = selected.and_then(|path| self.items.iter().position(|it| it.path == path));
    }

    fn subdirs_of(&mut self, p: &Path) -> Vec<PathBuf> {
        if let Some(v) = self.subdirs.get(p) {
            return v.clone();
        }
        let show_cache = self.private_cache;
        let saf_cache = saf_cache_dir();
        let mut v: Vec<PathBuf> = std::fs::read_dir(p)
            .map(|rd| rd.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir()) && !e.file_name().to_string_lossy().starts_with('.') && !is_hidden_cache(show_cache, saf_cache.as_deref(), &e.path())).map(|e| e.path()).collect())
            .unwrap_or_default();
        v.sort_by_key(|a| a.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default());
        self.subdirs.insert(p.to_path_buf(), v.clone());
        v
    }

    fn thumb(&mut self, ctx: &egui::Context, item: usize) -> Option<egui::TextureId> {
        let it = &self.items[item];
        if !paint_formats::preview::supported(&it.path) {
            return None;
        }
        match self.thumbs.get(&it.path) {
            Some(Thumb::Ready(t)) => Some(t.id()),
            Some(_) => None,
            None => {
                let job = (self.generation, it.path.clone(), it.modified, it.size);
                self.queue.0.lock().unwrap_or_else(|e| e.into_inner()).push_back(job);
                self.queue.1.notify_one();
                self.thumbs.insert(it.path.clone(), Thumb::Loading);
                let _ = ctx;
                None
            }
        }
    }

    fn take_ready(&mut self, ctx: &egui::Context) {
        while let Ok((generation, p, img)) = self.rx.try_recv() {
            if generation != self.generation {
                continue;
            }
            let t = match img {
                Some(img) => Thumb::Ready(ctx.load_texture(format!("fv-{}", p.display()), img, egui::TextureOptions::LINEAR)),
                None => Thumb::Failed,
            };
            self.thumbs.insert(p, t);
        }
    }

    fn sync_format(&mut self) {
        if let Some(i) = save_format(&self.name) {
            self.save_fmt = i;
        }
    }

    /// Путь для сохранения из поля имени и выбранного формата.
    fn save_path(&self) -> Option<PathBuf> {
        let name = self.name.trim();
        if !leaf_name(name) {
            return None;
        }
        Some(self.dir.join(save_name(name, self.save_fmt)))
    }

    /// Показ окна; `Some` — выбор сделан или окно закрыто.
    pub fn show(&mut self, ctx: &egui::Context) -> Option<Outcome> {
        self.poll_import(ctx);
        #[cfg(target_os = "android")]
        self.poll_export(ctx);
        self.take_ready(ctx);
        if self.thumbs.values().any(|t| matches!(t, Thumb::Loading)) {
            ctx.request_repaint_after(std::time::Duration::from_millis(60));
        }
        let mut out = None;
        let mut open = true;
        let title = if self.private_cache {
            tr("Приватный кэш")
        } else {
            match self.mode {
                Mode::Open => tr("Открыть"),
                Mode::Save => tr("Сохранить"),
                Mode::Browse => tr("Плагины"),
            }
        };
        let screen = ctx.screen_rect();
        egui::Window::new(title)
            .id(egui::Id::new("file_viewer"))
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_size(screen.size() * 0.8)
            .default_pos(screen.center() - screen.size() * 0.4)
            .show_fitted(ctx, |ui| out = self.contents(ui));
        if !open {
            out = Some(Outcome::Cancel);
        }
        self.dialogs(ctx);
        if self.apply_pending() {
            ctx.request_repaint();
        }
        out
    }

    /// Выполнить отложенный переход в папку; `true`, если он был.
    fn apply_pending(&mut self) -> bool {
        match self.pending_dir.take() {
            Some(d) => {
                self.go(d);
                true
            }
            None => false,
        }
    }

    /// Начать выбор файла через SAF (Android) или системный диалог (десктоп).
    fn start_import(&mut self, ctx: &egui::Context) {
        let busy = self.import.is_some();
        #[cfg(target_os = "android")]
        let busy = busy || self.export.is_some();
        if self.private_cache || busy {
            return;
        }
        self.status.clear();
        self.import = Some(files::ask(files::Ask::Open, &self.dir.join("import"), ctx));
    }

    #[cfg(target_os = "android")]
    fn start_export(&mut self, path: &Path, ctx: &egui::Context) {
        if self.private_cache
            || is_hidden_cache(false, saf_cache_dir().as_deref(), path)
            || self.import.is_some()
            || self.export.is_some()
        {
            return;
        }
        self.status.clear();
        self.export = Some((path.to_path_buf(), files::ask(files::Ask::ExportFile, path, ctx)));
    }

    fn poll_import(&mut self, ctx: &egui::Context) {
        let answer = self.import.as_ref().and_then(|p| p.poll());
        if let Some(answer) = answer {
            self.import = None;
            self.finish_import(answer);
        } else if self.import.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }

    #[cfg(target_os = "android")]
    fn poll_export(&mut self, ctx: &egui::Context) {
        let answer = self.export.as_ref().and_then(|(_, p)| p.poll());
        if let Some(answer) = answer {
            let (src, _) = self.export.take().unwrap();
            self.finish_export(&src, answer);
        } else if self.export.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }

    fn finish_import(&mut self, answer: files::Answer) {
        match answer {
            files::Answer::Path(src) => match import_file(&self.dir, &src) {
                Ok(dest) => {
                    let name = dest.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    self.status = trf("Импортировано: {0}", &[&name]);
                    self.selected = None;
                    self.reload();
                }
                Err(e) => self.status = trf("Не удалось импортировать: {0}", &[&e]),
            },
            #[cfg(any(test, target_os = "android"))]
            files::Answer::Failed(error) => self.status = error,
            files::Answer::Cancelled | files::Answer::Unavailable | files::Answer::Many(_) => {}
        }
    }

    #[cfg(target_os = "android")]
    fn finish_export(&mut self, src: &Path, answer: files::Answer) {
        match answer {
            files::Answer::Path(dest) => match export_file(src, &dest) {
                Ok(()) => {
                    self.status = trf("Экспортировано: {0}", &[&files::display_path(&dest)]);
                }
                Err(e) => self.status = trf("Не удалось экспортировать: {0}", &[&e]),
            },
            #[cfg(any(test, target_os = "android"))]
            files::Answer::Failed(error) => self.status = error,
            files::Answer::Cancelled | files::Answer::Unavailable | files::Answer::Many(_) => {}
        }
    }

    fn paste_clipboard(&mut self, dest_dir: &Path) {
        let Some(clip) = self.clipboard.clone() else { return };
        if !self.in_root(&clip.path)
            || (!self.private_cache && is_hidden_cache(false, saf_cache_dir().as_deref(), &clip.path))
        {
            self.clipboard = None;
            return;
        }
        if !self.in_root(dest_dir) || !dest_dir.is_dir() {
            return;
        }
        let result = if clip.cut { move_into(&clip.path, dest_dir) } else { copy_into(&clip.path, dest_dir) };
        match result {
            Ok(_) => {
                if clip.cut {
                    self.clipboard = None;
                }
                self.selected = None;
                self.status.clear();
                self.reload();
            }
            Err(e) => self.status = e,
        }
    }

    fn contents(&mut self, ui: &mut egui::Ui) -> Option<Outcome> {
        let mut out = None;
        // путь цепочкой папок
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("Путь:"));
            let mut go = None;
            if let Some(root) = self.root.clone() {
                let root_label = root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| root.display().to_string());
                if ui.add(egui::Button::new(root_label).small().frame(false)).clicked() {
                    go = Some(root.clone());
                }
                if let Ok(rel) = self.dir.strip_prefix(&root) {
                    let mut acc = root;
                    for c in rel.components() {
                        let label = c.as_os_str().to_string_lossy().into_owned();
                        if label.is_empty() {
                            continue;
                        }
                        acc.push(c.as_os_str());
                        ui.label("/");
                        if ui.add(egui::Button::new(label).small().frame(false)).clicked() {
                            go = Some(acc.clone());
                        }
                    }
                }
            } else {
                let mut acc = PathBuf::new();
                for c in self.dir.components() {
                    acc.push(c.as_os_str());
                    let label = match c {
                        std::path::Component::RootDir => "/".to_string(),
                        other => other.as_os_str().to_string_lossy().into_owned(),
                    };
                    if label.is_empty() {
                        continue;
                    }
                    if ui.add(egui::Button::new(label).small().frame(false)).clicked() {
                        go = Some(acc.clone());
                    }
                    if !matches!(c, std::path::Component::RootDir | std::path::Component::Prefix(_)) {
                        ui.label("/");
                    }
                }
            }
            if let Some(d) = go {
                self.go(d);
            }
        });
        ui.separator();
        let bottom_h = 64.0;
        let h = (ui.available_height() - bottom_h).max(120.0);
        ui.horizontal(|ui| {
            // слева: проводник и закладки
            ui.allocate_ui(Vec2::new(250.0, h), |ui| {
                ui.set_min_size(Vec2::new(250.0, h));
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut self.left_tab, 0, tr("Проводник"));
                        ui.selectable_value(&mut self.left_tab, 1, tr("Закладки"));
                    });
                    egui::Frame::none().fill(sai_ui::gray(255)).stroke(egui::Stroke::new(1.0_f32, sai_ui::border())).show(ui, |ui| {
                        egui::ScrollArea::both().id_salt("fv_tree").auto_shrink([false, false]).max_height(h - 30.0).show(ui, |ui| {
                            ui.set_min_width(240.0);
                            if self.left_tab == 0 {
                                for r in roots() {
                                    self.tree_node(ui, &r, 0);
                                }
                                self.scroll_tree = false;
                            } else {
                                self.bookmark_list(ui);
                            }
                        });
                    });
                });
            });
            ui.separator();
            ui.vertical(|ui| {
                out = self.toolbar_and_grid(ui, h);
            });
        });
        ui.separator();
        // низ: тип файлов, имя и формат (сохранение), состояние, OK / Отмена
        ui.horizontal(|ui| {
            ui.label(tr("Тип:"));
            if self.mode == Mode::Browse {
                ui.label(tr("Все файлы"));
            } else {
                let label = |all: bool| if all { tr("Все файлы").to_string() } else { tr("Рисунки (*.sai, *.sai2, *.clip, *.psd, *.psb, *.ora, *.png, *.jpg, *.bmp, *.tga, *.tif, *.webp, *.qoi)").replace("*.ora", "*.ora, *.kra") };
                let before = self.all_files;
                egui::ComboBox::from_id_salt("fv_type").selected_text(label(self.all_files)).width(420.0).show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.all_files, false, label(false));
                    ui.selectable_value(&mut self.all_files, true, label(true));
                });
                if before != self.all_files {
                    self.reload();
                }
            }
            if self.mode == Mode::Save {
                ui.label(tr("Имя:"));
                if ui.add(egui::TextEdit::singleline(&mut self.name).desired_width(220.0)).changed() {
                    self.sync_format();
                }
                let previous = self.save_fmt;
                egui::ComboBox::from_id_salt("fv_fmt").selected_text(SAVE_FORMATS[self.save_fmt].1).show_ui(ui, |ui| {
                    for (i, (_, l)) in SAVE_FORMATS.iter().enumerate() {
                        ui.selectable_value(&mut self.save_fmt, i, *l);
                    }
                });
                if previous != self.save_fmt && save_format(&self.name).is_some() {
                    self.name = save_name(self.name.trim(), self.save_fmt);
                }
            }
        });
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(&self.status).color(Color32::from_rgb(170, 40, 30)));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if self.mode == Mode::Browse {
                    if ui.button(tr("Закрыть")).clicked() {
                        out = Some(Outcome::Cancel);
                    }
                } else {
                    if ui.button(tr("Отмена")).clicked() {
                        out = Some(Outcome::Cancel);
                    }
                    if ui.button("OK").clicked() {
                        out = self.ok();
                    }
                }
                let show_import = self.mode == Mode::Browse && !self.private_cache;
                #[cfg(target_os = "android")]
                let show_import = show_import || self.mode == Mode::Open;
                if show_import {
                    let busy = self.import.is_some();
                    #[cfg(target_os = "android")]
                    let busy = busy || self.export.is_some();
                    if ui.add_enabled(!busy, egui::Button::new(tr("Импорт из внешнего хранилища"))).clicked() {
                        let ctx = ui.ctx().clone();
                        self.start_import(&ctx);
                    }
                }
            });
        });
        let typing = ui.ctx().wants_keyboard_input();
        let (enter, esc, back) = ui.input(|i| (i.key_pressed(egui::Key::Enter), i.key_pressed(egui::Key::Escape), i.key_pressed(egui::Key::Backspace)));
        if esc && self.rename.is_none() && self.new_folder.is_none() {
            out = Some(Outcome::Cancel);
        }
        if enter && (self.mode == Mode::Save || !typing) && self.rename.is_none() && self.new_folder.is_none() {
            out = out.or_else(|| self.ok());
        }
        if back && !typing {
            if let Some(p) = self.parent_dir() {
                self.go(p);
            }
        }
        out
    }

    /// OK: открыть выбранный файл (папку — войти) или сохранить под именем из поля.
    fn ok(&mut self) -> Option<Outcome> {
        match self.mode {
            Mode::Open => {
                let it = self.items.get(self.selected?)?;
                if it.dir {
                    // переход — в конце кадра: сетка ещё рисует ячейки по текущему списку
                    self.pending_dir = Some(it.path.clone());
                    None
                } else {
                    Some(Outcome::Open(it.path.clone()))
                }
            }
            Mode::Save => {
                let p = self.save_path()?;
                if occupied(&p).unwrap_or(true) {
                    self.overwrite_ask = Some(p);
                    None
                } else {
                    Some(Outcome::Save(p))
                }
            }
            Mode::Browse => {
                let it = self.items.get(self.selected?)?;
                if it.dir {
                    self.pending_dir = Some(it.path.clone());
                }
                None
            }
        }
    }

    fn tree_node(&mut self, ui: &mut egui::Ui, p: &Path, depth: usize) {
        let open = self.expanded.contains(p);
        let current = self.dir == p;
        let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.display().to_string());
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width().max(200.0), 20.0), egui::Sense::click());
        let painter = ui.painter();
        if current {
            painter.rect_filled(rect, 0.0, sai_ui::select_bg());
            painter.rect_stroke(rect, 0.0, egui::Stroke::new(1.0_f32, sai_ui::select_edge()));
            if self.scroll_tree {
                ui.scroll_to_rect(rect, Some(egui::Align::Center));
            }
        }
        let x0 = rect.left() + 4.0 + depth as f32 * 12.0;
        let arrow = Rect::from_center_size(Pos2::new(x0 + 5.0, rect.center().y), Vec2::splat(12.0));
        // треугольник раскрытия (символов ▸▾ нет во всех шрифтах — рисуется сам)
        let (c, k) = (arrow.center(), 3.5);
        let tri = if open {
            vec![c + Vec2::new(-k, -k * 0.5), c + Vec2::new(k, -k * 0.5), c + Vec2::new(0.0, k * 0.7)]
        } else {
            vec![c + Vec2::new(-k * 0.5, -k), c + Vec2::new(k * 0.7, 0.0), c + Vec2::new(-k * 0.5, k)]
        };
        painter.add(egui::Shape::convex_polygon(tri, if open { sai_ui::ink() } else { sai_ui::dim() }, egui::Stroke::NONE));
        let icon = Rect::from_min_size(Pos2::new(x0 + 13.0, rect.top() + 3.0), Vec2::new(16.0, 14.0));
        sai_ui::glyph(painter, icon, Color32::from_rgb(70, 110, 180), "new_folder");
        painter.text(Pos2::new(icon.right() + 5.0, rect.center().y), egui::Align2::LEFT_CENTER, &name, egui::FontId::proportional(13.0), sai_ui::ink());
        if resp.clicked() {
            let on_arrow = resp.interact_pointer_pos().is_some_and(|q| q.x < arrow.right() + 2.0);
            if on_arrow {
                if open {
                    self.expanded.remove(p);
                } else {
                    self.expanded.insert(p.to_path_buf());
                }
            } else {
                self.expanded.insert(p.to_path_buf());
                self.go(p.to_path_buf());
            }
        }
        let target = p.to_path_buf();
        let can_paste = self.clipboard.is_some();
        resp.context_menu(|ui| {
            if can_paste && ui.add(crate::menu_icons::button("Вставить")).clicked() {
                self.paste_clipboard(&target);
                ui.close_menu();
            }
            if ui.add(crate::menu_icons::button("В закладки")).clicked() {
                if !self.bookmarks.iter().any(|b| b == p) {
                    self.bookmarks.push(p.to_path_buf());
                }
                ui.close_menu();
            }
        });
        if self.expanded.contains(p) {
            for c in self.subdirs_of(p) {
                self.tree_node(ui, &c, depth + 1);
            }
        }
    }

    fn bookmark_list(&mut self, ui: &mut egui::Ui) {
        let mut go = None;
        let mut remove = None;
        let mut swap = None;
        let root = self.root.clone();
        let saf_cache = saf_cache_dir();
        let private_cache = self.private_cache;
        if let Some(root) = root.as_deref() {
            self.bookmarks.retain(|b| in_scope(Some(root), b) && (private_cache || !is_hidden_cache(false, saf_cache.as_deref(), b)));
        }
        if self.bookmarks.is_empty() {
            ui.weak(tr("Закладок нет: звёздочка над миниатюрами добавляет текущую папку"));
        }
        for (i, b) in self.bookmarks.iter().enumerate() {
            let name = b.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| b.display().to_string());
            let r = ui.selectable_label(self.dir == *b, format!("★ {name}")).on_hover_text(b.display().to_string());
            if r.clicked() {
                go = Some(b.clone());
            }
            r.context_menu(|ui| {
                if i > 0 && ui.add(crate::menu_icons::button("Выше")).clicked() {
                    swap = Some((i, i - 1));
                    ui.close_menu();
                }
                if i + 1 < self.bookmarks.len() && ui.add(crate::menu_icons::button("Ниже")).clicked() {
                    swap = Some((i, i + 1));
                    ui.close_menu();
                }
                if ui.add(crate::menu_icons::button("Убрать из закладок")).clicked() {
                    remove = Some(i);
                    ui.close_menu();
                }
            });
        }
        if let Some((a, b)) = swap {
            self.bookmarks.swap(a, b);
        }
        if let Some(i) = remove {
            self.bookmarks.remove(i);
        }
        if let Some(d) = go {
            self.go(d);
        }
    }

    fn toolbar_and_grid(&mut self, ui: &mut egui::Ui, h: f32) -> Option<Outcome> {
        let mut out = None;
        let b = Vec2::splat(22.0);
        ui.horizontal(|ui| {
            let up = self.parent_dir();
            if sai_ui::icon_button(ui, b, false, up.is_some(), tr("Вверх (Backspace)"), |p, r, c| sai_ui::glyph(p, r, c, "up")).clicked() {
                if let Some(p) = up {
                    self.go(p);
                }
            }
            if sai_ui::icon_button(ui, b, false, true, tr("Обновить"), |p, r, c| sai_ui::glyph(p, r, c, "cw")).clicked() {
                self.reload();
            }
            if self.mode != Mode::Browse {
                if sai_ui::icon_button(ui, b, false, true, tr("Новая папка"), |p, r, c| sai_ui::glyph(p, r, c, "new_folder")).clicked() {
                    self.new_folder = Some(tr("Новая папка").to_string());
                }
                let sel = self.selected.and_then(|i| self.items.get(i)).map(|it| it.path.clone());
                if sai_ui::icon_button(ui, b, false, sel.is_some(), tr("Переименовать"), |p, r, c| sai_ui::glyph(p, r, c, "pen")).clicked() {
                    if let Some(p) = &sel {
                        self.rename = Some((p.clone(), p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()));
                    }
                }
                if sai_ui::icon_button(ui, b, false, sel.is_some(), tr("Удалить"), |p, r, c| sai_ui::glyph(p, r, c, "delete")).clicked() {
                    self.delete_ask = sel;
                }
            }
            if !self.private_cache {
                let marked = self.bookmarks.contains(&self.dir);
                if sai_ui::icon_button(ui, b, marked, true, tr("Текущую папку — в закладки"), |p, r, c| {
                    p.text(r.center(), egui::Align2::CENTER_CENTER, "★", egui::FontId::proportional(15.0), c);
                })
                .clicked()
                {
                    if marked {
                        self.bookmarks.retain(|x| *x != self.dir);
                    } else {
                        self.bookmarks.push(self.dir.clone());
                    }
                }
            }
            let can_paste = self.clipboard.is_some();
            if sai_ui::icon_button(ui, b, false, can_paste, tr("Вставить"), |p, r, c| {
                let paste = crate::menu_icons::icon("Вставить").unwrap_or("?");
                p.text(r.center(), egui::Align2::CENTER_CENTER, paste, egui::FontId::proportional(r.height()), c);
            }).clicked() {
                let dir = self.dir.clone();
                self.paste_clipboard(&dir);
            }
            ui.add_space(8.0);
            ui.label(tr("Вид"));
            egui::ComboBox::from_id_salt("fv_view").selected_text(if self.view == 0 { tr("Миниатюры") } else { tr("Список") }).show_ui(ui, |ui| {
                ui.selectable_value(&mut self.view, 0, tr("Миниатюры"));
                ui.selectable_value(&mut self.view, 1, tr("Список"));
            });
            ui.label(tr("Порядок"));
            let names = [tr("Имя"), tr("Дата"), tr("Размер")];
            let before = self.sort;
            egui::ComboBox::from_id_salt("fv_sort").selected_text(names[self.sort as usize % 3]).show_ui(ui, |ui| {
                for (i, n) in names.iter().enumerate() {
                    ui.selectable_value(&mut self.sort, i as u8, *n);
                }
            });
            if before != self.sort {
                self.sort_items();
            }
        });
        egui::Frame::none().fill(sai_ui::gray(255)).stroke(egui::Stroke::new(1.0_f32, sai_ui::border())).show(ui, |ui| {
            egui::ScrollArea::vertical().id_salt("fv_grid").auto_shrink([false, false]).max_height(h - 34.0).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                if self.view == 0 {
                    let per_row = ((ui.available_width() / (CELL.x + 4.0)).floor() as usize).max(1);
                    let n = self.items.len();
                    for row in 0..n.div_ceil(per_row) {
                        ui.horizontal(|ui| {
                            for i in row * per_row..((row + 1) * per_row).min(n) {
                                if let Some(o) = self.cell(ui, i) {
                                    out = Some(o);
                                }
                            }
                        });
                    }
                } else {
                    for i in 0..self.items.len() {
                        if let Some(o) = self.list_row(ui, i) {
                            out = Some(o);
                        }
                    }
                }
                if self.items.is_empty() {
                    ui.weak(tr("Здесь нет рисунков"));
                }
            });
        });
        out
    }

    /// Нажатия по элементу: выбор, двойной щелчок, меню.
    fn item_input(&mut self, resp: &egui::Response, i: usize) -> Option<Outcome> {
        let mut out = None;
        if resp.clicked() || resp.secondary_clicked() {
            self.selected = Some(i);
            if self.mode == Mode::Save && !self.items[i].dir {
                self.name = self.items[i].name.clone();
                self.sync_format();
            }
        }
        if resp.double_clicked() {
            self.selected = Some(i);
            out = self.ok();
        }
        let path = self.items[i].path.clone();
        let dir = self.items[i].dir;
        let can_paste = self.clipboard.is_some();
        let paste_dir = if dir { path.clone() } else { self.dir.clone() };
        #[cfg(target_os = "android")]
        let can_transfer = self.import.is_none() && self.export.is_none();
        resp.context_menu(|ui| {
            if (dir || self.mode == Mode::Open)
                && ui.add(crate::menu_icons::button("Открыть")).clicked()
            {
                self.selected = Some(i);
                out = self.ok();
                ui.close_menu();
            }
            if ui.add(crate::menu_icons::button("Копировать")).clicked() {
                self.clipboard = Some(FileClipboard { path: path.clone(), cut: false });
                ui.close_menu();
            }
            if ui.add(crate::menu_icons::button("Вырезать")).clicked() {
                self.clipboard = Some(FileClipboard { path: path.clone(), cut: true });
                ui.close_menu();
            }
            if can_paste && ui.add(crate::menu_icons::button("Вставить")).clicked() {
                self.paste_clipboard(&paste_dir);
                ui.close_menu();
            }
            if self.mode != Mode::Browse || !dir {
                if ui.add(crate::menu_icons::button("Переименовать…")).clicked() {
                    self.rename = Some((path.clone(), path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()));
                    ui.close_menu();
                }
                if ui.add(crate::menu_icons::button("Удалить…")).clicked() {
                    self.delete_ask = Some(path.clone());
                    ui.close_menu();
                }
            }
            #[cfg(target_os = "android")]
            if !dir && !self.private_cache && ui.add_enabled(can_transfer, crate::menu_icons::button("Экспорт")).clicked() {
                let ctx = ui.ctx().clone();
                self.start_export(&path, &ctx);
                ui.close_menu();
            }
            if dir && ui.add(crate::menu_icons::button("В закладки")).clicked() {
                if !self.bookmarks.contains(&path) {
                    self.bookmarks.push(path.clone());
                }
                ui.close_menu();
            }
        });
        out
    }

    fn cell(&mut self, ui: &mut egui::Ui, i: usize) -> Option<Outcome> {
        let (rect, resp) = ui.allocate_exact_size(CELL, egui::Sense::click());
        let sel = self.selected == Some(i);
        let tex = if self.items[i].dir { None } else { self.thumb(ui.ctx(), i) };
        let it = &self.items[i];
        let p = ui.painter();
        if sel {
            p.rect_filled(rect, 0.0, sai_ui::select_bg());
            p.rect_stroke(rect, 0.0, egui::Stroke::new(1.0_f32, sai_ui::select_edge()));
        } else if resp.hovered() {
            p.rect_filled(rect, 0.0, sai_ui::gray(242));
        }
        let area = Rect::from_center_size(Pos2::new(rect.center().x, rect.top() + 8.0 + THUMB as f32 / 2.0), Vec2::splat(THUMB as f32));
        if it.dir {
            sai_ui::glyph(p, Rect::from_center_size(area.center(), Vec2::new(46.0, 38.0)), Color32::from_rgb(70, 110, 180), "new_folder");
        } else {
            // значок вида файла в углу, как у SAI
            // листок с загнутым углом
            let o = rect.min + Vec2::new(4.0, 4.0);
            let sheet = vec![o, o + Vec2::new(6.0, 0.0), o + Vec2::new(9.0, 3.0), o + Vec2::new(9.0, 12.0), o + Vec2::new(0.0, 12.0)];
            p.add(egui::Shape::closed_line(sheet, egui::Stroke::new(1.0_f32, sai_ui::dim())));
            p.line_segment([o + Vec2::new(6.0, 0.0), o + Vec2::new(6.0, 3.0)], egui::Stroke::new(1.0_f32, sai_ui::dim()));
            p.line_segment([o + Vec2::new(6.0, 3.0), o + Vec2::new(9.0, 3.0)], egui::Stroke::new(1.0_f32, sai_ui::dim()));
            match (&tex, self.thumbs.get(&it.path)) {
                (Some(t), _) => {
                    let size = ui.ctx().tex_manager().read().meta(*t).map(|m| m.size).unwrap_or([THUMB as usize; 2]);
                    let k = (THUMB as f32 / size[0].max(size[1]) as f32).min(1.0);
                    let r = Rect::from_center_size(area.center(), Vec2::new(size[0] as f32 * k, size[1] as f32 * k));
                    sai_ui::checker(p, r, 6.0);
                    p.image(*t, r, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                    p.rect_stroke(r, 0.0, egui::Stroke::new(1.0_f32, sai_ui::gray(200)));
                }
                (None, Some(Thumb::Failed)) => {
                    p.text(area.center(), egui::Align2::CENTER_CENTER, "ERROR", egui::FontId::proportional(12.0), Color32::from_rgb(220, 30, 60));
                }
                _ if paint_formats::preview::supported(&it.path) => {
                    p.text(area.center(), egui::Align2::CENTER_CENTER, "…", egui::FontId::proportional(16.0), sai_ui::dim());
                }
                _ => {}
            }
        }
        let galley = ui.painter().layout(it.name.clone(), egui::FontId::proportional(12.0), sai_ui::ink(), CELL.x - 8.0);
        let text_pos = Pos2::new(rect.center().x - galley.size().x / 2.0, area.bottom() + 6.0);
        ui.painter().with_clip_rect(rect).galley(text_pos, galley, sai_ui::ink());
        let resp = resp.on_hover_text(it.name.clone());
        self.item_input(&resp, i)
    }

    fn list_row(&mut self, ui: &mut egui::Ui, i: usize) -> Option<Outcome> {
        let it = &self.items[i];
        let when = it.modified.duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let text = if it.dir { format!("📁 {}", it.name) } else { format!("{}    {}    {}", it.name, human_size(it.size), date(when)) };
        let resp = ui.selectable_label(self.selected == Some(i), text);
        self.item_input(&resp, i)
    }

    /// Окна вопросов: новая папка, переименование, удаление, замена файла.
    fn dialogs(&mut self, ctx: &egui::Context) {
        if let Some(mut name) = self.new_folder.take() {
            let mut keep = true;
            egui::Window::new(tr("Новая папка")).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO).show_fitted(ctx, |ui| {
                let r = ui.text_edit_singleline(&mut name);
                r.request_focus();
                crate::dialog_actions(ui, |ui| {
                    if ui.button("OK").clicked() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        if !leaf_name(name.trim()) {
                            self.status = std::io::ErrorKind::InvalidInput.to_string();
                            return;
                        }
                        match std::fs::create_dir(self.dir.join(name.trim())) {
                            Ok(()) => self.reload(),
                            Err(e) => self.status = e.to_string(),
                        }
                        keep = false;
                    }
                    if ui.button(tr("Отмена")).clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        keep = false;
                    }
                });
            });
            if keep {
                self.new_folder = Some(name);
            }
        }
        if let Some((path, mut name)) = self.rename.take() {
            let mut keep = true;
            egui::Window::new(tr("Переименовать")).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO).show_fitted(ctx, |ui| {
                ui.text_edit_singleline(&mut name).request_focus();
                crate::dialog_actions(ui, |ui| {
                    if ui.button("OK").clicked() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        if !leaf_name(name.trim()) {
                            self.status = std::io::ErrorKind::InvalidInput.to_string();
                            return;
                        }
                        let to = path.with_file_name(name.trim());
                        if occupied(&to).unwrap_or(true) {
                            self.status = trf("Уже есть: {0}", &[&to.display()]);
                        } else if let Err(e) = std::fs::rename(&path, &to) {
                            self.status = e.to_string();
                        } else {
                            self.reload();
                        }
                        keep = false;
                    }
                    if ui.button(tr("Отмена")).clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        keep = false;
                    }
                });
            });
            if keep {
                self.rename = Some((path, name));
            }
        }
        if let Some(path) = self.delete_ask.clone() {
            egui::Window::new(tr("Удалить")).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO).show_fitted(ctx, |ui| {
                let msg = if cfg!(xdg) { tr("Переместить в корзину:") } else { tr("Удалить навсегда:") };
                ui.label(msg);
                ui.label(path.display().to_string());
                ui.horizontal(|ui| {
                    if ui.button(tr("Удалить")).clicked() {
                        match delete(&path) {
                            Ok(()) => self.reload(),
                            Err(e) => self.status = e,
                        }
                        self.delete_ask = None;
                    }
                    if ui.button(tr("Отмена")).clicked() {
                        self.delete_ask = None;
                    }
                });
            });
        }
        if self.overwrite_ask.is_some() {
            // ответ «да» отдаётся через `confirmed_overwrite`
        }
    }

    /// Окно «Заменить файл?» при сохранении; `Some` — ответ «да».
    pub fn overwrite_window(&mut self, ctx: &egui::Context) -> Option<Outcome> {
        let path = self.overwrite_ask.clone()?;
        let mut out = None;
        egui::Window::new(tr("Сохранить")).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO).show_fitted(ctx, |ui| {
            ui.label(trf("Файл уже есть: {0}. Заменить?", &[&path.display()]));
            ui.horizontal(|ui| {
                if ui.button(tr("Заменить")).clicked() {
                    out = Some(Outcome::Save(path.clone()));
                    self.overwrite_ask = None;
                }
                if ui.button(tr("Отмена")).clicked() {
                    self.overwrite_ask = None;
                }
            });
        });
        out
    }
}

/// Корни дерева: в Windows — диски, иначе `/` и домашняя папка.
fn in_scope(root: Option<&Path>, path: &Path) -> bool {
    let Some(root) = root else { return true };
    let Ok(root) = root.canonicalize() else { return false };
    path.canonicalize().is_ok_and(|p| p.starts_with(root))
}

/// Приватный временный каталог SAF; обычный FileViewer его скрывает.
#[cfg(target_os = "android")]
pub fn saf_cache_dir() -> Option<PathBuf> {
    let dir = std::env::temp_dir().join("GrazySAI-saf");
    Some(dir.canonicalize().unwrap_or(dir))
}

#[cfg(not(target_os = "android"))]
pub fn saf_cache_dir() -> Option<PathBuf> {
    None
}

fn is_hidden_cache(show_cache: bool, cache: Option<&Path>, path: &Path) -> bool {
    !show_cache && cache.is_some_and(|c| path.starts_with(c))
}

fn leaf_name(name: &str) -> bool {
    Path::new(name).file_name() == Some(std::ffi::OsStr::new(name))
}

// A dangling link occupies its name even when its target is missing.
fn occupied(path: &Path) -> Result<bool, String> {
    match path.symlink_metadata() {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.to_string()),
    }
}

/// Имя для импорта: сохраняем имя, а при совпадении добавляем « (2)», « (3)»…
fn unique_destination(dir: &Path, name: &std::ffi::OsStr) -> Result<PathBuf, String> {
    let Some(name) = Path::new(name).file_name() else { return Err("missing file name".into()); };
    let first = dir.join(name);
    if !occupied(&first)? {
        return Ok(first);
    }
    let stem = Path::new(name).file_stem().unwrap_or(name).to_string_lossy();
    let ext = Path::new(name).extension().map(|e| e.to_string_lossy().into_owned());
    for n in 2.. {
        let mut candidate = format!("{stem} ({n})");
        if let Some(ext) = &ext {
            candidate.push('.');
            candidate.push_str(ext);
        }
        let path = dir.join(candidate);
        if !occupied(&path)? {
            return Ok(path);
        }
    }
    unreachable!()
}

fn import_file(dir: &Path, src: &Path) -> Result<PathBuf, String> {
    let Some(name) = src.file_name() else { return Err("missing file name".to_string()) };
    let dest = unique_destination(dir, name)?;
    copy_path(src, &dest).map_err(|e| e.to_string())?;
    Ok(dest)
}

fn ensure_paste_target(src: &Path, dir: &Path) -> Result<(), String> {
    if src.is_symlink() { return Ok(()); }
    let src = src.canonicalize().map_err(|e| e.to_string())?;
    let dir = dir.canonicalize().map_err(|e| e.to_string())?;
    if src.is_dir() && dir.starts_with(&src) {
        return Err("cannot paste a directory into itself".to_string());
    }
    Ok(())
}

fn copy_path(src: &Path, dest: &Path) -> std::io::Result<()> {
    use std::fs;
    let meta = src.symlink_metadata()?;
    if meta.is_symlink() {
        #[cfg(unix)]
        return std::os::unix::fs::symlink(fs::read_link(src)?, dest);
        #[cfg(not(unix))]
        return Err(std::io::ErrorKind::Unsupported.into());
    }
    if meta.is_dir() {
        fs::create_dir(dest)?;
        let result = fs::read_dir(src).and_then(|mut entries| entries.try_for_each(|entry| {
            let entry = entry?;
            copy_path(&entry.path(), &dest.join(entry.file_name()))
        }));
        if result.is_err() {
            let _ = fs::remove_dir_all(dest);
        }
        return result;
    }
    if !meta.is_file() {
        return Err(std::io::ErrorKind::Unsupported.into());
    }
    let mut input = fs::File::open(src)?;
    let mut output = fs::File::create_new(dest)?;
    let result = std::io::copy(&mut input, &mut output)
        .and_then(|_| output.set_permissions(meta.permissions()));
    drop(output);
    if result.is_err() {
        let _ = fs::remove_file(dest);
    }
    result
}

fn copy_into(src: &Path, dir: &Path) -> Result<PathBuf, String> {
    ensure_paste_target(src, dir)?;
    let Some(name) = src.file_name() else { return Err("missing file name".to_string()) };
    let dest = unique_destination(dir, name)?;
    copy_path(src, &dest).map_err(|e| e.to_string())?;
    Ok(dest)
}

fn move_into(src: &Path, dir: &Path) -> Result<PathBuf, String> {
    ensure_paste_target(src, dir)?;
    let Some(name) = src.file_name() else { return Err("missing file name".to_string()) };
    if src.parent().and_then(|p| p.canonicalize().ok()).is_some_and(|p| dir.canonicalize().ok() == Some(p)) {
        return Ok(src.to_owned());
    }
    let dest = unique_destination(dir, name)?;
    match std::fs::rename(src, &dest) {
        Ok(()) => return Ok(dest),
        Err(e) if e.kind() == std::io::ErrorKind::CrossesDevices => {}
        Err(e) => return Err(e.to_string()),
    }
    copy_path(src, &dest).map_err(|e| e.to_string())?;
    let removed = if !src.is_symlink() && src.is_dir() { std::fs::remove_dir_all(src) } else { std::fs::remove_file(src) };
    if let Err(e) = removed {
        return Err(format!("copied to {}, but could not remove source: {e}", dest.display()));
    }
    Ok(dest)
}

#[cfg(target_os = "android")]
fn export_file(src: &Path, dest: &Path) -> Result<(), String> {
    let same = src.canonicalize().ok() == dest.canonicalize().ok();
    if !same {
        std::fs::copy(src, dest).map_err(|e| e.to_string())?;
    }
    files::saf_flush(dest)
}

#[cfg(target_os = "android")]
fn viewer_root() -> Option<PathBuf> {
    let home = home();
    // На Android дерево и навигация начинаются с приватного files/, а не с /
    Some(home.canonicalize().unwrap_or(home))
}

#[cfg(not(target_os = "android"))]
fn viewer_root() -> Option<PathBuf> {
    None
}

fn roots() -> Vec<PathBuf> {
    if let Some(root) = viewer_root() {
        vec![root]
    } else if cfg!(windows) {
        (b'A'..=b'Z').map(|c| PathBuf::from(format!("{}:\\", c as char))).filter(|p| p.exists()).collect()
    } else {
        vec![PathBuf::from("/")]
    }
}

pub fn home() -> PathBuf {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/"))
}

fn human_size(n: u64) -> String {
    match n {
        0..=1023 => format!("{n} B"),
        1024..=1_048_575 => format!("{:.1} KB", n as f64 / 1024.0),
        _ => format!("{:.1} MB", n as f64 / 1_048_576.0),
    }
}

/// Дата UTC: ГГГГ-ММ-ДД ЧЧ:ММ:СС (без сторонних библиотек).
pub(super) fn date(secs: u64) -> String {
    let days = (secs / 86400) as i64;
    let (y, m, d) = civil(days);
    let s = secs % 86400;
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

/// Дни от 1970-01-01 → год, месяц, день (алгоритм Хиннанта).
fn civil(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + (m <= 2) as i64, m, d)
}

/// Удалить: в Linux — в корзину рабочего стола (freedesktop.org Trash), иначе — насовсем.
fn delete(path: &Path) -> Result<(), String> {
    #[cfg(xdg)]
    {
        let base = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".local/share")).join("Trash");
        delete_to_trash(path, &base)
    }
    #[cfg(not(xdg))]
    {
        let r = if path.is_dir() { std::fs::remove_dir_all(path) } else { std::fs::remove_file(path) };
        r.map_err(|e: std::io::Error| e.to_string())
    }
}

/// Переместить файл в корзину `base` (freedesktop.org: `files/` + `info/*.trashinfo`).
/// Корзина передаётся аргументом: тесты не переписывают `XDG_DATA_HOME` через
/// `set_var` — это гонка с getenv других потоков (glibc освобождает строку
/// environ во время обхода — intermittent SIGSEGV всего набора тестов).
#[cfg(xdg)]
fn delete_to_trash(path: &Path, base: &Path) -> Result<(), String> {
    let (files, info) = (base.join("files"), base.join("info"));
    std::fs::create_dir_all(&files).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&info).map_err(|e| e.to_string())?;
    let name = path.file_name().ok_or("нет имени")?.to_string_lossy().into_owned();
    let mut target = name.clone();
    let mut n = 1;
    while occupied(&files.join(&target))? || occupied(&info.join(format!("{target}.trashinfo")))? {
        n += 1;
        target = format!("{name}.{n}");
    }
    let abs = std::path::absolute(path).map_err(|e| e.to_string())?;
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let when = date(now).replace(' ', "T");
    let enc: String = abs.as_os_str().as_encoded_bytes().iter().copied().map(|b| if b.is_ascii_alphanumeric() || b"/-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
    use std::io::Write;
    let record = info.join(format!("{target}.trashinfo"));
    let mut out = std::fs::File::create_new(&record).map_err(|e| e.to_string())?;
    let written = writeln!(out, "[Trash Info]\nPath={enc}\nDeletionDate={when}").and_then(|_| out.sync_all());
    drop(out);
    if let Err(e) = written.and_then(|_| std::fs::rename(path, files.join(&target))) {
        let _ = std::fs::remove_file(record);
        return Err(trf("Не удалось переместить в корзину: {0}", &[&e]));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selected_format_replaces_only_a_known_suffix() {
        let psd = save_format("file.psd").unwrap();
        assert_eq!(save_name("art.v2.SAI2", psd), "art.v2.psd");
        assert_eq!(save_name("art.PSD", psd), "art.PSD");
        assert_eq!(save_name("art.v2", psd), "art.v2.psd");
        assert_eq!(save_name("art", psd), "art.psd");
    }

    /// В Linux удаление — в корзину по freedesktop.org: файл в `Trash/files`, рядом `.trashinfo`.
    /// Корзина передаётся аргументом: `set_var("XDG_DATA_HOME")` в тестах гоняется с getenv
    /// других потоков набора (glibc освобождает environ во время обхода) — intermittent SIGSEGV.
    #[cfg(xdg)]
    #[test]
    fn deleting_moves_to_the_trash() {
        let d = std::env::temp_dir().join(format!("grazysai-trash-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("рисунок 1.png");
        std::fs::write(&f, b"x").unwrap();
        delete_to_trash(&f, &d.join("data/Trash")).unwrap();
        assert!(!f.exists());
        let trash = d.join("data/Trash");
        assert!(trash.join("files/рисунок 1.png").exists());
        let info = std::fs::read_to_string(trash.join("info/рисунок 1.png.trashinfo")).unwrap();
        assert!(info.starts_with("[Trash Info]\nPath=/") && info.contains("%20"), "{info}");
        std::fs::remove_dir_all(d).ok();
    }

    /// Двойной щелчок по папке приходит посреди отрисовки сетки: после `ok()` обработчик ещё
    /// читает `items[i]`, а сетка — остальные ячейки. Переход не должен менять список до конца
    /// кадра, иначе вход в папку, где элементов меньше, ронял программу.
    #[test]
    fn entering_a_folder_keeps_items_until_the_frame_ends() {
        let d = std::env::temp_dir().join(format!("grazysai-fv-{}", std::process::id()));
        let sub = d.join("пустая папка");
        std::fs::create_dir_all(&sub).unwrap();
        for n in ["1.png", "2.png", "3.png"] {
            std::fs::write(d.join(n), b"x").unwrap();
        }
        let mut v = FileViewer::new(Mode::Open, d.clone(), String::new(), Vec::new());
        v.all_files = true;
        v.reload();
        let i = v.items.iter().position(|it| it.dir).unwrap();
        let n = v.items.len();
        v.selected = Some(i);
        assert!(v.ok().is_none());
        assert!(v.items.get(i).is_some() && v.items.len() == n, "список сменился посреди кадра");
        v.apply_pending();
        assert_eq!(v.dir, sub);
        assert!(v.items.is_empty());
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn saved_sort_applies_to_first_listing_and_follows_selection() {
        let root = std::env::temp_dir().join(format!("gs-view-sort-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        std::fs::write(root.join("a.png"), b"x").unwrap();
        std::fs::write(root.join("b.png"), b"larger").unwrap();
        let mut v = FileViewer::new(Mode::Browse, root.clone(), String::new(), Vec::new());
        v.selected = Some(0);
        v.restore_view((1, 2));
        assert_eq!(v.items[0].name, "b.png");
        assert_eq!(v.items[v.selected.unwrap()].name, "a.png");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn refreshed_view_rejects_old_thumbnail_for_same_path() {
        let root = std::env::temp_dir().join(format!("gs-view-late-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let path = root.join("same.png");
        std::fs::write(&path, b"x").unwrap();
        let mut v = FileViewer::new(Mode::Browse, root.clone(), String::new(), Vec::new());
        let (tx, rx) = mpsc::channel();
        v.rx = rx;
        let old = v.generation;
        v.reload();
        v.thumbs.insert(path.clone(), Thumb::Loading);
        let ctx = egui::Context::default();
        tx.send((old, path.clone(), None)).unwrap();
        v.take_ready(&ctx);
        assert!(matches!(v.thumbs.get(&path), Some(Thumb::Loading)));
        tx.send((v.generation, path.clone(), None)).unwrap();
        v.take_ready(&ctx);
        assert!(matches!(v.thumbs.get(&path), Some(Thumb::Failed)));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn reload_follows_selected_path_and_drops_cancelled_thumbnails() {
        let root = std::env::temp_dir().join(format!("gs-view-refresh-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let chosen = root.join("b.png");
        std::fs::write(&chosen, b"b").unwrap();
        std::fs::write(root.join("c.png"), b"c").unwrap();
        let mut v = FileViewer::new(Mode::Browse, root.clone(), String::new(), Vec::new());
        v.selected = Some(0);
        v.thumbs.insert(chosen.clone(), Thumb::Loading);
        std::fs::create_dir(root.join("folder")).unwrap();
        v.reload();
        let selected = v.items[v.selected.unwrap()].path.clone();
        let loading = v.thumbs.contains_key(&chosen);
        std::fs::remove_file(&chosen).unwrap();
        v.reload();
        std::fs::remove_dir_all(root).unwrap();
        assert_eq!(selected, chosen);
        assert!(v.selected.is_none());
        assert!(!loading);
    }

    #[test]
    fn browse_mode_shows_all_files_and_never_opens_a_file() {
        let d = std::env::temp_dir().join(format!("grazysai-fv-browse-{}", std::process::id()));
        let sub = d.join("sub");
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::write(d.join("plugin.gsplugin"), b"x").unwrap();
        let mut v = FileViewer::new(Mode::Browse, d.clone(), String::new(), Vec::new());
        v.reload();
        let file = v.items.iter().position(|it| it.name == "plugin.gsplugin").unwrap();
        v.selected = Some(file);
        assert!(v.ok().is_none(), "browse mode must not open a plugin file");
        let dir = v.items.iter().position(|it| it.dir).unwrap();
        v.selected = Some(dir);
        assert!(v.ok().is_none());
        assert_eq!(v.pending_dir.as_deref(), Some(sub.as_path()));
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn scoped_viewer_cannot_go_above_its_root() {
        let d = std::env::temp_dir().join(format!("grazysai-fv-scope-{}", std::process::id()));
        let root = d.join("files");
        let plugins = root.join("GrazySAI").join("plugins");
        let outside = d.join("outside");
        std::fs::create_dir_all(&plugins).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        let root = root.canonicalize().unwrap();
        let outside = outside.canonicalize().unwrap();
        let mut v = FileViewer::new(Mode::Browse, plugins.clone(), String::new(), Vec::new());
        v.root = Some(root.clone());
        v.go(plugins.clone());
        assert_eq!(v.dir, plugins.canonicalize().unwrap());
        v.go(root.clone());
        assert!(v.parent_dir().is_none());
        v.go(outside.clone());
        assert_eq!(v.dir, root);
        assert!(v.in_root(&root));
        assert!(!v.in_root(&outside));
        assert!(!in_scope(Some(&root), &outside));
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn importing_a_file_copies_it_into_the_browsed_directory() {
        let d = std::env::temp_dir().join(format!("grazysai-fv-import-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let src = d.join("source.gsplugin");
        std::fs::write(&src, b"plugin payload").unwrap();
        let dir = d.join("plugins");
        std::fs::create_dir_all(&dir).unwrap();
        let first = import_file(&dir, &src).unwrap();
        assert_eq!(first, dir.join("source.gsplugin"));
        assert_eq!(std::fs::read(&first).unwrap(), b"plugin payload");
        let second = import_file(&dir, &src).unwrap();
        assert_eq!(second, dir.join("source (2).gsplugin"));
        assert_eq!(std::fs::read(&first).unwrap(), b"plugin payload");
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    #[cfg(target_os = "android")]
    fn exporting_a_file_copies_it_to_the_chosen_destination() {
        let d = std::env::temp_dir().join(format!("grazysai-fv-export-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let src = d.join("plugin.gsplugin");
        let dest = d.join("exported.gsplugin");
        std::fs::write(&src, b"plugin payload").unwrap();
        export_file(&src, &dest).unwrap();
        assert_eq!(std::fs::read(&dest).unwrap(), b"plugin payload");
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn private_saf_cache_is_hidden_unless_browsing_cache() {
        let cache = PathBuf::from("/private/GrazySAI/cache/GrazySAI-saf");
        assert!(is_hidden_cache(false, Some(&cache), &cache));
        assert!(is_hidden_cache(false, Some(&cache), &cache.join("drawing.sai2")));
        assert!(!is_hidden_cache(true, Some(&cache), &cache.join("drawing.sai2")));
        assert!(!is_hidden_cache(false, Some(&cache), &cache.parent().unwrap().join("cache")));
    }

    #[test]
    fn viewer_names_stay_inside_the_selected_folder() {
        for name in ["", ".", "..", "../a", "/tmp/file", "folder/name", "folder/"] {
            assert!(!leaf_name(name));
        }
        assert!(leaf_name("Рисунок 1.sai2"));
    }

    #[cfg(unix)]
    #[test]
    fn paste_preserves_links_and_cleans_up_failed_copies() {
        use std::fs;
        use std::os::unix::{fs::symlink, net::UnixListener};
        let root = std::env::temp_dir().join(format!("gs-links-{}", std::process::id()));
        let src = root.join("src");
        let dst = root.join("dst");
        fs::create_dir(&root).unwrap();
        fs::create_dir(&src).unwrap();
        fs::create_dir(&dst).unwrap();
        symlink(".", src.join("loop")).unwrap();
        symlink("missing", dst.join("src")).unwrap();
        let copy = copy_into(&src, &dst).unwrap();
        assert_eq!(copy, dst.join("src (2)"));
        assert_eq!(fs::read_link(copy.join("loop")).unwrap(), Path::new("."));
        assert!(!dst.join("missing").exists());
        assert_eq!(move_into(&src, &root).unwrap(), src);
        let socket = UnixListener::bind(src.join("socket")).unwrap();
        assert!(copy_into(&src, &dst).is_err());
        assert!(!dst.join("src (3)").exists());
        assert!(src.join("socket").exists());
        drop(socket);
        let original = src.join("file");
        fs::write(&original, b"original").unwrap();
        let other = dst.join("file");
        fs::write(&other, b"other").unwrap();
        assert!(copy_path(&original, &other).is_err());
        assert_eq!(fs::read(other).unwrap(), b"other");
        fs::remove_dir_all(root).unwrap();
    }

    #[cfg(xdg)]
    #[test]
    fn trash_records_link_path_even_for_dangling_links() {
        use std::fs;
        let root = std::env::temp_dir().join(format!("gs-link-trash-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let link = root.join("alias");
        std::os::unix::fs::symlink("missing", &link).unwrap();
        delete_to_trash(&link, &root.join("trash")).unwrap();
        let info = fs::read_to_string(root.join("trash/info/alias.trashinfo")).unwrap();
        assert!(info.contains("/alias\n"));
        assert_eq!(fs::read_link(root.join("trash/files/alias")).unwrap(), Path::new("missing"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn copying_and_moving_files_does_not_overwrite() {
        let d = std::env::temp_dir().join(format!("grazysai-fv-paste-{}", std::process::id()));
        let src = d.join("source.txt");
        let target = d.join("target");
        std::fs::create_dir_all(&target).unwrap();
        std::fs::write(&src, b"rescue me").unwrap();
        let first = copy_into(&src, &target).unwrap();
        assert_eq!(first, target.join("source.txt"));
        assert_eq!(std::fs::read(&first).unwrap(), b"rescue me");
        let second = copy_into(&src, &target).unwrap();
        assert_eq!(second, target.join("source (2).txt"));
        assert!(src.exists(), "copy must not remove the source");
        let moved = move_into(&src, &target).unwrap();
        assert_eq!(moved, target.join("source (3).txt"));
        assert!(!src.exists());
        assert_eq!(std::fs::read(&moved).unwrap(), b"rescue me");
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn copying_directories_preserves_children_and_blocks_recursion() {
        let d = std::env::temp_dir().join(format!("grazysai-fv-paste-dir-{}", std::process::id()));
        let src = d.join("source");
        let target = d.join("target");
        std::fs::create_dir_all(src.join("nested")).unwrap();
        std::fs::create_dir_all(&target).unwrap();
        std::fs::write(src.join("nested/file.txt"), b"payload").unwrap();
        let copied = copy_into(&src, &target).unwrap();
        assert_eq!(std::fs::read(copied.join("nested/file.txt")).unwrap(), b"payload");
        assert!(src.exists());
        let inside = src.join("dest");
        std::fs::create_dir_all(&inside).unwrap();
        assert!(copy_into(&src, &inside).is_err());
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn dates_are_civil() {
        assert_eq!(date(0), "1970-01-01 00:00:00");
        assert_eq!(date(1_760_000_000), "2025-10-09 08:53:20");
    }
}
