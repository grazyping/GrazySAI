//! GrazySAI-Convert — перевод рисунков и моделей 3D из формата в формат, пачкой.
//! Окно: перетащить файлы, выбрать форматы, «Преобразовать». Без окна:
//! `GrazySAI-Convert --to psd [--out ПАПКА] ФАЙЛЫ…` (и `--to glb` / `--to obj` для моделей).

#![cfg_attr(windows, windows_subsystem = "windows")]

#[allow(
    dead_code,
    reason = "модуль общий с GrazySAI, конвертер берёт из него часть"
)]
#[path = "../../paint-app/src/i18n.rs"]
mod i18n;

use eframe::egui;
use i18n::{tr, trf};
use std::collections::HashSet;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};

/// Во что переводятся рисунки (со слоями — первые четыре) и модели.
const PICTURE_OUT: [&str; 11] = [
    "sai2", "psd", "psb", "ora", "png", "jpg", "webp", "tiff", "bmp", "tga", "qoi",
];
use paint_3d::MODEL_OUT;
mod split;

fn clip_target(mode: usize, picture: &'static str, model: &'static str) -> &'static str {
    match mode {
        0 => "split",
        1 => "layers",
        2 => "models",
        3 => picture,
        _ => model,
    }
}

fn run_job(src: &Path, dst: &Path, used: &HashSet<PathBuf>, picture: &str, model: &str) -> Result<Vec<String>, String> {
    if matches!(ext(dst).as_str(), "split" | "layers" | "models") {
        return std::panic::catch_unwind(|| split::run(src, dst, picture, model))
            .unwrap_or_else(|_| Err(tr("сбой при разборе файла").into()));
    }
    convert(src, dst, used)
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Picture,
    Model,
    Clip,
}

fn ext(p: &Path) -> String {
    p.extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
}

fn kind(p: &Path) -> Option<Kind> {
    if ext(p) == "clip" {
        Some(Kind::Clip)
    } else if paint_formats::convert::can_read(p) {
        Some(Kind::Picture)
    } else if paint_3d::MODEL_EXTS.contains(&ext(p).as_str()) {
        Some(Kind::Model)
    } else {
        None
    }
}

/// Куда писать: в папку `out` или рядом с исходным, с новым расширением; исходный файл не
/// затирается никогда — при совпадении имени к нему добавляется «-converted».
fn out_path(src: &Path, out: Option<&Path>, to: &str) -> PathBuf {
    let stem = src
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "file".into());
    let dir = out
        .map(Path::to_path_buf)
        .or_else(|| src.parent().map(Path::to_path_buf))
        .unwrap_or_default();
    let p = dir.join(format!("{stem}.{to}"));
    if same_file(&p, src) {
        dir.join(format!("{stem}-converted.{to}"))
    } else {
        p
    }
}

// Резервируем все входы до первой записи. У ещё не созданных файлов
// приводим к общему пути хотя бы каталог (включая симлинки и «.»).
fn path_key(path: &Path) -> PathBuf {
    let key = path.canonicalize().unwrap_or_else(|_| {
        let dir = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
        dir.canonicalize().unwrap_or_else(|_| dir.to_owned()).join(path.file_name().unwrap_or_default())
    });
    #[cfg(windows)]
    let key = PathBuf::from(key.to_string_lossy().to_lowercase());
    key
}

fn unique(dst: PathBuf, used: &mut HashSet<PathBuf>) -> PathBuf {
    let mut p = dst.clone();
    let mut n = 2;
    while p.symlink_metadata().is_ok() || !used.insert(path_key(&p)) {
        let stem = dst.file_stem().unwrap_or_default().to_string_lossy();
        p = dst.with_file_name(format!("{stem}-{n}.{}", ext(&dst)));
        n += 1;
    }
    p
}

fn same_file(a: &Path, b: &Path) -> bool {
    path_key(a) == path_key(b)
}

fn save_model(model: &paint_3d::Model, dst: &Path, reserved: &HashSet<PathBuf>) -> Result<Vec<String>, String> {
    let to = ext(dst);
    if !MODEL_OUT.contains(&to.as_str()) {
        return Err(trf("модель нельзя записать в .{0}", &[&to]));
    }
    let mut notes = vec![tr("модель — в позе покоя: анимации не переносятся").to_string()];
    let stem = dst.file_stem().unwrap_or_default().to_string_lossy();
    let mut base = stem.to_string();
    if to == "obj" {
        let occupied = |name: String| {
            let path = dst.with_file_name(name);
            path.symlink_metadata().is_ok() || reserved.contains(&path_key(&path))
        };
        for n in 2.. {
            let safe = paint_3d::export::obj_stem(&base);
            if !occupied(format!("{safe}.mtl"))
                && !(0..model.images.len()).any(|i| occupied(format!("{safe}_tex{i}.png"))) {
                break;
            }
            base = format!("{stem}-{n}");
        }
    }
    let files = paint_3d::export::encode(model, &to, &base).map_err(|e| e.to_string())?;
    paint_formats::model_convert::write_new(dst, &files)?;
    if !matches!(to.as_str(), "glb" | "gltf") {
        notes.push(tr(if to == "obj" { "в OBJ нет скелета и морфов — записана только сетка" } else { "Только геометрия без материалов и скелета" }).into());
    }
    Ok(notes)
}

fn save_picture(doc: &paint_core::Document, dst: &Path, options: paint_formats::psd::SaveOptions) -> Result<(), String> {
    write_new_picture(dst, || paint_formats::convert::save(doc, dst, options))
}

/// Planning a batch does not reserve names against other processes. Reserve
/// the final path exclusively before the encoder atomically replaces it.
fn write_new_picture(dst: &Path, write: impl FnOnce() -> Result<(), Box<dyn std::error::Error>>) -> Result<(), String> {
    struct Reservation<'a>(Option<&'a Path>);
    impl Drop for Reservation<'_> {
        fn drop(&mut self) {
            if let Some(path) = self.0 {
                let _ = std::fs::remove_file(path);
            }
        }
    }
    std::fs::File::create_new(dst).map_err(|e| format!("{} — {e}", dst.display()))?;
    let mut reservation = Reservation(Some(dst));
    write().map_err(|e| format!("{} — {e}", dst.display()))?;
    reservation.0 = None;
    Ok(())
}

/// Один файл: заметки о приближённом или ошибка. Сбой внутри чтения чужого файла не роняет
/// всю пачку.
fn convert(src: &Path, dst: &Path, reserved: &HashSet<PathBuf>) -> Result<Vec<String>, String> {
    if same_file(src, dst) {
        return Err(tr("файл не может заменить сам себя").into());
    }
    let to = ext(dst);
    let job = || -> Result<Vec<String>, String> {
        match kind(src) {
            Some(Kind::Clip) if MODEL_OUT.contains(&to.as_str()) => {
                let model = paint_formats::model_convert::load(src)?;
                save_model(&model, dst, reserved)
            }
            Some(Kind::Picture | Kind::Clip) => {
                if !PICTURE_OUT.contains(&to.as_str()) {
                    return Err(trf("рисунок нельзя записать в .{0}", &[&to]));
                }
                let raster = paint_core::io::IMAGE_EXTS.contains(&ext(src).as_str());
                if raster && paint_core::io::IMAGE_EXTS.contains(&to.as_str()) {
                    // Flattening a document discards hidden RGB and rounds low-alpha colors.
                    let (w, h, rgba) = paint_core::io::load_image(src).map_err(|e| e.to_string())?;
                    write_new_picture(dst, || paint_core::io::save_image(dst, w, h, &rgba))?;
                    return Ok(Vec::new());
                }
                let (mut doc, notes) = paint_formats::convert::load(src).map_err(|e| e.to_string())?;
                // Raster files have no paper layer. Keep the editor default out of the export.
                if raster {
                    doc.background = None;
                }
                let options = paint_formats::psd::SaveOptions { exact: true, ..Default::default() };
                save_picture(&doc, dst, options)?;
                Ok(notes)
            }
            Some(Kind::Model) => {
                let model = paint_formats::model_convert::load(src)?;
                save_model(&model, dst, reserved)
            }
            None => Err(trf("формат .{0} не читается", &[&ext(src)])),
        }
    };
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(job))
        .unwrap_or_else(|_| Err(tr("сбой при разборе файла").into()))
}

/// Куда писать отчёт без окна. Программа для Windows собрана оконной: своей консоли у неё нет,
/// поэтому — консоль, из которой её запустили (`CONOUT$` после AttachConsole).
fn console() -> Box<dyn std::io::Write> {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn AttachConsole(pid: u32) -> i32;
        }
        // SAFETY: AttachConsole принимает только число (ATTACH_PARENT_PROCESS = u32::MAX), ни на
        // какую память не ссылается; при отказе возвращает 0, и тогда пишем как обычно.
        if unsafe { AttachConsole(u32::MAX) } != 0 {
            if let Ok(f) = std::fs::OpenOptions::new().write(true).open("CONOUT$") {
                return Box::new(f);
            }
        }
    }
    Box::new(std::io::stdout())
}

/// Без окна: `--to ФОРМАТ [--out ПАПКА] ФАЙЛЫ…`. Код выхода 1, если что-то не вышло.
fn cli(args: &[String]) -> i32 {
    let mut con = console();
    let (mut to, mut out, mut files) = (None, None, Vec::new());
    let (mut picture, mut model) = ("png".to_string(), "obj".to_string());
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--to" | "--picture" | "--model" => {
                let Some(value) = it.next() else { return 2 };
                let format = value.trim_start_matches('.').to_ascii_lowercase();
                match a.as_str() {
                    "--picture" => picture = format,
                    "--model" => model = format,
                    _ => to = Some(format),
                }
            }
            "--out" => {
                let Some(folder) = it.next().filter(|s| !s.is_empty() && !s.starts_with("--")) else { return 2 };
                out = Some(PathBuf::from(folder));
            }
            "--" => { files.extend(it.map(PathBuf::from)); break; }
            _ if a.starts_with("--") => { let _ = writeln!(con, "{a} ?"); return 2; }
            _ => files.push(PathBuf::from(a)),
        }
    }
    let Some(to) = to else {
        let _ = writeln!(con, "--to ?");
        return 2;
    };
    if files.is_empty()
        || !(matches!(to.as_str(), "split" | "layers" | "models")
            || PICTURE_OUT.contains(&to.as_str()) || MODEL_OUT.contains(&to.as_str()))
        || !PICTURE_OUT.contains(&picture.as_str()) || !MODEL_OUT.contains(&model.as_str())
    {
        let _ = writeln!(con, "--to {to} --picture {picture} --model {model} ?");
        return 2;
    }
    if let Some(folder) = &out {
        if let Err(error) = std::fs::create_dir_all(folder) {
            let _ = writeln!(con, "{} — {error}", folder.display());
            return 1;
        }
    }
    let mut failed = false;
    let mut used = files.iter().map(|p| path_key(p)).collect();
    let targets: Vec<_> = files.iter()
        .map(|src| unique(out_path(src, out.as_deref(), &to), &mut used))
        .collect();
    for (src, dst) in files.iter().zip(targets) {
        match run_job(src, &dst, &used, &picture, &model) {
            Ok(notes) => {
                let _ = writeln!(con, "{} → {}", src.display(), dst.display());
                for n in notes {
                    let _ = writeln!(con, "  {n}");
                }
            }
            Err(e) => {
                failed = true;
                let _ = writeln!(con, "{}: {e}", src.display());
            }
        }
    }
    i32::from(failed)
}

struct Item {
    path: PathBuf,
    kind: Kind,
    /// Итог: `None` — ещё не делали.
    done: Option<Result<String, String>>,
}

struct App {
    items: Vec<Item>,
    picture_to: usize,
    model_to: usize,
    clip_to: usize,
    out: Option<PathBuf>,
    work: Option<Receiver<(usize, Result<String, String>)>>,
    /// Во время работы перетаскивание только дописывает строки за этой границей.
    batch_end: usize,
    picked: Option<Receiver<Vec<PathBuf>>>,
    folder: Option<Receiver<Option<PathBuf>>>,
    skipped: Vec<PathBuf>,
}

impl App {
    fn new() -> Self {
        Self {
            items: Vec::new(),
            picture_to: 4,
            model_to: 1,
            clip_to: 0,
            out: None,
            work: None,
            batch_end: 0,
            picked: None,
            folder: None,
            skipped: Vec::new(),
        }
    }

    fn add(&mut self, paths: impl IntoIterator<Item = PathBuf>) {
        for p in paths {
            if self.items.iter().any(|i| i.path == p) {
                continue;
            }
            match kind(&p) {
                Some(k) => self.items.push(Item {
                    path: p,
                    kind: k,
                    done: None,
                }),
                None if !self.skipped.contains(&p) => self.skipped.push(p),
                None => {}
            }
        }
    }

    fn ready(&self) -> bool {
        self.work.is_none() && self.folder.is_none() && self.picked.is_none()
    }

    fn poll_dialogs(&mut self) {
        fn poll<T>(slot: &mut Option<Receiver<T>>) -> Option<T> {
            let result = slot.as_ref()?.try_recv();
            if matches!(result, Err(std::sync::mpsc::TryRecvError::Empty)) {
                return None;
            }
            *slot = None;
            result.ok()
        }

        if let Some(paths) = poll(&mut self.picked) {
            self.add(paths);
        }
        if let Some(Some(folder)) = poll(&mut self.folder) {
            self.out = Some(folder);
        }
    }

    fn poll_work(&mut self) {
        if let Some(rx) = &self.work {
            loop {
                let (i, r) = match rx.try_recv() {
                    Ok(result) => result,
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        self.work = None;
                        if self.batch_end < self.items.len() {
                            self.start_batch(self.batch_end);
                        }
                        break;
                    }
                };
                if let Some(it) = self.items.get_mut(i) {
                    it.done = Some(r);
                }
            }
        }
    }

    fn start(&mut self) {
        if !self.ready() || self.items.is_empty() {
            return;
        }
        self.start_batch(0);
    }

    fn start_batch(&mut self, first: usize) {
        self.batch_end = self.items.len();
        let (tx, rx) = channel();
        let mut used = self.items.iter().map(|item| path_key(&item.path)).collect();
        let (picture, model) = (PICTURE_OUT[self.picture_to], MODEL_OUT[self.model_to]);
        let jobs: Vec<(usize, PathBuf, PathBuf)> = self
            .items
            .iter()
            .enumerate()
            .skip(first)
            .map(|(i, it)| {
                let to = match it.kind {
                    Kind::Picture => PICTURE_OUT[self.picture_to],
                    Kind::Model => MODEL_OUT[self.model_to],
                    Kind::Clip => clip_target(self.clip_to, picture, model),
                };
                (
                    i,
                    it.path.clone(),
                    unique(out_path(&it.path, self.out.as_deref(), to), &mut used),
                )
            })
            .collect();
        for it in &mut self.items[first..] {
            it.done = None;
        }
        std::thread::spawn(move || {
            for (i, src, dst) in jobs {
                let r = run_job(&src, &dst, &used, picture, model).map(|notes| {
                    let mut s = dst.display().to_string();
                    for n in notes {
                        s.push_str("; ");
                        s.push_str(&n);
                    }
                    s
                });
                if tx.send((i, r)).is_err() {
                    break;
                }
            }
        });
        self.work = Some(rx);
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        self.add(dropped);
        self.poll_dialogs();
        if self.picked.is_some() || self.folder.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
        }
        self.poll_work();
        if self.work.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        egui::TopBottomPanel::top("opts").show(ctx, |ui| {
            let busy = self.work.is_some();
            if !self.ready() {
                ui.disable();
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if ui.add_enabled(self.picked.is_none(), egui::Button::new(tr("Добавить файлы…"))).clicked() {
                    let (tx, rx) = channel();
                    std::thread::spawn(move || {
                        let _ = tx.send(rfd::FileDialog::new().pick_files().unwrap_or_default());
                    });
                    self.picked = Some(rx);
                }
                if ui.add_enabled(!busy, egui::Button::new(tr("Очистить список"))).clicked() {
                    self.items.clear();
                    self.skipped.clear();
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.label(tr("Рисунки в"));
                egui::ComboBox::from_id_salt("pic").selected_text(PICTURE_OUT[self.picture_to]).show_index(ui, &mut self.picture_to, PICTURE_OUT.len(), |i| PICTURE_OUT[i].to_string());
                ui.label(tr("Модели 3D в"));
                egui::ComboBox::from_id_salt("model").selected_text(MODEL_OUT[self.model_to]).show_index(ui, &mut self.model_to, MODEL_OUT.len(), |i| MODEL_OUT[i].to_string());
            });
            ui.horizontal_wrapped(|ui| {
                ui.label(".clip →");
                let choices = [
                    tr("Отдельные слои и 3D-модели"),
                    tr("Каждый слой отдельно"),
                    tr("Каждая 3D-модель отдельно"),
                    tr("Весь рисунок"),
                    tr("Единая 3D-сцена"),
                ];
                egui::ComboBox::from_id_salt("clip").selected_text(choices[self.clip_to]).show_index(ui, &mut self.clip_to, choices.len(), |i| choices[i]);
                let pic = PICTURE_OUT[self.picture_to];
                let model = MODEL_OUT[self.model_to];
                if self.clip_to == 0 { ui.strong(format!("{pic} + {model}")); }
                else { ui.strong(if matches!(self.clip_to, 1 | 3) { pic } else { model }); }
            });
            ui.horizontal(|ui| {
                ui.label(tr("Куда:"));
                match &self.out {
                    Some(d) => ui.label(d.display().to_string()),
                    None => ui.label(tr("рядом с исходными")),
                };
                if ui.add_enabled(self.folder.is_none(), egui::Button::new(tr("Выбрать папку…"))).clicked() {
                    let (tx, rx) = channel();
                    std::thread::spawn(move || {
                        let _ = tx.send(rfd::FileDialog::new().pick_folder());
                    });
                    self.folder = Some(rx);
                }
                if self.out.is_some() && ui.button(tr("Рядом с исходными")).clicked() {
                    self.out = None;
                }
            });
            ui.horizontal(|ui| {
                let go = egui::Button::new(if busy { tr("Идёт…") } else { tr("Преобразовать") });
                if ui.add_enabled(self.ready() && !self.items.is_empty(), go).clicked() {
                    self.start();
                }
                ui.weak(tr("Со слоями: SAI 2, PSD, PSB, OpenRaster; остальные картинки — сведённым рисунком."));
            });
            ui.add_space(4.0);
        });
        self.show_files(ctx);
    }
}

impl App {
    fn show_files(&self, ctx: &egui::Context) {
        egui::CentralPanel::default().show(ctx, |ui| {
            if self.items.is_empty() && self.skipped.is_empty() {
                ui.centered_and_justified(|ui| {
                    ui.label(tr("Перетащите сюда рисунки или модели 3D"))
                });
                return;
            }
            egui::ScrollArea::vertical().show(ui, |ui| {
                for it in &self.items {
                    ui.horizontal(|ui| {
                        let (mark, color) = match &it.done {
                            None => ("·", ui.visuals().weak_text_color()),
                            Some(Ok(_)) => ("✔", egui::Color32::from_rgb(60, 170, 80)),
                            Some(Err(_)) => ("✖", egui::Color32::from_rgb(210, 60, 60)),
                        };
                        ui.colored_label(color, mark);
                        let name = it
                            .path
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        ui.label(name).on_hover_text(it.path.display().to_string());
                        match &it.done {
                            Some(Ok(s)) => {
                                ui.weak(format!("→ {s}"));
                            }
                            Some(Err(e)) => {
                                ui.colored_label(color, e);
                            }
                            None => {}
                        }
                    });
                }
                for p in &self.skipped {
                    ui.weak(trf("{0} — этот формат не читается", &[&p.display()]));
                }
            });
        });
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let lang = std::env::var("PAINT_LANG")
        .ok()
        .unwrap_or_else(|| i18n::system().to_string());
    i18n::set(&lang);
    if args.iter().any(|a| a == "--to") {
        std::process::exit(cli(&args));
    }
    let mut app = App::new();
    app.add(args.into_iter().map(PathBuf::from));
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("GrazySAI-Convert")
            .with_inner_size([760.0, 460.0]),
        ..Default::default()
    };
    let _ = eframe::run_native(
        "GrazySAI-Convert",
        options,
        Box::new(|cc| {
            i18n::install_fonts(&cc.egui_ctx);
            Ok(Box::new(app))
        }),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixed_queue_processes_late_drops_once_after_failure() {
        let dir = std::env::temp_dir().join(format!("gs-mixed-{}", std::process::id()));
        let out = dir.join("out");
        std::fs::create_dir_all(&out).unwrap();
        let first = dir.join("first.png");
        let bad = dir.join("bad.png");
        let model = dir.join("mesh.obj");
        let late = dir.join("late.png");
        for path in [&first, &late] {
            paint_core::io::save_png(path, 1, 1, &[255, 0, 0, 128]).unwrap();
        }
        std::fs::write(&bad, "broken").unwrap();
        std::fs::write(&model, "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n").unwrap();
        std::fs::write(out.join("late.png"), "occupied").unwrap();
        let mut app = App::new();
        app.out = Some(out.clone());
        app.model_to = MODEL_OUT.iter().position(|&v| v == "glb").unwrap();
        app.add([first.clone(), bad, model]);
        app.start();
        app.add([late.clone(), first, late]);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while !app.ready() {
            assert!(std::time::Instant::now() < deadline);
            app.poll_work();
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert_eq!(app.items.len(), 4);
        assert_eq!(app.items.iter().map(|it| it.done.as_ref().map(Result::is_ok)).collect::<Vec<_>>(),
            [Some(true), Some(false), Some(true), Some(true)]);
        assert_eq!(std::fs::read(out.join("late.png")).unwrap(), b"occupied");
        assert_eq!(paint_core::io::load_png(&out.join("late-2.png")).unwrap().2, [255, 0, 0, 128]);
        assert_eq!(paint_formats::model_convert::load(&out.join("mesh.glb")).unwrap().triangles, 1);
        assert_eq!(std::fs::read_dir(&out).unwrap().count(), 4);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn pending_dialog_prevents_start() {
        let mut app = App::new();
        app.add([PathBuf::from("missing-input.png")]);
        let (_tx, rx) = channel();
        app.folder = Some(rx);
        app.start();
        assert!(app.work.is_none());
        app.folder = None;
        let (_tx, rx) = channel();
        app.picked = Some(rx);
        app.start();
        assert!(app.work.is_none());
    }

    #[test]
    fn converter_waits_for_destination_and_recovers_from_closed_dialogs() {
        let dir = std::env::temp_dir().join(format!("gs-dialog-{}", std::process::id()));
        let target = dir.join("selected");
        std::fs::create_dir_all(&target).unwrap();
        let src = dir.join("source.bmp");
        paint_core::io::save_image(&src, 1, 1, &[255; 4]).unwrap();
        let mut app = App::new();
        app.add([src]);
        let (tx, rx) = channel();
        app.folder = Some(rx);
        app.poll_dialogs();
        assert!(!app.ready());
        tx.send(Some(target.clone())).unwrap();
        app.poll_dialogs();
        assert!(app.ready());
        let (tx, rx) = channel();
        app.folder = Some(rx);
        tx.send(None).unwrap();
        app.poll_dialogs();
        assert_eq!(app.out.as_ref(), Some(&target));
        app.picked = Some(channel().1);
        app.poll_dialogs();
        assert!(app.ready());
        app.start();
        assert!(!app.ready());
        let (_, result) = app.work.take().unwrap().recv_timeout(std::time::Duration::from_secs(10)).unwrap();
        let dst = target.join("source.png");
        assert_eq!(result.unwrap(), dst.display().to_string());
        assert!(dst.is_file());
        assert!(!dir.join("source.png").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn skipped_files_are_visible_even_without_a_supported_input() {
        let ctx = egui::Context::default();
        let labels = |app: &App| {
            let output = ctx.run(Default::default(), |ctx| app.show_files(ctx));
            output.shapes.into_iter().filter_map(|shape| match shape.shape {
                egui::Shape::Text(text) => Some(text.galley.text().to_owned()),
                _ => None,
            }).collect::<Vec<_>>()
        };
        let mut app = App::new();
        let empty = labels(&app);
        let bad = PathBuf::from("unreadable.unknown");
        app.add([bad.clone()]);
        let visible = labels(&app);
        assert!(visible.iter().any(|s| s.contains("unreadable.unknown")), "{visible:?}");
        app.add([bad, PathBuf::from("picture.png")]);
        let mixed = labels(&app);
        assert_eq!(mixed.iter().filter(|s| s.contains("unreadable.unknown")).count(), 1);
        assert!(mixed.iter().any(|s| s.contains("picture.png")));
        app.items.clear();
        app.skipped.clear();
        assert_eq!(labels(&app), empty);
    }

    #[test]
    fn late_picture_collision_preserves_both_files() {
        let dir = std::env::temp_dir().join(format!("gs-late-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let src = dir.join("drawing.bmp");
        paint_core::io::save_image(&src, 2, 2, &[255; 16]).unwrap();
        let original = std::fs::read(&src).unwrap();
        let mut used = HashSet::from([path_key(&src)]);
        let dst = unique(out_path(&src, None, "png"), &mut used);
        std::fs::write(&dst, b"other export").unwrap();
        let result = run_job(&src, &dst, &used, "png", "obj");
        let kept = std::fs::read(&dst).unwrap();
        assert_eq!(std::fs::read(&src).unwrap(), original);
        std::fs::remove_dir_all(dir).unwrap();
        assert!(result.is_err());
        assert_eq!(kept, b"other export");
    }

    #[test]
    fn format_options_accept_dots_and_uppercase() {
        let dir = std::env::temp_dir().join(format!("gs-ext-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let src = dir.join("sample.bmp");
        paint_core::io::save_image(&src, 1, 1, &[255; 4]).unwrap();
        let mut args = ["--to", ".PNG", "--picture", ".PNG", "--model", "OBJ"].map(String::from).to_vec();
        args.push(src.display().to_string());
        let status = cli(&args);
        let image = paint_core::io::load_png(&dir.join("sample.png"));
        std::fs::remove_dir_all(dir).unwrap();
        assert_eq!(status, 0);
        assert_eq!(image.unwrap().2, [255; 4]);
    }

    #[test]
    fn obj_keeps_existing_files_and_references_new_materials() {
        let dir = std::env::temp_dir().join(format!("gs-obj-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let src = dir.join("test mesh.stl");
        std::fs::write(&src, "solid mesh\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 1 0 0\nvertex 0 1 0\nendloop\nendfacet\nendsolid mesh").unwrap();
        std::fs::write(dir.join("test_mesh.mtl"), b"existing").unwrap();
        let args = vec!["--to".into(), "obj".into(), src.display().to_string()];
        assert_eq!(cli(&args), 0);
        let dst = dir.join("test mesh.obj");
        let obj = std::fs::read_to_string(&dst).unwrap();
        assert!(obj.contains("mtllib test_mesh-2.mtl"));
        assert_eq!(cli(&args), 0);
        assert_eq!(std::fs::read_to_string(dst).unwrap(), obj);
        assert_eq!(std::fs::read(dir.join("test_mesh.mtl")).unwrap(), b"existing");
        let next = dir.join("test mesh-2.obj");
        assert!(std::fs::read_to_string(&next).unwrap().contains("mtllib test_mesh-2-2.mtl"));
        assert_eq!(paint_formats::model_convert::load(&next).unwrap().triangles, 1);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn failed_picture_encoding_releases_the_destination() {
        let dir = std::env::temp_dir().join(format!("gs-encode-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let dst = dir.join("large.tga");
        let doc = paint_core::Document::new(65_536, 1);
        assert!(save_picture(&doc, &dst, Default::default()).is_err());
        assert!(!dst.exists());
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn invalid_cli_arguments_fail_before_writing() {
        for args in [vec!["--to", "png", "--out", "--picture", "png", "test.clip"], vec!["--to", "obj"], vec!["--to", "png", "test.clip", "--out"],
            vec!["--to", "fake.obj", "source.clip"], vec!["--to", "split", "--picture", "bad", "test.clip"]] {
            assert_eq!(cli(&args.into_iter().map(String::from).collect::<Vec<_>>()), 2);
        }
    }

    #[test]
    fn clip_uses_both_selectors() {
        assert_eq!(clip_target(0, "png", "obj"), "split");
        assert_eq!(clip_target(3, "png", "obj"), "png");
        assert_eq!(clip_target(4, "png", "obj"), "obj");
        let root = std::env::temp_dir().join(format!("gs-clip-{}", std::process::id()));
        std::fs::create_dir_all(root.join("scene.split")).unwrap();
        assert_eq!(unique(root.join("scene.split"), &mut HashSet::new()), root.join("scene-2.split"));
        std::fs::remove_dir(root.join("scene.split")).unwrap();
        std::fs::remove_dir(root).unwrap();
    }

    #[test]
    fn batch_preserves_all_inputs_in_both_orders() {
        let dir = std::env::temp_dir().join(format!("gs-batch-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let png = dir.join("pair.png");
        let bmp = dir.join("pair.bmp");
        paint_core::io::save_image(&bmp, 3, 3, &[255; 36]).unwrap();
        paint_core::io::save_image(&png, 2, 2, &[255; 16]).unwrap();
        let before = std::fs::read(&png).unwrap();
        for paths in [[&bmp, &png], [&png, &bmp]] {
            let mut args = vec!["--to".into(), "png".into()];
            args.extend(paths.map(|p| p.display().to_string()));
            assert_eq!(cli(&args), 0);
            assert_eq!(std::fs::read(&png).unwrap(), before);
            assert_eq!(paint_core::io::load_png(&dir.join("pair-2.png")).unwrap().0, 3);
            assert_eq!(paint_core::io::load_png(&dir.join("pair-converted.png")).unwrap().0, 2);
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn raster_conversion_preserves_hidden_rgb_and_existing_destinations() {
        let dir = std::env::temp_dir().join(format!("gs-hidden-rgb-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let src = dir.join("source.png");
        let pixels = [12, 243, 128, 0, 55, 90, 80, 1, 5, 6, 7, 255];
        paint_core::io::save_png(&src, 3, 1, &pixels).unwrap();
        let used = HashSet::new();
        let dst = dir.join("existing.bmp");
        std::fs::write(&dst, b"keep").unwrap();
        assert!(convert(&src, &dst, &used).is_err());
        assert_eq!(std::fs::read(&dst).unwrap(), b"keep");
        for ext in ["bmp", "tga", "qoi", "tiff"] {
            let middle = dir.join(format!("middle.{ext}"));
            let back = dir.join(format!("{ext}.png"));
            convert(&src, &middle, &used).unwrap();
            convert(&middle, &back, &used).unwrap();
            assert_eq!(paint_core::io::load_png(&back).unwrap().2, pixels, "{ext}");
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn raster_conversion_keeps_alpha_and_composites_jpeg_on_white() {
        let dir = std::env::temp_dir().join(format!("gs-alpha-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let src = dir.join("transparent.png");
        let used = HashSet::new();
        let bmp = dir.join("converted.bmp");
        let back = dir.join("back.png");
        let jpg = dir.join("opaque.jpg");
        paint_core::io::save_png(&src, 2, 1, &[0; 8]).unwrap();
        convert(&src, &bmp, &used).unwrap();
        convert(&bmp, &back, &used).unwrap();
        convert(&src, &jpg, &used).unwrap();
        let transparent = paint_core::io::load_png(&back).unwrap();
        let opaque = paint_core::io::load_jpeg(&jpg).unwrap();
        let partial = dir.join("partial.png");
        let tga = dir.join("partial.tga");
        let pixels = [255, 0, 0, 128, 0, 0, 255, 255];
        paint_core::io::save_png(&partial, 2, 1, &pixels).unwrap();
        convert(&partial, &tga, &used).unwrap();
        let mixed = paint_core::io::load_image(&tga).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(transparent, (2, 1, vec![0; 8]));
        assert_eq!(opaque, (2, 1, vec![255; 8]));
        assert_eq!(mixed, (2, 1, pixels.to_vec()));
    }

    #[test]
    fn never_overwrites_the_source() {
        let dir = std::env::temp_dir().join(format!("gs-convert-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("a.png");
        paint_core::io::save_png(&src, 2, 2, &[255; 16]).unwrap();
        let dst = out_path(&src, None, "png");
        assert_eq!(dst, dir.join("a-converted.png"));
        let mut used = HashSet::new();
        assert_eq!(unique(dir.join("b.glb"), &mut used), dir.join("b.glb"));
        assert_eq!(unique(dir.join("b.glb"), &mut used), dir.join("b-2.glb"));
        assert!(convert(&src, &src, &used).is_err());
        convert(&src, &out_path(&src, None, "psd"), &used).unwrap();
        let (doc, _) = paint_formats::convert::load(&dir.join("a.psd")).unwrap();
        assert_eq!((doc.width, doc.height), (2, 2));
        assert!(
            convert(&dir.join("a.psd"), &dir.join("a.glb"), &used).is_err(),
            "рисунок — не модель"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
