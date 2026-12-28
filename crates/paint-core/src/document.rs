//! Документ: холст, стопка слоёв, отмена и повтор, сведение в картинку.

use crate::blend::composite;
use crate::layer::{Layer, TileBackup};
use crate::pixel::{from_f32, to_f32, to_rgba8, Px, ONE};
use crate::selection::{Combine, Selection};
use crate::stroke::Stroke;
use crate::tile::{ColorMap, Key, MaskMap, Tile, TILE, TILE_LEN};
use std::collections::HashMap;

// Промежуточный f32-буфер сведения плитки (OPT-03, аудит 11.12.2026): переиспользуется
// по потоку вместо выделения 64 КБ на каждую плитку при непрерывном мазке. Содержимое
// всегда перезаписывается перед чтением (`fill`), поэтому начальное значение не важно.
thread_local! {
    static TILE_F32: std::cell::RefCell<Vec<[f32; 4]>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// Шаг истории. Обратный шаг получается при выполнении (`Document::apply_op`).
enum Op {
    Background { code: u8, color: [u8; 3] },
    EffectColor([u8; 4]),
    Rename { path: Vec<usize>, name: String },
    Visibility { path: Vec<usize>, visible: bool },
    /// Вернуть плитки слоя к сохранённому виду.
    Tiles { path: Vec<usize>, tiles: TileBackup },
    /// То же, плитки выгружены на диск (`history_disk`).
    TilesOnDisk { path: Vec<usize>, spill: crate::history_disk::Spill },
    /// Вставить слой на место `path` (последний номер — место в стопке).
    Insert { path: Vec<usize>, layer: Box<Layer> },
    /// Убрать слой с места `path`.
    Remove { path: Vec<usize> },
    /// Заменить выделение (обратный шаг — прежнее выделение).
    Selection { mask: MaskMap },
    /// Заменить кривые слоя контура или фигур (обратный шаг — прежние кривые).
    Vector { path: Vec<usize>, vector: Option<crate::layer::VectorData> },
    /// Заменить сцену слоя 3D (обратный шаг — прежняя сцена).
    Scene { path: Vec<usize>, scene: Option<Box<crate::layer::Scene3dData>> },
    /// Заменить метки папки анимации (обратный шаг — прежние).
    // New cels also move the playhead. Keep both positions so later scrubbing
    // cannot change the target of Undo or Redo. Plain track edits never seek.
    Anim { path: Vec<usize>, anim: Option<Box<crate::anim::AnimTrack>>, seek: Option<(u32, u32)> },
    /// Заменить марионетку слоя (обратный шаг — прежняя); пиксели пересчитывает `update_puppets`.
    Puppet { path: Vec<usize>, puppet: Option<Box<crate::puppet::Puppet>> },
    /// Заменить маску слоя (обратный шаг — прежняя маска).
    Mask { path: Vec<usize>, mask: Option<crate::layer::LayerMask> },
    /// Заменить весь холст: размер, слои, выделение (для действий над холстом).
    Canvas { width: u32, height: u32, layers: Vec<Layer>, selection: MaskMap, shift: Option<(i32, i32)> },
}

/// Вид шага истории (по убыванию важности для подписи).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepKind {
    Canvas,
    NewLayer,
    DeleteLayer,
    Mask,
    Vector,
    Scene3d,
    Paint,
    Selection,
    Other,
}

/// Подпись шага: вид и слой, если он понятен.
#[derive(Clone, Debug, PartialEq)]
pub struct StepInfo {
    pub kind: StepKind,
    pub layer: Option<String>,
}

/// Одно действие пользователя: шаги выполняются по порядку, отмена — обратными шагами в обратном
/// порядке.
/// Второе поле — номер первой операции группы, сохраняемый при отмене и повторе.
struct HistoryEntry(Vec<Op>, u64);

/// Шагов отмены не больше этого — как в SAI (100).
pub const HISTORY_STEPS: usize = 100;
/// И не больше этой памяти на шаги, которые нельзя выгрузить на диск (слои целиком, холст);
/// плитки сверх `history_disk::ram_budget` уходят на диск.
pub const HISTORY_BYTES: usize = 2 << 30;

impl HistoryEntry {
    // Read the entire disk-backed part before changing the document. On
    // failure leave the original entry (and its files) available for retry.
    fn load_tiles(&mut self) -> Option<()> {
        let mut loaded = Vec::new();
        for (index, op) in self.0.iter().enumerate() {
            if let Op::TilesOnDisk { path, spill } = op {
                let tiles = crate::history_disk::load(spill)?;
                loaded.push((index, Op::Tiles { path: path.clone(), tiles }));
            }
        }
        for (index, op) in loaded {
            self.0[index] = op;
        }
        Some(())
    }

    /// Сколько памяти занимает шаг (плитки и слои — по их пикселям).
    fn bytes(&self) -> usize {
        fn layer_bytes(l: &Layer) -> usize {
            l.pixels.tiles.len() * TILE_LEN * 8 + l.children.as_ref().map_or(0, |c| c.iter().map(layer_bytes).sum())
        }
        self.0
            .iter()
            .map(|op| match op {
                Op::Tiles { tiles, .. } => tiles.iter().filter(|(_, t)| t.is_some()).count() * TILE_LEN * 8,
                Op::Insert { layer, .. } => layer_bytes(layer),
                Op::Canvas { layers, selection, .. } => layers.iter().map(layer_bytes).sum::<usize>() + selection.tiles.len() * TILE_LEN * 2,
                Op::Selection { mask } => mask.tiles.len() * TILE_LEN * 2,
                Op::Vector { vector, .. } => vector.as_ref().map_or(0, |v| v.raw.len()),
                Op::Scene { scene, .. } => scene.as_ref().map_or(0, |s| s.state.len()),
                Op::Rename { name, .. } => name.len(),
                Op::Anim { anim, .. } => anim.as_ref().map_or(0, |a| a.keys.len() * 16),
                Op::Puppet { puppet, .. } => puppet.as_ref().map_or(0, |p| p.source.tiles.len() * TILE_LEN * 8 + p.pins.len() * 64),
                Op::Background { .. } | Op::EffectColor(_) | Op::Visibility { .. } | Op::Remove { .. } | Op::TilesOnDisk { .. } => 0,
                Op::Mask { mask, .. } => mask.as_ref().map_or(0, |m| m.hide.tiles.len() * TILE_LEN * 2),
            })
            .sum::<usize>()
            + 64
    }
}

/// Штрих, который ещё рисуется: слой уже показывает его, но отмена пока не записана.
pub struct LiveStroke {
    uid: Option<u64>,
    pub path: Vec<usize>,
    pub stroke: Stroke,
    pub rgb: [u8; 3],
    originals: HashMap<Key, Option<Tile<Px>>>,
}

impl LiveStroke {
    pub fn new(path: Vec<usize>, stroke: Stroke, rgb: [u8; 3]) -> Self {
        Self { uid: None, path, stroke, rgb, originals: HashMap::new() }
    }

    /// Bind before the first dab, including deferred straight lines.
    pub fn on_layer(path: Vec<usize>, uid: u64, stroke: Stroke, rgb: [u8; 3]) -> Self {
        Self { uid: Some(uid), ..Self::new(path, stroke, rgb) }
    }

    pub fn resolve(&mut self, doc: &Document) -> bool {
        let current = doc.layer(&self.path).map(|l| l.uid);
        let Some(uid) = self.uid else {
            self.uid = current;
            return current.is_some();
        };
        if current == Some(uid) { return true; }
        let Some(path) = doc.picked_roots(&std::collections::HashSet::from([uid])).pop() else {
            return false;
        };
        self.path = path;
        true
    }
}

/// Что изменилось в документе — для записи процесса (`Document::journal`).
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    /// У слоя `uid` изменились плитки `keys`.
    Tiles { uid: u64, keys: Vec<Key> },
    /// Слой `uid` целиком (вставлен, маска, кривые): записать заново.
    Layer(u64),
    /// Весь холст (размер, сведение, поворот…): записать всё заново.
    Canvas,
}

pub struct Document {
    /// Журнал изменений для записи процесса; `None` — запись не идёт (ничего не копится).
    pub journal: Option<Vec<Change>>,
    pub width: u32,
    pub height: u32,
    /// Слои снизу вверх.
    pub layers: Vec<Layer>,
    /// Цвет фона холста; `None` — прозрачный (следует из `bg_code`, см. `set_background`).
    pub background: Option<[u8; 3]>,
    /// Фон холста, как байт 0x11 заголовка `.sai2` (поле холста +0x249 в SAI 2017): младшие
    /// 4 бита — 0 прозрачный, 1 непрозрачный; старшие — вид. Прозрачный показывается: 0 — светлой
    /// шашкой, 1 — тёмной, 2 — белым, 3 — чёрным, 4 — цветом `bg_color`; непрозрачный: 0 — белый,
    /// 1 — чёрный, 2 — цвет `bg_color` (docs/03-sai2-format.md).
    pub bg_code: u8,
    /// Цвет «Canvas Background Color» (смещение 0x38 заголовка).
    pub bg_color: [u8; 3],
    /// «Layer Effect Color» (0x3C заголовка): `norm`, `vivd`, `deep`, `mult`, `ver1` — хранится как был.
    pub effect_color: [u8; 4],
    /// Таймлайн анимации (`anim.rs`).
    pub timeline: crate::anim::Timeline,
    /// Разрешение печати, как в `.sai2` (0x1C): точек на сантиметр × 65536; 96 dpi по умолчанию.
    pub resolution: u32,
    /// Выделение; пустое — рисовать можно везде.
    pub selection: Selection,
    undo: Vec<HistoryEntry>,
    /// Сколько шагов записано в историю с начала (метки автодействий).
    pushes: u64,
    history_group_depth: usize,
    // A correction can change even the displayed background. Track this
    // separately so history does not allocate a canvas-sized list of keys.
    adjustment_redraw: bool,
    redo: Vec<HistoryEntry>,
}

/// Снимок слоя для независимого расчёта трансформации без блокировки документа.
#[derive(Clone)]
pub struct TransformSource {
    pub pixels: ColorMap,
    pub mask: Option<MaskMap>,
    pub selection: Selection,
}

impl TransformSource {
    pub fn render(&self, warp: crate::selection::Warp, grid: Option<&crate::gridwarp::GridWarp>, mode: crate::resample::Mode) -> Self {
        // Целочисленный сдвиг всего слоя не требует плотных буферов
        // ресэмплинга. Особенно важно для разреженных больших документов.
        if let crate::selection::Warp::Affine([1.0, 0.0, dx, 0.0, 1.0, dy]) = warp {
            if grid.is_none() && self.selection.mask.tiles.is_empty()
                && matches!(mode, crate::resample::Mode::Nearest | crate::resample::Mode::Bilinear)
                && dx == dx as i32 as f64 && dy == dy as i32 as f64
            {
                let (dx, dy) = (dx as i32, dy as i32);
                return Self {
                    pixels: crate::selection::shift_pixels(&self.pixels, &self.selection, dx, dy),
                    mask: self.mask.as_ref().map(|m| crate::selection::shift_mask(m, dx, dy)),
                    selection: Selection::default(),
                };
            }
        }
        Self::map(&self.pixels, self.mask.as_ref(), |pixels| match grid {
            Some(g) => crate::gridwarp::warp_pixels(pixels, &self.selection, g, mode),
            None => crate::selection::warp_pixels(pixels, &self.selection, warp, mode),
        })
    }

    fn map(pixels: &ColorMap, mask: Option<&MaskMap>, transform: impl Fn(&ColorMap) -> (ColorMap, MaskMap)) -> Self {
        let (pixels, sel) = transform(pixels);
        let mask = mask.map(|m| color_as_mask(&transform(&mask_as_color(m)).0));
        Self { pixels, mask, selection: Selection { mask: sel } }
    }
}

impl Document {
    /// Check every enclosing folder without changing the child's own lock flags.
    pub fn parent_locked(&self, path: &[usize]) -> bool {
        let Some((_, parents)) = path.split_last() else { return false };
        self.stack_locked(parents)
    }

    fn stack_locked(&self, parents: &[usize]) -> bool {
        let mut stack = self.layers.as_slice();
        for &index in parents {
            let Some(folder) = stack.get(index) else { return true };
            if folder.lock_all { return true; }
            let Some(children) = folder.children.as_deref() else { return true };
            stack = children;
        }
        false
    }

    /// Walk in stack order. Moving a folder already moves its descendants.
    pub fn picked_roots(&self, ids: &std::collections::HashSet<u64>) -> Vec<Vec<usize>> {
        fn visit(rows: &[Layer], ids: &std::collections::HashSet<u64>, path: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
            for (i, layer) in rows.iter().enumerate() {
                path.push(i);
                if ids.contains(&layer.uid) {
                    out.push(path.clone());
                } else if let Some(children) = &layer.children {
                    visit(children, ids, path, out);
                }
                path.pop();
            }
        }
        let mut out = Vec::new();
        visit(&self.layers, ids, &mut Vec::new(), &mut out);
        out
    }

    pub fn delete_picked(&mut self, ids: &std::collections::HashSet<u64>) -> Option<(Vec<usize>, Vec<Key>)> {
        let roots = self.picked_roots(ids);
        let first = roots.first()?.clone();
        if roots.iter().any(|p| self.parent_locked(p) || self.layer(p).is_none_or(|l| l.lock_all)) { return None; }
        let mut undo = Vec::new();
        let mut keys = Vec::new();
        // Compute cel changes against the updated timeline after each removal.
        for path in roots.into_iter().rev() {
            let mut ops = self.cel_leaves(&path);
            ops.push(Op::Remove { path });
            let (back, changed) = self.apply_entry(ops);
            undo.extend(back.into_iter().rev());
            keys.extend(changed);
        }
        undo.reverse();
        self.push_raw(undo);
        Some((first, keys))
    }

    /// Step every selected root by one row without packing disjoint ranges together.
    /// Validate the whole step before applying it as one undo entry.
    pub fn step_picked(&mut self, ids: &std::collections::HashSet<u64>, up: bool)
        -> Option<(Vec<usize>, Vec<Key>)>
    {
        let mut roots = self.picked_roots(ids);
        let mut first = roots.first()?.clone();
        let (_, parent) = first.split_last()?;
        let len = if parent.is_empty() { self.layers.len() } else { self.layer(parent)?.children.as_ref()?.len() };
        // Moving the leading edge first keeps each remaining source index valid.
        if up { roots.reverse(); }
        let delta = if up { 1 } else { -1 };
        let mut ops = Vec::with_capacity(roots.len() * 2);
        for src in roots {
            let (i, stack) = src.split_last()?;
            let to = i.checked_add_signed(delta)?;
            let layer = self.layer(&src)?;
            if stack != parent || to >= len || self.stack_locked(parent) || layer.lock_all || layer.lock_move { return None; }
            let mut dst = parent.to_vec();
            dst.push(to);
            ops.push(Op::Remove { path: src });
            ops.push(Op::Insert { path: dst, layer: Box::new(layer.clone()) });
        }
        let index = first.last_mut()?;
        *index = index.checked_add_signed(delta)?;
        Some((first, self.perform(ops)))
    }

    pub fn move_picked_to(&mut self, ids: &std::collections::HashSet<u64>, parent: &[usize], index: usize)
        -> Option<(Vec<usize>, Vec<Key>)>
    {
        let roots = self.picked_roots(ids);
        let len = if parent.is_empty() { self.layers.len() } else { self.layer(parent)?.children.as_ref()?.len() };
        if roots.is_empty() || index > len || self.stack_locked(parent) { return None; }
        let mut dst = parent.to_vec();
        let mut at = index;
        for path in &roots {
            let (i, src) = path.split_last()?;
            let layer = self.layer(path)?;
            if parent.starts_with(path) || self.stack_locked(src) || layer.lock_all || layer.lock_move { return None; }
            if src != parent && [src, parent].iter().any(|p| self.layer(p).is_some_and(|l| l.anim.is_some())) {
                return None;
            }
            // Compare against original paths, accumulate shifts in the destination.
            if src == parent && *i < index { at -= 1; }
            if parent.starts_with(src) && parent.get(src.len()).is_some_and(|n| n > i) {
                dst[src.len()] -= 1;
            }
        }
        let mut ops: Vec<_> = roots.iter().rev().map(|p| Op::Remove { path: p.clone() }).collect();
        let mut changed = false;
        for (k, src) in roots.iter().enumerate() {
            let mut path = dst.clone();
            path.push(at + k);
            changed |= path != *src;
            ops.push(Op::Insert { path, layer: Box::new(self.layer(src)?.clone()) });
        }
        if !changed { return None; }
        dst.push(at);
        Some((dst, self.perform(ops)))
    }

    /// Change all picked rows in one undoable transaction.
    pub fn set_picked_visibility(&mut self, ids: &std::collections::HashSet<u64>, visible: bool) {
        fn visit(rows: &[Layer], path: &mut Vec<usize>, ids: &std::collections::HashSet<u64>, visible: bool, ops: &mut Vec<Op>) {
            for (i, layer) in rows.iter().enumerate() {
                path.push(i);
                if ids.contains(&layer.uid) && layer.visible != visible {
                    ops.push(Op::Visibility { path: path.clone(), visible });
                }
                if let Some(children) = &layer.children {
                    visit(children, path, ids, visible, ops);
                }
                path.pop();
            }
        }
        let mut ops = Vec::new();
        visit(&self.layers, &mut Vec::new(), ids, visible, &mut ops);
        if !ops.is_empty() { self.perform(ops); }
    }

    pub fn new(width: u32, height: u32) -> Self {
        Self {
            journal: None,
            width,
            height,
            layers: vec![Layer::new("Слой 1")],
            background: Some([255, 255, 255]),
            bg_code: 0x01,
            bg_color: [0x80, 0x80, 0x80],
            effect_color: *b"norm",
            timeline: Default::default(),
            resolution: (96.0f64 / 2.54 * 65536.0).round() as u32,
            selection: Selection::default(),
            undo: Vec::new(),
            pushes: 0,
            history_group_depth: 0,
            adjustment_redraw: false,
            redo: Vec::new(),
        }
    }

    /// Копия холста без истории (для записи в фоне).
    pub fn snapshot(&self) -> Document {
        Document {
            journal: None,
            width: self.width,
            height: self.height,
            layers: self.layers.clone(),
            background: self.background,
            bg_code: self.bg_code,
            bg_color: self.bg_color,
            effect_color: self.effect_color,
            timeline: self.timeline.clone(),
            resolution: self.resolution,
            selection: self.selection.clone(),
            undo: Vec::new(),
            pushes: 0,
            history_group_depth: 0,
            adjustment_redraw: false,
            redo: Vec::new(),
        }
    }

    /// Документ из картинки RGBA по 8 бит (один слой; фон — белый, как у нового холста).
    pub fn from_rgba(width: u32, height: u32, rgba: &[u8]) -> Self {
        let mut doc = Document::new(width, height);
        for (i, p) in rgba.chunks(4).enumerate() {
            if p[3] > 0 {
                doc.layers[0].pixels.set((i as u32 % width) as i32, (i as u32 / width) as i32, crate::pixel::from_rgba8([p[0], p[1], p[2], p[3]]));
            }
        }
        doc
    }

    pub fn add_layer(&mut self, name: &str) -> usize {
        self.layers.push(Layer::new(name));
        self.layers.len() - 1
    }

    pub fn layer(&self, path: &[usize]) -> Option<&Layer> {
        let (first, rest) = path.split_first()?;
        let mut layer = self.layers.get(*first)?;
        for i in rest {
            layer = layer.children.as_ref()?.get(*i)?;
        }
        Some(layer)
    }

    pub fn layer_mut(&mut self, path: &[usize]) -> Option<&mut Layer> {
        self.layer_mut_with_selection(path).map(|(layer, _)| layer)
    }

    /// Borrow the active mask without cloning it on every pointer movement.
    pub fn layer_mut_with_selection(&mut self, path: &[usize]) -> Option<(&mut Layer, &Selection)> {
        let (first, rest) = path.split_first()?;
        let mut layer = self.layers.get_mut(*first)?;
        for i in rest {
            layer = layer.children.as_mut()?.get_mut(*i)?;
        }
        Some((layer, &self.selection))
    }

    /// Завершает штрих: переносит его на слой и запоминает для отмены.
    pub fn commit_stroke(&mut self, layer: usize, stroke: &Stroke, rgb: [u8; 3]) {
        let tiles = self.layers[layer].apply_stroke(stroke, rgb, &self.selection);
        self.push(vec![Op::Tiles { path: vec![layer], tiles }]);
    }

    /// Перевести все обычные слои в оттенки серого (SAI 2026: «перевод в оттенки серого» с
    /// предупреждением — цвет не вернуть, кроме отмены). Яркость — как у PSD/Rec. 601. Одна
    /// запись истории.
    pub fn to_grayscale(&mut self) -> Vec<Key> {
        fn paths(layers: &[Layer], prefix: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
            for (i, l) in layers.iter().enumerate() {
                prefix.push(i);
                match &l.children {
                    Some(c) => paths(c, prefix, out),
                    None if l.vector.is_none() && l.scene3d.is_none() => out.push(prefix.clone()),
                    None => {}
                }
                prefix.pop();
            }
        }
        let mut all = Vec::new();
        paths(&self.layers, &mut Vec::new(), &mut all);
        let mut ops = Vec::new();
        let mut keys = Vec::new();
        for path in all {
            let Some(layer) = self.layer_mut(&path) else { continue };
            let mut tiles: TileBackup = Vec::new();
            for (k, t) in layer.pixels.tiles.iter_mut() {
                let before = t.clone();
                let mut changed = false;
                for p in t.0.iter_mut() {
                    let y = ((p[0] as u32 * 299 + p[1] as u32 * 587 + p[2] as u32 * 114 + 500) / 1000).min(p[3] as u32) as u16;
                    if p[0] != y || p[1] != y || p[2] != y {
                        *p = [y, y, y, p[3]];
                        changed = true;
                    }
                }
                if changed {
                    tiles.push((*k, Some(before)));
                    keys.push(*k);
                }
            }
            if !tiles.is_empty() {
                ops.push(Op::Tiles { path, tiles });
            }
        }
        if !ops.is_empty() {
            self.push(ops);
        }
        keys.sort_unstable();
        keys.dedup();
        keys
    }

    /// Показывает на слое новые отпечатки незавершённого штриха. Возвращает изменившиеся плитки.
    pub fn live_update(&mut self, live: &mut LiveStroke) -> Vec<Key> {
        if !live.resolve(self) { return Vec::new(); }
        self.live_paint(live, false)
    }

    fn live_paint(&mut self, live: &mut LiveStroke, finish: bool) -> Vec<Key> {
        if live.stroke.is_mixing() {
            // Смешивающая кисть рисует прямо в слой: краска зависит от того, что уже на холсте.
            let sel = std::mem::take(&mut self.selection);
            let Some(layer) = self.layer_mut(&live.path) else {
                self.selection = sel;
                return Vec::new();
            };
            let preserve = layer.preserve_opacity;
            let keys = live.stroke.paint_mixed(&mut layer.pixels, live.rgb, preserve, &sel, &mut live.originals, finish);
            self.selection = sel;
            live.stroke.take_touched();
            return keys;
        }
        let mut touched = live.stroke.take_touched();
        if live.stroke.params.erase {
            // На пустом участке ластику нечего менять. Не создаём прозрачные
            // плитки, снимки для отмены и задания на перерисовку.
            let Some(layer) = self.layer(&live.path) else { return Vec::new() };
            touched.retain(|k| layer.pixels.tiles.contains_key(k) || live.originals.contains_key(k));
        }
        if touched.is_empty() {
            return Vec::new();
        }
        let touched: Vec<Key> = touched.into_iter().collect();
        let sel: HashMap<Key, Option<Tile<u16>>> = touched.iter().map(|k| (*k, self.selection.tile(*k))).collect();
        let Some(layer) = self.layer_mut(&live.path) else { return Vec::new() };
        // Плитку возвращаем к исходному виду и накладываем покрытие штриха заново целиком;
        // плитки независимы — у огромных кистей их тысячи, считаются параллельно.
        let mut jobs: Vec<(Key, Option<Tile<Px>>)> = touched
            .iter()
            .map(|key| (*key, live.originals.entry(*key).or_insert_with(|| layer.pixels.tiles.get(key).cloned()).clone()))
            .collect();
        let (erase, rgb, preserve, mask, effect) = (live.stroke.params.erase, live.rgb, layer.preserve_opacity, &live.stroke.mask, live.stroke.params.effect);
        let run = |job: &mut (Key, Option<Tile<Px>>)| {
            if let Some(m) = mask.tiles.get(&job.0) {
                let t = job.1.get_or_insert_with(|| Tile::filled(Px::default()));
                crate::layer::mask_into_tile(t, m, erase, rgb, preserve, sel[&job.0].as_ref(), effect);
            }
        };
        let threads = crate::threads();
        if jobs.len() < 32 || threads < 2 {
            jobs.iter_mut().for_each(run);
        } else {
            let chunk = jobs.len().div_ceil(threads);
            std::thread::scope(|scope| {
                for part in jobs.chunks_mut(chunk) {
                    let run = &run;
                    scope.spawn(move || part.iter_mut().for_each(run));
                }
            });
        }
        for (key, tile) in jobs {
            match tile {
                Some(t) => {
                    layer.pixels.tiles.insert(key, t);
                }
                None => {
                    layer.pixels.tiles.remove(&key);
                }
            }
        }
        touched
    }

    /// Убрать штрих, который ещё рисуется: плитки слоя — как до него, в историю ничего.
    pub fn live_cancel(&mut self, mut live: LiveStroke) -> Vec<Key> {
        if !live.resolve(self) { return Vec::new(); }
        let Some(layer) = self.layer_mut(&live.path) else { return Vec::new() };
        let keys: Vec<Key> = live.originals.keys().copied().collect();
        for (key, original) in live.originals {
            match original {
                Some(t) => {
                    layer.pixels.tiles.insert(key, t);
                }
                None => {
                    layer.pixels.tiles.remove(&key);
                }
            }
        }
        keys
    }

    /// Перо поднято: записывает штрих в историю.
    pub fn live_finish(&mut self, mut live: LiveStroke) -> Vec<Key> {
        if !live.resolve(self) { return Vec::new(); }
        let keys = self.live_paint(&mut live, true);
        // Unchanged tiles (including an empty eraser or a stroke outside
        // the selection) must not consume undo or discard redo.
        if let Some(layer) = self.layer_mut(&live.path) {
            live.originals.retain(|key, original| {
                let current = layer.pixels.tiles.get(key);
                if current == original.as_ref() {
                    return false;
                }
                if original.is_none() && current.is_some_and(|t| t.0.iter().all(|px| *px == [0; 4])) {
                    layer.pixels.tiles.remove(key);
                    return false;
                }
                true
            });
        }
        if !live.originals.is_empty() {
            self.push(vec![Op::Tiles { path: live.path, tiles: live.originals.into_iter().collect() }]);
        }
        keys
    }

    /// Записать в журнал то, что сделали шаги `ops`, если запись идёт. `inverse` — это обратные
    /// шаги (история хранит их): `Remove` значит «вставили», `Insert` — «убрали».
    fn journal_ops(&mut self, ops: &[Op], inverse: bool) {
        if self.journal.is_none() {
            return;
        }
        let mut out = Vec::new();
        for op in ops {
            match op {
                Op::Tiles { path, tiles } => {
                    if let Some(l) = self.layer(path) {
                        out.push(Change::Tiles { uid: l.uid, keys: tiles.iter().map(|(k, _)| *k).collect() });
                    }
                }
                Op::Rename { path, .. } | Op::Visibility { path, .. } | Op::TilesOnDisk { path, .. } | Op::Vector { path, .. } | Op::Scene { path, .. } | Op::Anim { path, .. } | Op::Puppet { path, .. } | Op::Mask { path, .. } => {
                    if let Some(l) = self.layer(path) {
                        out.push(Change::Layer(l.uid));
                    }
                }
                Op::Remove { path } if inverse => {
                    if let Some(l) = self.layer(path) {
                        out.push(Change::Layer(l.uid));
                    }
                }
                Op::Insert { path, .. } if !inverse => {
                    if let Some(l) = self.layer(path) {
                        out.push(Change::Layer(l.uid));
                    }
                }
                Op::Canvas { .. } => out.push(Change::Canvas),
                _ => {}
            }
        }
        if let Some(j) = self.journal.as_mut() {
            j.extend(out);
        }
    }

    fn push(&mut self, ops: Vec<Op>) {
        self.journal_ops(&ops, true);
        self.push_raw(ops);
    }

    fn push_raw(&mut self, ops: Vec<Op>) {
        self.pushes += 1;
        self.undo.push(HistoryEntry(ops, self.pushes));
        self.redo.clear();
        // Count completed user actions, not intermediate macro steps.
        if self.history_group_depth == 0 {
            self.trim_history_count();
        }
        // сверх бюджета памяти — старые плитки на диск, начиная с самых старых шагов
        let budget = crate::history_disk::ram_budget();
        let mut total: usize = self.undo.iter().map(HistoryEntry::bytes).sum();
        let mut i = 0;
        while total > budget && i + 1 < self.undo.len() {
            let before = self.undo[i].bytes();
            for op in self.undo[i].0.iter_mut() {
                if let Op::Tiles { path, tiles } = op {
                    if let Some(spill) = crate::history_disk::spill(tiles) {
                        *op = Op::TilesOnDisk { path: std::mem::take(path), spill };
                    }
                }
            }
            total = total - before + self.undo[i].bytes();
            i += 1;
        }
        // и общий предел памяти для того, что на диск не ушло
        while total > HISTORY_BYTES && self.undo.len() > 1 {
            total -= self.undo.remove(0).bytes();
        }
    }

    fn trim_history_count(&mut self) {
        let excess = self.undo.len().saturating_sub(HISTORY_STEPS);
        self.undo.drain(..excess);
    }

    /// Defer the entry count limit until the caller has squashed the action.
    /// Disk spill and the hard memory limit stay active during playback.
    pub fn begin_history_group(&mut self) {
        self.history_group_depth += 1;
    }

    pub fn end_history_group(&mut self) {
        self.history_group_depth = self.history_group_depth.saturating_sub(1);
        if self.history_group_depth == 0 {
            self.trim_history_count();
        }
    }

    /// Сколько шагов отмены сейчас доступно.
    pub fn undo_steps(&self) -> usize {
        self.undo.len()
    }

    /// Стопка, в которой лежит слой `path`, и его место в ней.
    fn stack_mut(&mut self, path: &[usize]) -> Option<(&mut Vec<Layer>, usize)> {
        let (last, parent) = path.split_last()?;
        let stack = if parent.is_empty() { &mut self.layers } else { self.layer_mut(parent)?.children.as_mut()? };
        Some((stack, *last))
    }

    /// Выполняет шаг; возвращает обратный шаг и плитки, которые надо перерисовать.
    fn apply_op(&mut self, op: Op) -> Option<(Op, Vec<Key>)> {
        match op {
            Op::Tiles { path, tiles } => {
                let keys = tiles.iter().map(|(k, _)| *k).collect();
                let back = self.layer_mut(&path)?.restore(tiles);
                Some((Op::Tiles { path, tiles: back }, keys))
            }
            Op::TilesOnDisk { path, spill } => {
                let tiles = crate::history_disk::load(&spill)?;
                self.apply_op(Op::Tiles { path, tiles })
            }
            Op::Insert { path, layer } => {
                let (stack, at) = self.stack_mut(&path)?;
                let at = at.min(stack.len());
                let keys = stack_change_keys(stack, at, &layer);
                stack.insert(at, *layer);
                Some((Op::Remove { path }, keys))
            }
            Op::Canvas { width, height, layers, selection, shift } => {
                let back = Op::Canvas {
                    shift: shift.map(|(x, y)| (x.saturating_neg(), y.saturating_neg())),
                    width: self.width,
                    height: self.height,
                    layers: std::mem::replace(&mut self.layers, layers),
                    selection: std::mem::replace(&mut self.selection.mask, selection),
                };
                // With unchanged bounds, only tiles covered before or after
                // the operation can change. Include old styles on undo, too.
                if (self.width, self.height) == (width, height) {
                    let mut affected = std::collections::HashSet::new();
                    let (tw, th) = (width.div_ceil(TILE as u32) as i32, height.div_ceil(TILE as u32) as i32);
                    if let Op::Canvas { layers, .. } = &back {
                        collect_composite_keys(layers, tw, th, &mut affected);
                    }
                    collect_composite_keys(&self.layers, tw, th, &mut affected);
                    let mut keys: Vec<_> = affected.into_iter().collect();
                    keys.sort_unstable();
                    return Some((back, keys));
                }
                let mut keys: Vec<Key> = Vec::new();
                for (w, h) in [(self.width, self.height), (width, height)] {
                    for ty in 0..(h as i32 + TILE - 1) / TILE {
                        for tx in 0..(w as i32 + TILE - 1) / TILE {
                            keys.push((tx, ty));
                        }
                    }
                }
                self.width = width;
                self.height = height;
                keys.sort_unstable();
                keys.dedup();
                Some((back, keys))
            }
            Op::Vector { path, vector } => {
                let layer = self.layer_mut(&path)?;
                let old = std::mem::replace(&mut layer.vector, vector);
                Some((Op::Vector { path, vector: old }, Vec::new()))
            }
            Op::Scene { path, scene } => {
                let layer = self.layer_mut(&path)?;
                let old = std::mem::replace(&mut layer.scene3d, scene);
                Some((Op::Scene { path, scene: old }, Vec::new()))
            }
            Op::Puppet { path, puppet } => {
                let layer = self.layer_mut(&path)?;
                let old = std::mem::replace(&mut layer.puppet, puppet);
                let keys = layer_keys(layer);
                Some((Op::Puppet { path, puppet: old }, keys))
            }
            Op::Background { code, color } => {
                let back = Op::Background { code: self.bg_code, color: self.bg_color };
                self.set_background(code, color);
                Some((back, Vec::new()))
            }
            Op::EffectColor(tag) => {
                let old = std::mem::replace(&mut self.effect_color, tag);
                Some((Op::EffectColor(old), Vec::new()))
            }
            Op::Rename { path, name } => {
                let old = std::mem::replace(&mut self.layer_mut(&path)?.name, name);
                Some((Op::Rename { path, name: old }, Vec::new()))
            }
            Op::Anim { path, anim, seek } => {
                let layer = self.layer_mut(&path)?;
                let old = std::mem::replace(&mut layer.anim, anim);
                let keys = layer_keys(layer);
                if let Some((_, target)) = seek {
                    self.timeline.frame = target.min(self.timeline.frames.saturating_sub(1));
                }
                Some((Op::Anim { path, anim: old, seek: seek.map(|(a, b)| (b, a)) }, keys))
            }
            Op::Mask { path, mask } => {
                let layer = self.layer_mut(&path)?;
                let old = std::mem::replace(&mut layer.mask, mask);
                let mut keys = layer_keys(layer);
                keys.extend(old.iter().chain(layer.mask.iter()).flat_map(|m| m.hide.tiles.keys().copied()));
                keys.sort_unstable();
                keys.dedup();
                Some((Op::Mask { path, mask: old }, keys))
            }
            Op::Visibility { path, visible } => {
                let layer = self.layer_mut(&path)?;
                let old = std::mem::replace(&mut layer.visible, visible);
                Some((Op::Visibility { path, visible: old }, layer_keys(layer)))
            }
            Op::Selection { mask } => {
                let old = std::mem::replace(&mut self.selection.mask, mask);
                Some((Op::Selection { mask: old }, Vec::new()))
            }
            Op::Remove { path } => {
                let (stack, at) = self.stack_mut(&path)?;
                if at >= stack.len() {
                    return None;
                }
                let layer = stack.remove(at);
                let mut keys = stack_change_keys(stack, at, &layer);
                // The display expands dirty tiles using the surviving styles only.
                let removed = std::slice::from_ref(&layer);
                if style_ring(removed) > 0 {
                    let mut affected = keys.into_iter().collect();
                    let tw = self.width.div_ceil(TILE as u32) as i32;
                    let th = self.height.div_ceil(TILE as u32) as i32;
                    collect_composite_keys(removed, tw, th, &mut affected);
                    keys = affected.into_iter().collect();
                }
                Some((Op::Insert { path, layer: Box::new(layer) }, keys))
            }
        }
    }

    /// Consume the full-display invalidation from structural adjustment edits.
    pub fn take_adjustment_redraw(&mut self) -> bool {
        std::mem::take(&mut self.adjustment_redraw)
    }

    /// Выполняет шаги по порядку; возвращает обратную запись и изменившиеся плитки.
    fn apply_entry(&mut self, ops: Vec<Op>) -> (Vec<Op>, Vec<Key>) {
        let mut back = Vec::with_capacity(ops.len());
        let mut keys = Vec::new();
        for op in ops {
            if let Some((inv, k)) = self.apply_op(op) {
                self.adjustment_redraw |= match &inv {
                    Op::Insert { layer, .. } => contains_adjustment(layer),
                    Op::Remove { path } | Op::Visibility { path, .. } =>
                        self.layer(path).is_some_and(contains_adjustment),
                    Op::Canvas { layers, .. } => layers.iter().chain(&self.layers).any(contains_adjustment),
                    _ => false,
                };
                // в журнал — по уже применённому шагу (его обратный — `inv`)
                self.journal_ops(std::slice::from_ref(&inv), true);
                back.push(inv);
                keys.extend(k);
            }
        }
        back.reverse();
        (back, keys)
    }

    /// Выполняет действие и записывает его в историю.
    fn perform(&mut self, ops: Vec<Op>) -> Vec<Key> {
        let (back, keys) = self.apply_entry(ops);
        if !back.is_empty() {
            // в журнал уже записано по шагам (apply_entry)
            self.push_raw(back);
        }
        keys
    }

    /// Метка истории: сколько шагов записано с начала (для [`Document::squash_since`]).
    pub fn history_mark(&self) -> u64 {
        self.pushes
    }

    /// Слить шаги истории, записанные после метки `mark`, в один (автодействие отменяется целиком).
    pub fn squash_since(&mut self, mark: u64) {
        // A nested squash or undo can leave fewer entries than pushes.
        // Never extend the group backwards into an earlier user action.
        let start = self.undo.partition_point(|entry| entry.1 <= mark);
        if self.undo.len() - start < 2 {
            return;
        }
        let tail = self.undo.split_off(start);
        let first = tail[0].1;
        // обратные шаги — от последнего к первому
        let ops: Vec<Op> = tail.into_iter().rev().flat_map(|e| e.0).collect();
        self.undo.push(HistoryEntry(ops, first));
    }

    /// Pixel translation of the next standalone reframe in the requested direction.
    pub fn history_frame_shift(&self, redo: bool) -> Option<(i32, i32)> {
        let entry = if redo { self.redo.last() } else { self.undo.last() }?;
        match entry.0.as_slice() {
            [Op::Canvas { shift, .. }] => *shift,
            _ => None,
        }
    }

    /// Отменяет последнее действие; возвращает плитки, которые изменились.
    pub fn undo(&mut self) -> Option<Vec<Key>> {
        self.undo.last_mut()?.load_tiles()?;
        let HistoryEntry(ops, first) = self.undo.pop()?;
        let (back, keys) = self.apply_entry(ops);
        self.redo.push(HistoryEntry(back, first));
        Some(keys)
    }

    pub fn redo(&mut self) -> Option<Vec<Key>> {
        self.redo.last_mut()?.load_tiles()?;
        let HistoryEntry(ops, first) = self.redo.pop()?;
        let (back, keys) = self.apply_entry(ops);
        self.undo.push(HistoryEntry(back, first));
        Some(keys)
    }

    /// Вставляет слой на место `path` (с отменой).
    pub fn insert_layer(&mut self, path: &[usize], layer: Layer) -> Vec<Key> {
        self.perform(vec![Op::Insert { path: path.to_vec(), layer: Box::new(layer) }])
    }

    /// Удаляет слой (с отменой).
    pub fn delete_layer(&mut self, path: &[usize]) -> Vec<Key> {
        if self.parent_locked(path) || self.layer(path).is_none_or(|layer| layer.lock_all) { return Vec::new(); }
        let mut ops = self.cel_leaves(path);
        ops.push(Op::Remove { path: path.to_vec() });
        self.perform(ops)
    }

    /// Слой уходит из папки анимации: его метки становятся пустыми кадрами, иначе таймлайн
    /// показывал бы имя слоя, которого в папке нет (или чужой слой с тем же именем).
    fn cel_leaves(&self, path: &[usize]) -> Vec<Op> {
        let Some((_, parent)) = path.split_last() else { return Vec::new() };
        let (Some(layer), Some(track)) = (self.layer(path), self.layer(parent).and_then(|p| p.anim.as_deref())) else { return Vec::new() };
        if !track.keys.values().any(|v| *v == layer.name) {
            return Vec::new();
        }
        let mut track = track.clone();
        track.rename(&layer.name, "");
        vec![Op::Anim { path: parent.to_vec(), seek: None, anim: Some(Box::new(track)) }]
    }

    /// Копия слоя над ним (с отменой).
    pub fn duplicate_layer(&mut self, path: &[usize]) -> Vec<Key> {
        let Some((&index, parent)) = path.split_last() else { return Vec::new() };
        let Some(layer) = self.layer(path) else { return Vec::new() };
        let mut copy = layer.clone();
        copy.fresh_uid();
        copy.name = format!("{} (копия)", layer.name);
        // Animation keys reference names. A temporary duplicate name could
        // also redirect another cel's keys during a subsequent rename.
        if let Some(track) = self.layer(parent).filter(|l| l.anim.is_some()) {
            let names: std::collections::HashSet<_> = track.children.iter().flatten().map(|c| c.name.as_str()).collect();
            let base = copy.name.clone();
            let mut suffix = 2;
            while names.contains(copy.name.as_str()) {
                copy.name = format!("{base}-{suffix}");
                suffix += 1;
            }
        }
        let mut at = parent.to_vec();
        at.push(index + 1);
        self.insert_layer(&at, copy)
    }

    /// Очищает обычный слой (с отменой).
    /// Очищает слой; при выделении — только выделенное (как Delete в SAI).
    pub fn clear_layer(&mut self, path: &[usize]) -> Vec<Key> {
        self.clear_pixels(path, false)
    }

    /// Cut only copies pixels inside the canvas, even for a larger selection.
    pub fn clear_copied_pixels(&mut self, path: &[usize]) -> Vec<Key> {
        self.clear_pixels(path, true)
    }

    fn clear_pixels(&mut self, path: &[usize], canvas_only: bool) -> Vec<Key> {
        let Some(layer) = self.layer(path) else { return Vec::new() };
        if layer.children.is_some() || !layer.paintable() {
            return Vec::new();
        }
        let whole = self.selection.is_empty();
        let mut tiles = TileBackup::new();
        for (&key, tile) in &layer.pixels.tiles {
            let (w, h) = if canvas_only {
                if key.0 < 0 || key.1 < 0 { continue; }
                let w = (self.width as i32 - key.0 * TILE).min(TILE);
                let h = (self.height as i32 - key.1 * TILE).min(TILE);
                if w <= 0 || h <= 0 { continue; }
                (w, h)
            } else {
                (TILE, TILE)
            };
            if whole && w == TILE && h == TILE {
                if tile.0.iter().any(|px| *px != [0; 4]) {
                    tiles.push((key, None));
                }
                continue;
            }
            let mask = self.selection.mask.tiles.get(&key);
            if !whole && mask.is_none_or(|m| m.0.iter().all(|&v| v == 0)) {
                continue;
            }
            let mut t = tile.clone();
            for y in 0..h {
                for x in 0..w {
                    let i = (y * TILE + x) as usize;
                    let keep = mask.map_or(0, |m| ONE - m.0[i] as u32);
                    for c in &mut t.0[i] {
                        *c = ((*c as u32 * keep + ONE / 2) / ONE) as u16;
                    }
                }
            }
            if t.0 != tile.0 {
                tiles.push((key, Some(t)));
            }
        }
        if tiles.is_empty() { return Vec::new(); }
        self.perform(vec![Op::Tiles { path: path.to_vec(), tiles }])
    }

    /// Соединяет область с выделением (`selection::Combine`) — одна запись истории.
    pub fn select(&mut self, area: &MaskMap, mode: Combine) {
        let mut next = if mode == Combine::Replace { Selection::default() } else { self.selection.clone() };
        next.combine(area, mode);
        if next != self.selection {
            self.perform(vec![Op::Selection { mask: next.mask }]);
        }
    }

    pub fn select_all(&mut self) {
        let all = Selection::all(self.width, self.height);
        self.select(&all, Combine::Replace);
    }

    pub fn deselect(&mut self) {
        if !self.selection.is_empty() {
            self.perform(vec![Op::Selection { mask: MaskMap::new() }]);
        }
    }

    /// Показ сдвига без записи в историю: пиксели слоя `path` и выделение берутся из исходных
    /// (`original`, `orig_sel`) и сдвигаются на (`dx`, `dy`); маска слоя (`orig_mask` — какой она
    /// была до сдвига) едет вместе с ними. Возвращает плитки для перерисовки.
    pub fn move_preview(&mut self, path: &[usize], original: &ColorMap, orig_mask: Option<&MaskMap>, orig_sel: &Selection, dx: i32, dy: i32) -> Vec<Key> {
        let previous = if original.tiles.len() >= 256 && crate::threads() >= 2 {
            self.layer_mut(path).map(|layer| std::mem::take(&mut layer.pixels))
        } else {
            None
        };
        let old_keys: Vec<Key> = previous.as_ref().map(|pixels| pixels.tiles.keys().copied().collect()).unwrap_or_default();
        let moved = if let Some(previous) = previous {
            crate::selection::shift_pixels_reusing(original, orig_sel, dx, dy, previous)
        } else {
            crate::selection::shift_pixels(original, orig_sel, dx, dy)
        };
        let mask = orig_mask.map(|m| {
            if orig_sel.mask.tiles.is_empty() {
                crate::selection::shift_mask(m, dx, dy)
            } else {
                color_as_mask(&crate::selection::shift_pixels(&mask_as_color(m), orig_sel, dx, dy))
            }
        });
        let new_sel = if orig_sel.mask.tiles.is_empty() { MaskMap::new() } else { crate::selection::shift_mask(&orig_sel.mask, dx, dy) };
        self.selection.mask = new_sel;
        let mut keys = self.replace_preview(path, moved, mask);
        keys.extend(old_keys);
        keys.sort_unstable();
        keys.dedup();
        keys
    }

    /// Показ трансформации без записи в историю (как `move_preview`): матрица `m` переводит точку
    /// исходного слоя в точку результата.
    pub fn transform_preview(&mut self, path: &[usize], original: &ColorMap, orig_mask: Option<&MaskMap>, orig_sel: &Selection, m: [f64; 6], mode: crate::resample::Mode) -> Vec<Key> {
        self.warp_preview(path, original, orig_mask, orig_sel, crate::selection::Warp::Affine(m), mode)
    }

    /// Как `transform_preview`, но с любым отображением (в том числе перспективой).
    pub fn warp_preview(&mut self, path: &[usize], original: &ColorMap, orig_mask: Option<&MaskMap>, orig_sel: &Selection, warp: crate::selection::Warp, mode: crate::resample::Mode) -> Vec<Key> {
        let result = TransformSource::map(original, orig_mask, |pixels| crate::selection::warp_pixels(pixels, orig_sel, warp, mode));
        self.show_transform(path, result)
    }

    /// Показ деформации сеткой (как `warp_preview`).
    pub fn grid_preview(&mut self, path: &[usize], original: &ColorMap, orig_mask: Option<&MaskMap>, orig_sel: &Selection, grid: &crate::gridwarp::GridWarp, mode: crate::resample::Mode) -> Vec<Key> {
        let result = TransformSource::map(original, orig_mask, |pixels| crate::gridwarp::warp_pixels(pixels, orig_sel, grid, mode));
        self.show_transform(path, result)
    }

    pub fn show_transform(&mut self, path: &[usize], result: TransformSource) -> Vec<Key> {
        self.selection = result.selection;
        self.replace_preview(path, result.pixels, result.mask)
    }

    /// Поставить слою пиксели (и маску, если есть) без записи в историю; плитки для перерисовки.
    fn replace_preview(&mut self, path: &[usize], pixels: ColorMap, mask: Option<MaskMap>) -> Vec<Key> {
        let Some(layer) = self.layer_mut(path) else { return Vec::new() };
        let mut keys: Vec<Key> = layer.pixels.tiles.keys().copied().collect();
        keys.extend(pixels.tiles.keys().copied());
        layer.pixels = pixels;
        if let (Some(new), Some(m)) = (mask, layer.mask.as_mut()) {
            keys.extend(m.hide.tiles.keys().copied());
            keys.extend(new.tiles.keys().copied());
            m.hide = new;
        }
        keys.sort_unstable();
        keys.dedup();
        keys
    }

    /// Заменить пиксели слоя без записи в историю (показ фильтра); возвращает плитки для перерисовки.
    pub fn set_layer_pixels(&mut self, path: &[usize], pixels: ColorMap) -> Vec<Key> {
        let Some(layer) = self.layer_mut(path) else { return Vec::new() };
        let mut keys: Vec<Key> = layer.pixels.tiles.keys().copied().collect();
        keys.extend(pixels.tiles.keys().copied());
        layer.pixels = pixels;
        keys.sort_unstable();
        keys.dedup();
        keys
    }

    /// Закончить сдвиг или трансформацию: одна запись истории, отмена возвращает исходные
    /// пиксели, маску (`orig_mask`, если она двигалась) и выделение.
    pub fn move_commit(&mut self, path: &[usize], original: ColorMap, orig_mask: Option<MaskMap>, orig_sel: Selection) {
        self.move_commit_inner(path, original, orig_mask, orig_sel, None);
    }

    /// Закончить сдвиг редактируемого текстового слоя: координаты текста и пиксели
    /// возвращаются одним шагом отмены.
    pub fn move_commit_vector(&mut self, path: &[usize], original: ColorMap, orig_mask: Option<MaskMap>, orig_sel: Selection, original_vector: crate::layer::VectorData) {
        self.move_commit_inner(path, original, orig_mask, orig_sel, Some(original_vector));
    }

    fn move_commit_inner(&mut self, path: &[usize], original: ColorMap, orig_mask: Option<MaskMap>, orig_sel: Selection, original_vector: Option<crate::layer::VectorData>) {
        let ops = self.move_ops(path, original, orig_mask, orig_sel, original_vector);
        if !ops.is_empty() { self.push(ops); }
    }

    pub fn commit_moves(&mut self, moves: impl Iterator<Item = (Vec<usize>, ColorMap, Option<MaskMap>, Selection, Option<crate::layer::VectorData>)>) {
        let ops: Vec<_> = moves.flat_map(|(path, pixels, mask, sel, vector)| {
            self.move_ops(&path, pixels, mask, sel, vector)
        }).collect();
        if !ops.is_empty() { self.push(ops); }
    }

    fn move_ops(&self, path: &[usize], mut original: ColorMap, orig_mask: Option<MaskMap>, orig_sel: Selection, original_vector: Option<crate::layer::VectorData>) -> Vec<Op> {
        let Some(layer) = self.layer(path) else { return Vec::new() };
        let mask_changed = match (&orig_mask, &layer.mask) {
            (Some(o), Some(m)) => *o != m.hide,
            _ => false,
        };
        let vector_changed = original_vector.as_ref().is_some_and(|v| layer.vector.as_ref() != Some(v));
        if layer.pixels == original && self.selection == orig_sel && !mask_changed && !vector_changed {
            return Vec::new();
        }
        let mut keys: Vec<Key> = layer.pixels.tiles.keys().copied().collect();
        keys.extend(original.tiles.keys().copied());
        keys.sort_unstable();
        keys.dedup();
        // Снимок уже принадлежит операции. Передаём плитки истории без копирования.
        let tiles: TileBackup = keys.into_iter().map(|k| (k, original.tiles.remove(&k))).collect();
        let mut ops = vec![Op::Tiles { path: path.to_vec(), tiles }, Op::Selection { mask: orig_sel.mask }];
        if mask_changed {
            let flags = layer.mask.as_ref().map_or([1, 1, 1, 0], |m| m.flags);
            ops.push(Op::Mask { path: path.to_vec(), mask: orig_mask.map(|hide| crate::layer::LayerMask { hide, flags }) });
        }
        if vector_changed {
            ops.push(Op::Vector { path: path.to_vec(), vector: original_vector });
        }
        ops
    }

    /// Маска слоя такой, какая она сейчас (для `move_preview` и `move_commit`).
    pub fn mask_snapshot(&self, path: &[usize]) -> Option<MaskMap> {
        self.layer(path)?.mask.as_ref().map(|m| m.hide.clone())
    }

    /// Сдвиг слоя (или выделенного на нём) на целые пиксели одной записью истории; маска — вместе.
    pub fn move_layer_pixels(&mut self, path: &[usize], dx: i32, dy: i32) -> Vec<Key> {
        let Some(layer) = self.layer(path) else { return Vec::new() };
        if layer.children.is_some() {
            return Vec::new();
        }
        let original = layer.pixels.clone();
        let mask = self.mask_snapshot(path);
        let orig_sel = self.selection.clone();
        let keys = self.move_preview(path, &original, mask.as_ref(), &orig_sel, dx, dy);
        self.move_commit(path, original, mask, orig_sel);
        keys
    }

    /// Новый холст той же истории: размер, слои (выделение снимается).
    fn replace_canvas(&mut self, width: u32, height: u32, layers: Vec<Layer>) -> Vec<Key> {
        self.perform(vec![Op::Canvas { shift: None, width, height, layers, selection: MaskMap::new() }])
    }

    /// Отразить холст по горизонтали (`horizontal`) или вертикали.
    pub fn flip_canvas(&mut self, horizontal: bool) -> Vec<Key> {
        let (w, h) = (self.width as i32, self.height as i32);
        let mut layers = self.layers.clone();
        if horizontal {
            crate::canvas_ops::remap_layers(&mut layers, &|x, y| (w - 1 - x, y));
        } else {
            crate::canvas_ops::remap_layers(&mut layers, &|x, y| (x, h - 1 - y));
        }
        self.replace_canvas(self.width, self.height, layers)
    }

    /// Повернуть холст на 90° по часовой (`clockwise`) или против.
    pub fn rotate_canvas(&mut self, clockwise: bool) -> Vec<Key> {
        let (w, h) = (self.width as i32, self.height as i32);
        let mut layers = self.layers.clone();
        if clockwise {
            crate::canvas_ops::remap_layers(&mut layers, &|x, y| (h - 1 - y, x));
        } else {
            crate::canvas_ops::remap_layers(&mut layers, &|x, y| (y, w - 1 - x));
        }
        self.replace_canvas(self.height, self.width, layers)
    }

    /// Новый размер холста; рисунок не масштабируется, а сдвигается по привязке.
    pub fn resize_canvas(&mut self, width: u32, height: u32, anchor: (u8, u8)) -> Vec<Key> {
        let (dx, dy) = crate::canvas_ops::anchor_offset(self.width, self.height, width, height, anchor);
        self.reframe_canvas(width, height, dx, dy)
    }

    /// «Обрезать по выделению» (Trim Canvas by Selection в SAI 2017): холст — прямоугольник
    /// выделения. Без выделения ничего не делает.
    pub fn trim_to_selection(&mut self) -> Vec<Key> {
        let Some((x0, y0, x1, y1)) = self.selection.canvas_bounds(self.width, self.height) else { return Vec::new() };
        self.reframe_canvas((x1 - x0) as u32, (y1 - y0) as u32, -x0, -y0)
    }

    /// Новый размер холста, рисунок сдвигается на (dx, dy); вышедшее за холст отбрасывается.
    pub fn reframe_canvas(&mut self, width: u32, height: u32, dx: i32, dy: i32) -> Vec<Key> {
        let mut layers = self.layers.clone();
        crate::canvas_ops::remap_layers(&mut layers, &|x, y| (x + dx, y + dy));
        // всё, что вышло за новый холст, отбрасывается
        let (w, h) = (width as i32, height as i32);
        fn crop(layers: &mut [Layer], w: i32, h: i32) {
            for l in layers {
                if let Some(m) = l.mask.as_mut() {
                    let keys: Vec<Key> = m.hide.tiles.keys().copied().collect();
                    for k in keys {
                        let t = m.hide.tile_mut(k);
                        for (i, v) in t.0.iter_mut().enumerate() {
                            let (x, y) = (k.0 * TILE + i as i32 % TILE, k.1 * TILE + i as i32 / TILE);
                            if x < 0 || y < 0 || x >= w || y >= h {
                                *v = 0;
                            }
                        }
                    }
                    m.hide.tiles.retain(|_, t| t.0.iter().any(|&v| v != 0));
                }
                match l.children.as_mut() {
                    Some(ch) => crop(ch, w, h),
                    None => {
                        let keys: Vec<Key> = l.pixels.tiles.keys().copied().collect();
                        for k in keys {
                            let t = l.pixels.tile_mut(k);
                            for (i, p) in t.0.iter_mut().enumerate() {
                                let (x, y) = (k.0 * TILE + i as i32 % TILE, k.1 * TILE + i as i32 / TILE);
                                if x < 0 || y < 0 || x >= w || y >= h {
                                    *p = [0; 4];
                                }
                            }
                        }
                        l.pixels.tiles.retain(|_, t| t.0.iter().any(|p| p[3] != 0));
                    }
                }
            }
        }
        crop(&mut layers, w, h);
        self.perform(vec![Op::Canvas {
            width, height, layers, selection: MaskMap::new(), shift: Some((dx, dy)),
        }])
    }

    /// Новое разрешение холста: все слои пересэмплируются способом `mode`.
    pub fn resample_canvas(&mut self, width: u32, height: u32, mode: crate::resample::Mode) -> Vec<Key> {
        let mut layers = self.layers.clone();
        crate::canvas_ops::resample_layers(&mut layers, self.width, self.height, width, height, mode);
        self.replace_canvas(width, height, layers)
    }

    /// Повернуть слой на 90° (`cw` — по часовой) вокруг середины его рисунка, как «Rotate Layer
    /// 90deg.» SAI 2017 (с выделением — выделенное, вокруг его середины). При разной чётности сторон
    /// сохраняем координаты середины, округлённые вниз.
    pub fn rotate_layer(&mut self, path: &[usize], cw: bool) -> Vec<Key> {
        let Some(layer) = self.layer(path) else { return Vec::new() };
        if layer.children.is_some() {
            return Vec::new();
        }
        let sel = self.selection.clone();
        let bounds = if sel.mask.tiles.is_empty() { crate::selection::content_bounds(&layer.pixels) } else { sel.bounds() };
        let Some((x0, y0, x1, y1)) = bounds else { return Vec::new() };
        // После обмена ширины и высоты сдвиг меняет знак, поэтому обратный
        // поворот вернёт исходные границы даже при разной чётности сторон.
        let shift = (x1 - x0) / 2 - (y1 - y0) / 2;
        let (left, top) = (x0 + shift, y0 - shift);
        self.remap_layer(path, sel, |x, y| {
            if cw {
                (left + (y1 - 1 - y), top + (x - x0))
            } else {
                (left + (y - y0), top + (x1 - 1 - x))
            }
        })
    }

    // Целочисленные повороты и отражения не требуют буфера на весь прямоугольник рисунка.
    fn remap_layer(&mut self, path: &[usize], sel: Selection, map: impl Fn(i32, i32) -> (i32, i32)) -> Vec<Key> {
        let Some(layer) = self.layer(path) else { return Vec::new() };
        let original = layer.pixels.clone();
        let mask = self.mask_snapshot(path);
        let (pixels, moved_mask) = if sel.mask.tiles.is_empty() {
            (crate::canvas_ops::remap(&original, &map), mask.as_ref().map(|m| crate::canvas_ops::remap(m, &map)))
        } else {
            let selected = |src: &ColorMap| crate::selection::remap_selected(src, &sel, &map);
            self.selection.mask = crate::canvas_ops::remap(&sel.mask, &map);
            (selected(&original), mask.as_ref().map(|m| color_as_mask(&selected(&mask_as_color(m)))))
        };
        let keys = self.replace_preview(path, pixels, moved_mask);
        self.move_commit(path, original, mask, sel);
        keys
    }

    /// «Слить видимые» (Merge Visible Layers в SAI 2017): видимые слои верхнего уровня сводятся в
    /// новый слой `name` на месте самого верхнего из них; скрытые остаются. Возвращает его номер.
    pub fn merge_visible(&mut self, name: &str) -> Option<(usize, Vec<Key>)> {
        let top = self.layers.iter().rposition(|l| l.visible)?;
        let mut merged = Layer::new(name);
        merged.pixels = self.merged_pixels();
        let mut layers = Vec::new();
        let mut index = 0;
        for (i, l) in self.layers.iter().enumerate() {
            if !l.visible {
                layers.push(l.clone());
            }
            if i == top {
                index = layers.len();
                layers.push(merged.clone());
            }
        }
        let selection = self.selection.mask.clone();
        let keys = self.perform(vec![Op::Canvas { shift: None, width: self.width, height: self.height, layers, selection }]);
        Some((index, keys))
    }

    /// Отразить слой `path` (с выделением — только выделенное, вокруг его середины).
    pub fn flip_layer(&mut self, path: &[usize], horizontal: bool) -> Vec<Key> {
        let Some(layer) = self.layer(path) else { return Vec::new() };
        if layer.children.is_some() {
            return Vec::new();
        }
        let sel = self.selection.clone();
        let (x0, y0, x1, y1) = if sel.mask.tiles.is_empty() {
            (0, 0, self.width as i32, self.height as i32)
        } else {
            sel.bounds().unwrap_or((0, 0, self.width as i32, self.height as i32))
        };
        self.remap_layer(path, sel, |x, y| {
            if horizontal { (x0 + (x1 - 1 - x), y) } else { (x, y0 + (y1 - 1 - y)) }
        })
    }

    /// «Обводка» слоя, как в SAI 2017 (сверено с живой SAI, docs/31-gradient-selection.md):
    /// основной цвет поверх слоя с долей «расширенная на `outside` непрозрачность минус суженная на
    /// `inside`». Снаружи — (N, 0), внутри — (0, N), по центру — (⌊N/2⌋, ⌈N/2⌉). `canvas_edges` —
    /// «Apply to Canvas Edges too»: за краем холста прозрачно, иначе непрозрачно (у края нет обводки).
    pub fn outline(&mut self, path: &[usize], outside: u32, inside: u32, canvas_edges: bool, rgb: [u8; 3]) -> Vec<Key> {
        let Some(layer) = self.layer(path) else { return Vec::new() };
        if layer.children.is_some() || !layer.paintable() {
            return Vec::new();
        }
        let tiles: TileBackup = self.outline_tiles(&layer.pixels, layer.preserve_opacity, outside, inside, canvas_edges, rgb).into_iter().map(|(k, t)| (k, Some(t))).collect();
        let keys = tiles.iter().map(|(k, _)| *k).collect();
        if !tiles.is_empty() {
            self.perform(vec![Op::Tiles { path: path.to_vec(), tiles }]);
        }
        keys
    }

    /// Плитки слоя `src` после обводки (для предпросмотра и для `outline`).
    pub fn outline_tiles(&self, src: &ColorMap, preserve: bool, outside: u32, inside: u32, canvas_edges: bool, rgb: [u8; 3]) -> Vec<(Key, Tile<Px>)> {
        let Some((cx0, cy0, cx1, cy1)) = crate::selection::content_bounds(src) else { return Vec::new() };
        let pad = outside as i32 + 1;
        let (x0, y0) = ((cx0 - pad).max(0), (cy0 - pad).max(0));
        let (x1, y1) = ((cx1 + pad).min(self.width as i32), (cy1 + pad).min(self.height as i32));
        if x0 >= x1 || y0 >= y1 {
            return Vec::new();
        }
        let mut tiles: std::collections::HashMap<Key, Tile<Px>> = std::collections::HashMap::new();
        let regions = crate::selection::morph_regions(src.tiles.keys(), [x0, y0, x1, y1], outside as i32, outside.max(inside) as i32);
        for ([l, t, r, b], [x0, y0, x1, y1]) in regions {
            let (bw, bh) = ((x1 - x0) as usize, (y1 - y0) as usize);
            let alpha: Vec<u16> = src.read_rect(x0, y0, bw, bh).into_iter().map(|px| px[3]).collect();
            let grown = crate::selection::morph(alpha.clone(), bw, bh, outside, true, 0);
            // за краем карты, но внутри холста — пустой запас (pad), так что `edge` действует только у края холста
            let edge = if canvas_edges { 0 } else { ONE as u16 };
            let shrunk = crate::selection::morph(alpha, bw, bh, inside, false, edge);
            for (i, (&g, &s)) in grown.iter().zip(&shrunk).enumerate() {
                let band = g.saturating_sub(s) as u32;
                if band == 0 {
                    continue;
                }
                let (x, y) = (x0 + (i % bw) as i32, y0 + (i / bw) as i32);
                if x < l || x >= r || y < t || y >= b { continue; }
                let m = (band * self.selection.amount(x, y) + ONE / 2) / ONE;
                if m == 0 {
                    continue;
                }
                let key = crate::tile::key_of(x, y);
                let j = crate::tile::index_of(x, y);
                let old = src.tiles.get(&key).map_or([0; 4], |tile| tile.0[j]);
                let new = blend_paint(old, rgb, m, preserve);
                if new != old {
                    let tile = tiles.entry(key).or_insert_with(|| src.tiles.get(&key).cloned().unwrap_or_else(|| Tile::filled([0; 4])));
                    tile.0[j] = new;
                }
            }
        }
        tiles.into_iter().collect()
    }

    /// Залить слой цветом `rgb` в пределах `area` (доля 0..=ONE) и выделения — одна запись истории.
    /// С «сохранять непрозрачность» меняется только цвет.
    pub fn fill(&mut self, path: &[usize], area: &MaskMap, rgb: [u8; 3]) -> Vec<Key> {
        self.fill_with(path, area, rgb, true)
    }

    /// То же; `clip` — только в пределах выделения (иначе выделение не учитывается).
    pub fn fill_with(&mut self, path: &[usize], area: &MaskMap, rgb: [u8; 3], clip: bool) -> Vec<Key> {
        self.fill_tiles(path, Some(area), rgb, clip)
    }

    /// Fill the canvas clipped by the selection, without allocating a canvas-sized mask.
    pub fn fill_selection(&mut self, path: &[usize], rgb: [u8; 3]) -> Vec<Key> {
        self.fill_tiles(path, None, rgb, true)
    }

    fn fill_tiles(&mut self, path: &[usize], area: Option<&MaskMap>, rgb: [u8; 3], clip: bool) -> Vec<Key> {
        let Some(layer) = self.layer(path) else { return Vec::new() };
        if layer.children.is_some() || !layer.paintable() {
            return Vec::new();
        }
        let selection = (clip && !self.selection.mask.tiles.is_empty()).then_some(&self.selection.mask);
        let mut tiles: TileBackup = Vec::new();
        let solid = blend_paint([0; 4], rgb, ONE, false);
        let mut visit = |key: Key| {
            let original = layer.pixels.tiles.get(&key);
            if layer.preserve_opacity && original.is_none() { return; }
            let mask = area.and_then(|a| a.tiles.get(&key));
            let sel = selection.and_then(|s| s.tiles.get(&key));
            if (area.is_some() && mask.is_none()) || (selection.is_some() && sel.is_none()) { return; }
            // Explicit masks retain their existing semantics. The implicit full
            // mask ends at the canvas edge even when a selection extends past it.
            let (w, h) = if area.is_some() {
                (TILE, TILE)
            } else {
                if key.0 < 0 || key.1 < 0 { return; }
                let w = (self.width as i32 - key.0 * TILE).min(TILE);
                let h = (self.height as i32 - key.1 * TILE).min(TILE);
                if w <= 0 || h <= 0 { return; }
                (w, h)
            };
            if w == TILE && h == TILE && !layer.preserve_opacity && sel.is_none()
                && mask.is_none_or(|a| a.0.iter().all(|&v| v as u32 == ONE))
            {
                if !original.is_some_and(|t| t.0.iter().all(|&p| p == solid)) {
                    tiles.push((key, Some(Tile::filled(solid))));
                }
                return;
            }
            let mut changed = None;
            for y in 0..h as usize {
                for x in 0..w as usize {
                    let i = y * TILE as usize + x;
                    let mut m = mask.map_or(ONE, |a| a.0[i] as u32);
                    if let Some(s) = sel { m = crate::selection::limit(m, s.0[i]); }
                    if m == 0 { continue; }
                    let old = original.map_or([0; 4], |t| t.0[i]);
                    let new = blend_paint(old, rgb, m, layer.preserve_opacity);
                    if new != old {
                        let tile = changed.get_or_insert_with(|| original.cloned().unwrap_or_else(|| Tile::filled([0; 4])));
                        tile.0[i] = new;
                    }
                }
            }
            if changed.is_some() { tiles.push((key, changed)); }
        };
        let mut candidates = area;
        if let Some(sel) = selection {
            if candidates.is_none_or(|m| m.tiles.len() > sel.tiles.len()) { candidates = Some(sel); }
        }
        if layer.preserve_opacity && candidates.is_none_or(|m| m.tiles.len() > layer.pixels.tiles.len()) {
            layer.pixels.tiles.keys().copied().for_each(visit);
        } else if let Some(mask) = candidates {
            mask.tiles.keys().copied().for_each(visit);
        } else {
            for y in 0..self.height.div_ceil(TILE as u32) as i32 {
                for x in 0..self.width.div_ceil(TILE as u32) as i32 { visit((x, y)); }
            }
        }
        let keys = tiles.iter().map(|(k, _)| *k).collect();
        if !tiles.is_empty() {
            self.perform(vec![Op::Tiles { path: path.to_vec(), tiles }]);
        }
        keys
    }

    /// Откуда палочка и заливка берут цвет: сведённые слои с «Источником выбора», а если таких
    /// нет — пиксели слоя `path`.
    pub fn pick_source(&self, path: &[usize]) -> ColorMap {
        self.pick_source_view(path).into_owned()
    }

    /// Без отмеченных источников читаем текущий слой напрямую.
    pub fn pick_source_view(&self, path: &[usize]) -> std::borrow::Cow<'_, ColorMap> {
        use std::borrow::Cow;
        fn marked(layers: &[Layer]) -> bool {
            layers.iter().any(|l| l.selection_source || l.children.as_deref().is_some_and(marked))
        }
        if !marked(&self.layers) {
            return self.layer(path).map(|l| Cow::Borrowed(&l.pixels)).unwrap_or_default();
        }
        fn hide_others(layers: &mut [Layer]) {
            for layer in layers {
                if layer.selection_source {
                    continue;
                }
                if let Some(children) = &mut layer.children {
                    hide_others(children);
                } else {
                    layer.visible = false;
                }
            }
        }
        let mut layers = self.layers.clone();
        hide_others(&mut layers);
        Cow::Owned(self.composite_pixels(&layers))
    }

    /// Сведённое изображение всех видимых слоёв (без фона холста) — плитками.
    pub fn merged_pixels(&self) -> ColorMap {
        self.composite_pixels(&self.layers)
    }

    fn composite_pixels(&self, layers: &[Layer]) -> ColorMap {
        // Without a background, masks and adjustment layers cannot create
        // opacity. Styles can, including from pixels just outside the canvas.
        let mut keys = std::collections::HashSet::new();
        collect_composite_keys(layers, self.width.div_ceil(TILE as u32) as i32, self.height.div_ceil(TILE as u32) as i32, &mut keys);
        let mut out = ColorMap::new();
        let cx = self.rcx();
        let mut buf = vec![[0f32; 4]; TILE_LEN];
        for key in keys {
            buf.fill([0.0; 4]);
            render_group(layers, key, &mut buf, &cx);
            if buf.iter().any(|p| p[3] > 0.0) {
                out.tiles.insert(key, Tile(buf.iter().map(|p| from_f32(*p)).collect()));
            }
        }
        out
    }

    /// «Яркость в прозрачность»: белое становится прозрачным, тёмное остаётся, цвет линий
    /// сохраняется (как «цвет в альфу» по белому). С выделением — только выделенное.
    pub fn luminance_to_alpha(&mut self, path: &[usize]) -> Vec<Key> {
        let Some(layer) = self.layer(path) else { return Vec::new() };
        if layer.children.is_some() || !layer.paintable() {
            return Vec::new();
        }
        let mut tiles: TileBackup = Vec::new();
        for (key, t) in &layer.pixels.tiles {
            let sel = self.selection.tile(*key);
            let mut nt = t.clone();
            for (i, px) in nt.0.iter_mut().enumerate() {
                let s = sel.as_ref().map_or(ONE, |s| s.0[i] as u32);
                if s == 0 || px[3] == 0 {
                    continue;
                }
                let f = to_f32(*px);
                let a = f[3];
                let c = [f[0] / a, f[1] / a, f[2] / a];
                // новая альфа — насколько цвет темнее белого; цвет — такой, чтобы поверх белого было то же
                let na = (1.0 - c[0]).max(1.0 - c[1]).max(1.0 - c[2]);
                let out = if na <= 1e-6 {
                    [0.0; 4]
                } else {
                    let nc = c.map(|v| ((v - (1.0 - na)) / na).clamp(0.0, 1.0));
                    let aa = a * na;
                    [nc[0] * aa, nc[1] * aa, nc[2] * aa, aa]
                };
                let k = s as f32 / ONE as f32;
                let mixed = [0, 1, 2, 3].map(|c| f[c] + (out[c] - f[c]) * k);
                *px = from_f32(mixed);
            }
            tiles.push((*key, Some(nt)));
        }
        let keys = tiles.iter().map(|(k, _)| *k).collect();
        if !tiles.is_empty() {
            self.perform(vec![Op::Tiles { path: path.to_vec(), tiles }]);
        }
        keys
    }

    /// Новые кривые слоя и их пиксели — одна запись истории.
    pub fn set_vector_layer(&mut self, path: &[usize], vector: crate::layer::VectorData, mut pixels: ColorMap) -> Vec<Key> {
        let Some(layer) = self.layer(path) else { return Vec::new() };
        let mut keys: Vec<Key> = layer.pixels.tiles.keys().copied().collect();
        keys.extend(pixels.tiles.keys().copied());
        keys.sort_unstable();
        keys.dedup();
        let tiles: TileBackup = keys.into_iter().map(|k| (k, pixels.tiles.remove(&k))).collect();
        self.perform(vec![Op::Vector { path: path.to_vec(), vector: Some(vector) }, Op::Tiles { path: path.to_vec(), tiles }])
    }

    /// Новая сцена слоя 3D и её пиксели — одна запись истории.
    /// Сделать слой марионеткой (исходник — его рисунок) или снять её (рисунок — снова исходник).
    pub fn set_puppet(&mut self, path: &[usize], on: bool) -> Vec<Key> {
        let Some(l) = self.layer(path) else { return Vec::new() };
        if on {
            if l.puppet.is_some() || l.children.is_some() {
                return Vec::new();
            }
            let p = crate::puppet::Puppet::new(l.pixels.clone());
            return self.perform(vec![Op::Puppet { path: path.to_vec(), puppet: Some(Box::new(p)) }]);
        }
        let Some(p) = l.puppet.as_deref() else { return Vec::new() };
        let mut keys: Vec<Key> = l.pixels.tiles.keys().chain(p.source.tiles.keys()).copied().collect();
        keys.sort_unstable();
        keys.dedup();
        let tiles: TileBackup = keys.iter().map(|k| (*k, p.source.tiles.get(k).cloned())).collect();
        self.perform(vec![Op::Puppet { path: path.to_vec(), puppet: None }, Op::Tiles { path: path.to_vec(), tiles }])
    }

    /// Записать в историю правку марионетки, сделанную напрямую (`before` — как было).
    pub fn puppet_edited(&mut self, path: &[usize], before: crate::puppet::Puppet) {
        if self.layer(path).and_then(|l| l.puppet.as_deref()) == Some(&before) {
            return;
        }
        self.push_raw(vec![Op::Puppet { path: path.to_vec(), puppet: Some(Box::new(before)) }]);
    }

    /// Пересчитать пиксели слоёв-марионеток для текущего кадра (без записи в историю).
    pub fn update_puppets(&mut self) -> Vec<Key> {
        fn walk(layers: &mut [Layer], f: u32, keys: &mut Vec<Key>) {
            for l in layers {
                if let Some(c) = l.children.as_mut() {
                    walk(c, f, keys);
                } else if let Some(p) = l.puppet.as_deref() {
                    let px = p.frame(f);
                    keys.extend(l.pixels.tiles.keys().chain(px.tiles.keys()).copied());
                    l.pixels = px;
                }
            }
        }
        let mut keys = Vec::new();
        let f = self.timeline.frame;
        walk(&mut self.layers, f, &mut keys);
        keys.sort_unstable();
        keys.dedup();
        keys
    }

    /// Метки папки анимации (с записью в историю); `None` — папка перестаёт быть анимацией.
    pub fn set_anim(&mut self, path: &[usize], anim: Option<crate::anim::AnimTrack>) -> Vec<Key> {
        self.perform(vec![Op::Anim { path: path.to_vec(), anim: anim.map(Box::new), seek: None }])
    }

    /// Store the new cel key and its playhead movement in the same history step.
    pub fn set_cel_track(&mut self, path: &[usize], track: crate::anim::AnimTrack, target: u32) -> Vec<Key> {
        let seek = Some((self.timeline.frame, target));
        self.perform(vec![Op::Anim { path: path.to_vec(), anim: Some(Box::new(track)), seek }])
    }

    /// Переименовать слой; у cel папки анимации имя меняется и в метках (имя — уникальное в
    /// папке: при совпадении добавляется номер). Возвращает итоговое имя.
    pub fn rename_layer(&mut self, path: &[usize], name: &str) -> Option<String> {
        let (last, parent) = path.split_last()?;
        let old = self.layer(path)?.name.clone();
        let mut name = name.to_string();
        if let Some(p) = self.layer(parent).filter(|p| p.anim.is_some()) {
            let siblings: Vec<&str> = p.children.as_deref().unwrap_or(&[]).iter().enumerate().filter(|(i, _)| i != last).map(|(_, c)| c.name.as_str()).collect();
            let base = name.clone();
            let mut k = 2;
            while siblings.contains(&name.as_str()) {
                name = format!("{base}-{k}");
                k += 1;
            }
        }
        if name == old || name.trim().is_empty() {
            return Some(old);
        }
        let mut ops = vec![Op::Rename { path: path.to_vec(), name: name.clone() }];
        if let Some(track) = self.layer(parent).and_then(|p| p.anim.as_ref()) {
            // Empty keys represent blank frames, even if an imported layer has no name.
            if !old.is_empty() && track.keys.values().any(|key| *key == old) {
                let mut updated = track.clone();
                updated.rename(&old, &name);
                ops.push(Op::Anim { path: parent.to_vec(), seek: None, anim: Some(updated) });
            }
        }
        self.perform(ops);
        Some(name)
    }

    pub fn set_scene_layer(&mut self, path: &[usize], scene: crate::layer::Scene3dData, pixels: ColorMap) -> Vec<Key> {
        let Some(layer) = self.layer(path) else { return Vec::new() };
        let mut keys: Vec<Key> = layer.pixels.tiles.keys().copied().collect();
        keys.extend(pixels.tiles.keys().copied());
        keys.sort_unstable();
        keys.dedup();
        let tiles: TileBackup = keys.iter().map(|k| (*k, pixels.tiles.get(k).cloned())).collect();
        self.perform(vec![Op::Scene { path: path.to_vec(), scene: Some(Box::new(scene)) }, Op::Tiles { path: path.to_vec(), tiles }])
    }

    /// Сцена и пиксели слоя 3D без записи в историю (живая правка: камера, поза). Итог — потом
    /// `set_scene_layer` от прежнего состояния.
    pub fn set_scene_quiet(&mut self, path: &[usize], scene: Option<crate::layer::Scene3dData>, pixels: ColorMap) -> Vec<Key> {
        let Some(layer) = self.layer_mut(path) else { return Vec::new() };
        let mut keys: Vec<Key> = layer.pixels.tiles.keys().copied().collect();
        keys.extend(pixels.tiles.keys().copied());
        keys.sort_unstable();
        keys.dedup();
        layer.scene3d = scene.map(Box::new);
        layer.pixels = pixels;
        keys
    }

    /// Вставить слой без записи в историю — для живой правки (итог потом записывается обычным
    /// шагом, а этот снимается `remove_layer_quiet`).
    pub fn insert_layer_quiet(&mut self, path: &[usize], layer: Layer) -> Vec<Key> {
        self.apply_op(Op::Insert { path: path.to_vec(), layer: Box::new(layer) }).map_or(Vec::new(), |(_, k)| k)
    }

    /// Убрать слой без записи в историю.
    pub fn remove_layer_quiet(&mut self, path: &[usize]) -> (Option<Layer>, Vec<Key>) {
        match self.apply_op(Op::Remove { path: path.to_vec() }) {
            Some((Op::Insert { layer, .. }, k)) => (Some(*layer), k),
            _ => (None, Vec::new()),
        }
    }

    /// Заменить кривые и пиксели слоя без записи в историю (живая правка надписи).
    pub fn set_vector_quiet(&mut self, path: &[usize], vector: Option<crate::layer::VectorData>, pixels: ColorMap) -> Vec<Key> {
        let Some(layer) = self.layer_mut(path) else { return Vec::new() };
        let mut keys: Vec<Key> = layer.pixels.tiles.keys().copied().collect();
        keys.extend(pixels.tiles.keys().copied());
        keys.sort_unstable();
        keys.dedup();
        layer.vector = vector;
        layer.pixels = pixels;
        keys
    }

    /// Растеризовать слой контура или фигур: кривые отбрасываются, пиксели остаются; отмена —
    /// одним шагом.
    pub fn rasterize_layer(&mut self, path: &[usize]) -> Vec<Key> {
        if self.layer(path).is_none_or(|l| l.vector.is_none() && l.scene3d.is_none()) {
            return Vec::new();
        }
        let mut layers = self.layers.clone();
        fn at<'a>(ls: &'a mut [Layer], path: &[usize]) -> Option<&'a mut Layer> {
            let (first, rest) = path.split_first()?;
            let l = ls.get_mut(*first)?;
            if rest.is_empty() {
                Some(l)
            } else {
                at(l.children.as_deref_mut()?, rest)
            }
        }
        if let Some(l) = at(&mut layers, path) {
            l.vector = None;
            l.scene3d = None;
        }
        let selection = self.selection.mask.clone();
        self.perform(vec![Op::Canvas { shift: None, width: self.width, height: self.height, layers, selection }])
    }

    /// «Применить стиль»: обводка, тень, свечение и наложение цвета становятся пикселями слоя
    /// (для SAI и PSD, которые стилей не знают); стиль снимается. Одна запись истории.
    pub fn bake_styles(&mut self, path: &[usize]) -> Vec<Key> {
        let Some(l) = self.layer(path) else { return Vec::new() };
        let Some(st) = l.styles.as_deref() else { return Vec::new() };
        if l.children.is_some() || l.adjust.is_some() {
            return Vec::new();
        }
        let n = (st.reach() + TILE - 1) / TILE;
        let mut keys: Vec<Key> = l.pixels.tiles.keys().flat_map(|k| (-n..=n).flat_map(move |dy| (-n..=n).map(move |dx| (k.0 + dx, k.1 + dy)))).collect();
        keys.sort_unstable();
        keys.dedup();
        let mut solo = l.clone();
        solo.opacity = 1.0;
        solo.mode = crate::blend::BlendMode::Normal;
        solo.visible = true;
        solo.clipping = false;
        solo.mask = None;
        let solo = [solo];
        let mut tiles: TileBackup = Vec::with_capacity(keys.len());
        for key in &keys {
            let mut buf = vec![[0f32; 4]; TILE_LEN];
            render_group(&solo, *key, &mut buf, &self.rcx());
            let tile: Vec<Px> = buf.iter().map(|c| from_f32(*c)).collect();
            tiles.push((*key, (!tile.iter().all(|p| p[3] == 0)).then(|| Tile(tile.into_boxed_slice()))));
        }
        let mut layer = self.layer(path).cloned().unwrap_or_else(|| Layer::new(""));
        layer.styles = None;
        for (k, t) in tiles {
            match t {
                Some(t) => {
                    layer.pixels.tiles.insert(k, t);
                }
                None => {
                    layer.pixels.tiles.remove(&k);
                }
            }
        }
        // слой целиком: стиль и пиксели возвращаются одной отменой
        let mut at = path.to_vec();
        let ops = vec![Op::Remove { path: at.clone() }, Op::Insert { path: std::mem::take(&mut at), layer: Box::new(layer) }];
        let mut k = self.perform(ops);
        k.extend(keys);
        k
    }

    /// «Свести всё»: все слои в один обычный слой (фон холста не входит).
    pub fn flatten_layers(&mut self) -> Vec<Key> {
        let mut layer = Layer::new("Слой 1");
        layer.pixels = self.merged_pixels();
        let selection = self.selection.mask.clone();
        self.perform(vec![Op::Canvas { shift: None, width: self.width, height: self.height, layers: vec![layer], selection }])
    }

    /// Сдвинуть только рамку выделения (Nudge в SAI при выделении) — одна запись истории.
    pub fn nudge_selection(&mut self, dx: i32, dy: i32) {
        if self.selection.is_empty() || (dx, dy) == (0, 0) {
            return;
        }
        let mask = crate::selection::shift_mask(&self.selection.mask, dx, dy);
        self.perform(vec![Op::Selection { mask }]);
    }

    /// Есть ли на слое `path` непрозрачные точки внутри выделения (без выделения — на всём слое).
    pub fn has_pixels_in_selection(&self, path: &[usize]) -> bool {
        let Some(layer) = self.layer(path) else { return false };
        let all = self.selection.mask.tiles.is_empty();
        layer.pixels.tiles.iter().any(|(key, t)| {
            if all {
                return t.0.iter().any(|p| p[3] > 0);
            }
            let Some(s) = self.selection.mask.tiles.get(key) else { return false };
            t.0.iter().zip(s.0.iter()).any(|(p, &m)| p[3] > 0 && m > 0)
        })
    }

    /// Расширить или сузить выделение на 1 px.
    pub fn grow_selection(&mut self, grow: bool) {
        let mut next = self.selection.clone();
        next.grow(grow);
        if next != self.selection {
            self.perform(vec![Op::Selection { mask: next.mask }]);
        }
    }

    /// Расширить или сузить выделение на `n` px (как в SAI: углы срезаются под 45°).
    pub fn grow_selection_by(&mut self, n: u32, grow: bool) {
        let mut next = self.selection.clone();
        next.grow_by(n, grow);
        if next != self.selection {
            self.perform(vec![Op::Selection { mask: next.mask }]);
        }
    }

    pub fn invert_selection(&mut self) {
        let mut next = self.selection.clone();
        next.invert(self.width, self.height);
        self.perform(vec![Op::Selection { mask: next.mask }]);
    }

    /// Переставляет слой на `delta` мест в той же стопке (+1 — выше). Возвращает новый путь.
    pub fn move_layer(&mut self, path: &[usize], delta: isize) -> Option<(Vec<usize>, Vec<Key>)> {
        let (last, parent) = path.split_last()?;
        let len = if parent.is_empty() { self.layers.len() } else { self.layer(parent)?.children.as_ref()?.len() };
        let to = *last as isize + delta;
        if to < 0 || to >= len as isize || delta == 0 || self.stack_locked(parent) {
            return None;
        }
        let layer = self.layer(path).filter(|l| !l.lock_all && !l.lock_move)?.clone();
        let mut dst = parent.to_vec();
        dst.push(to as usize);
        let keys = self.perform(vec![Op::Remove { path: path.to_vec() }, Op::Insert { path: dst.clone(), layer: Box::new(layer) }]);
        Some((dst, keys))
    }

    /// Переносит слой в стопку `parent` на место `index` (номер считается до переноса, как
    /// видно в списке; +1 — выше), в том числе в другую папку (с отменой). Возвращает новый путь.
    pub fn move_layer_to(&mut self, from: &[usize], parent: &[usize], index: usize) -> Option<(Vec<usize>, Vec<Key>)> {
        let (last, from_parent) = from.split_last()?;
        if parent.starts_with(from) {
            return None; // папку в саму себя
        }
        let len = if parent.is_empty() { self.layers.len() } else { self.layer(parent)?.children.as_ref()?.len() };
        if index > len || self.stack_locked(from_parent) || self.stack_locked(parent) {
            return None;
        }
        // после изъятия слоя номера за ним в той же стопке сдвигаются на один
        let mut dst = parent.to_vec();
        let n = from_parent.len();
        if dst.len() > n && dst.starts_with(from_parent) && dst[n] > *last {
            dst[n] -= 1;
        }
        let at = if parent == from_parent && index > *last { index - 1 } else { index };
        dst.push(at);
        if dst == from {
            return None;
        }
        let mut layer = self.layer(from).filter(|l| !l.lock_all && !l.lock_move)?.clone();
        // в папке анимации имена cel уникальны: метки ссылаются на cel по имени
        if parent != from_parent {
            if let Some(p) = self.layer(parent).filter(|p| p.anim.is_some()) {
                let names: Vec<&str> = p.children.as_deref().unwrap_or(&[]).iter().map(|c| c.name.as_str()).collect();
                let base = layer.name.clone();
                let mut k = 2;
                while names.contains(&layer.name.as_str()) {
                    layer.name = format!("{base}-{k}");
                    k += 1;
                }
            }
        }
        let mut ops = if parent == from_parent { Vec::new() } else { self.cel_leaves(from) };
        ops.extend([Op::Remove { path: from.to_vec() }, Op::Insert { path: dst.clone(), layer: Box::new(layer) }]);
        let keys = self.perform(ops);
        Some((dst, keys))
    }

    /// Задать или убрать маску слоя (с отменой).
    pub fn set_mask(&mut self, path: &[usize], mask: Option<crate::layer::LayerMask>) -> Vec<Key> {
        if self.parent_locked(path) || self.layer(path).is_none_or(|layer| layer.lock_all) {
            return Vec::new();
        }
        self.perform(vec![Op::Mask { path: path.to_vec(), mask }])
    }

    /// Новая маска слоя: пустая, слой виден целиком (как в SAI).
    pub fn new_mask(&mut self, path: &[usize]) -> Vec<Key> {
        if self.layer(path).is_none_or(|l| l.mask.is_some()) {
            return Vec::new();
        }
        self.set_mask(path, Some(crate::layer::LayerMask { hide: MaskMap::new(), flags: [1, 1, 1, 0] }))
    }

    /// Применить маску: скрытое по маске стирается из пикселей слоя, маска убирается (с отменой).
    /// Только у обычных слоёв.
    pub fn apply_mask(&mut self, path: &[usize]) -> Vec<Key> {
        let Some(layer) = self.layer(path) else { return Vec::new() };
        let Some(mask) = &layer.mask else { return Vec::new() };
        if self.parent_locked(path) || !layer.can_apply_mask() {
            return Vec::new();
        }
        let mut pixels = layer.pixels.clone();
        for (key, tile) in pixels.tiles.iter_mut() {
            if let Some(m) = mask.hide.tiles.get(key) {
                for (px, &h) in tile.0.iter_mut().zip(m.0.iter()) {
                    let k = 0x4000 - h.min(0x4000) as u32;
                    *px = px.map(|c| ((c as u32 * k + 0x2000) >> 14) as u16);
                }
            }
        }
        let tiles: TileBackup = pixels.tiles.into_iter().map(|(k, t)| (k, Some(t))).collect();
        self.perform(vec![Op::Tiles { path: path.to_vec(), tiles }, Op::Mask { path: path.to_vec(), mask: None }])
    }

    /// Мазок в маске без записи в историю (показ, пока перо не поднято): `orig` — маска до мазка,
    /// `cover` — покрытие мазка (0..=ONE), `target` — значение маски, к которому ведёт мазок
    /// (0 — показать, 16384 — скрыть). Возвращает изменившиеся плитки.
    pub fn mask_stroke_preview(&mut self, path: &[usize], orig: &MaskMap, cover: &MaskMap, target: u16) -> Vec<Key> {
        self.mask_stroke_tiles(path, orig, cover, target, cover.tiles.keys().copied())
    }

    /// При продолжении штриха меняются только плитки новых отпечатков.
    pub fn mask_stroke_delta(&mut self, path: &[usize], orig: &MaskMap, stroke: &mut Stroke, target: u16) -> Vec<Key> {
        let touched = stroke.take_touched();
        self.mask_stroke_tiles(path, orig, &stroke.mask, target, touched)
    }

    fn mask_stroke_tiles(&mut self, path: &[usize], orig: &MaskMap, cover: &MaskMap, target: u16, changed: impl IntoIterator<Item = Key>) -> Vec<Key> {
        let Some(mask) = self.layer_mut(path).and_then(|l| l.mask.as_mut()) else { return Vec::new() };
        let target = target.min(0x4000) as u32;
        let mut keys = Vec::new();
        for key in changed {
            let Some(c) = cover.tiles.get(&key) else { continue };
            let base = orig.tiles.get(&key);
            let tile = mask.hide.tile_mut(key);
            for (i, &cv) in c.0.iter().enumerate() {
                // Округляем итог, чтобы при осветлении не смещать отрицательную разницу к нулю.
                let o = base.map_or(0, |t| t.0[i].min(0x4000)) as u32;
                let weight = u32::from(cv).min(ONE);
                tile.0[i] = ((o * (ONE - weight) + target * weight + ONE / 2) / ONE) as u16;
            }
            keys.push(key);
        }
        keys
    }

    /// Записать мазок в маске в историю: `orig` — маска до мазка.
    pub fn mask_stroke_commit(&mut self, path: &[usize], orig: crate::layer::LayerMask) {
        if self.layer(path).is_some() {
            self.push(vec![Op::Mask { path: path.to_vec(), mask: Some(orig) }]);
        }
    }

    /// Записать изменение плиток пикселей слоя как одну запись истории (деформация
    /// «Ликсеф», #372). Пустой список не тратит отмену.
    pub fn commit_tiles(&mut self, path: &[usize], tiles: TileBackup) {
        if !tiles.is_empty() && self.layer(path).is_some() {
            self.push(vec![Op::Tiles { path: path.to_vec(), tiles }]);
        }
    }

    /// Сливает обычный слой с нижним обычным слоем той же стопки (с отменой): нижний получает
    /// результат наложения верхнего с его режимом и непрозрачностью, верхний убирается.
    /// Возвращает путь нижнего слоя.
    pub fn merge_down(&mut self, path: &[usize]) -> Option<(Vec<usize>, Vec<Key>)> {
        self.combine_down(path, false)
    }

    /// «Перенести на нижний», как в образце: рисунок слоя накладывается на нижний слой, а сам
    /// слой остаётся пустым (с отменой). Возвращает путь нижнего слоя.
    pub fn transfer_down(&mut self, path: &[usize]) -> Option<(Vec<usize>, Vec<Key>)> {
        self.combine_down(path, true)
    }

    fn combine_down(&mut self, path: &[usize], keep_upper: bool) -> Option<(Vec<usize>, Vec<Key>)> {
        let (last, parent) = path.split_last()?;
        if *last == 0 {
            return None;
        }
        let mut below = parent.to_vec();
        below.push(last - 1);
        let upper = self.layer(path)?;
        let lower = self.layer(&below)?;
        if self.stack_locked(parent) || [upper, lower].iter().any(|layer| layer.lock_all || layer.lock_paint) {
            return None;
        }
        // слой 3D рисует сам себя: в него не сливают, и «перенести» его нельзя (сцена осталась бы)
        if upper.children.is_some() || lower.children.is_some() || lower.scene3d.is_some() || lower.adjust.is_some() || (keep_upper && (upper.scene3d.is_some() || upper.adjust.is_some())) {
            return None;
        }
        // У нижнего слоя с маской маска сначала применяется (как «Применить маску»), иначе она
        // легла бы и на рисунок верхнего; у верхнего маска учитывается при наложении. Итоговый
        // нижний слой — без маски.
        let lower_masked = lower.mask.is_some();
        // Нижний слой — как обычный непрозрачный «фон» пары; верхний — со своими свойствами.
        let mut base = lower.clone();
        base.mode = crate::blend::BlendMode::Normal;
        base.opacity = 1.0;
        base.visible = true;
        base.clipping = false;
        // стиль нижнего остаётся на слое (теперь и на рисунке верхнего), в пиксели не входит
        base.styles = None;
        let mut top = upper.clone();
        top.visible = true;
        let pair = [base, top];
        let mut keys: Vec<Key> = lower.pixels.tiles.keys().chain(upper.pixels.tiles.keys()).copied().collect();
        if let Some(m) = &lower.mask {
            keys.extend(m.hide.tiles.keys().copied());
        }
        // стиль верхнего выходит за его рисунок
        let n = upper.styles.as_deref().map_or(0, |s| (s.reach() + TILE - 1) / TILE);
        if n > 0 {
            let near: Vec<Key> = upper.pixels.tiles.keys().flat_map(|k| (-n..=n).flat_map(move |dy| (-n..=n).map(move |dx| (k.0 + dx, k.1 + dy)))).collect();
            keys.extend(near);
        }
        keys.sort_unstable();
        keys.dedup();
        let mut tiles: TileBackup = Vec::with_capacity(keys.len());
        for key in &keys {
            let mut buf = vec![[0f32; 4]; TILE_LEN];
            render_group(&pair, *key, &mut buf, &self.rcx());
            let tile: Vec<Px> = buf.iter().map(|c| from_f32(*c)).collect();
            if tile.iter().all(|p| p[3] == 0) {
                tiles.push((*key, None));
            } else {
                tiles.push((*key, Some(Tile(tile.into_boxed_slice()))));
            }
        }
        let second = if keep_upper {
            let upper_tiles: TileBackup = self.layer(path)?.pixels.tiles.keys().map(|k| (*k, None)).collect();
            Op::Tiles { path: path.to_vec(), tiles: upper_tiles }
        } else {
            Op::Remove { path: path.to_vec() }
        };
        // слитый в нижний слой уходит, и в папке анимации его кадры — пустые, как при удалении
        let mut ops = if keep_upper { Vec::new() } else { self.cel_leaves(path) };
        // SAI2 writes vector payloads instead of raster tiles. Replace stale
        // payloads in the same undo step as the pixels they used to describe.
        if lower.vector.is_some() {
            ops.push(Op::Vector { path: below.clone(), vector: None });
        }
        if keep_upper && upper.vector.is_some() {
            ops.push(Op::Vector { path: path.to_vec(), vector: None });
        }
        ops.push(Op::Tiles { path: below.clone(), tiles });
        if lower_masked {
            ops.push(Op::Mask { path: below.clone(), mask: None });
        }
        ops.push(second);
        let k = self.perform(ops);
        Some((below, k))
    }

    /// Что делал шаг истории — для окна истории. В шаге отмены лежит обратная операция (возврат
    /// слоя — значит, его удалили), в шаге повтора — прямая (`forward`).
    fn step_info(&self, e: &HistoryEntry, forward: bool) -> StepInfo {
        let name = |path: &[usize]| self.layer(path).map(|l| l.name.clone());
        let mut kind = StepKind::Other;
        let mut layer = None;
        for op in &e.0 {
            let (k, path): (StepKind, Option<&[usize]>) = match op {
                Op::Tiles { path, .. } | Op::TilesOnDisk { path, .. } => (StepKind::Paint, Some(path)),
                Op::Insert { layer: l, .. } => {
                    layer = layer.or(Some(l.name.clone()));
                    (if forward { StepKind::NewLayer } else { StepKind::DeleteLayer }, None)
                }
                Op::Remove { path } => (if forward { StepKind::DeleteLayer } else { StepKind::NewLayer }, Some(path)),
                Op::Selection { .. } => (StepKind::Selection, None),
                Op::Vector { path, .. } => (StepKind::Vector, Some(path)),
                Op::Visibility { path, .. } | Op::Puppet { path, .. } => (StepKind::Other, Some(path)),
                Op::Rename { path, .. } | Op::Anim { path, .. } => (StepKind::Other, Some(path)),
                Op::Scene { path, .. } => (StepKind::Scene3d, Some(path)),
                Op::Mask { path, .. } => (StepKind::Mask, Some(path)),
                Op::Background { .. } | Op::EffectColor(_) | Op::Canvas { .. } => (StepKind::Canvas, None),
            };
            // главное действие шага: холст и слои важнее рисования и выделения
            if kind == StepKind::Other || (k as u8) < (kind as u8) {
                kind = k;
            }
            if layer.is_none() {
                layer = path.and_then(name);
            }
        }
        StepInfo { kind, layer }
    }

    /// Шаги отмены (самый старый первым) и повтора (ближайший первым).
    pub fn history_steps(&self) -> (Vec<StepInfo>, Vec<StepInfo>) {
        (self.undo.iter().map(|e| self.step_info(e, false)).collect(), self.redo.iter().rev().map(|e| self.step_info(e, true)).collect())
    }

    /// Number of currently retained undo entries.
    pub fn undo_depth(&self) -> usize {
        self.undo.len()
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    fn size(&self) -> (i32, i32) {
        (self.width as i32, self.height as i32)
    }

    /// User edits are undoable. File loading uses set_background directly.
    pub fn edit_background(&mut self, code: u8, color: [u8; 3]) -> bool {
        let code = Self::background_code(code);
        if (self.bg_code, self.bg_color) == (code, color) {
            return false;
        }
        self.perform(vec![Op::Background { code, color }]);
        true
    }

    pub fn edit_effect_color(&mut self, fx: u8) -> bool {
        if fx > 4 || self.fx() == fx {
            return false;
        }
        self.perform(vec![Op::EffectColor(crate::paper::fx_tag(fx))]);
        true
    }

    fn background_code(code: u8) -> u8 {
        let (opaque, kind) = (code & 0xf != 0, code >> 4);
        let ok = if opaque { kind <= 2 } else { kind <= 4 };
        if ok { code } else { 0x01 }
    }

    /// Задать фон холста кодом SAI (`bg_code`) и цветом; неизвестный код — белый непрозрачный.
    pub fn set_background(&mut self, code: u8, color: [u8; 3]) {
        self.bg_code = Self::background_code(code);
        self.bg_color = color;
        self.background = match (self.bg_code & 0xf != 0, self.bg_code >> 4) {
            (false, _) => None,
            (true, 1) => Some([0, 0, 0]),
            (true, 2) => Some(color),
            _ => Some([255, 255, 255]),
        };
    }

    /// Чем показывается прозрачный холст в точке (x, y), как в SAI: шашка клетками 16 px или цвет.
    fn display_bg(&self, x: i32, y: i32) -> [f32; 4] {
        let g = |v: f32| [v, v, v, 1.0];
        match self.bg_code >> 4 {
            k @ (0 | 1) => {
                let odd = ((x >> 4) + (y >> 4)) & 1 == 1;
                // светлая: 0x4000 и 0x3800 из 0x4000; тёмная: 0x2000 и 0x1800
                let (a, b) = if k == 0 { (1.0, 0.875) } else { (0.5, 0.375) };
                g(if odd { b } else { a })
            }
            2 => g(1.0),
            3 => g(0.0),
            _ => [self.bg_color[0] as f32 / 255.0, self.bg_color[1] as f32 / 255.0, self.bg_color[2] as f32 / 255.0, 1.0],
        }
    }

    /// Цвет эффектов слоя (номер для `effects`/`paper`).
    /// Сведение для файла и команд: кадр таймлайна, без Onion skin.
    pub fn rcx(&self) -> Rcx {
        Rcx { size: self.size(), fx: self.fx(), frame: self.timeline.enabled.then_some(self.timeline.frame), onion: None }
    }

    /// Сведение для экрана: ещё и Onion skin.
    pub fn rcx_display(&self) -> Rcx {
        let t = &self.timeline;
        Rcx { onion: (t.enabled && t.onion_on).then_some(t.onion), ..self.rcx() }
    }

    /// Сведённая картинка кадра `frame` (для вывода анимации): RGBA по 8 бит, с фоном холста.
    pub fn flatten_frame(&self, frame: u32) -> Vec<u8> {
        let cx = Rcx { frame: Some(frame), ..self.rcx() };
        let (w, h) = (self.width as i32, self.height as i32);
        let bg = self.background_f32();
        // размер — в usize: w·h·4 в i32 переполнялся уже на холсте 23170×23170
        let mut out = vec![0u8; w as usize * h as usize * 4];
        for ty in 0..(h + TILE - 1) / TILE {
            for tx in 0..(w + TILE - 1) / TILE {
                let mut buf = vec![bg; TILE_LEN];
                render_group(&self.layers, (tx, ty), &mut buf, &cx);
                for y in 0..TILE {
                    let py = ty * TILE + y;
                    if py >= h {
                        break;
                    }
                    for x in 0..TILE {
                        let px = tx * TILE + x;
                        if px >= w {
                            break;
                        }
                        let o = (py as usize * w as usize + px as usize) * 4;
                        out[o..o + 4].copy_from_slice(&to_rgba8(from_f32(buf[(y * TILE + x) as usize])));
                    }
                }
            }
        }
        out
    }

    pub fn fx(&self) -> u8 {
        crate::paper::fx_of(&self.effect_color)
    }

    fn background_f32(&self) -> [f32; 4] {
        match self.background {
            Some(c) => [c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0, 1.0],
            None => [0.0; 4],
        }
    }

    /// Для сведения на видеокарте: фон и слои снизу вверх со своими номером режима
    /// (`BlendMode::ALL`) и непрозрачностью. `None` — есть то, что умеет только процессор: годятся
    /// лишь обычные слои, как в быстрой ветке `render_group`, и сквозные папки без ослабления.
    pub fn gpu_stack(&self) -> Option<([f32; 4], GpuStack<'_>)> {
        fn add<'a>(layers: &'a [Layer], out: &mut Vec<(&'a Layer, u32, f32)>) -> Option<()> {
            for l in layers {
                if l.clipping {
                    return None;
                }
                if !l.visible || l.opacity <= 0.0 {
                    continue;
                }
                if l.mask.is_some() || l.effect.is_some() || l.paper.is_some() || l.styles.is_some() || l.adjust.is_some() || l.anim.is_some() {
                    return None;
                }
                if let Some(ch) = &l.children {
                    if !l.pass_through || l.opacity < 1.0 {
                        return None;
                    }
                    add(ch, out)?;
                    continue;
                }
                let mode = crate::blend::BlendMode::ALL.iter().position(|m| *m == l.mode)? as u32;
                out.push((l, mode, l.opacity));
            }
            Some(())
        }
        if self.background.is_none() || self.rcx_display().onion.is_some() {
            return None;
        }
        let mut out = Vec::new();
        add(&self.layers, &mut out)?;
        Some((self.background_f32(), out))
    }

    /// Сведённая плитка для показа: RGBA по 8 бит, 64×64.
    pub fn render_tile(&self, key: Key) -> Vec<u8> {
        let mut out = vec![0u8; TILE_LEN * 4];
        self.render_tile_into(key, &mut out);
        out
    }

    /// Uniform screen tile on an opaque background. Only pointwise unmasked
    /// corrections can contribute here, so one sample suffices at any zoom.
    pub fn uniform_display_tile(&self, key: Key) -> Option<[u8; 4]> {
        self.background?;
        for layer in &self.layers {
            if layer.children.is_some() || layer.styles.is_some() || layer.effect.is_some()
                || layer.pixels.tiles.contains_key(&key)
                || layer.mask.as_ref().is_some_and(|m| m.hide.tiles.contains_key(&key)) {
                return None;
            }
        }
        let mut sample = [self.background_f32()];
        render_group(&self.layers, key, &mut sample, &self.rcx_display());
        Some(to_rgba8(from_f32(sample[0])))
    }

    /// То же сведение в готовый буфер `out` (TILE_LEN·4 байта, RGBA8) — без выделения
    /// памяти на вызов. Промежуточный f32-буфер берётся из `TILE_F32` (переиспользуется
    /// по потоку): при непрерывном мазке показ выделял по 16 КБ + 64 КБ на каждую плитку
    /// (аудит 11.12.2026, OPT-03). Результат побитово тот же, что у прежнего `render_tile`.
    pub fn render_tile_into(&self, key: Key, out: &mut [u8]) {
        assert_eq!(out.len(), TILE_LEN * 4);
        // Частый случай большого мазка: один обычный слой на белом холсте. Предумноженный
        // цвет слоя + (1 - alpha) белого фона точно даёт тот же результат, что и float-сведение,
        // но не требует буфера f32 и прохода через дерево слоёв на каждую плитку.
        if self.background == Some([255, 255, 255]) && self.layers.len() == 1 {
            let layer = &self.layers[0];
            if layer.visible && layer.opacity == 1.0 && layer.mode == crate::blend::BlendMode::Normal
                && !layer.clipping && layer.children.is_none() && layer.mask.is_none()
                && layer.paper.is_none() && layer.effect.is_none() && layer.styles.is_none()
                && layer.adjust.is_none() && layer.anim.is_none() && layer.puppet.is_none()
                && layer.vector.is_none() && layer.scene3d.is_none()
            {
                out.fill(255);
                if let Some(tile) = layer.pixels.tiles.get(&key) {
                    for (src, dst) in tile.0.iter().zip(out.as_chunks_mut::<4>().0) {
                        let white = ONE.saturating_sub(u32::from(src[3]));
                        for c in 0..3 {
                            let v = (u32::from(src[c]) + white).min(ONE);
                            dst[c] = ((v * 255 + ONE / 2) / ONE) as u8;
                        }
                    }
                }
                return;
            }
        }
        TILE_F32.with(|cell| {
            let mut buf = cell.borrow_mut();
            if buf.len() < TILE_LEN {
                buf.resize(TILE_LEN, [0.0; 4]);
            }
            buf.fill(self.background_f32());
            if self.background.is_none() {
                // прозрачный холст на экране — шашкой или цветом, как выбрано в «Фоне холста»
                for (i, b) in buf.iter_mut().enumerate() {
                    *b = self.display_bg(key.0 * TILE + i as i32 % TILE, key.1 * TILE + i as i32 / TILE);
                }
            }
            let cx = self.rcx_display();
            render_group(&self.layers, key, buf.as_mut_slice(), &cx);
            for (px, o) in buf.iter().zip(out.as_chunks_mut::<4>().0) {
                *o = to_rgba8(from_f32(*px));
            }
        });
    }

    /// Помещается ли сведение всего холста в память одним буфером (до 30000×30000, 3,6 ГБ RGBA).
    /// Больше — у холстов до 100000×100000: такие пишутся в `.sai2` полосами, а действия, которым
    /// нужна вся картинка сразу (PSD, PNG, раскраска по контуру…), отказываются с сообщением.
    pub fn fits_flat(&self) -> bool {
        u64::from(self.width) * u64::from(self.height) <= MAX_FLAT
    }

    /// Сводит все видимые слои в RGBA по 8 бит на канал (без предумножения).
    pub fn flatten(&self) -> Vec<u8> {
        self.flatten_on(self.background_f32())
    }

    /// Сведение одной плитки без фона холста, в предумноженных цветах.
    pub fn render_clear_tile_into(&self, key: Key, out: &mut [[f32; 4]]) {
        assert_eq!(out.len(), TILE_LEN);
        out.fill([0.0; 4]);
        render_group(&self.layers, key, out, &self.rcx());
    }

    /// Сведение без подложки фона (прозрачное остаётся прозрачным).
    pub fn flatten_clear(&self) -> Vec<u8> {
        self.flatten_on([0.0; 4])
    }

    /// Сводит все видимые слои в RGBA по 16 бит на канал (без предумножения), с подложкой фона.
    pub fn flatten16(&self) -> Vec<u16> {
        self.flatten_into(self.background_f32(), crate::pixel::f32_to_rgba16)
    }

    /// Сведение без подложки фона по 16 бит на канал (без предумножения).
    pub fn flatten_clear16(&self) -> Vec<u16> {
        self.flatten_into([0.0; 4], crate::pixel::f32_to_rgba16)
    }

    fn flatten_on(&self, bg: [f32; 4]) -> Vec<u8> {
        self.flatten_into(bg, |c| to_rgba8(from_f32(c)))
    }

    /// Полоса строк `y0..y1` сведения (RGBA по 8 бит без предумножения): с фоном холста или без.
    /// `y0` — кратно 64. Для больших холстов: сохранение пишет сведённую картинку полосами, а не
    /// одним буфером (у 100000×100000 он был бы 40 ГБ).
    pub fn flatten_rows(&self, y0: u32, y1: u32, with_background: bool) -> Vec<u8> {
        let bg = if with_background { self.background_f32() } else { [0.0; 4] };
        self.flatten_rows_into(bg, |c| to_rgba8(from_f32(c)), y0 as i32, y1.min(self.height) as i32)
    }

    fn flatten_into<T: Copy + Default + Send>(&self, bg: [f32; 4], conv: impl Fn([f32; 4]) -> [T; 4] + Sync) -> Vec<T> {
        self.flatten_rows_into(bg, conv, 0, self.height as i32)
    }

    fn flatten_rows_into<T: Copy + Default + Send>(&self, bg: [f32; 4], conv: impl Fn([f32; 4]) -> [T; 4] + Sync, y0: i32, y1: i32) -> Vec<T> {
        debug_assert!(y0 % TILE == 0);
        let w = self.width as i32;
        let h = (y1 - y0).max(0);
        // размеры — в usize: w·h·4 в i32 переполнялся уже на холсте 23170×23170
        let mut out = vec![T::default(); w as usize * h as usize * 4];
        let rows = (h + TILE - 1) / TILE;
        let cols = (w + TILE - 1) / TILE;
        let row_bytes = w as usize * 4 * TILE as usize;
        // полосы по высоте плитки — каждая в своём потоке
        let threads = crate::threads();
        let next = std::sync::atomic::AtomicI32::new(0);
        let strips: Vec<std::sync::Mutex<&mut [T]>> = out.chunks_mut(row_bytes).map(std::sync::Mutex::new).collect();
        std::thread::scope(|scope| {
            for _ in 0..threads.min(rows.max(1) as usize) {
                scope.spawn(|| {
                    let mut buf = vec![bg; TILE_LEN];
                    loop {
                        let ty = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        if ty >= rows {
                            break;
                        }
                        let mut strip = strips[ty as usize].lock().unwrap();
                        // Буфер строки: сворачиваем всю строку сразу и копируем её в полосу
                        // одним вызовом — проверки границ на каждый пиксель и copy_from_slice
                        // по 4 байта были горячим местом на больших холстах (OPT-05, аудит
                        // 11.12.2026). Результат свёртки побитово тот же, что у цикла попиксельно.
                        let mut row = [T::default(); (TILE * 4) as usize];
                        for tx in 0..cols {
                            buf.fill(bg);
                            render_group(&self.layers, (tx, y0 / TILE + ty), &mut buf, &self.rcx());
                            for y in 0..TILE {
                                let gy = ty * TILE + y;
                                if gy >= h {
                                    break;
                                }
                                // Пикселей в этой строке: полная плитка, кроме последней колонки
                                let n = (w - tx * TILE).min(TILE) as usize;
                                let src = &buf[(y * TILE) as usize..][..n];
                                for (px, o) in src.iter().zip(row.as_chunks_mut::<4>().0.iter_mut()) {
                                    let c = conv(*px);
                                    o.copy_from_slice(&c);
                                }
                                let o = (y as usize * w as usize + tx as usize * TILE as usize) * 4;
                                strip[o..o + n * 4].copy_from_slice(&row[..n * 4]);
                            }
                        }
                    }
                });
            }
        });
        drop(strips);
        out
    }
}

type Buf = Vec<[f32; 4]>;

/// Наибольшая площадь холста, которую сводят одним буфером (см. `fits_flat`): 30000×30000 —
/// наибольший холст в окне программы (3,6 ГБ RGBA).
pub const MAX_FLAT: u64 = 30_000 * 30_000;

/// Выше этой площади заливки с закрытием щелей считаются в рамке рисунка, а не по всему холсту.
pub const DENSE_LIMIT: u64 = 1 << 29;

/// Как сводить: размер холста и цвет эффектов (для каймы и бумаги), кадр таймлайна (у папок
/// анимации — только его cel) и Onion skin (только на экране).
pub struct Rcx {
    pub size: (i32, i32),
    pub fx: u8,
    pub frame: Option<u32>,
    pub onion: Option<crate::anim::Onion>,
}

fn contains_adjustment(layer: &Layer) -> bool {
    layer.adjust.is_some() || layer.children.iter().flatten().any(contains_adjustment)
}

/// The stack excludes the inserted/removed row in both directions. Even an
/// empty base can redirect a chain of clipped layers, including on undo.
fn stack_change_keys(stack: &[Layer], at: usize, row: &Layer) -> Vec<Key> {
    let mut keys = layer_keys(row);
    if !row.clipping && stack.get(at).is_some_and(|l| l.clipping) {
        for clip in stack[at..].iter().take_while(|l| l.clipping) {
            keys.extend(layer_keys(clip));
        }
        // A clipped adjustment has no paint tiles of its own.
        if let Some(base) = stack[..at].iter().rev().find(|l| !l.clipping) {
            keys.extend(layer_keys(base));
        }
        keys.sort_unstable();
        keys.dedup();
    }
    keys
}

/// Плитки слоя (у папки — всех вложенных).
fn layer_keys(layer: &Layer) -> Vec<Key> {
    match &layer.children {
        Some(children) => children.iter().flat_map(layer_keys).collect(),
        None => layer.pixels.tiles.keys().copied().collect(),
    }
}

/// Плитки, которые меняются при смене кадра таймлайна: рисунок всех папок анимации (cel
/// и Onion skin). `None` — где-то есть то, что действует на весь холст (слой коррекции в папке
/// анимации), тогда пересчитывать всё.
pub fn anim_tiles(layers: &[Layer]) -> Option<Vec<Key>> {
    fn walk(ls: &[Layer], out: &mut std::collections::HashSet<Key>) -> bool {
        ls.iter().all(|l| match &l.children {
            Some(_) if l.anim.is_some() => all(l, out),
            Some(ch) => walk(ch, out),
            None => true,
        })
    }
    let mut out = std::collections::HashSet::new();
    walk(layers, &mut out).then(|| out.into_iter().collect())
}

/// Playback only: the track and onion settings have not changed. A held cel
/// needs no work unless the set or order of its onion skins changed.
pub fn playback_tiles(layers: &[Layer], timeline: &crate::anim::Timeline, previous: u32) -> Option<Vec<Key>> {
    fn walk(layers: &[Layer], t: &crate::anim::Timeline, previous: u32,
            out: &mut std::collections::HashSet<Key>) -> bool {
        for layer in layers.iter().filter(|l| l.visible) {
            let Some(children) = &layer.children else { continue };
            let Some(track) = &layer.anim else {
                if !walk(children, t, previous, out) { return false; }
                continue;
            };
            // Nested tracks can change even when the outer exposure is held.
            if children.iter().any(|c| c.children.is_some()) {
                if !all(layer, out) { return false; }
                continue;
            }
            let exposure = |frame| {
                let (before, after) = if t.onion_on {
                    track.neighbours(frame, t.onion.before as usize, t.onion.after as usize)
                } else {
                    (Vec::new(), Vec::new())
                };
                (track.cel_at(frame), before, after)
            };
            let old = exposure(previous);
            let new = exposure(t.frame);
            if old == new { continue; }
            for (cel, before, after) in [old, new] {
                for name in cel.into_iter().chain(before).chain(after) {
                    if let Some(child) = children.iter().find(|c| c.name == name) {
                        if child.visible && !all(child, out) { return false; }
                    }
                }
            }
        }
        true
    }
    let mut out = std::collections::HashSet::new();
    (!timeline.enabled || walk(layers, timeline, previous, &mut out)).then(|| out.into_iter().collect())
}

/// Плитки рисунка слоя (с папкой — всего, что в ней): что меняется на экране, если слой
/// скрыть или показать. `None` — слой действует на весь холст (слой коррекции).
pub fn layer_tiles(layer: &Layer) -> Option<Vec<Key>> {
    let mut out = std::collections::HashSet::new();
    all(layer, &mut out).then(|| out.into_iter().collect())
}

fn all(l: &Layer, out: &mut std::collections::HashSet<Key>) -> bool {
    if l.adjust.is_some() {
        return false;
    }
    out.extend(l.pixels.tiles.keys().copied());
    if let Some(m) = &l.mask {
        out.extend(m.hide.tiles.keys().copied());
    }
    l.children.iter().flatten().all(|c| all(c, out))
}

fn collect_composite_keys(layers: &[Layer], tw: i32, th: i32, keys: &mut std::collections::HashSet<Key>) {
    for layer in layers.iter().filter(|l| l.visible) {
        if let Some(children) = &layer.children {
            collect_composite_keys(children, tw, th, keys);
            continue;
        }
        let n = layer.styles.as_deref().map_or(0, |s| (s.reach() + TILE - 1) / TILE);
        for &(tx, ty) in layer.pixels.tiles.keys() {
            for y in (ty - n).max(0)..=(ty + n).min(th - 1) {
                for x in (tx - n).max(0)..=(tx + n).min(tw - 1) {
                    keys.insert((x, y));
                }
            }
        }
    }
}

fn touches(layer: &Layer, key: Key) -> bool {
    match &layer.children {
        Some(children) => children.iter().any(|c| c.visible && touches(c, key)),
        // слой коррекции действует везде
        None if layer.adjust.is_some() => true,
        None => layer.pixels.tiles.contains_key(&key) || styled_near(layer, key),
    }
}

/// У слоя со стилем рядом с плиткой `key` (в пределах выхода стиля) есть рисунок.
fn styled_near(layer: &Layer, key: Key) -> bool {
    let Some(st) = layer.styles.as_deref() else { return false };
    let n = (st.reach() + TILE - 1) / TILE;
    n > 0 && (-n..=n).any(|dy| (-n..=n).any(|dx| layer.pixels.tiles.contains_key(&(key.0 + dx, key.1 + dy))))
}

/// Насколько плиток вокруг выходят стили слоёв документа (0 — стилей нет).
pub fn style_ring(layers: &[Layer]) -> i32 {
    layers
        .iter()
        .map(|l| match &l.children {
            Some(c) => style_ring(c),
            None => l.styles.as_deref().map_or(0, |s| (s.reach() + TILE - 1) / TILE),
        })
        .max()
        .unwrap_or(0)
}

/// Слой коррекции на точки `buf` (`key` — для маски): цвет — по коррекции, режимом и
/// непрозрачностью слоя, альфа прежняя.
fn adjust_into(layer: &Layer, a: &crate::adjust::Adjust, key: Key, buf: &mut [[f32; 4]]) {
    let mask = layer.mask.as_ref().and_then(|m| m.hide.tiles.get(&key));
    for (i, b) in buf.iter_mut().enumerate() {
        if b[3] <= 0.0 {
            continue;
        }
        let k = mask.map_or(1.0, |t| 1.0 - t.0[i].min(0x4000) as f32 / 16384.0) * layer.opacity;
        if k <= 0.0 {
            continue;
        }
        let al = b[3];
        let adj = crate::pixel::to_f32(a.apply(crate::pixel::from_f32(*b)));
        let opaque = [b[0] / al, b[1] / al, b[2] / al, 1.0];
        let top = [adj[0] / al, adj[1] / al, adj[2] / al, 1.0];
        let mixed = composite(layer.mode, opaque, top, k);
        *b = [mixed[0] * al, mixed[1] * al, mixed[2] * al, al];
    }
}

/// Содержимое слоя или папки в одной плитке, без учёта его режима и непрозрачности.
fn layer_source(layer: &Layer, key: Key, cx: &Rcx) -> Option<Buf> {
    let mut buf = layer_content(layer, key, cx)?;
    if let Some(tile) = layer.mask.as_ref().and_then(|m| m.hide.tiles.get(&key)) {
        for (px, &m) in buf.iter_mut().zip(tile.0.iter()) {
            let k = 1.0 - m.min(0x4000) as f32 / 16384.0;
            *px = px.map(|v| v * k);
        }
    }
    Some(buf)
}

/// Содержимое слоя или папки без маски.
fn layer_content(layer: &Layer, key: Key, cx: &Rcx) -> Option<Buf> {
    match &layer.children {
        Some(children) if layer.anim.is_some() && cx.frame.is_some() => anim_content(layer, children, key, cx),
        Some(children) => {
            if !children.iter().any(|c| c.visible && touches(c, key)) {
                return None;
            }
            let mut buf = vec![[0.0f32; 4]; TILE_LEN];
            render_group(children, key, &mut buf, cx);
            Some(buf)
        }
        None => layer.pixels.tiles.get(&key).map(|t| t.0.iter().map(|p| to_f32(*p)).collect()),
    }
}

/// Папка анимации при включённом таймлайне: cel текущего кадра, на экране — с Onion skin
/// (соседние cel окрашены и полупрозрачны, под текущим).
fn anim_content(layer: &Layer, children: &[Layer], key: Key, cx: &Rcx) -> Option<Buf> {
    let track = layer.anim.as_deref()?;
    let f = cx.frame?;
    let one = |name: &str| -> Option<Buf> {
        let i = children.iter().position(|c| c.name == name)?;
        let c = &children[i];
        if !c.visible || !touches(c, key) {
            return None;
        }
        let mut buf = vec![[0.0f32; 4]; TILE_LEN];
        render_group(&children[i..=i], key, &mut buf, cx);
        Some(buf)
    };
    let mut out: Option<Buf> = None;
    if let Some(o) = cx.onion {
        let (before, after) = track.neighbours(f, o.before as usize, o.after as usize);
        // дальние снизу: сначала самые далёкие
        let mut skins: Vec<(&str, usize, [u8; 3])> = before.iter().enumerate().map(|(k, n)| (*n, k, o.color_before)).collect();
        skins.extend(after.iter().enumerate().map(|(k, n)| (*n, k, o.color_after)));
        skins.sort_by_key(|s| std::cmp::Reverse(s.1));
        for (name, k, color) in skins {
            let a = (o.opacity - o.step * k as f32).clamp(0.0, 1.0);
            if a <= 0.0 {
                continue;
            }
            let Some(src) = one(name) else { continue };
            let c = color.map(|v| v as f32 / 255.0);
            let dst = out.get_or_insert_with(|| vec![[0.0f32; 4]; TILE_LEN]);
            for (d, s) in dst.iter_mut().zip(&src) {
                let sa = s[3] * a;
                if sa <= 0.0 {
                    continue;
                }
                let col = if o.tint { [c[0] * sa, c[1] * sa, c[2] * sa] } else { [s[0] * a, s[1] * a, s[2] * a] };
                for ch in 0..3 {
                    d[ch] = col[ch] + d[ch] * (1.0 - sa);
                }
                d[3] = sa + d[3] * (1.0 - sa);
            }
        }
    }
    if let Some(cur) = track.cel_at(f).and_then(one) {
        match out.as_mut() {
            Some(dst) => {
                for (d, s) in dst.iter_mut().zip(&cur) {
                    for ch in 0..4 {
                        d[ch] = s[ch] + d[ch] * (1.0 - s[3]);
                    }
                }
            }
            None => out = Some(cur),
        }
    }
    out
}

/// Бумага слоя на его плитку.
fn apply_paper(layer: &Layer, key: Key, buf: &mut [[f32; 4]], fx: u8) {
    let Some(paper) = &layer.paper else { return };
    let Some(tex) = &paper.texture else { return };
    if paper.strength > 0 {
        let vals = crate::paper::sample(tex, paper.scale, key.0 * TILE, key.1 * TILE, TILE as usize, TILE as usize);
        crate::paper::apply(buf, &vals, paper.strength, fx);
    }
}

/// Накладывает стопку слоёв (снизу вверх) на `backdrop` в пределах одной плитки.
/// `size` — размер холста (кайма за краем холста продолжает крайние точки, как в SAI).
/// Маска как картинка (значение — во всех каналах), чтобы сдвигать и трансформировать её теми
/// же функциями, что и пиксели слоя. 0x4000 у маски — это ONE у пикселя.
fn mask_as_color(m: &MaskMap) -> ColorMap {
    let mut out = ColorMap::new();
    for (k, t) in &m.tiles {
        let tile = out.tile_mut(*k);
        for (p, &v) in tile.0.iter_mut().zip(t.0.iter()) {
            let a = (v.min(0x4000) as u32 * 2).min(ONE) as u16;
            *p = [a, a, a, a];
        }
    }
    out.tiles.retain(|_, t| t.0.iter().any(|p| p[3] != 0));
    out
}

fn color_as_mask(c: &ColorMap) -> MaskMap {
    let mut out = MaskMap::new();
    for (k, t) in &c.tiles {
        let tile = out.tile_mut(*k);
        for (v, p) in tile.0.iter_mut().zip(t.0.iter()) {
            *v = (p[3] as u32).div_ceil(2).min(0x4000) as u16;
        }
    }
    out.tiles.retain(|_, t| t.0.iter().any(|&v| v != 0));
    out
}

fn render_group(layers: &[Layer], key: Key, backdrop: &mut [[f32; 4]], cx: &Rcx) {
    let mut i = 0;
    while i < layers.len() {
        let base = &layers[i];
        // Слои с обтравкой, лежащие сразу над этим, привязаны к нему.
        let mut end = i + 1;
        if !base.clipping {
            while end < layers.len() && layers[end].clipping {
                end += 1;
            }
        }
        let clips = &layers[i + 1..end];
        i = end;
        if !base.visible || base.opacity <= 0.0 {
            continue;
        }
        if base.children.is_some() && base.pass_through && clips.is_empty() {
            if !touches(base, key) {
                continue;
            }
            let mut inner = backdrop.to_vec();
            render_group(base.children.as_deref().unwrap_or(&[]), key, &mut inner, cx);
            // Сквозная папка уже содержит фон. Маска ослабляет только разницу с ним.
            let opacity = base.opacity.clamp(0.0, 1.0);
            let mask = base.mask.as_ref().and_then(|m| m.hide.tiles.get(&key));
            for (i, (dst, src)) in backdrop.iter_mut().zip(inner.iter()).enumerate() {
                let k = opacity * mask.map_or(1.0, |t| 1.0 - t.0[i].min(0x4000) as f32 / 16384.0);
                for c in 0..4 {
                    dst[c] += (src[c] - dst[c]) * k;
                }
            }
            continue;
        }
        if let (Some(a), None) = (&base.adjust, &base.children) {
            adjust_into(base, a, key, backdrop);
            continue;
        }
        // обычный слой без маски, эффекта, бумаги, стиля и прикреплённых — прямо из плитки,
        // без промежуточного буфера (самый частый случай: на 4K с десятками слоёв — основное время)
        if clips.is_empty() && base.children.is_none() && base.mask.is_none() && base.effect.is_none() && base.paper.is_none() && base.styles.is_none() {
            let Some(tile) = base.pixels.tiles.get(&key) else { continue };
            let op = base.opacity;
            // Единый диспетч (OPT-02): Normal и Multiply/Screen — векторные ядра
            // с проверкой железа, остальные режимы — прежний скалярный цикл.
            // Бит-в-бит как скаляр, прозрачные пиксели ничего не вносят.
            crate::simd::composite_layer(backdrop, &tile.0, op, base.mode);
            continue;
        }
        let src = layer_source(base, key, cx).or_else(|| styled_near(base, key).then(|| vec![[0.0f32; 4]; TILE_LEN]));
        let Some(mut src) = src else { continue };
        // эффект и бумага — до прикреплённых слоёв (бумага сверена со сведённой картинкой образца)
        crate::effects::apply(base, key, &mut src, cx.size, cx.fx);
        apply_paper(base, key, &mut src, cx.fx);
        crate::style::overlay(base, &mut src);
        for clip in clips.iter().filter(|c| c.visible && c.opacity > 0.0) {
            if let (Some(a), None) = (&clip.adjust, &clip.children) {
                // коррекция с обтравкой — только рисунок слоя под ней
                adjust_into(clip, a, key, &mut src);
                continue;
            }
            let Some(mut top) = layer_source(clip, key, cx) else { continue };
            crate::effects::apply(clip, key, &mut top, cx.size, cx.fx);
            apply_paper(clip, key, &mut top, cx.fx);
            for (b, t) in src.iter_mut().zip(top.iter()) {
                if b[3] <= 0.0 || t[3] <= 0.0 {
                    continue;
                }
                // Цвет основы считаем непрозрачным, накладываем на него слой, альфу основы сохраняем.
                let a = b[3];
                let opaque = [b[0] / a, b[1] / a, b[2] / a, 1.0];
                let mixed = composite(clip.mode, opaque, *t, clip.opacity);
                *b = [mixed[0] * a, mixed[1] * a, mixed[2] * a, a];
            }
        }
        // обводка, тень, свечение — под рисунком вместе с прикреплёнными слоями
        crate::style::outer(base, key, &mut src);
        for (dst, s) in backdrop.iter_mut().zip(src.iter()) {
            if s[3] > 0.0 {
                *dst = composite(base.mode, *dst, *s, base.opacity);
            }
        }
    }
}

/// Слои для сведения на видеокарте: слой, номер режима, непрозрачность.
pub type GpuStack<'a> = Vec<(&'a Layer, u32, f32)>;

/// Пиксель после наложения краски `rgb` с долей `m` (0..=ONE): «поверх»; при сохранении
/// непрозрачности — только цвет, альфа прежняя.
pub(crate) fn blend_paint(px: Px, rgb: [u8; 3], m: u32, preserve: bool) -> Px {
    let color = rgb.map(|c| (c as u32 * ONE + 127) / 255);
    let inv = ONE - m;
    let mut out = px;
    if preserve {
        let a = px[3] as u32;
        for i in 0..3 {
            let src = color[i] * a / ONE;
            out[i] = ((src * m + px[i] as u32 * inv + ONE / 2) / ONE) as u16;
        }
    } else {
        for i in 0..3 {
            out[i] = ((color[i] * m + px[i] as u32 * inv + ONE / 2) / ONE) as u16;
        }
        out[3] = (m + (px[3] as u32 * inv + ONE / 2) / ONE).min(ONE) as u16;
    }
    out
}

#[test]
fn unreadable_history_does_not_partially_change_the_document() {
    for redo in [false, true] {
        let mut doc = Document::new(32, 32);
        let spill = crate::history_disk::spill(&[((0, 0), Some(Tile::filled([0; 4])))]).unwrap();
        spill.truncate_for_test();
        let entry = HistoryEntry(vec![
            Op::Visibility { path: vec![0], visible: false },
            Op::TilesOnDisk { path: vec![0], spill },
        ], 1);
        if redo {
            doc.redo.push(entry);
            assert!(doc.redo().is_none());
        } else {
            doc.undo.push(entry);
            assert!(doc.undo().is_none());
        }
        assert!(doc.layers[0].visible);
        assert_eq!(doc.can_redo(), redo);
        assert_eq!(doc.can_undo(), !redo);
    }
}

#[test]
fn adjustment_redraw_survives_group_history_and_visibility() {
    let mut doc = Document::new(192, 64);
    let mut invert = Layer::new("invert");
    invert.adjust = Some(crate::adjust::Adjust::Invert);
    doc.insert_layer(&[1], Layer::folder("group", vec![invert]));
    assert!(doc.take_adjustment_redraw());
    assert!(!doc.take_adjustment_redraw());
    doc.set_picked_visibility(&[doc.layers[1].uid].into_iter().collect(), false);
    assert!(doc.take_adjustment_redraw());
    doc.undo().unwrap();
    assert!(doc.take_adjustment_redraw());
    doc.delete_layer(&[1]);
    assert!(doc.take_adjustment_redraw());
}

#[test]
fn uniform_background_matches_full_tile_and_rejects_variable_masks() {
    let mut doc = Document::new(192, 64);
    let mut invert = Layer::new("invert");
    invert.adjust = Some(crate::adjust::Adjust::Invert);
    invert.opacity = 0.75;
    doc.layers.push(invert);
    doc.layers[0].pixels.set(1, 1, crate::pixel::from_rgba8([100, 20, 30, 255]));
    assert!(doc.uniform_display_tile((0, 0)).is_none());
    for clipped in [false, true] {
        doc.layers[1].clipping = clipped;
        let color = doc.uniform_display_tile((1, 0)).unwrap();
        assert!(doc.render_tile((1, 0)).as_chunks::<4>().0.iter().all(|p| *p == color));
    }
    doc.new_mask(&[1]);
    doc.layers[1].mask.as_mut().unwrap().hide.set(65, 1, 16384);
    assert!(doc.uniform_display_tile((1, 0)).is_none());
    doc.background = None;
    assert!(doc.uniform_display_tile((2, 0)).is_none());
}

#[test]
fn picked_visibility_is_one_undo_step() {
    let mut doc = Document::new(32, 32);
    doc.add_layer("A");
    doc.add_layer("B");
    doc.add_layer("C");
    let ids = [doc.layers[0].uid, doc.layers[2].uid].into_iter().collect();
    doc.set_picked_visibility(&ids, false);
    assert!(!doc.layers[0].visible && doc.layers[1].visible && !doc.layers[2].visible);
    assert!(doc.undo().is_some());
    assert!(doc.layers.iter().all(|l| l.visible));
    assert!(doc.redo().is_some());
    assert!(!doc.layers[0].visible && !doc.layers[2].visible);
}

#[test]
fn picked_rows_keep_order_and_skip_descendants() {
    let mut doc = Document::new(32, 32);
    doc.layers = vec![Layer::new("A"), Layer::new("B"), Layer::new("C"), Layer::folder("F", vec![Layer::new("D")])];
    let ids = [doc.layers[0].uid, doc.layers[2].uid].into_iter().collect();
    doc.move_picked_to(&ids, &[3], 1).unwrap();
    let children = doc.layers[1].children.as_ref().unwrap();
    assert_eq!(children.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["D","A","C"]);
    let group = [doc.layers[1].uid, children[1].uid].into_iter().collect();
    assert!(doc.move_picked_to(&group, &[1], 0).is_none());
    doc.delete_picked(&group).unwrap();
    assert_eq!(doc.layers.len(), 1);
    doc.undo().unwrap();
    assert_eq!(doc.layers[1].children.as_ref().unwrap().len(), 3);
    doc.undo().unwrap();
    assert_eq!(doc.layers.len(), 4);
    doc.redo().unwrap();
    assert_eq!(doc.layers.len(), 2);
}

#[test]
fn combine_down_respects_paint_and_full_locks_on_both_layers() {
    for index in 0..2 {
        for all in [true, false] {
            let mut doc = Document::new(32, 32);
            doc.add_layer("Upper");
            doc.layers[index].lock_all = all;
            doc.layers[index].lock_paint = !all;
            assert!(doc.transfer_down(&[1]).is_none());
            assert!(doc.merge_down(&[1]).is_none());
            assert_eq!(doc.layers.len(), 2);
            assert!(!doc.can_undo());
        }
    }
}

#[test]
fn locked_ancestor_rejects_stack_changes_atomically() {
    let mut doc = Document::new(32, 32);
    let inner = Layer::folder("Inner", vec![Layer::new("A"), Layer::new("B"), Layer::new("C")]);
    doc.layers.push(Layer::folder("Outer", vec![inner]));
    doc.insert_layer(&[2], Layer::new("Free"));
    doc.undo().unwrap();
    doc.layers[1].lock_all = true;
    let mark = doc.history_mark();
    let a = doc.layer(&[1, 0, 0]).unwrap().uid;
    let b = doc.layer(&[1, 0, 1]).unwrap().uid;
    let free = doc.layers[0].uid;
    let mixed = [free, a].into_iter().collect();
    let inside = [a, b].into_iter().collect();
    assert!(doc.delete_picked(&mixed).is_none());
    assert!(doc.move_picked_to(&mixed, &[], 2).is_none());
    assert!(doc.step_picked(&inside, true).is_none());
    assert!(doc.move_layer(&[1, 0, 0], 1).is_none());
    assert!(doc.move_layer_to(&[1, 0, 0], &[], 0).is_none());
    assert!(doc.move_layer_to(&[0], &[1, 0], 0).is_none());
    assert!(doc.move_picked_to(&[free].into_iter().collect(), &[1], 0).is_none());
    assert!(doc.merge_down(&[1, 0, 1]).is_none());
    assert!(doc.transfer_down(&[1, 0, 1]).is_none());
    doc.delete_layer(&[1, 0, 0]);
    assert_eq!(doc.history_mark(), mark);
    assert!(doc.can_redo());
    assert_eq!(doc.layers[0].uid, free);
    assert_eq!(doc.layer(&[1, 0, 0]).unwrap().uid, a);
    doc.layers[1].lock_all = false;
    doc.delete_picked(&mixed).unwrap();
    assert_eq!(doc.layer(&[0, 0, 0]).unwrap().uid, b);
    doc.undo().unwrap();
    assert_eq!(doc.layers[0].uid, free);
    assert_eq!(doc.layer(&[1, 0, 0]).unwrap().uid, a);
    doc.redo().unwrap();
    assert_eq!(doc.layer(&[0, 0, 0]).unwrap().uid, b);
}

#[test]
fn trim_uses_only_selected_pixels_on_canvas_and_restores_masks() {
    let mut doc = Document::new(67, 35);
    let mut ink = Layer::new("Ink");
    let red = crate::pixel::from_rgba8([255, 0, 0, 255]);
    ink.pixels.set(64, 33, red);
    let mut hide = MaskMap::new();
    hide.set(64, 33, 0x2000);
    ink.mask = Some(crate::layer::LayerMask { hide, flags: [1, 1, 1, 0] });
    doc.layers = vec![Layer::folder("Group", vec![ink])];
    for (x, y) in [(-1, 5), (67, 34), (63, -1), (65, 35)] {
        doc.selection.mask.set(x, y, 0x4000);
    }
    doc.trim_to_selection();
    assert!(!doc.can_undo());
    doc.selection.mask.set(63, 32, 1);
    doc.selection.mask.set(65, 34, 0x4000);
    let original = doc.selection.clone();
    let check = |doc: &Document, x, y| {
        let layer = doc.layer(&[0, 0]).unwrap();
        assert_eq!(layer.pixels.get(x, y), red);
        assert_eq!(layer.mask.as_ref().unwrap().hide.get(x, y), 0x2000);
    };
    doc.trim_to_selection();
    assert_eq!((doc.width, doc.height), (3, 3));
    assert!(doc.selection.is_empty());
    check(&doc, 1, 1);
    doc.undo().unwrap();
    assert_eq!((doc.width, doc.height), (67, 35));
    assert!(doc.selection == original);
    check(&doc, 64, 33);
    doc.redo().unwrap();
    assert_eq!((doc.width, doc.height), (3, 3));
    check(&doc, 1, 1);
}
