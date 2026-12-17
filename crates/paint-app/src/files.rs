//! Системные окна «Открыть» и «Сохранить»: в Windows — проводник, в Linux — окно рабочего стола
//! через xdg-desktop-portal (KDE, GNOME и другие). Окно ждёт ответа в своём потоке, программа
//! тем временем рисует кадры; ответ забирается в `poll`.
//!
//! Если системного окна нет (в Linux не запущен portal) — ответ приходит сразу пустым, тогда
//! показывается встроенное окно с путём. `PAINT_NATIVE_DIALOGS=off` — всегда встроенное (так
//! устроены проверки на скрытом экране).

use crate::i18n::tr;
use std::collections::HashMap;
#[cfg(target_os = "android")]
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
#[cfg(target_os = "android")]
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// Что спрашиваем.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    Open,
    SaveAs,
    /// Экспорт: расширение `png`, `jpg` или `psd`.
    Export(&'static str),
    /// Экспорт существующего файла (через системный диалог / SAF).
    #[cfg_attr(not(target_os = "android"), allow(dead_code, reason = "используется в Android-меню файлового браузера"))]
    ExportFile,
    /// Опорная картинка поверх холста.
    Reference,
    /// Картинка — отпечаток кисти.
    Tip,
    /// Сохранить инструмент сетки `n` в файл кисти `.gsbrush`.
    SaveBrush(usize),
    /// Сохранить все инструменты сетки набором `.gsbrushes`.
    SaveBrushSet,
    /// Сохранить пакет плагина `.gsplugin` (только мастерская).
    #[allow(dead_code, reason = "используется только мастерской")]
    SavePlugin,
    /// Модуль WebAssembly для плагина (только мастерская).
    #[allow(dead_code, reason = "используется только мастерской")]
    OpenWasm,
    /// Модель для слоя 3D (`true` — добавить в сцену выбранного слоя 3D).
    Model3d(bool),
    /// Вывод анимации: 0 — GIF, 1 — APNG, 2 — PNG-кадры, 3 — видео MP4.
    AnimExport(u8),
    /// Выгрузка записи процесса: `true` — zip с паролем, иначе анимированный PNG.
    RecordExport(bool),
    /// Картинка водяного знака.
    #[allow(dead_code, reason = "модуль общий с мастерской, там не используется")]
    Watermark,
    /// Сторонние кисти — в библиотеку.
    LibraryAdd,
}

pub struct Pending {
    pub ask: Ask,
    rx: Receiver<Reply>,
    started: Instant,
    #[cfg(target_os = "android")]
    suggested: PathBuf,
}

/// Ответ системного окна.
pub enum Answer {
    Path(PathBuf),
    /// Несколько файлов (добавление кистей в библиотеку пачкой).
    Many(Vec<PathBuf>),
    Cancelled,
    /// Системного окна нет — нужно встроенное.
    Unavailable,
}

/// Ответ Android SAF: URI выбранного/созданного документа.
#[cfg(target_os = "android")]
#[derive(Clone, Debug)]
pub(crate) struct SafResult {
    pub uri: String,
    pub name: String,
    pub location: String,
    #[allow(dead_code, reason = "kept for future URI permission checks")]
    pub flags: i32,
}

enum Reply {
    #[cfg_attr(target_os = "android", allow(dead_code, reason = "desktop file dialog reply"))]
    Files(Vec<PathBuf>),
    #[cfg(target_os = "android")]
    Saf(SafResult),
    #[cfg(target_os = "android")]
    Cancel,
}

#[cfg(target_os = "android")]
static SAF_NEXT: AtomicI32 = AtomicI32::new(1);
#[cfg(target_os = "android")]
static SAF_EXPORT_NEXT: AtomicI32 = AtomicI32::new(1);
#[cfg(target_os = "android")]
static SAF_WAITERS: OnceLock<Mutex<HashMap<i32, std::sync::mpsc::Sender<Reply>>>> = OnceLock::new();
static SAF_TARGETS: OnceLock<Mutex<HashMap<PathBuf, String>>> = OnceLock::new();
#[cfg(target_os = "android")]
static SAF_LOCATIONS: OnceLock<Mutex<HashMap<PathBuf, String>>> = OnceLock::new();

#[cfg(target_os = "android")]
fn saf_waiters() -> &'static Mutex<HashMap<i32, std::sync::mpsc::Sender<Reply>>> {
    SAF_WAITERS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn saf_targets() -> &'static Mutex<HashMap<PathBuf, String>> {
    SAF_TARGETS.get_or_init(|| Mutex::new(HashMap::new()))
}

#[cfg(target_os = "android")]
fn saf_locations() -> &'static Mutex<HashMap<PathBuf, String>> {
    SAF_LOCATIONS.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Вызывается Java-классом `SafActivity` после выбора документа.
#[cfg(target_os = "android")]
pub(crate) fn saf_result(request: i32, uri: String, name: String, location: String, flags: i32) {
    let tx = saf_waiters().lock().unwrap().remove(&request);
    if let Some(tx) = tx {
        let _ = tx.send(Reply::Saf(SafResult { uri, name, location, flags }));
    }
}

#[cfg(target_os = "android")]
pub(crate) fn saf_cancel(request: i32) {
    let tx = saf_waiters().lock().unwrap().remove(&request);
    if let Some(tx) = tx {
        let _ = tx.send(Reply::Cancel);
    }
}

pub fn native() -> bool {
    // На Android системное окно — SAF (см. `ask`).
    if cfg!(target_os = "android") {
        return true;
    }
    std::env::var("PAINT_NATIVE_DIALOGS").map_or(true, |v| v != "off")
}

/// Открыть системное окно; `suggested` — папка и имя по умолчанию.
pub fn ask(ask: Ask, suggested: &Path, ctx: &eframe::egui::Context) -> Pending {
    let (tx, rx) = channel();
    let dir = suggested.parent().map(Path::to_path_buf).filter(|d| d.is_dir());
    let name = suggested.file_name().map(|n| n.to_string_lossy().into_owned());
    let (title, filters): (&str, Vec<(String, Vec<&'static str>)>) = match &ask {
        Ask::Open => (
            tr("Открыть"),
            vec![
                (tr("Рисунки").to_string(), vec!["sai", "sai2", "clip", "psd", "psb", "ora", "png", "jpg", "jpeg", "bmp", "tga", "tif", "tiff", "webp", "qoi"]),
                (tr("Модели 3D (glTF, VRM, OBJ, FBX, PMX, DAE)").to_string(), vec!["glb", "gltf", "vrm", "obj", "fbx", "pmx", "dae"] /* = paint_3d::MODEL_EXTS (Studio без paint-3d) */),
                (tr("Палитры (GIMP, Krita)").to_string(), vec!["gpl", "kpl"]),
                (tr("Кисти GrazySAI").to_string(), vec!["gsbrush", "gsbrushes"]),
                (tr("Плагины GrazySAI").to_string(), vec!["gsplugin"]),
                (tr("Кисти Clip Studio Paint").to_string(), vec!["sut", "bfps"]),
                (tr("Кисти Krita и GIMP").to_string(), vec!["kpp", "bundle", "gbr", "gih", "abr"]),
                (tr("Все файлы").to_string(), vec!["*"]),
            ],
        ),
        Ask::LibraryAdd => (
            tr("Добавить кисти в библиотеку"),
            vec![(tr("Кисти (SAI 2, Clip Studio, Krita, Photoshop, GIMP, GrazySAI)").to_string(), vec!["saitdat", "saitgrp", "sut", "bfps", "kpp", "bundle", "abr", "gbr", "gih", "gsbrush", "gsbrushes"])],
        ),
        Ask::Tip => (
            tr("Отпечаток кисти"),
            vec![(tr("Картинки и кисти GIMP").to_string(), vec!["png", "jpg", "jpeg", "bmp", "tga", "tif", "tiff", "webp", "qoi", "svg", "gbr", "gih", "abr"])],
        ),
        Ask::Reference => (
            tr("Опорная картинка"),
            vec![(tr("Картинки").to_string(), vec!["png", "jpg", "jpeg", "bmp", "tga", "tif", "tiff", "webp", "qoi"])],
        ),
        Ask::SaveBrush(_) => (tr("Сохранить кисть"), vec![(tr("Кисть GrazySAI").to_string(), vec!["gsbrush"])]),
        Ask::SaveBrushSet => (tr("Сохранить набор кистей"), vec![(tr("Набор кистей GrazySAI").to_string(), vec!["gsbrushes"])]),
        Ask::SavePlugin => (tr("Сохранить плагин"), vec![(tr("Плагины GrazySAI").to_string(), vec!["gsplugin"])]),
        Ask::OpenWasm => (tr("Модуль WebAssembly"), vec![("WebAssembly (.wasm)".to_string(), vec!["wasm"])]),
        Ask::Watermark => (tr("Водяной знак"), vec![(tr("Картинки").to_string(), vec!["png", "webp", "bmp", "tga", "tif", "tiff", "qoi", "jpg", "jpeg"])]),
        Ask::Model3d(_) => (tr("Модель 3D"), vec![(tr("Модели 3D (glTF, VRM, OBJ, FBX, PMX, DAE)").to_string(), vec!["glb", "gltf", "vrm", "obj", "fbx", "pmx", "dae"])]),
        Ask::AnimExport(k) => (
            tr("Вывод анимации"),
            vec![match k {
                0 => ("GIF".to_string(), vec!["gif"]),
                3 => ("MP4".to_string(), vec!["mp4"]),
                _ => ("PNG".to_string(), vec!["png"]),
            }],
        ),
        Ask::RecordExport(zip) => (
            tr("Выгрузить запись процесса"),
            vec![if *zip { (tr("Zip с паролем").to_string(), vec!["zip"]) } else { (tr("Анимированный PNG").to_string(), vec!["png"]) }],
        ),
        Ask::SaveAs => (
            tr("Сохранить как"),
            vec![("SAI 2 (.sai2)".to_string(), vec!["sai2"]), ("OpenRaster (.ora)".to_string(), vec!["ora"]), ("Photoshop (.psd)".to_string(), vec!["psd"]), ("Photoshop PSB (.psb)".to_string(), vec!["psb"])],
        ),
        Ask::Export(ext) => (
            tr("Экспорт"),
            vec![(
                match *ext {
                    "jpg" => "JPEG (.jpg)".to_string(),
                    "psd" => "Photoshop (.psd)".to_string(),
                    "psb" => "Photoshop (.psb)".to_string(),
                    "ora" => "OpenRaster (.ora)".to_string(),
                    e => format!("{} (.{e})", e.to_ascii_uppercase()),
                },
                vec![*ext],
            )],
        ),
        Ask::ExportFile => (tr("Экспорт"), vec![(tr("Все файлы").to_string(), vec!["*"])]),
    };
    let ctx = ctx.clone();
    #[cfg(not(target_os = "android"))]
    {
        let kind = ask.clone();
        std::thread::spawn(move || {
            let mut d = rfd::FileDialog::new().set_title(title);
            for (label, exts) in &filters {
                d = d.add_filter(label, exts);
            }
            if let Some(dir) = dir {
                d = d.set_directory(dir);
            }
            let picked = match kind {
                Ask::LibraryAdd => d.pick_files(),
                Ask::Open | Ask::Reference | Ask::Tip | Ask::OpenWasm | Ask::Watermark | Ask::Model3d(_) => d.pick_file().map(|p| vec![p]),
                _ => {
                    if let Some(n) = name {
                        d = d.set_file_name(n);
                    }
                    d.save_file().map(|p| vec![p])
                }
            };
            let _ = tx.send(Reply::Files(picked.unwrap_or_default()));
            ctx.request_repaint();
        });
    }
    #[cfg(target_os = "android")]
    {
        let request = SAF_NEXT.fetch_add(1, Ordering::Relaxed);
        let suggested_name = name.unwrap_or_default();
        let read = matches!(
            ask,
            Ask::Open | Ask::Reference | Ask::Tip | Ask::LibraryAdd | Ask::OpenWasm | Ask::Watermark | Ask::Model3d(_)
        );
        let started = if read {
            crate::android::saf_open(request, "", &suggested_name)
        } else {
            let ext = suggested.extension().and_then(|e| e.to_str()).unwrap_or("");
            crate::android::saf_save(request, mime_for(ext), &suggested_name)
        };
        if started {
            saf_waiters().lock().unwrap().insert(request, tx);
        } else {
            let _ = tx.send(Reply::Cancel);
        }
        let _ = (title, filters, dir, ctx);
    }
    Pending {
        ask,
        rx,
        started: Instant::now(),
        #[cfg(target_os = "android")]
        suggested: suggested.to_path_buf(),
    }
}

impl Pending {
    /// Ответ, если он уже есть.
    pub fn poll(&self) -> Option<Answer> {
        let reply = match self.rx.try_recv() {
            Ok(reply) => reply,
            Err(std::sync::mpsc::TryRecvError::Empty) => return None,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => return Some(Answer::Cancelled),
        };
        Some(match reply {
            Reply::Files(v) if self.ask == Ask::LibraryAdd && !v.is_empty() => Answer::Many(v),
            Reply::Files(mut v) if !v.is_empty() => Answer::Path(v.swap_remove(0)),
            Reply::Files(_) if cfg!(xdg) && self.started.elapsed() < Duration::from_millis(250) => Answer::Unavailable,
            Reply::Files(_) => Answer::Cancelled,
            #[cfg(target_os = "android")]
            Reply::Saf(s) => saf_answer(&self.ask, &self.suggested, s),
            #[cfg(target_os = "android")]
            Reply::Cancel => Answer::Cancelled,
        })
    }
}

#[cfg(target_os = "android")]
fn saf_answer(ask: &Ask, suggested: &Path, result: SafResult) -> Answer {
    let read = matches!(
        ask,
        Ask::Open | Ask::Reference | Ask::Tip | Ask::LibraryAdd | Ask::OpenWasm | Ask::Watermark | Ask::Model3d(_)
    );
    let mut name = result.name.clone();
    if name.is_empty() {
        name = suggested
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "document".into());
    }
    // Экспорт существующего файла не должен занимать путь другого документа
    // в общем GrazySAI-saf/: иначе fs::write ниже обрежет исходный кэш.
    let temp_name = if matches!(ask, Ask::ExportFile) {
        format!("export-{}-{}", std::process::id(), SAF_EXPORT_NEXT.fetch_add(1, Ordering::Relaxed))
    } else {
        name.clone()
    };
    let Some(mut path) = saf_temp_path(&temp_name) else { return Answer::Cancelled };
    if let Some(ext) = ask_ext(ask, suggested) {
        path = with_ext(path, ext);
    }
    #[cfg(target_os = "android")]
    {
        if read {
            if let Err(e) = crate::android::saf_copy_to_path(&result.uri, &path) {
                eprintln!("SAF open: {e}");
                return Answer::Cancelled;
            }
        } else {
            if let Some(parent) = path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            let _ = fs::write(&path, []);
        }
        saf_targets().lock().unwrap().insert(path.clone(), result.uri.clone());
        let location = if result.location.is_empty() { name } else { result.location };
        saf_locations().lock().unwrap().insert(path.clone(), location);
        Answer::Path(path)
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (read, result);
        Answer::Cancelled
    }
}

#[cfg(target_os = "android")]
fn ask_ext(ask: &Ask, suggested: &Path) -> Option<&'static str> {
    match ask {
        Ask::SaveAs => {
            let e = suggested.extension().and_then(|e| e.to_str()).unwrap_or("sai2").to_ascii_lowercase();
            Some(match e.as_str() {
                "ora" => "ora",
                "psd" => "psd",
                "psb" => "psb",
                _ => "sai2",
            })
        }
        Ask::Export(ext) => Some(*ext),
        Ask::AnimExport(3) => Some("mp4"),
        Ask::AnimExport(0) => Some("gif"),
        Ask::AnimExport(_) => Some("png"),
        Ask::RecordExport(true) => Some("zip"),
        Ask::RecordExport(false) => Some("png"),
        Ask::SaveBrush(_) => Some("gsbrush"),
        Ask::SaveBrushSet => Some("gsbrushes"),
        Ask::SavePlugin => Some("gsplugin"),
        _ => None,
    }
}

#[cfg(target_os = "android")]
fn saf_temp_path(name: &str) -> Option<PathBuf> {
    let base = Path::new(name).file_name()?.to_string_lossy().into_owned();
    let safe: String = base
        .chars()
        .map(|c| if matches!(c, '/' | '\\' | ':' | '\0') { '_' } else { c })
        .collect();
    let dir = std::env::temp_dir().join("GrazySAI-saf");
    fs::create_dir_all(&dir).ok()?;
    Some(dir.join(if safe.is_empty() { "document" } else { &safe }))
}

/// После записи во временный путь скопировать его в URI, выбранный через SAF.
pub fn saf_flush(path: &Path) -> Result<(), String> {
    let uri = saf_targets().lock().unwrap().get(path).cloned();
    let Some(uri) = uri else { return Ok(()) };
    #[cfg(target_os = "android")]
    {
        crate::android::saf_copy_from_path(&uri, path)
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (uri, path);
        Ok(())
    }
}

/// Путь для строки состояния: у SAF-документа — внешнее расположение,
/// иначе обычный путь рабочего файла.
pub fn display_path(path: &Path) -> String {
    #[cfg(target_os = "android")]
    {
        if let Some(location) = saf_locations().lock().unwrap().get(path) {
            return location.clone();
        }
    }
    path.display().to_string()
}

/// Путь с нужным расширением (системные окна Linux его не всегда добавляют).
pub fn with_ext(path: PathBuf, ext: &str) -> PathBuf {
    let has = path.extension().is_some_and(|e| {
        let e = e.to_string_lossy().to_lowercase();
        e == ext || (ext == "jpg" && e == "jpeg")
    });
    if has {
        path
    } else {
        let mut s = path.into_os_string();
        s.push(format!(".{ext}"));
        PathBuf::from(s)
    }
}

#[cfg(target_os = "android")]
fn mime_for(ext: &str) -> &'static str {
    match ext.to_ascii_lowercase().as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "tif" | "tiff" => "image/tiff",
        "gif" => "image/gif",
        "ora" => "image/openraster",
        // Нестандартные расширения: Provider ищет их в MimeTypeMap и для
        // application/octet-stream подставляет .bin. Для неизвестного
        // application/x-* расширение из EXTRA_TITLE сохраняется.
        "sai2" => "application/x-sai2",
        "sai" => "application/x-sai",
        "clip" => "application/x-clip",
        "psd" => "application/x-psd",
        "psb" => "application/x-psb",
        "gsbrush" => "application/x-gsbrush",
        "gsbrushes" => "application/x-gsbrushes",
        "gsplugin" => "application/x-gsplugin",
        "zip" => "application/zip",
        "mp4" => "video/mp4",
        "txt" | "md" | "log" | "csv" => "text/plain",
        "json" => "application/json",
        "xml" => "application/xml",
        "html" | "htm" => "text/html",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
pub fn test_reply(ask: Ask, path: Option<PathBuf>) -> Pending {
    let (tx, rx) = channel();
    tx.send(Reply::Files(path.map(|p| vec![p]).unwrap_or_default())).unwrap();
    Pending {
        ask,
        rx,
        started: Instant::now(),
        #[cfg(target_os = "android")]
        suggested: PathBuf::new(),
    }
}

#[test]
fn empty_export_response_never_falls_back_to_writing() {
    // Пустой ответ экспорта никогда не ведёт к записи. На xdg быстрый пустой ответ —
    // это ошибка портала (Unavailable), иначе отмена (Cancelled); оба исхода безопасны.
    for ask in [Ask::Export("png"), Ask::AnimExport(0), Ask::RecordExport(false), Ask::SaveBrush(0)] {
        assert!(matches!(
            test_reply(ask, None).poll(),
            Some(Answer::Cancelled) | Some(Answer::Unavailable)
        ));
    }
}

#[cfg(target_os = "android")]
#[test]
fn desktop_file_reply_returns_selected_path() {
    let expected = PathBuf::from("selected.sai2");
    let pending = test_reply(Ask::SaveAs, Some(expected.clone()));
    assert!(matches!(pending.poll(), Some(Answer::Path(path)) if path == expected));
}

#[test]
fn with_ext_keeps_matching_extension_and_appends_otherwise() {
    assert_eq!(with_ext(PathBuf::from("drawing"), "sai2"), PathBuf::from("drawing.sai2"));
    assert_eq!(with_ext(PathBuf::from("drawing.sai2"), "sai2"), PathBuf::from("drawing.sai2"));
    assert_eq!(with_ext(PathBuf::from("photo.jpeg"), "jpg"), PathBuf::from("photo.jpeg"));
    assert_eq!(with_ext(PathBuf::from("photo.bin"), "sai2"), PathBuf::from("photo.bin.sai2"));
}

#[cfg(not(target_os = "android"))]
#[test]
fn desktop_saf_flush_without_android_mapping_is_noop() {
    assert!(saf_flush(Path::new("not-a-saf-document.sai2")).is_ok());
}

#[test]
fn display_path_falls_back_to_working_path_without_saf_location() {
    let path = PathBuf::from("working.sai2");
    assert_eq!(display_path(&path), path.display().to_string());
}

#[cfg(all(test, target_os = "android"))]
#[test]
fn custom_save_formats_use_unregistered_mime_types() {
    for (ext, mime) in [
        ("sai2", "application/x-sai2"),
        ("sai", "application/x-sai"),
        ("clip", "application/x-clip"),
        ("psd", "application/x-psd"),
        ("psb", "application/x-psb"),
        ("gsbrush", "application/x-gsbrush"),
        ("gsbrushes", "application/x-gsbrushes"),
        ("gsplugin", "application/x-gsplugin"),
    ] {
        assert_eq!(mime_for(ext), mime);
        assert_ne!(mime_for(ext), "application/octet-stream");
    }
}
