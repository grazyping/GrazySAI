//! «Автодействия» (как Auto Actions в Clip Studio Paint и «Операции» в Photoshop): запись команд
//! меню с их настройками и повтор одной кнопкой. Пишутся фильтры, команды слоя, холста и
//! выделения; рисование, смена инструмента и отмена не пишутся. Наборы — текстовые файлы
//! `<набор>.gsact` в папке `actions` настроек программы. Одно действие — одна отмена.

use crate::FittedWindow as _;
use crate::i18n::{tr, trf};
use crate::{filter_title, FilterDialog, FilterKind, LayerAction, PaintApp};
use eframe::egui;
use std::path::Path;
use paint_core::filters::DistortKind;

/// Шаг действия.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    /// Preserve unrecognized commands when editing a set from another version.
    Unsupported(String),
    Filter(FilterKind, Vec<f64>),
    Layer(LayerAction),
    /// Повернуть слой (по часовой — `Some(true)`) или отразить (по горизонтали — `Some(true)`).
    LayerTurn(Option<bool>, Option<bool>),
    /// Холст: 0 — отразить по горизонтали, 1 — по вертикали, 2 — повернуть против часовой, 3 — по часовой.
    Canvas(u8),
    Trim,
    Flatten,
    SelectAll,
    Deselect,
    InvertSelection,
    /// Расширить (`true`) или сузить выделение на n точек.
    Grow(u32, bool),
    /// Новый слой: 0 — обычный, 1 — папка, 2 — контура, 3 — фигур.
    NewLayer(u8),
    /// Новый слой коррекции (её текст, `Adjust::to_text`).
    Adjust(String),
    /// Залить выделенное основным цветом.
    Fill,
}

pub(crate) const FILTERS: [FilterKind; 34] = [
    FilterKind::HueSaturation,
    FilterKind::BrightnessContrast,
    FilterKind::SelectiveColor,
    FilterKind::GaussianBlur,
    FilterKind::Sharpen,
    FilterKind::SharpenMore,
    FilterKind::Unsharp,
    FilterKind::LineWidth,
    FilterKind::Dust,
    FilterKind::Aberration,
    FilterKind::Noise,
    FilterKind::Mosaic,
    FilterKind::Crystallize,
    FilterKind::RetroFilm,
    FilterKind::Perlin,
    FilterKind::Pencil,
    FilterKind::Artistic,
    FilterKind::Average,
    FilterKind::Blur,
    FilterKind::BlurStrong,
    FilterKind::Motion,
    FilterKind::Radial,
    FilterKind::Spin,
    FilterKind::Smoothing,
    FilterKind::Lens,
    FilterKind::Distort(DistortKind::Pinch),
    FilterKind::Distort(DistortKind::Ripple),
    FilterKind::Distort(DistortKind::Fisheye),
    FilterKind::Distort(DistortKind::Polar),
    FilterKind::Distort(DistortKind::Wave),
    FilterKind::Distort(DistortKind::Twirl),
    FilterKind::Levels,
    FilterKind::Curves,
    FilterKind::Median,
];

const LAYER_ACTIONS: [LayerAction; 8] = [LayerAction::Duplicate, LayerAction::Delete, LayerAction::Clear, LayerAction::ClearCopied, LayerAction::Merge, LayerAction::Transfer, LayerAction::Up, LayerAction::Down];

/// Настройки фильтра числами — в одном порядке для записи и чтения.
pub(crate) fn filter_params(f: &FilterDialog) -> Vec<f64> {
    let b = |v: bool| v as u8 as f64;
    let mut params = vec![
        f.hs.hue as f64, f.hs.saturation as f64, f.hs.luminance as f64, b(f.hs.colorize),
        f.bc.brightness as f64, f.bc.contrast as f64, f.bc.depth as f64,
        f.levels.in_black as f64, f.levels.in_white as f64, f.levels.gamma, f.levels.out_black as f64, f.levels.out_white as f64,
        f.curve.points[0][0] as f64, f.curve.points[0][1] as f64, f.curve.points[1][0] as f64, f.curve.points[1][1] as f64,
        f.median_r as f64, f.radius, f.amount, f.threshold as f64, f.width_px as f64, b(f.thicken), f.dust_size as f64, f.dust_mode as f64,
        b(f.ca_radial), f.ca_px, f.ca_angle, b(f.noise_color), f.noise_amount, f.tile as f64, f.cell as f64, f.randomness, b(f.tiling),
        f.retro.preset as f64, f.retro.effect as f64, f.retro.intensity, f.retro.noise,
        f.perlin.scale, f.perlin.amplitude, f.perlin.attenuation, f.perlin.repetition as f64, f.perlin.offset[0], f.perlin.offset[1],
        f.motion.strength, f.motion.angle, f.motion.dir as f64, b(f.motion.smooth),
        f.radial.strength, f.radial.angle, f.radial.dir as f64, b(f.radial.smooth),
        f.spin_angle, f.spin_dir as f64, f.lens_radius, f.lens_sides as f64, f.lens_highlight,
        f.distort.center.0, f.distort.center.1, f.distort.radius, f.distort.amount, f.distort.amplitude, f.distort.wavelength, f.distort.angle, f.distort.shape as f64, b(f.distort.to_polar),
        f.pencil.thickness, f.pencil.darkness, f.pencil.hatching, b(f.pencil.color),
        f.artistic.radius as f64, f.artistic.levels as f64, f.artistic.edges,
    ];
    // Keep the original gsact parameter positions for existing recordings.
    match f.kind {
        FilterKind::HueSaturation => {
            params.push(f64::from(f.hue_width));
            if let Some(target) = f.hue_target {
                params.extend(target.to_array().map(f64::from));
            }
        }
        FilterKind::SelectiveColor => params.extend(f.selective.into_iter().flatten().map(f64::from)),
        _ => {}
    }
    params
}

pub(crate) fn set_filter_params(f: &mut FilterDialog, v: &[f64]) {
    let mut it = v.iter().copied().filter(|x| x.is_finite());
    macro_rules! put {
        ($e:expr, bool) => {
            if let Some(x) = it.next() {
                $e = x != 0.0;
            }
        };
        ($e:expr, $t:ty) => {
            if let Some(x) = it.next() {
                $e = x as $t;
            }
        };
    }
    put!(f.hs.hue, i32); put!(f.hs.saturation, i32); put!(f.hs.luminance, i32); put!(f.hs.colorize, bool);
    put!(f.bc.brightness, i32); put!(f.bc.contrast, i32); put!(f.bc.depth, i32);
    put!(f.levels.in_black, u8); put!(f.levels.in_white, u8); put!(f.levels.gamma, f64); put!(f.levels.out_black, u8); put!(f.levels.out_white, u8);
    put!(f.curve.points[0][0], f32); put!(f.curve.points[0][1], f32); put!(f.curve.points[1][0], f32); put!(f.curve.points[1][1], f32);
    put!(f.median_r, u32); put!(f.radius, f64); put!(f.amount, f64); put!(f.threshold, u8); put!(f.width_px, u32); put!(f.thicken, bool); put!(f.dust_size, u32); put!(f.dust_mode, u8);
    put!(f.ca_radial, bool); put!(f.ca_px, f64); put!(f.ca_angle, f64); put!(f.noise_color, bool); put!(f.noise_amount, f64); put!(f.tile, u32); put!(f.cell, u32); put!(f.randomness, f64); put!(f.tiling, bool);
    put!(f.retro.preset, u8); put!(f.retro.effect, u8); put!(f.retro.intensity, f64); put!(f.retro.noise, f64);
    put!(f.perlin.scale, f64); put!(f.perlin.amplitude, f64); put!(f.perlin.attenuation, f64); put!(f.perlin.repetition, u32); put!(f.perlin.offset[0], f64); put!(f.perlin.offset[1], f64);
    put!(f.motion.strength, f64); put!(f.motion.angle, f64); put!(f.motion.dir, u8); put!(f.motion.smooth, bool);
    put!(f.radial.strength, f64); put!(f.radial.angle, f64); put!(f.radial.dir, u8); put!(f.radial.smooth, bool);
    put!(f.spin_angle, f64); put!(f.spin_dir, u8); put!(f.lens_radius, f64); put!(f.lens_sides, u32); put!(f.lens_highlight, f64);
    put!(f.distort.center.0, f64); put!(f.distort.center.1, f64); put!(f.distort.radius, f64); put!(f.distort.amount, f64); put!(f.distort.amplitude, f64); put!(f.distort.wavelength, f64); put!(f.distort.angle, f64); put!(f.distort.shape, u8); put!(f.distort.to_polar, bool);
    put!(f.pencil.thickness, f64); put!(f.pencil.darkness, f64); put!(f.pencil.hatching, f64); put!(f.pencil.color, bool);
    put!(f.artistic.radius, u32); put!(f.artistic.levels, u32); put!(f.artistic.edges, f64);
    match f.kind {
        FilterKind::HueSaturation => {
            // Legacy actions have no target. Never inherit the last dialog's range.
            f.hue_width = it.next().unwrap_or(45.).clamp(1., 180.) as u32;
            f.hue_target = match (it.next(), it.next(), it.next(), it.next()) {
                (Some(r), Some(g), Some(b), Some(a)) =>
                    Some(egui::Color32::from_rgba_premultiplied(r as u8, g as u8, b as u8, a as u8)),
                _ => None,
            };
        }
        FilterKind::SelectiveColor => {
            for amount in f.selective.iter_mut().flatten() {
                *amount = it.next().unwrap_or(0.).clamp(-100., 100.) as i32;
            }
        }
        FilterKind::Distort(k) => f.distort.kind = k,
        _ => {}
    }
}

impl Step {
    pub fn to_text(&self) -> String {
        let yn = |b: bool| if b { "1" } else { "0" };
        match self {
            Step::Unsupported(raw) => raw.clone(),
            Step::Filter(k, v) => format!("filter {k:?} {}", v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(" ")),
            Step::Layer(a) => format!("layer {a:?}"),
            Step::LayerTurn(cw, h) => match (cw, h) {
                (Some(true), _) => "turn cw".into(),
                (Some(false), _) => "turn ccw".into(),
                (_, Some(true)) => "turn fliph".into(),
                _ => "turn flipv".into(),
            },
            Step::Canvas(op) => format!("canvas {op}"),
            Step::Trim => "trim".into(),
            Step::Flatten => "flatten".into(),
            Step::SelectAll => "selall".into(),
            Step::Deselect => "deselect".into(),
            Step::InvertSelection => "invert".into(),
            Step::Grow(n, g) => format!("grow {n} {}", yn(*g)),
            Step::NewLayer(k) => format!("new {k}"),
            Step::Adjust(t) => format!("adjust {t}"),
            Step::Fill => "fill".into(),
        }
    }

    pub fn from_text(s: &str) -> Option<Step> {
        let (head, rest) = s.trim().split_once(' ').unwrap_or((s.trim(), ""));
        let mut w = rest.split_ascii_whitespace();
        Some(match head {
            "filter" => {
                let name = w.next()?;
                let k = *FILTERS.iter().find(|k| format!("{k:?}") == name)?;
                let values = w.map(str::parse::<f64>).collect::<Result<Vec<_>, _>>().ok()?;
                if !values.iter().all(|v| v.is_finite()) { return None; }
                Step::Filter(k, values)
            }
            "layer" => Step::Layer(*LAYER_ACTIONS.iter().find(|a| format!("{a:?}") == rest.trim())?),
            "turn" => match rest.trim() {
                "cw" => Step::LayerTurn(Some(true), None),
                "ccw" => Step::LayerTurn(Some(false), None),
                "fliph" => Step::LayerTurn(None, Some(true)),
                "flipv" => Step::LayerTurn(None, Some(false)),
                _ => return None,
            },
            "canvas" => Step::Canvas(rest.trim().parse::<u8>().ok().filter(|v| *v < 4)?),
            "trim" if rest.is_empty() => Step::Trim,
            "flatten" if rest.is_empty() => Step::Flatten,
            "selall" if rest.is_empty() => Step::SelectAll,
            "deselect" if rest.is_empty() => Step::Deselect,
            "invert" if rest.is_empty() => Step::InvertSelection,
            "grow" => {
                let n = w.next()?.parse::<u32>().ok().filter(|n| (1..=1000).contains(n))?;
                let grow = match (w.next(), w.next()) {
                    (Some("1"), None) => true,
                    (Some("0"), None) => false,
                    _ => return None,
                };
                Step::Grow(n, grow)
            }
            "new" => Step::NewLayer(rest.trim().parse::<u8>().ok().filter(|v| *v < 4)?),
            "adjust" => {
                paint_core::adjust::Adjust::from_text(rest)?;
                Step::Adjust(rest.trim().to_string())
            }
            "fill" if rest.is_empty() => Step::Fill,
            _ => return None,
        })
    }

    /// Подпись шага в окне.
    pub fn label(&self) -> String {
        match self {
            Step::Unsupported(raw) => format!("✖ {raw}"),
            Step::Filter(k, _) => trf("Фильтр: {0}", &[&filter_title(*k)]),
            Step::Layer(a) => tr(match a {
                LayerAction::Duplicate => "Копировать слой",
                LayerAction::Delete => "Удалить слой",
                LayerAction::Clear => "Очистить слой",
                LayerAction::ClearCopied => "Вырезать",
                LayerAction::Merge => "Слить с нижним",
                LayerAction::Transfer => "Перенести на нижний",
                LayerAction::Up => "Поднять слой",
                LayerAction::Down => "Опустить слой",
            })
            .to_string(),
            Step::LayerTurn(cw, h) => tr(match (cw, h) {
                (Some(false), _) => "Повернуть слой на 90° против часовой",
                (Some(true), _) => "Повернуть слой на 90° по часовой",
                (_, Some(true)) => "Отразить слой по горизонтали",
                _ => "Отразить слой по вертикали",
            })
            .to_string(),
            Step::Canvas(op) => tr(["Отразить по горизонтали", "Отразить по вертикали", "Повернуть на 90° против часовой", "Повернуть на 90° по часовой"][(*op as usize).min(3)]).to_string(),
            Step::Trim => tr("Обрезать по выделению").to_string(),
            Step::Flatten => tr("Свести всё").to_string(),
            Step::SelectAll => tr("Выделить всё").to_string(),
            Step::Deselect => tr("Снять выделение").to_string(),
            Step::InvertSelection => tr("Инвертировать выделение").to_string(),
            Step::Grow(n, g) => trf(if *g { "Расширить выделение на {0} px" } else { "Сузить выделение на {0} px" }, &[n]),
            Step::NewLayer(k) => tr(["Новый слой", "Новая папка", "Новый слой контура", "Новый слой фигур"][(*k as usize).min(3)]).to_string(),
            Step::Adjust(t) => match paint_core::adjust::Adjust::from_text(t) {
                Some(a) => trf("Слой коррекции: {0}", &[&crate::layer_style::adjust_name(&a)]),
                None => t.clone(),
            },
            Step::Fill => tr("Залить").to_string(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Action {
    pub name: String,
    /// Шаги с галочкой «выполнять».
    pub steps: Vec<(bool, Step)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ActionSet {
    pub name: String,
    pub actions: Vec<Action>,
}

impl ActionSet {
    fn rename_action(&mut self, index: usize, name: String, quick: &mut crate::customize::CustomUi) -> bool {
        if self.actions[index].name == name { return false; }
        let old = std::mem::replace(&mut self.actions[index].name, name);
        // A legacy duplicate never identified a single action reliably.
        let target = (!self.name_taken(&old, None)).then_some(self.actions[index].name.as_str());
        quick.update_action_links(&self.name, Some(&old), target)
    }

    fn name_taken(&self, name: &str, except: Option<usize>) -> bool {
        self.actions.iter().enumerate().any(|(i, a)| Some(i) != except && a.name == name)
    }

    fn unique_name(&self, base: String) -> String {
        let mut name = base.clone();
        let mut n = 1;
        while self.name_taken(&name, None) {
            n += 1;
            name = format!("{base} ({n})");
        }
        name
    }

    pub fn to_text(&self) -> String {
        let mut s = String::from("gsact 1\n");
        for a in &self.actions {
            s += &format!("action {}\n", a.name.replace('\n', " "));
            for (on, st) in &a.steps {
                s += &format!("step {} {}\n", *on as u8, st.to_text());
            }
        }
        s
    }

    pub fn from_text(name: &str, text: &str) -> ActionSet {
        let mut set = ActionSet { name: name.to_string(), actions: Vec::new() };
        for line in text.lines() {
            if let Some(n) = line.strip_prefix("action ") {
                set.actions.push(Action { name: n.trim().to_string(), steps: Vec::new() });
            } else if let Some(r) = line.strip_prefix("step ") {
                let Some(action) = set.actions.last_mut() else { continue };
                let (on, raw) = match r.split_once(' ') {
                    Some(("0", raw)) => (false, raw),
                    Some(("1", raw)) => (true, raw),
                    _ => (true, r),
                };
                let step = Step::from_text(raw).unwrap_or_else(|| Step::Unsupported(raw.to_owned()));
                action.steps.push((on, step));
            }
        }
        set
    }
}

fn dir() -> Option<std::path::PathBuf> {
    Some(crate::settings::dir()?.join("actions"))
}

/// Наборы из папки настроек; без них — один пустой «Мои действия».
pub fn load() -> Vec<ActionSet> {
    load_in(dir().as_deref())
}

// Old sets may start directly with an action. Never interpret a future
// format as a partially understood v1 set or rewrite it on the next edit.
fn read_set_text(path: &Path) -> std::io::Result<String> {
    let text = std::fs::read_to_string(path)?;
    let first = text.trim_start_matches('\u{feff}').lines().find(|line| !line.trim().is_empty());
    if !first.is_some_and(|line| line.trim_end() == "gsact 1" || line.starts_with("action ")) {
        return Err(std::io::ErrorKind::InvalidData.into());
    }
    Ok(text)
}

fn check_destination(path: &Path) -> std::io::Result<()> {
    match path.symlink_metadata() {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
        Ok(meta) if !meta.is_file() => Err(std::io::ErrorKind::InvalidInput.into()),
        Ok(_) => read_set_text(path).map(drop),
    }
}

fn load_in(root: Option<&Path>) -> Vec<ActionSet> {
    let mut out: Vec<ActionSet> = root
        .and_then(|d| std::fs::read_dir(d).ok())
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "gsact"))
        .filter_map(|e| {
            let p = e.path();
            let name = p.file_stem()?.to_str()?.to_owned();
            let text = read_set_text(&p).ok()?;
            Some(ActionSet::from_text(&name, text.trim_start_matches('\u{feff}')))
        })
        .collect();
    out.sort_by_key(|s| s.name.to_lowercase());
    if out.is_empty() {
        let mut name = crate::assets::clean_name(tr("Мои действия"));
        let mut n = 1;
        while root.is_some_and(|d| d.join(format!("{name}.gsact")).symlink_metadata().is_ok()) {
            name = crate::assets::clean_name(&trf("Набор {0}", &[&n]));
            n += 1;
        }
        out.push(ActionSet { name, actions: Vec::new() });
    }
    out
}

pub fn save(set: &ActionSet) -> Result<(), String> {
    let d = dir().ok_or(tr("нет папки настроек"))?;
    save_in(&d, set).map_err(|e| e.to_string())
}

// Loaded names are exact file stems. Sanitizing them again aliases A+B and A_B.
fn set_path(d: &Path, name: &str) -> std::io::Result<std::path::PathBuf> {
    let file = format!("{name}.gsact");
    if Path::new(&file).file_name() != Some(file.as_ref()) {
        return Err(std::io::ErrorKind::InvalidInput.into());
    }
    Ok(d.join(file))
}

fn save_in(d: &Path, set: &ActionSet) -> std::io::Result<()> {
    std::fs::create_dir_all(d)?;
    let path = set_path(d, &set.name)?;
    check_destination(&path)?;
    paint_core::io::write_atomic(&path, set.to_text().as_bytes())
}

fn create_set(d: &Path, sets: &[ActionSet]) -> std::io::Result<ActionSet> {
    use std::io::Write;
    std::fs::create_dir_all(d)?;
    let mut n = sets.len();
    loop {
        n += 1;
        let name = crate::assets::clean_name(&trf("Набор {0}", &[&n]));
        if sets.iter().any(|s| s.name == name) { continue; }
        let path = set_path(d, &name)?;
        let mut file = match std::fs::File::create_new(&path) {
            Ok(file) => file,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        };
        let set = ActionSet { name, actions: Vec::new() };
        if let Err(e) = file.write_all(set.to_text().as_bytes()) {
            drop(file);
            let _ = std::fs::remove_file(path);
            return Err(e);
        }
        return Ok(set);
    }
}

fn remove_in(d: &Path, set: &ActionSet) -> std::io::Result<()> {
    let path = set_path(d, &set.name)?;
    check_destination(&path)?;
    match std::fs::remove_file(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

/// Состояние окна «Автодействия».
#[derive(Default)]
pub struct ActionsUi {
    pub sets: Vec<ActionSet>,
    /// Выбрано: набор, действие, шаг.
    pub sel: (usize, Option<usize>, Option<usize>),
    /// Идёт запись в выбранное действие.
    pub recording: bool,
    /// Идёт повтор: шаги не пишутся.
    pub playing: bool,
    save_errors: std::collections::BTreeMap<String, String>,
    pub rename: Option<String>,
    pub loaded: bool,
}

fn persist(set: &ActionSet, errors: &mut std::collections::BTreeMap<String, String>, write: impl FnOnce(&ActionSet) -> Result<(), String>) {
    match write(set) {
        Ok(()) => { errors.remove(&set.name); }
        Err(e) => {
            errors.insert(set.name.clone(), trf("Не удалось сохранить {0}: {1}", &[&set.name, &e]));
        }
    }
}

impl ActionsUi {
    pub(super) fn pending_errors(&self) -> impl Iterator<Item = &String> {
        self.save_errors.values()
    }

    pub(super) fn retry_pending(&mut self, write: impl Fn(&ActionSet) -> Result<(), String>) -> bool {
        for set in &self.sets {
            if self.save_errors.contains_key(&set.name) {
                persist(set, &mut self.save_errors, &write);
            }
        }
        self.save_errors.is_empty()
    }

    fn select(&mut self, set: usize, action: Option<usize>) {
        if (self.sel.0, self.sel.1) != (set, action) {
            self.stop_editing();
        }
        self.sel = (set, action, None);
    }

    fn stop_editing(&mut self) {
        self.recording = false;
        self.rename = None;
    }
}

impl PaintApp {
    /// Записать шаг, если идёт запись.
    pub(crate) fn rec(&mut self, step: Step) {
        self.record_with(step, save);
    }

    fn record_with(&mut self, step: Step, write: impl FnOnce(&ActionSet) -> Result<(), String>) {
        let a = &mut self.actions;
        if !a.recording || a.playing {
            return;
        }
        let (si, Some(ai), _) = a.sel else { return };
        let Some(act) = a.sets.get_mut(si).and_then(|s| s.actions.get_mut(ai)) else { return };
        act.steps.push((true, step));
        let n = act.steps.len() - 1;
        a.sel.2 = Some(n);
        persist(&a.sets[si], &mut a.save_errors, write);
    }

    /// Выполнить один шаг.
    fn run_step(&mut self, step: &Step, write: impl FnOnce(&mut crate::clip::Clip, &crate::clip::Image) -> bool) -> bool {
        match step {
            Step::Unsupported(_) => return false,
            Step::Filter(k, v) => {
                self.open_filter(*k);
                let Some(f) = self.filter.as_mut() else { return false };
                set_filter_params(f, v);
                f.dirty = true;
                self.filter_job = None;
                self.finish_filter(true);
            }
            // A recorded cut must copy the current pixels before erasing them.
            Step::Layer(LayerAction::ClearCopied) => return self.copy_to(true, false, write),
            Step::Layer(a) => return self.layer_action(*a),
            Step::LayerTurn(cw, h) => return self.layer_turn(*cw, *h),
            Step::Canvas(op) => return self.canvas_op(crate::CanvasEdit::Turn(*op)),
            Step::Trim => return self.canvas_op(crate::CanvasEdit::Trim),
            Step::Flatten => return self.canvas_op(crate::CanvasEdit::Flatten),
            Step::SelectAll => self.select_all(),
            Step::Deselect => self.deselect(),
            Step::InvertSelection | Step::Grow(..) => {
                // An empty mask enables painting everywhere. Only an explicit
                // Deselect step should remove the restriction during playback.
                let mut next = self.doc.selection.clone();
                if let Step::Grow(n, grow) = step {
                    next.grow_by(*n, *grow);
                } else {
                    next.invert(self.doc.width, self.doc.height);
                }
                if next.is_empty() {
                    self.status = tr("Нет выделения").to_string();
                    return false;
                }
                self.doc.select(&next.mask, paint_core::selection::Combine::Replace);
                self.sel_dirty = true;
            }
            Step::NewLayer(k) => match k {
                0 => self.add_layer(false),
                1 => self.add_layer(true),
                2 => self.add_linework_layer(),
                _ => self.add_shape_layer(),
            },
            Step::Adjust(t) => {
                if let Some(a) = paint_core::adjust::Adjust::from_text(t) {
                    self.add_adjust_layer(a);
                }
            }
            Step::Fill => return self.fill_selection(),
        }
        true
    }

    /// Повторить действие с шага `from`: одна запись истории на всё действие.
    pub(crate) fn play_action(&mut self, si: usize, ai: usize, from: usize) {
        self.play_with_clipboard(si, ai, from, crate::clip::Clip::set_image);
    }

    fn play_with_clipboard(&mut self, si: usize, ai: usize, from: usize, mut write: impl FnMut(&mut crate::clip::Clip, &crate::clip::Image) -> bool) {
        if self.actions.recording {
            self.status = tr("Перед запуском действия остановите запись").to_string();
            return;
        }
        let Some(act) = self.actions.sets.get(si).and_then(|s| s.actions.get(ai)).cloned() else { return };
        if !act.steps.iter().skip(from).any(|(on, _)| *on) { return; }
        // Check the entire requested range before even the first destructive step.
        for (index, (enabled, step)) in act.steps.iter().enumerate().skip(from) {
            if *enabled && matches!(step, Step::Unsupported(_)) {
                self.status = format!("{} · #{} · {}", act.name, index + 1, step.label());
                return;
            }
        }
        // Finishing an empty caption can remove the intended target.
        let target = self.selected_uid();
        if !self.finish_pending_scene() { return; }
        self.finish_drawing_for_write();
        if self.selected_uid() != target { return; }
        self.actions.playing = true;
        self.doc.begin_history_group();
        let mark = self.doc.history_mark();
        let completed = act.steps.iter().skip(from).all(|(on, st)| !*on || self.run_step(st, &mut write));
        self.doc.squash_since(mark);
        self.doc.end_history_group();
        self.actions.playing = false;
        if !completed && self.doc.history_mark() == mark {
            return;
        }
        // Do not enumerate every empty tile on large canvases after a macro.
        self.invalidate_display();
        self.nav = None;
        self.nav_dirty.clear();
        self.dirty |= self.doc.history_mark() != mark;
        if completed {
            self.status = trf("Выполнено действие «{0}»", &[&act.name]);
        }
    }

    pub(crate) fn actions_window(&mut self, ctx: &egui::Context) {
        if !self.show_actions {
            return;
        }
        if !self.actions.loaded {
            self.actions.sets = load();
            self.actions.loaded = true;
        }
        let mut open = true;
        let mut links_changed = false;
        let mut play: Option<(usize, usize, usize)> = None;
        egui::Window::new(tr("Автодействия")).id(egui::Id::new("auto_actions")).open(&mut open).default_width(300.0).resizable(true).show_fitted(ctx, |ui| {
            let a = &mut self.actions;
            // Show unsaved sets even after the user switches to a different one.
            if !a.save_errors.is_empty() {
                for set in &a.sets {
                    let Some(message) = a.save_errors.get(&set.name) else { continue };
                    let retry = ui.push_id(&set.name, |ui| {
                        ui.colored_label(ui.visuals().error_fg_color, message);
                        ui.button(tr("Сохранить")).clicked()
                    }).inner;
                    if retry { persist(set, &mut a.save_errors, save); }
                }
            }
            // набор
            ui.horizontal(|ui| {
                let cur = a.sets.get(a.sel.0).map(|s| s.name.clone()).unwrap_or_default();
                egui::ComboBox::from_id_salt("action_set").selected_text(cur).width(150.0).show_ui(ui, |ui| {
                    let mut chosen = None;
                    for (i, s) in a.sets.iter().enumerate() {
                        if ui.selectable_label(i == a.sel.0, &s.name).clicked() {
                            chosen = Some(i);
                        }
                    }
                    if let Some(i) = chosen { a.select(i, None); }
                });
                if ui.button(tr("Новый набор")).clicked() {
                    let Some(d) = dir() else { self.status = tr("нет папки настроек").to_string(); return };
                    match create_set(&d, &a.sets) {
                        Ok(set) => {
                            a.sets.push(set);
                            a.select(a.sets.len() - 1, None);
                        }
                        Err(e) => self.status = trf("Не удалось сохранить {0}: {1}", &[&d.display(), &e]),
                    }
                }
            });
            let si = a.sel.0.min(a.sets.len().saturating_sub(1));
            ui.separator();
            egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                let Some(set) = a.sets.get_mut(si) else { return };
                let mut changed = false;
                let mut clicked = None;
                for (ai, act) in set.actions.iter_mut().enumerate() {
                    let selected = a.sel.1 == Some(ai);
                    let rec = selected && a.recording;
                    let title = if rec { format!("● {}", act.name) } else { act.name.clone() };
                    let r = ui.selectable_label(selected && a.sel.2.is_none(), egui::RichText::new(title).strong());
                    if r.clicked() {
                        clicked = Some(ai);
                    }
                    if r.double_clicked() {
                        play = Some((si, ai, 0));
                    }
                    if selected {
                        ui.indent(("steps", ai), |ui| {
                            for (k, (on, st)) in act.steps.iter_mut().enumerate() {
                                ui.horizontal(|ui| {
                                    changed |= ui.checkbox(on, "").changed();
                                    if ui.selectable_label(a.sel.2 == Some(k), st.label()).clicked() {
                                        a.sel.2 = Some(k);
                                    }
                                });
                            }
                            if act.steps.is_empty() {
                                ui.label(egui::RichText::new(tr("Пусто: нажмите «Запись» и выполните команды меню")).small());
                            }
                        });
                    }
                }
                if changed {
                    persist(set, &mut a.save_errors, save);
                }
                if let Some(ai) = clicked { a.select(si, Some(ai)); }
            });
            ui.separator();
            let has_act = a.sel.1.is_some();
            let mut delete_set = false;
            let n_sets = a.sets.len();
            ui.horizontal_wrapped(|ui| {
                if ui.button(tr("Новое действие")).clicked() {
                    if let Some(set) = a.sets.get_mut(si) {
                        let n = set.actions.len() + 1;
                        set.actions.push(Action { name: set.unique_name(trf("Действие {0}", &[&n])), steps: Vec::new() });
                        persist(set, &mut a.save_errors, save);
                        a.select(si, Some(n - 1));
                        a.recording = true;
                    }
                }
                let rec_label = if a.recording { tr("Стоп") } else { tr("Запись") };
                if ui.add_enabled(has_act, egui::Button::new(rec_label)).clicked() {
                    a.recording = !a.recording;
                }
                if ui.add_enabled(has_act && !a.recording, egui::Button::new(tr("Пуск"))).on_hover_text(tr("С выбранного шага или с начала; отменяется одним шагом")).clicked() {
                    if let (Some(ai), from) = (a.sel.1, a.sel.2.unwrap_or(0)) {
                        play = Some((si, ai, from));
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                let Some(set) = a.sets.get_mut(si) else { return };
                let mut changed = false;
                let mut target = a.sel.1;
                if let Some(ai) = a.sel.1.filter(|&i| i < set.actions.len()) {
                    match a.sel.2.filter(|&k| k < set.actions[ai].steps.len()) {
                        Some(k) => {
                            let steps = &mut set.actions[ai].steps;
                            if ui.add_enabled(k > 0, egui::Button::new("▲")).clicked() {
                                steps.swap(k, k - 1);
                                a.sel.2 = Some(k - 1);
                                changed = true;
                            }
                            if ui.add_enabled(k + 1 < steps.len(), egui::Button::new("▼")).clicked() {
                                steps.swap(k, k + 1);
                                a.sel.2 = Some(k + 1);
                                changed = true;
                            }
                            if ui.button(tr("Копировать шаг")).clicked() {
                                let s = steps[k].clone();
                                steps.insert(k + 1, s);
                                a.sel.2 = Some(k + 1);
                                changed = true;
                            }
                            if ui.button(tr("Удалить шаг")).clicked() {
                                steps.remove(k);
                                a.sel.2 = None;
                                changed = true;
                            }
                        }
                        None => {
                            if ui.button(tr("Копировать действие")).clicked() {
                                let mut c = set.actions[ai].clone();
                                c.name = set.unique_name(trf("{0} (копия)", &[&c.name]));
                                set.actions.insert(ai + 1, c);
                                target = Some(ai + 1);
                                changed = true;
                            }
                            if ui.button(tr("Переименовать")).clicked() {
                                a.rename = Some(set.actions[ai].name.clone());
                            }
                            if ui.button(tr("Удалить действие")).clicked() {
                                let removed = set.actions.remove(ai);
                                links_changed |= self.custom.update_action_links(&set.name, Some(&removed.name), None);
                                target = None;
                                changed = true;
                            }
                        }
                    }
                } else if ui.add_enabled(n_sets > 1, egui::Button::new(tr("Удалить набор"))).clicked() {
                    delete_set = true;
                }
                if changed {
                    persist(set, &mut a.save_errors, save);
                }
                if target != a.sel.1 { a.select(si, target); }
            });
            if delete_set {
                let Some(d) = dir() else { self.status = tr("нет папки настроек").to_string(); return };
                match remove_in(&d, &a.sets[si]) {
                    Ok(()) => {
                        a.save_errors.remove(&a.sets[si].name);
                        let removed = a.sets.remove(si);
                        links_changed |= self.custom.update_action_links(&removed.name, None, None);
                        a.select(0, None);
                    }
                    Err(e) => self.status = format!("{}: {e}", a.sets[si].name),
                }
            }
            if let Some(name) = a.rename.as_mut() {
                let mut done = false;
                ui.horizontal(|ui| {
                    ui.text_edit_singleline(name);
                    let duplicate = a.sets[si].name_taken(name.trim(), a.sel.1);
                    done = ui.add_enabled(!duplicate, egui::Button::new("OK")).clicked();
                    if duplicate { ui.label(tr("В наборе есть действия с одинаковым именем. Измените имя.")); }
                });
                if done {
                    let n = name.trim().to_string();
                    a.rename = None;
                    if let (Some(set), Some(ai)) = (a.sets.get_mut(si), a.sel.1) {
                        if ai < set.actions.len() && !n.is_empty() {
                            links_changed |= set.rename_action(ai, n, &mut self.custom);
                            persist(set, &mut a.save_errors, save);
                        }
                    }
                }
            }
        });
        if links_changed { self.save_settings(); }
        if !open {
            self.show_actions = false;
            self.actions.stop_editing();
        }
        if let Some((si, ai, from)) = play {
            self.play_action(si, ai, from);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsaved_action_set_cancels_window_close_on_clean_canvas() {
        let mut app = PaintApp::new(None, crate::pen::new_feed());
        let set = ActionSet { name: "pending".into(), actions: vec![] };
        persist(&set, &mut app.actions.save_errors, |_| Err("disk full".into()));
        app.actions.sets.push(set);
        assert!(!app.any_dirty() && !app.show_actions);
        let ctx = egui::Context::default();
        let mut raw = egui::RawInput::default();
        raw.viewports.entry(egui::ViewportId::ROOT).or_default().events.push(egui::ViewportEvent::Close);
        let out = ctx.run(raw, |ctx| app.check_exit(ctx));
        assert!(app.exit_ask && !app.exit_ok);
        assert!(out.viewport_output[&egui::ViewportId::ROOT].commands.iter()
            .any(|cmd| matches!(cmd, egui::ViewportCommand::CancelClose)));

        app.exit_ask = false;
        app.exit_saving = true;
        app.dirty = true;
        app.exit_waiting = Some(app.active_tab);
        let _ = ctx.run(Default::default(), |ctx| {
            app.check_exit_with(ctx, |_| panic!("canvas save was cancelled"));
        });
        assert!(!app.exit_ok && !app.exit_saving && app.dirty);
        assert!(app.actions.pending_errors().next().is_some());

        app.dirty = false;
        app.exit_saving = true;
        app.check_exit_with(&ctx, |_| Err("still full".into()));
        assert!(!app.exit_ok && !app.exit_saving && app.show_actions);
        assert!(app.actions.pending_errors().next().unwrap().contains("still full"));

        app.exit_saving = true;
        app.check_exit_with(&ctx, |set| {
            assert_eq!(set.name, "pending");
            Ok(())
        });
        assert!(app.exit_ok && !app.exit_saving);
        assert!(app.actions.pending_errors().next().is_none());
    }

    #[test]
    fn failed_action_write_keeps_step_and_retries_latest_state() {
        let id = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let d = std::env::temp_dir().join(format!("gs-retry-{}-{id}", std::process::id()));
        std::fs::create_dir(&d).unwrap();
        let root = d.join("actions");
        std::fs::write(&root, "occupied").unwrap();
        let write = |set: &ActionSet| save_in(&root, set).map_err(|e| e.to_string());
        let mut app = PaintApp::new(None, crate::pen::new_feed());
        for name in ["first", "other"] {
            app.actions.sets.push(ActionSet {
                name: name.into(), actions: vec![Action { name: "test".into(), steps: vec![] }],
            });
        }
        app.actions.select(0, Some(0));
        app.actions.recording = true;
        app.record_with(Step::Fill, write);
        app.record_with(Step::Deselect, write);
        let a = &mut app.actions;
        a.select(1, Some(0));
        persist(&a.sets[1], &mut a.save_errors, write);
        assert_eq!(a.save_errors.len(), 2);
        assert_eq!(std::fs::read_to_string(&root).unwrap(), "occupied");
        std::fs::remove_file(&root).unwrap();
        persist(&a.sets[0], &mut a.save_errors, write);
        assert!(!a.save_errors.contains_key("first"));
        assert!(a.save_errors.contains_key("other"));
        let loaded = load_in(Some(&root));
        assert_eq!(loaded[0].actions[0].steps, [(true, Step::Fill), (true, Step::Deselect)]);
        persist(&a.sets[1], &mut a.save_errors, write);
        assert!(a.save_errors.is_empty());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn quick_links_follow_rename_across_panels_and_reload() {
        use crate::customize::{Cmd, CustomUi, QuickSet};
        let mut set = ActionSet::from_text("A", "gsact 1\naction old\nstep 1 fill\n");
        let old = Cmd::Auto("A".into(), "old".into()).id();
        let new = Cmd::Auto("A".into(), "new".into()).id();
        let other = Cmd::Auto("B".into(), "old".into()).id();
        let mut quick = CustomUi {
            quick: ["one", "two"].map(|name| QuickSet {
                name: name.into(), cmds: vec![other.clone(), old.clone(), Cmd::Window(1).id()],
            }).to_vec(),
            ..Default::default()
        };
        set.rename_action(0, "new".into(), &mut quick);
        let mut settings = crate::settings::Settings::default();
        quick.save(&mut settings);
        let mut loaded = CustomUi::default();
        loaded.load(&crate::settings::Settings::from_text(&settings.to_text()));
        assert_eq!(loaded.quick.len(), 2);
        for panel in &loaded.quick {
            assert_eq!(panel.cmds, [other.clone(), new.clone(), Cmd::Window(1).id()]);
        }
        assert!(loaded.update_action_links("A", Some("new"), None));
        assert!(!loaded.update_action_links("A", Some("new"), None));
        for panel in &loaded.quick {
            assert_eq!(panel.cmds, [other.clone(), Cmd::Window(1).id()]);
        }
        assert!(loaded.update_action_links("B", None, None));
        for panel in &loaded.quick {
            assert_eq!(panel.cmds, [Cmd::Window(1).id()]);
        }
    }

    #[test]
    fn action_names_skip_existing_suffixes_and_allow_unchanged_name() {
        let set = ActionSet::from_text("test", "gsact 1\naction X\naction X (2)\n");
        assert_eq!(set.unique_name("X".into()), "X (3)");
        assert_eq!(set.unique_name("Y".into()), "Y");
        assert!(!set.name_taken("X", Some(0)));
        assert!(set.name_taken("X", Some(1)));
    }

    #[test]
    fn action_selection_does_not_redirect_recording_or_rename() {
        let mut ui = ActionsUi {
            sel: (0, Some(0), Some(2)),
            recording: true,
            rename: Some("draft".into()),
            ..Default::default()
        };
        ui.select(0, Some(0));
        assert_eq!(ui.sel.2, None);
        assert!(ui.recording && ui.rename.is_some());
        ui.select(0, Some(1));
        assert!(!ui.recording && ui.rename.is_none());
        ui.recording = true;
        ui.rename = Some("second".into());
        ui.select(1, Some(1));
        assert!(!ui.recording && ui.rename.is_none());
    }

    #[cfg(unix)]
    #[test]
    fn action_writes_leave_broken_links_in_place() {
        let d = std::env::temp_dir().join(format!("gs-link-{}", std::process::id()));
        std::fs::create_dir(&d).unwrap();
        let set = load_in(Some(&d)).remove(0);
        let path = set_path(&d, &set.name).unwrap();
        std::os::unix::fs::symlink("missing", &path).unwrap();
        assert_ne!(load_in(Some(&d))[0].name, set.name);
        assert!(save_in(&d, &set).is_err());
        assert!(remove_in(&d, &set).is_err());
        assert_eq!(path.read_link().unwrap(), Path::new("missing"));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn incompatible_action_files_are_not_played_replaced_or_removed() {
        let d = std::env::temp_dir().join(format!("gs-versions-{}", std::process::id()));
        std::fs::create_dir(&d).unwrap();
        let path = set_path(&d, &load_in(Some(&d))[0].name).unwrap();
        let future = b"gsact 2\naction future\nstep 1 layer Clear\n";
        std::fs::write(&path, future).unwrap();
        let fallback = load_in(Some(&d));
        assert!(fallback[0].actions.is_empty());
        assert_ne!(set_path(&d, &fallback[0].name).unwrap(), path);
        std::fs::write(&path, "\u{feff}gsact 1\r\naction valid\r\nstep 1 fill\r\n").unwrap();
        let current = load_in(Some(&d)).remove(0);
        assert_eq!(current.actions[0].steps, [(true, Step::Fill)]);
        for bytes in [future.as_slice(), b"other file", b"\xff", b""] {
            std::fs::write(&path, bytes).unwrap();
            assert!(save_in(&d, &current).is_err());
            assert!(remove_in(&d, &current).is_err());
            assert_eq!(std::fs::read(&path).unwrap(), bytes);
        }
        std::fs::write(&path, "action legacy\nstep 1 selall\n").unwrap();
        let legacy = load_in(Some(&d)).remove(0);
        assert_eq!(legacy.actions[0].steps, [(true, Step::SelectAll)]);
        save_in(&d, &legacy).unwrap();
        assert_eq!(load_in(Some(&d)), [legacy]);
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn action_files_keep_distinct_names_on_save_and_delete() {
        let id = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let d = std::env::temp_dir().join(format!("gs-actions-{}-{id}", std::process::id()));
        std::fs::create_dir(&d).unwrap();
        let original = d.join("A+B.gsact");
        let neighbor = d.join("A_B.gsact");
        let other = "gsact 1\naction keep\n";
        std::fs::write(&original, "gsact 1\naction old\n").unwrap();
        std::fs::write(&neighbor, other).unwrap();
        let mut set = load_in(Some(&d)).into_iter().find(|s| s.name == "A+B").unwrap();
        set.actions[0].name = "new".into();
        save_in(&d, &set).unwrap();
        let saved = std::fs::read_to_string(&original).unwrap();
        let untouched = std::fs::read_to_string(&neighbor).unwrap();
        remove_in(&d, &set).unwrap();
        let removed = !original.exists();
        let remaining = std::fs::read_to_string(&neighbor).ok();
        let first = create_set(&d, &[]).unwrap();
        let first_path = set_path(&d, &first.name).unwrap();
        std::fs::write(&first_path, other).unwrap();
        let second = create_set(&d, &[]).unwrap();
        assert_ne!(second.name, first.name);
        assert_eq!(std::fs::read_to_string(first_path).unwrap(), other);
        assert!(set_path(&d, "../outside").is_err());
        std::fs::remove_dir_all(&d).unwrap();
        assert_eq!(saved, set.to_text());
        assert_eq!(untouched, other);
        assert!(removed);
        assert_eq!(remaining.as_deref(), Some(other));
    }

    #[test]
    fn recorded_cut_requires_a_successful_clipboard_write() {
        let mut app = PaintApp::new(None, crate::pen::new_feed());
        app.doc = paint_core::Document::new(32, 32);
        app.selected = vec![0];
        let red = paint_core::pixel::from_rgba8([255, 0, 0, 255]);
        app.doc.layers[0].pixels.set(3, 3, red);
        let step = Step::Layer(LayerAction::ClearCopied);
        let action = Action { name: "Cut".into(), steps: vec![(true, step), (true, Step::NewLayer(0))] };
        app.actions.sets = vec![ActionSet { name: "test".into(), actions: vec![action] }];
        app.play_with_clipboard(0, 0, 0, |_, _| false);
        assert!(!app.actions.playing);
        assert_eq!(app.doc.layers.len(), 1);
        assert!(!app.dirty);
        assert_eq!(app.doc.layers[0].pixels.get(3, 3), red);
        assert!(!app.doc.can_undo());
        app.play_with_clipboard(0, 0, 0, |_, image| {
            assert!(image.rgba.as_chunks::<4>().0.contains(&[255, 0, 0, 255]));
            true
        });
        assert_eq!(app.doc.layers.len(), 2);
        assert_eq!(app.doc.layers[0].pixels.get(3, 3), [0; 4]);
        app.undo();
        assert_eq!(app.doc.layers[0].pixels.get(3, 3), red);
    }

    fn replay_color_filter(kind: FilterKind) {
        let mut app = PaintApp::new(None, crate::pen::new_feed());
        app.doc = paint_core::Document::new(16, 16);
        app.selected = vec![0];
        let red = paint_core::pixel::from_rgba8([255, 0, 0, 255]);
        let blue = paint_core::pixel::from_rgba8([0, 0, 255, 255]);
        app.doc.layers[0].pixels.set(1, 1, red);
        app.doc.layers[0].pixels.set(2, 1, blue);
        app.open_filter(kind);
        let f = app.filter.as_mut().unwrap();
        f.hs.hue = 90;
        f.hue_target = Some(egui::Color32::RED);
        f.hue_width = 23;
        f.selective[0] = [50, -5, 3, 0];
        f.selective[8] = [-10, 20, 0, 70];
        let bands = f.selective;
        let expected = crate::filter_result(f, 16, 16, egui::Color32::BLACK);
        assert_ne!(expected.get(1, 1), red);
        assert_eq!(expected.get(2, 1), blue);
        let step = Step::Filter(kind, filter_params(f));
        let set = ActionSet { name: "test".into(), actions: vec![Action { name: "color".into(), steps: vec![(true, step)] }] };
        let loaded = ActionSet::from_text("test", &set.to_text());
        assert_eq!(loaded, set);
        f.hue_target = None;
        f.hue_width = 180;
        f.selective = [[0; 4]; 9];
        app.finish_filter(false);
        app.actions.sets = vec![loaded];
        app.play_action(0, 0, 0);
        assert!(app.doc.layers[0].pixels == expected);
        let last = app.filter_last.as_ref().unwrap();
        if kind == FilterKind::SelectiveColor {
            assert_eq!(last.selective, bands);
        } else {
            assert_eq!(last.hue_target, Some(egui::Color32::RED));
            assert_eq!(last.hue_width, 23);
        }
    }

    #[test]
    fn color_action_selective_round_trip() {
        replay_color_filter(FilterKind::SelectiveColor);
    }

    #[test]
    fn color_action_hue_round_trip() {
        replay_color_filter(FilterKind::HueSaturation);
    }

    #[test]
    fn color_action_legacy_hue_uses_whole_range() {
        let mut app = PaintApp::new(None, crate::pen::new_feed());
        app.open_filter(FilterKind::HueSaturation);
        let f = app.filter.as_mut().unwrap();
        f.hue_target = Some(egui::Color32::BLUE);
        set_filter_params(f, &[30., 0., 0., 0.]);
        assert_eq!(f.hs.hue, 30);
        assert_eq!(f.hue_target, None);
    }

    #[test]
    fn steps_round_trip() {
        let steps = vec![
            Step::Filter(FilterKind::Distort(DistortKind::Wave), vec![1.0, 2.5, -3.0]),
            Step::Filter(FilterKind::GaussianBlur, vec![]),
            Step::Layer(LayerAction::Duplicate),
            Step::Layer(LayerAction::ClearCopied),
            Step::LayerTurn(Some(true), None),
            Step::LayerTurn(None, Some(false)),
            Step::Canvas(3),
            Step::Trim,
            Step::Flatten,
            Step::SelectAll,
            Step::Deselect,
            Step::InvertSelection,
            Step::Grow(5, false),
            Step::NewLayer(2),
            Step::Adjust("gradient 0 0 0 0 1 255 255 255".into()),
            Step::Fill,
        ];
        for s in &steps {
            assert_eq!(Step::from_text(&s.to_text()).as_ref(), Some(s), "{}", s.to_text());
        }
        let set = ActionSet { name: "н".into(), actions: vec![Action { name: "А б".into(), steps: steps.into_iter().map(|s| (true, s)).collect() }] };
        assert_eq!(ActionSet::from_text("н", &set.to_text()), set);
        assert_eq!(Step::from_text("canvas 9"), None);
        for value in ["bad", "NaN", "inf"] {
            let text = format!("gsact 1\naction test\nstep 1 filter GaussianBlur 1 {value} 3\n");
            let loaded = ActionSet::from_text("test", &text);
            assert!(matches!(loaded.actions[0].steps[0].1, Step::Unsupported(_)));
            assert_eq!(loaded.to_text(), text);
        }
        assert_eq!(Step::from_text("что-то"), None);
    }

    #[test]
    fn long_action_undo_preserves_the_whole_action_and_previous_step() {
        let mut app = PaintApp::new(None, crate::pen::new_feed());
        app.doc = paint_core::Document::new(16, 16);
        app.selected = vec![0];
        app.add_layer(false);
        let count = paint_core::document::HISTORY_STEPS + 2;
        let action = Action { name: "many layers".into(), steps: vec![(true, Step::NewLayer(0)); count] };
        app.actions.sets = vec![ActionSet { name: "test".into(), actions: vec![action] }];
        app.play_action(0, 0, 0);
        assert_eq!(app.doc.layers.len(), 2 + count);
        app.undo();
        assert_eq!(app.doc.layers.len(), 2);
        app.undo();
        assert_eq!(app.doc.layers.len(), 1);
        app.redo();
        app.redo();
        assert_eq!(app.doc.layers.len(), 2 + count);
    }

    #[test]
    fn refused_layer_steps_cannot_clear_the_wrong_layer() {
        let mut app = PaintApp::new(None, crate::pen::new_feed());
        app.doc = paint_core::Document::new(16, 16);
        app.selected = vec![0];
        let pixel = paint_core::pixel::from_rgba8([255, 0, 0, 255]);
        app.doc.layers[0].pixels.set(2, 3, pixel);
        for op in [LayerAction::Merge, LayerAction::Transfer, LayerAction::Up, LayerAction::Down] {
            let action = Action { name: "stop".into(), steps: vec![
                (true, Step::Layer(op)), (true, Step::Layer(LayerAction::Clear)),
            ] };
            app.actions.sets = vec![ActionSet { name: "test".into(), actions: vec![action] }];
            app.play_action(0, 0, 0);
            assert_eq!(app.doc.layers[0].pixels.get(2, 3), pixel, "{op:?}");
            assert!(!app.dirty && !app.doc.can_undo());
        }
        for op in [LayerAction::Delete, LayerAction::Clear] {
            app.doc.layers[0].lock_all = true;
            app.actions.sets[0].actions[0].steps = vec![(true, Step::Layer(op)), (true, Step::NewLayer(0))];
            app.play_action(0, 0, 0);
            assert_eq!(app.doc.layers.len(), 1);
            assert!(!app.doc.can_undo());
        }
        app.doc.layers[0].lock_all = false;
        app.play_action(0, 0, 0);
        assert_eq!(app.doc.layers.len(), 2);
        assert_eq!(app.doc.layers[0].pixels.get(2, 3)[3], 0);
        app.undo();
        assert_eq!(app.doc.layers.len(), 1);
        assert_eq!(app.doc.layers[0].pixels.get(2, 3), pixel);
    }

    #[test]
    fn rejected_layer_turn_stops_action_and_keeps_prior_steps_undoable() {
        let mut app = PaintApp::new(None, crate::pen::new_feed());
        app.doc = paint_core::Document::new(16, 16);
        app.selected = vec![0];
        let action = Action { name: "turn".into(), steps: vec![
            (true, Step::SelectAll), (true, Step::LayerTurn(Some(true), None)), (true, Step::NewLayer(0)),
        ] };
        app.actions.sets = vec![ActionSet { name: "test".into(), actions: vec![action] }];
        app.doc.layers[0].lock_move = true;
        app.play_action(0, 0, 1);
        assert_eq!(app.doc.layers.len(), 1);
        assert!(!app.dirty && !app.doc.can_undo());
        assert_eq!(app.status, tr("Трансформировать можно видимый обычный слой без запрета перемещения").to_string());
        app.doc.layers[0].lock_move = false;
        app.doc.layers[0].visible = false;
        app.actions.sets[0].actions[0].steps[1].1 = Step::LayerTurn(None, Some(true));
        app.play_action(0, 0, 0);
        assert_eq!(app.doc.layers.len(), 1);
        assert_eq!(app.doc.undo_steps(), 1);
        assert!(!app.doc.selection.is_empty());
        app.undo();
        assert!(app.doc.selection.is_empty());
        app.redo();
        assert!(!app.doc.selection.is_empty());
        app.undo();
        app.doc.layers[0].visible = true;
        // A valid flip of an empty layer is a no-op, not a rejection.
        app.play_action(0, 0, 1);
        assert_eq!(app.doc.layers.len(), 2);
        app.undo();
        assert_eq!(app.doc.layers.len(), 1);
    }

    #[test]
    fn rejected_fill_stops_action_but_matching_color_continues() {
        let mut app = PaintApp::new(None, crate::pen::new_feed());
        app.doc = paint_core::Document::new(16, 16);
        app.selected = vec![0];
        let action = Action { name: "fill".into(), steps: vec![
            (true, Step::Fill), (true, Step::NewLayer(0)),
        ] };
        app.actions.sets = vec![ActionSet { name: "test".into(), actions: vec![action] }];
        app.doc.layers[0].lock_paint = true;
        app.play_action(0, 0, 0);
        assert_eq!(app.doc.layers.len(), 1);
        assert!(!app.dirty && !app.doc.can_undo());
        assert_eq!(app.status, tr("Заливать можно видимый обычный слой без запрета рисования").to_string());
        app.doc.layers[0].lock_paint = false;
        app.fill_selection();
        let steps = app.doc.undo_steps();
        app.play_action(0, 0, 0);
        assert_eq!(app.doc.layers.len(), 2);
        assert_eq!(app.doc.undo_steps(), steps + 1);
        app.undo();
        assert_eq!(app.doc.layers.len(), 1);
        assert_ne!(app.doc.layers[0].pixels.get(0, 0)[3], 0);
    }

    #[test]
    fn oversized_fill_stops_action_and_keeps_previous_steps_undoable() {
        let mut app = PaintApp::new(None, crate::pen::new_feed());
        app.doc = paint_core::Document::new(100_000, 100_000);
        app.selected = vec![0];
        let action = Action { name: "large".into(), steps: vec![
            (true, Step::NewLayer(0)), (true, Step::Fill), (true, Step::NewLayer(0)),
        ] };
        app.actions.sets = vec![ActionSet { name: "test".into(), actions: vec![action] }];
        app.play_action(0, 0, 0);
        assert_eq!(app.doc.layers.len(), 2);
        assert_eq!(app.doc.undo_steps(), 1);
        app.undo();
        assert_eq!(app.doc.layers.len(), 1);
    }

    #[test]
    fn sparse_action_does_not_queue_the_whole_canvas() {
        let mut app = PaintApp::new(None, crate::pen::new_feed());
        app.doc = paint_core::Document::new(100_000, 100_000);
        app.selected = vec![0];
        app.wrap_around = false;
        let action = Action { name: "duplicate".into(), steps: vec![(true, Step::Layer(LayerAction::Duplicate))] };
        app.actions.sets = vec![ActionSet { name: "test".into(), actions: vec![action] }];
        app.play_action(0, 0, 0);
        assert_eq!(app.doc.layers.len(), 2);
        assert!(app.queue.is_empty() && app.queued.is_empty());
    }

    #[test]
    fn flatten_action_targets_result_for_next_step() {
        let mut app = PaintApp::new(None, crate::pen::new_feed());
        app.doc = paint_core::Document::new(32, 32);
        app.doc.layers.push(paint_core::Layer::new("upper"));
        app.selected = vec![1];
        app.picked_layers.insert(app.doc.layers[1].uid);
        let action = Action { name: "flatten".into(), steps: vec![
            (true, Step::Flatten), (true, Step::Layer(LayerAction::Duplicate)),
        ] };
        app.actions.sets = vec![ActionSet { name: "test".into(), actions: vec![action] }];
        app.play_action(0, 0, 0);
        assert_eq!(app.doc.layers.len(), 2);
        assert!(app.doc.layer(&app.selected).is_some());
        assert!(app.picked_layers.is_empty());
        app.undo();
        assert_eq!(app.doc.layers[1].name, "upper");
        app.redo();
        assert_eq!(app.doc.layers.len(), 2);
    }

    #[test]
    fn rejected_filter_stops_action_but_empty_valid_filter_continues() {
        let mut app = PaintApp::new(None, crate::pen::new_feed());
        app.doc = paint_core::Document::new(32, 32);
        app.selected = vec![0];
        app.doc.layers[0].lock_paint = true;
        let action = Action { name: "blur".into(), steps: vec![
            (true, Step::Filter(FilterKind::Blur, vec![])),
            (true, Step::NewLayer(0)),
        ] };
        app.actions.sets = vec![ActionSet { name: "test".into(), actions: vec![action] }];
        app.play_action(0, 0, 0);
        assert_eq!(app.doc.layers.len(), 1);
        assert!(!app.doc.can_undo() && !app.dirty);
        assert_eq!(app.status, tr("Фильтр применяется к обычному слою без запрета рисования").to_string());
        app.doc.layers[0].lock_paint = false;
        app.play_action(0, 0, 0);
        assert_eq!(app.doc.layers.len(), 2);
        assert_eq!(app.doc.undo_steps(), 1);
    }

    #[test]
    fn empty_selection_result_does_not_turn_local_clear_into_global_clear() {
        use paint_core::selection::rect;
        let mut app = PaintApp::new(None, crate::pen::new_feed());
        app.doc = paint_core::Document::new(8, 8);
        app.selected = vec![0];
        let pixel = paint_core::pixel::from_rgba8([255, 0, 0, 255]);
        app.doc.layers[0].pixels.set(2, 2, pixel);
        app.doc.layers[0].pixels.set(6, 6, pixel);
        let action = Action { name: "local".into(), steps: vec![
            (true, Step::Grow(1, false)), (true, Step::Layer(LayerAction::Clear)),
        ] };
        app.actions.sets = vec![ActionSet { name: "test".into(), actions: vec![action] }];
        for (step, mask) in [
            (Step::Grow(1, false), rect(2., 2., 3., 3.)),
            (Step::Grow(1, true), Default::default()),
            (Step::InvertSelection, rect(0., 0., 8., 8.)),
        ] {
            app.actions.sets[0].actions[0].steps[0].1 = step;
            app.doc.selection.mask = mask.clone();
            app.play_action(0, 0, 0);
            assert_eq!(app.doc.layers[0].pixels.get(6, 6), pixel);
            assert_eq!(app.doc.layers[0].pixels.get(2, 2), pixel);
            assert!(app.doc.selection.mask == mask);
            assert!(!app.dirty && !app.doc.can_undo());
            assert_eq!(app.status, tr("Нет выделения").to_string());
        }
        app.doc.selection.mask = rect(1., 1., 4., 4.);
        for step in [Step::Grow(1, false), Step::InvertSelection, Step::Deselect] {
            let outside = matches!(step, Step::Grow(..));
            let inside = matches!(step, Step::InvertSelection);
            app.actions.sets[0].actions[0].steps[0].1 = step;
            app.play_action(0, 0, 0);
            assert_eq!(app.doc.layers[0].pixels.get(6, 6) == pixel, outside);
            assert_eq!(app.doc.layers[0].pixels.get(2, 2) == pixel, inside);
            assert_eq!(app.doc.undo_steps(), 1);
            app.undo();
            assert!(app.doc.selection.mask == rect(1., 1., 4., 4.));
            assert_eq!(app.doc.layers[0].pixels.get(6, 6), pixel);
            assert_eq!(app.doc.layers[0].pixels.get(2, 2), pixel);
        }
    }

    #[test]
    fn macro_never_retargets_after_empty_caption_is_removed() {
        for quick in [false, true] {
            let mut app = PaintApp::new(None, crate::pen::new_feed());
            app.doc = paint_core::Document::new(16, 16);
            app.selected = vec![0];
            let uid = app.selected_uid();
            app.actions.loaded = true;
            app.actions.sets = vec![ActionSet::from_text("A", "gsact 1\naction X\nstep 1 layer Delete\nstep 1 new 0\n")];
            app.begin_text(1., 1.);
            assert_ne!(app.selected_uid(), uid);
            if quick {
                app.run_cmd(&crate::customize::Cmd::Auto("A".into(), "X".into()));
            } else {
                app.play_action(0, 0, 0);
            }
            assert!(app.text_edit.is_none());
            assert_eq!(app.selected_uid(), uid);
            assert_eq!(app.doc.layers.len(), 1);
            assert!(!app.dirty && !app.doc.can_undo());
            app.begin_text(1., 1.);
            app.text_edit.as_mut().unwrap().text = "Draft".into();
            app.text_changed();
            app.play_action(0, 0, 0);
            assert_eq!(app.doc.layers.len(), 2);
            assert!(app.doc.layers[1].vector.is_none());
            app.undo();
            assert!(app.doc.layers[1].vector.is_some());
            assert_eq!(Some(app.doc.layers[0].uid), uid);
        }
    }

    #[test]
    fn malformed_selection_and_canvas_steps_block_destructive_playback() {
        let mut app = PaintApp::new(None, crate::pen::new_feed());
        app.doc = paint_core::Document::new(8, 8);
        app.doc.layers.push(paint_core::Layer::new("Upper"));
        app.selected = vec![1];
        for raw in [
            "grow 1 unknown", "grow 1 0 extra", "grow 0 1", "grow 1001 0",
            "flatten visible", "trim extra", "selall next", "deselect next", "invert layer", "fill other",
        ] {
            let text = format!("gsact 1\naction invalid\nstep 1 selall\nstep 1 {raw}\nstep 1 flatten\n");
            let set = ActionSet::from_text("test", &text);
            app.actions.sets = vec![ActionSet::from_text("test", &set.to_text())];
            app.play_action(0, 0, 0);
            assert_eq!(app.doc.layers.len(), 2, "{raw}");
            assert_eq!(app.selected, [1]);
            assert!(app.doc.selection.is_empty() && !app.dirty && !app.doc.can_undo());
            assert!(app.status.contains(raw));
            assert_eq!(app.actions.sets[0].to_text(), text);
        }
        assert_eq!(Step::from_text("grow 1000 1"), Some(Step::Grow(1000, true)));
        assert_eq!(Step::from_text("grow 1 0"), Some(Step::Grow(1, false)));
    }

    #[test]
    fn unsupported_action_steps_survive_save_and_prevent_partial_playback() {
        let mut app = PaintApp::new(None, crate::pen::new_feed());
        app.doc = paint_core::Document::new(8, 8);
        app.selected = vec![0];
        let pixel = paint_core::pixel::from_rgba8([255, 0, 0, 255]);
        app.doc.layers[0].pixels.set(3, 4, pixel);
        let text = "gsact 1\naction future\nstep 1 selall\nstep 1 target next layer\nstep 1 layer Clear\n";
        app.actions.sets = vec![ActionSet::from_text("test", text)];
        app.play_action(0, 0, 0);
        assert_eq!(app.doc.layers[0].pixels.get(3, 4), pixel);
        assert!(app.doc.selection.is_empty() && !app.dirty && !app.doc.can_undo());
        assert!(app.status.contains("target next layer"));
        assert_eq!(app.actions.sets[0].to_text(), text);
        app.play_action(0, 0, 2);
        assert_eq!(app.doc.layers[0].pixels.get(3, 4)[3], 0);
        app.undo();
        let disabled = text.replace("step 1 target", "step 0 target");
        app.actions.sets[0] = ActionSet::from_text("test", &disabled);
        assert_eq!(app.actions.sets[0].to_text(), disabled);
        app.play_action(0, 0, 0);
        assert_eq!(app.doc.layers[0].pixels.get(3, 4)[3], 0);
        app.undo();
        assert_eq!(app.doc.layers[0].pixels.get(3, 4), pixel);
    }

    #[test]
    fn trim_requires_selection_inside_canvas_before_flatten() {
        let mut app = PaintApp::new(None, crate::pen::new_feed());
        app.doc = paint_core::Document::new(16, 12);
        app.doc.layers.push(paint_core::Layer::new("upper"));
        app.selected = vec![1];
        let action = Action { name: "crop".into(), steps: vec![(true, Step::Trim), (true, Step::Flatten)] };
        app.actions.sets = vec![ActionSet { name: "test".into(), actions: vec![action] }];
        let mut outside = paint_core::selection::rect(17., 0., 19., 4.);
        outside.set(-1, 2, 0x4000);
        for mask in [Default::default(), paint_core::selection::rect(17., 0., 19., 4.), outside] {
            app.doc.selection.mask = mask;
            app.play_action(0, 0, 0);
            assert_eq!(app.doc.layers.len(), 2);
            assert_eq!(app.selected, [1]);
            assert!(!app.dirty && !app.doc.can_undo());
            assert_eq!(app.status, tr("Нет выделения").to_string());
        }
        app.doc.selection.mask = paint_core::selection::rect(-2., 3., 7., 8.);
        let original = app.doc.selection.clone();
        app.sel_dirty = false;
        app.play_action(0, 0, 0);
        assert_eq!((app.doc.width, app.doc.height, app.doc.layers.len()), (7, 5, 1));
        assert!(app.doc.selection.is_empty() && app.sel_dirty);
        assert_eq!(app.doc.undo_steps(), 1);
        app.undo();
        assert_eq!((app.doc.width, app.doc.height, app.doc.layers.len()), (16, 12, 2));
        assert!(app.doc.selection == original);
        app.redo();
        assert_eq!((app.doc.width, app.doc.height, app.doc.layers.len()), (7, 5, 1));
    }

    #[test]
    fn failed_canvas_step_stops_before_flatten() {
        let mut app = PaintApp::new(None, crate::pen::new_feed());
        app.doc = paint_core::Document::new(64, 48);
        app.doc.layers[0].vector = Some(paint_core::layer::VectorData { kind: *b"shap", raw: vec![1] });
        let action = Action { name: "rotate".into(), steps: vec![(true, Step::Canvas(3)), (true, Step::Flatten)] };
        app.actions.sets = vec![ActionSet { name: "test".into(), actions: vec![action] }];
        app.play_action(0, 0, 0);
        assert!(app.doc.layers[0].vector.is_some());
        assert_eq!((app.doc.width, app.doc.height), (64, 48));
        assert!(!app.doc.can_undo());
        assert!(!app.dirty);
    }
}
