//! Бумага слоя (`ptex` в `.sai2`): серая текстура, по которой краска слоя где-то густеет и
//! темнеет, а где-то светлеет. Как в SAI 2: текстура повторяется по холсту с масштабом
//! 10–500 %, светлее середины — краска светлеет, темнее — густеет; сила 0–100 % задаёт, насколько
//! далеко пиксель уходит к этим двум крайним значениям (не больше чем на половину пути).
//!
//! Сами текстуры — файлы BMP из папки `papertex` программы SAI; в проект они не входят. Где
//! искать: `GRAZYSAI_PAPERTEX` (папка), иначе `papertex` рядом с программой.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};

/// Бумага слоя: имя текстуры и параметры, как в файле.
#[derive(Clone, Debug)]
pub struct Paper {
    pub name: String,
    /// Сила, 0–100 %.
    pub strength: u16,
    /// Масштаб, 10–500 %.
    pub scale: u16,
    /// Третий параметр файла (0 или 1); на вывод не влияет, хранится для записи.
    pub flag: u16,
    /// Текстура, если файл найден.
    pub texture: Option<Arc<PaperTexture>>,
}

impl Paper {
    pub fn new(name: &str, strength: u16, scale: u16, flag: u16) -> Self {
        Self {
            name: name.to_string(),
            strength: strength.min(100),
            scale: scale.clamp(10, 500),
            flag: u16::from(flag != 0),
            texture: texture(name),
        }
    }
}

/// Серая текстура, 8 бит на точку.
#[derive(Clone)]
pub struct PaperTexture {
    pub width: usize,
    pub height: usize,
    pub gray: Vec<u8>,
}

impl std::fmt::Debug for PaperTexture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "PaperTexture({}×{})", self.width, self.height)
    }
}

fn le16(b: &[u8], o: usize) -> Option<u32> {
    Some(u16::from_le_bytes(b.get(o..o + 2)?.try_into().ok()?) as u32)
}

fn le32(b: &[u8], o: usize) -> Option<i32> {
    Some(i32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?))
}

impl PaperTexture {
    /// BMP без сжатия: 8 бит (берётся номер цвета), 24 или 32 бита (переводится в серый).
    pub fn from_bmp(b: &[u8]) -> Option<Self> {
        if b.get(0..2)? != b"BM" || le32(b, 30)? != 0 && le32(b, 30)? != 3 {
            return None;
        }
        let off = usize::try_from(le32(b, 10)?).ok()?;
        let width = le32(b, 18)?;
        let h = le32(b, 22)?;
        let bits = le16(b, 28)?;
        let height = h.unsigned_abs() as usize;
        if width <= 0 || height == 0 || width > 8192 || height > 8192 {
            return None;
        }
        let width = width as usize;
        if !matches!(bits, 8 | 24 | 32) || off < 54 { return None; }
        let row = (width * bits as usize).div_ceil(32) * 4;
        b.get(off..off.checked_add(row.checked_mul(height)?)?)?;
        let mut gray = vec![0u8; width * height];
        let lum = |r: u8, g: u8, bl: u8| ((r as u32 * 77 + g as u32 * 150 + bl as u32 * 29 + 128) >> 8) as u8;
        for y in 0..height {
            // строки снизу вверх, если высота положительная
            let src = if h > 0 { height - 1 - y } else { y };
            let line = b.get(off + src * row..off + src * row + row)?;
            for x in 0..width {
                gray[y * width + x] = match bits {
                    // как в SAI: номер цвета и есть значение, палитра не смотрится
                    8 => line[x],
                    24 => lum(line[x * 3 + 2], line[x * 3 + 1], line[x * 3]),
                    32 => lum(line[x * 4 + 2], line[x * 4 + 1], line[x * 4]),
                    _ => return None,
                };
            }
        }
        Some(Self { width, height, gray })
    }

    /// BMP 8 бит с серой палитрой — так, как его читает [`Self::from_bmp`] (номер цвета — значение).
    pub fn to_bmp(&self) -> Vec<u8> {
        let row = self.width.div_ceil(4) * 4;
        let off = 14 + 40 + 256 * 4;
        let size = off + row * self.height;
        let mut b = Vec::with_capacity(size);
        b.extend_from_slice(b"BM");
        for v in [size as u32, 0, off as u32, 40, self.width as u32, self.height as u32] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&8u16.to_le_bytes());
        for v in [0u32, (row * self.height) as u32, 2835, 2835, 256, 256] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        for i in 0..=255u8 {
            b.extend_from_slice(&[i, i, i, 0]);
        }
        // строки снизу вверх
        for y in (0..self.height).rev() {
            b.extend_from_slice(&self.gray[y * self.width..(y + 1) * self.width]);
            b.resize(b.len() + row - self.width, 0);
        }
        b
    }

    fn at(&self, x: i64, y: i64) -> u32 {
        let x = x.rem_euclid(self.width as i64) as usize;
        let y = y.rem_euclid(self.height as i64) as usize;
        self.gray[y * self.width + x] as u32
    }

    /// Среднее по площади прямоугольника; координаты в 1/256 точки.
    fn area(&self, u0: i64, v0: i64, u1: i64, v1: i64) -> u32 {
        let (mut sum, mut total) = (0u64, 0u64);
        for j in v0.div_euclid(256)..(v1 + 255).div_euclid(256) {
            let wy = (v1.min((j + 1) * 256) - v0.max(j * 256)).max(0) as u64;
            for i in u0.div_euclid(256)..(u1 + 255).div_euclid(256) {
                let wx = (u1.min((i + 1) * 256) - u0.max(i * 256)).max(0) as u64;
                sum += self.at(i, j) as u64 * wx * wy;
                total += wx * wy;
            }
        }
        sum.checked_div(total).unwrap_or(0) as u32
    }

    /// Двулинейно, веса по 14 бит с отбрасыванием дробной части; координаты в 1/65536 точки.
    fn bilinear(&self, u: i64, v: i64) -> u32 {
        let (x, y) = (u >> 16, v >> 16);
        let (fx, fy) = ((u & 0xffff) as u32 >> 2, (v & 0xffff) as u32 >> 2);
        let row = |y| (self.at(x, y) * (0x4000 - fx) + self.at(x + 1, y) * fx) >> 14;
        (row(y) * (0x4000 - fy) + row(y + 1) * fy) >> 14
    }
}

/// Значения текстуры (0–255) для области холста `x0..x0+w`, `y0..y0+h` при масштабе `scale` %.
/// Текстура привязана к началу холста; шаг считается от начала каждого блока 32 точки, как в SAI.
pub fn sample(tex: &PaperTexture, scale: u16, x0: i32, y0: i32, w: usize, h: usize) -> Vec<u8> {
    let s = scale.clamp(10, 500) as f64 / 100.0;
    let axis = |size: usize| {
        let scaled = ((size as f64 * s) as i64).max(1);
        let ratio = size as f64 / scaled as f64;
        (scaled, ratio, ratio.max(1.0))
    };
    let (sw, rx, bx) = axis(tex.width);
    let (sh, ry, by) = axis(tex.height);
    let up = (tex.width as i64) < sw;
    let up_y = (tex.height as i64) < sh;
    // начало блока в 1/256 точки текстуры и шаг на точку
    let start = |p: i32, ratio: f64, boxw: f64, size: usize| {
        let block = p.div_euclid(32) * 32;
        let u = (((block as f64 + 0.5) * ratio - boxw * 0.5) * 256.0) as i64;
        (block, u.rem_euclid(size as i64 * 256))
    };
    let mut out = vec![0u8; w * h];
    for row in 0..h {
        let y = y0 + row as i32;
        let (by0, v0) = start(y, ry, by, tex.height);
        let v = v0 + (y - by0) as i64 * (ry * 256.0) as i64;
        for col in 0..w {
            let x = x0 + col as i32;
            let (bx0, u0) = start(x, rx, bx, tex.width);
            let u = u0 + (x - bx0) as i64 * (rx * 256.0) as i64;
            out[row * w + col] = if up || up_y {
                // при увеличении: двулинейно, шаг в 1/65536
                let su = u0 * 256 + (x - bx0) as i64 * (rx * 65536.0) as i64;
                let sv = v0 * 256 + (y - by0) as i64 * (ry * 65536.0) as i64;
                tex.bilinear(su, sv)
            } else {
                tex.area(u, v, u + (bx * 256.0) as i64, v + (by * 256.0) as i64)
            } as u8;
        }
    }
    out
}

/// Накладывает бумагу на пиксель: предумноженный RGBA в долях 1/16384 (`0x4000` — единица).
/// `g` — значение текстуры, `strength` — сила 0–100.
pub fn apply_q14(p: [i32; 4], g: u8, strength: u16) -> [i32; 4] {
    apply_q14_fx(p, g, strength, 0)
}

/// «Цвет эффектов слоя» холста (Layer Effect Color в SAI) по метке из файла: 0 — обычный,
/// 1 — яркий, 2 — глубокий, 3 — умножение, 4 — как в версии 1.
pub fn fx_of(tag: &[u8; 4]) -> u8 {
    match tag {
        b"vivd" => 1,
        b"deep" => 2,
        b"mult" => 3,
        b"ver1" => 4,
        _ => 0,
    }
}

/// Метка в файле по номеру цвета эффектов.
pub fn fx_tag(fx: u8) -> [u8; 4] {
    *[b"norm", b"vivd", b"deep", b"mult", b"ver1"][fx.min(4) as usize]
}

/// Бумага с учётом цвета эффектов (по коду SAI, пять своих функций).
pub fn apply_q14_fx(p: [i32; 4], g: u8, strength: u16, fx: u8) -> [i32; 4] {
    if p.iter().all(|&c| c <= 0) {
        return p;
    }
    let one = 0x4000i32;
    let s = (strength.min(100) as i32) * one / 100;
    let t = (g as i32 * 257) >> 1;
    let k = (((t - one) * s) >> 16) * 2;
    let w = k.abs();
    match fx {
        // глубокий: в тёмную сторону — на (2a − c)·k, в светлую — на a·k; не больше a
        2 => {
            let a = p[3];
            let mut out = p;
            for c in 0..3 {
                let d = if k < 0 { 2 * a - p[c] } else { a };
                out[c] = (p[c] + (((d * k) >> 16) << 1)).clamp(0, a);
            }
            out
        }
        // умножение: тёмная цель — цвет на белом, умноженный сам на себя; к ней вдвое сильнее
        3 => {
            let (target, w) = if k < 0 { (mult_q14(p), (2 * w).min(0x7fff)) } else { (light_q14(p), w) };
            toward_q14(p, target, w)
        }
        // как в версии 1: своя тёмная цель, шаг с отбрасыванием младших разрядов
        4 => {
            let w = ((t - one).abs() * 2 * s) >> 16;
            let target = if t < one { ver1_q14(p) } else { light_q14(p) };
            let mut out = p;
            for c in 0..4 {
                let d = target[c].min(one) - p[c];
                out[c] = (p[c] + (((d * w) >> 16) << 2)).max(0);
            }
            out
        }
        _ => {
            let target = if k < 0 { dense_q14_fx(p, fx == 0) } else { light_q14(p) };
            toward_q14(p, target, w)
        }
    }
}

/// «Густая» цель (её же использует кайма): цвет сводится к серому на 1/8 разброса каналов
/// (`gray`; у «яркого» цвета эффектов этого шага нет), затем удваивается с поправкой у ярких
/// каналов; непрозрачность растёт примерно в полтора раза, избыток сверх единицы вычитается из всех
/// каналов. Без ограничения 0..единица.
pub(crate) fn dense_q14_fx(p: [i32; 4], gray: bool) -> [i32; 4] {
    let one = 0x4000;
    let [c0, c1, c2, a] = p;
    let mn = c0.min(c1).min(c2);
    let mx = c0.max(c1).max(c2);
    let d = if gray { (mx - mn) >> 3 } else { 0 };
    let cp = [c0, c1, c2].map(|c| (c - d).max(0));
    let col = cp.map(|c| 2 * c - (a >> 1).min((2 * (mx - c)).min(0x7fff)));
    let alpha = a + ((a.min(mx) + a) >> 1);
    let e = (alpha - one).max(0);
    [col[0] - e, col[1] - e, col[2] - e, alpha - e]
}

/// Цель «умножения»: цвет на белом, умноженный сам на себя, обратно в предумноженный вид:
/// `(c + 1 − a)² − (1 − a)²`; непрозрачность — `1 − (1 − a)²`.
pub(crate) fn mult_q14(p: [i32; 4]) -> [i32; 4] {
    let t = 0x4000 - p[3];
    let sq = |v: i32| ((2 * v) * (2 * v)) >> 16;
    p.map(|c| (sq(c + t) - sq(t)).max(0))
}

/// Цель «как в версии 1»: цвет `max(3c − 2a, 0)` минус четверть суммы недостач `max(2a − 3c, 0)`
/// по трём каналам; непрозрачность — `2a`.
pub(crate) fn ver1_q14(p: [i32; 4]) -> [i32; 4] {
    let a = p[3];
    let short: i32 = (0..3).map(|c| (2 * a - 3 * p[c]).max(0)).sum();
    let col = |c: i32| ((3 * c - 2 * a).max(0) - (short >> 2)).max(0);
    [col(p[0]), col(p[1]), col(p[2]), 2 * a]
}

/// «Светлая» цель: каждый канал сдвигается к непрозрачности (к белому), непрозрачность прежняя.
fn light_q14(p: [i32; 4]) -> [i32; 4] {
    let [c0, c1, c2, a] = p;
    let l = |c: i32| ((((3 * c + a) & 0xffff) >> 2) + c).min(a);
    [l(c0), l(c1), l(c2), a]
}

/// Пиксель на долю `w` (единица — 16384) к цели `target`, с ограничением цели 0..единица.
pub(crate) fn toward_q14(p: [i32; 4], target: [i32; 4], w: i32) -> [i32; 4] {
    let mut out = p;
    for i in 0..4 {
        let diff = target[i].clamp(0, 0x4000) - p[i];
        out[i] = p[i] + ((diff * w) >> 14);
    }
    out
}

/// Бумага на плитку предумноженных пикселей в долях единицы. `vals` — значения текстуры.
pub fn apply(buf: &mut [[f32; 4]], vals: &[u8], strength: u16, fx: u8) {
    for (px, &g) in buf.iter_mut().zip(vals) {
        if px[3] <= 0.0 {
            continue;
        }
        let q = px.map(|v| (v * 16384.0).round() as i32);
        let r = apply_q14_fx(q, g, strength, fx);
        *px = r.map(|v| v as f32 / 16384.0);
    }
}

type Hairs = Arc<Vec<(f32, f32)>>;

#[derive(Default)]
struct Resources {
    revision: u64,
    textures: HashMap<String, ResolvedTexture>,
    sets: HashMap<String, Vec<Arc<crate::stroke::Stamp>>>,
    hairs: HashMap<String, Hairs>,
}

static CACHE: LazyLock<Mutex<Resources>> = LazyLock::new(Default::default);

// Не держим блокировку при чтении с диска. Запоздалые результаты не попадают в новый кеш.
fn reset_resources() {
    let mut cache = CACHE.lock().unwrap();
    *cache = Resources { revision: cache.revision.wrapping_add(1), ..Default::default() };
}

/// Сброс после изменения файлов в менеджере ресурсов.
pub fn invalidate_resource(kind: &str, name: &str) {
    let mut cache = CACHE.lock().unwrap();
    cache.revision = cache.revision.wrapping_add(1);
    match kind {
        "tips" => {
            cache.sets.remove(name);
        }
        "bristle" => { cache.hairs.remove(name); }
        _ => { cache.textures.remove(&format!("{kind}/{name}")); }
    }
}

static FOLDER: Mutex<Option<PathBuf>> = Mutex::new(None);
static USER: Mutex<Option<PathBuf>> = Mutex::new(None);

/// Своя папка программы (рядом с настройками): там лежат текстуры, взятые из кистей CSP.
pub fn set_user_dir(dir: Option<PathBuf>) {
    *USER.lock().unwrap() = dir;
    reset_resources();
}

/// Папка вида `kind` в своей папке программы, если она задана.
pub fn user_dir(kind: &str) -> Option<PathBuf> {
    USER.lock().unwrap().as_ref().map(|d| d.join(kind))
}

/// Папка с текстурами, выбранная в программе (ищется первой).
pub fn set_folder(dir: Option<PathBuf>) {
    *FOLDER.lock().unwrap() = dir;
    reset_resources();
}

/// Папки, где искать текстуры вида `kind` (`papertex`, `brushtex`, `blotmap`). Выбранная в
/// программе папка может быть самой `papertex` или папкой SAI — соседние папки ищутся рядом.
fn dirs(kind: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(d) = FOLDER.lock().unwrap().clone() {
        if kind == "papertex" {
            out.push(d.clone());
        }
        out.push(d.join(kind));
        if let Some(parent) = d.parent() {
            out.push(parent.join(kind));
        }
        // SAI 2 2020+: формы и щетина — в `settings/brushfom/…`
        if matches!(kind, "blotmap" | "bristle") {
            out.push(d.join("brushfom").join(kind));
            if let Some(parent) = d.parent() {
                out.push(parent.join("brushfom").join(kind));
            }
        }
    }
    // прежнее имя переменной (до 0.8.42) тоже понимается
    if let Some(d) = std::env::var_os("GRAZYSAI_PAPERTEX").or_else(|| std::env::var_os(concat!("SO", "SAI_PAPERTEX"))) {
        let d = PathBuf::from(d);
        if kind == "papertex" {
            out.push(d.clone());
        }
        if let Some(parent) = d.parent() {
            out.push(parent.join(kind));
        }
    }
    if let Some(exe) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) {
        out.push(exe.join(kind));
    }
    out.extend(user_dir(kind));
    out
}

/// Ищем только варианты расширения, сохраняя регистр имени и приоритет каталога.
pub fn bmp_path(dir: &Path, name: &str) -> Option<PathBuf> {
    image_path(dir, name, ["bmp", "BMP", "Bmp", "bMp", "bmP", "BMp", "BmP", "bMP"])
}

pub fn png_path(dir: &Path, name: &str) -> Option<PathBuf> {
    image_path(dir, name, ["png", "PNG", "Png", "pNg", "pnG", "PNg", "PnG", "pNG"])
}

fn image_path(dir: &Path, name: &str, extensions: [&str; 8]) -> Option<PathBuf> {
    let mut path = dir.join(format!("{name}.{}", extensions[0]));
    if path.is_file() { return Some(path); }
    if !dir.is_dir() { return None; }
    for ext in &extensions[1..] {
        path.set_extension(ext);
        if path.is_file() { return Some(path); }
    }
    None
}

/// Файлы, созданные при разборе одного набора. Совпавшие ресурсы сюда не попадают.
#[derive(Default)]
pub struct BrushImport {
    created: Vec<PathBuf>,
}

impl BrushImport {
    pub fn save_texture(&mut self, base: &str, bmp: &[u8]) -> std::io::Result<String> {
        write_brush_texture(base, bmp, &mut self.created)
    }

    pub fn save_tips(&mut self, name: &str, cells: &[crate::stroke::Stamp]) -> Result<String, Box<dyn std::error::Error>> {
        let dir = user_dir("tips").ok_or("нет папки настроек")?;
        save_tips_in(&dir, name, cells, &mut self.created)
    }

    pub fn commit(mut self) {
        self.created.clear();
    }
}

impl Drop for BrushImport {
    fn drop(&mut self) {
        if self.created.is_empty() { return; }
        for path in self.created.drain(..).rev() {
            let _ = std::fs::remove_file(path);
        }
        reset_resources();
    }
}

/// Сохраняет проверенный BMP под очищенным именем, не затеняя другие текстуры.
pub fn save_brush_texture(base: &str, bmp: &[u8]) -> std::io::Result<String> {
    write_brush_texture(base, bmp, &mut Vec::new())
}

fn write_brush_texture(base: &str, bmp: &[u8], created: &mut Vec<PathBuf>) -> std::io::Result<String> {
    use std::io::{ErrorKind, Write};
    if base.is_empty() || base.contains(['/', '\\', ':']) {
        return Err(ErrorKind::InvalidInput.into());
    }
    // Оставляем место для « (10000).bmp» даже при четырёхбайтных символах.
    let mut base = base.replace("..", "__");
    while base.len() > 243 {
        base.pop();
    }
    let dir = user_dir("brushtex").ok_or(ErrorKind::NotFound)?;
    std::fs::create_dir_all(&dir)?;
    let earlier: Vec<_> = dirs("brushtex").into_iter().take_while(|d| d != &dir).collect();
    for index in 1..=10000 {
        let name = if index == 1 { base.to_owned() } else { format!("{base} ({index})") };
        let file = format!("{name}.bmp");
        if earlier.iter().any(|d| bmp_path(d, &name).is_some()) {
            continue;
        }
        let path = dir.join(file);
        if let Some(existing) = bmp_path(&dir, &name) {
            if existing.symlink_metadata().is_ok_and(|m| m.is_file() && m.len() == bmp.len() as u64)
                && std::fs::read(existing).is_ok_and(|data| data == bmp)
            {
                return Ok(name);
            }
            continue;
        }
        match std::fs::File::create_new(&path) {
            Ok(mut out) => {
                if let Err(err) = out.write_all(bmp).and_then(|_| out.flush()) {
                    drop(out);
                    let _ = std::fs::remove_file(path);
                    return Err(err);
                }
                created.push(path);
                return Ok(name);
            }
            Err(err) if err.kind() == ErrorKind::AlreadyExists => continue,
            Err(err) => return Err(err),
        }
    }
    Err(ErrorKind::AlreadyExists.into())
}

/// Имена доступных текстур бумаги по алфавиту.
pub fn names() -> Vec<String> {
    names_of("papertex")
}

/// Используем те же папки, что и при чтении, без повторов одного имени.
pub fn names_of(kind: &str) -> Vec<String> {
    let mut names = std::collections::BTreeSet::new();
    for dir in dirs(kind) {
        let Ok(entries) = std::fs::read_dir(dir) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|x| x.eq_ignore_ascii_case("bmp")) && path.is_file() {
                if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                    names.insert(stem.to_owned());
                }
            }
        }
    }
    let mut out: Vec<_> = names.into_iter().collect();
    out.sort_by_cached_key(|n| n.to_lowercase());
    out
}

/// Текстура бумаги по имени (имя файла без `.bmp`).
pub fn texture(name: &str) -> Option<Arc<PaperTexture>> {
    texture_of("papertex", name)
}

#[derive(Clone)]
struct ResolvedTexture {
    texture: Arc<PaperTexture>,
    user_file: bool,
}

/// Включаем в архив только пользовательскую текстуру, реально выбранную для мазка.
pub fn brush_texture_for_export(name: &str) -> Option<Vec<u8>> {
    let resolved = resolve_texture("brushtex", name)?;
    resolved.user_file.then(|| resolved.texture.to_bmp())
}

/// Текстура вида `kind` по имени; прочитанные держатся в памяти, ненайденные ищутся снова в
/// следующий раз (папку могли указать позже).
pub fn texture_of(kind: &str, name: &str) -> Option<Arc<PaperTexture>> {
    resolve_texture(kind, name).map(|resolved| resolved.texture)
}

fn resolve_texture(kind: &str, name: &str) -> Option<ResolvedTexture> {
    let key = format!("{kind}/{name}");
    let revision = {
        let cache = CACHE.lock().unwrap();
        if let Some(t) = cache.textures.get(&key) {
            return Some(t.clone());
        }
        cache.revision
    };
    let own = user_dir(kind);
    let found = dirs(kind).into_iter().find_map(|d| {
        let bytes = std::fs::read(bmp_path(&d, name)?).ok()?;
        let texture = Arc::new(PaperTexture::from_bmp(&bytes)?);
        Some(ResolvedTexture { texture, user_file: own.as_ref() == Some(&d) })
    });
    if let Some(t) = &found {
        let mut cache = CACHE.lock().unwrap();
        if cache.revision == revision {
            cache.textures.insert(key, t.clone());
        }
    }
    found
}

/// Отпечаток-картинка по имени: `tips/<имя>.png` в своей папке программы (или рядом с SAI).
pub fn stamp_of(name: &str) -> Option<Arc<crate::stroke::Stamp>> {
    let (set, frame) = name.rsplit_once('.')
        .and_then(|(b, k)| Some((b, k.parse::<usize>().ok()?.checked_sub(1)?)))
        .unwrap_or((name, 0));
    if let Some(frames) = CACHE.lock().unwrap().sets.get(set) {
        return frames.get(frame).cloned();
    }
    let (dir, first) = first_stamp(set)?;
    if frame == 0 { return Some(first); }
    read_stamp(&dir, set, frame)
}

fn first_stamp(set: &str) -> Option<(PathBuf, Arc<crate::stroke::Stamp>)> {
    dirs("tips").into_iter().find_map(|dir| {
        let first = read_stamp(&dir, set, 0)?;
        Some((dir, first))
    })
}

fn read_stamp(dir: &Path, set: &str, frame: usize) -> Option<Arc<crate::stroke::Stamp>> {
    let name = if frame == 0 { set.to_owned() } else { format!("{set}.{}", frame + 1) };
    let data = std::fs::read(png_path(dir, &name)?).ok()?;
    let (w, h, rgba) = crate::io::decode_png(&data).ok()?;
    // Старые и полностью цветные серии используют пустую метку.
    let color = std::fs::read(dir.join(format!("{set}.argb"))).is_ok_and(|data| {
        data.strip_prefix(b"frames:").is_none_or(|flags| flags.get(frame) == Some(&b'1'))
    });
    Some(Arc::new(if color {
        crate::stroke::Stamp::from_rgba_color(w as usize, h as usize, &rgba)
    } else {
        crate::stroke::Stamp::from_rgba(w as usize, h as usize, &rgba)
    }))
}

/// Все картинки отпечатка: `<имя>.png`, затем `<имя>.2.png`, `<имя>.3.png`… (набор, меняется по
/// ходу мазка).
pub fn stamps_of(name: &str) -> Vec<Arc<crate::stroke::Stamp>> {
    let revision = {
        let cache = CACHE.lock().unwrap();
        if let Some(v) = cache.sets.get(name) {
            return v.clone();
        }
        cache.revision
    };
    let Some((dir, first)) = first_stamp(name) else { return Vec::new() };
    let mut out = vec![first];
    while let Some(next) = read_stamp(&dir, name, out.len()) {
        out.push(next);
    }
    let mut cache = CACHE.lock().unwrap();
    if cache.revision == revision {
        cache.sets.insert(name.to_string(), out.clone());
    }
    out
}

/// Имена отпечатков-картинок (`tips/*.png`), по алфавиту.
pub fn tip_names() -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for d in dirs("tips") {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("png")) && p.is_file() {
                if let Some(n) = p.file_stem().and_then(|n| n.to_str()) {
                    // «имя.2», «имя.3» — следующие картинки набора, не отдельные отпечатки
                    let cell = n.rsplit_once('.').is_some_and(|(_, k)| !k.is_empty() && k.bytes().all(|b| b.is_ascii_digit()));
                    if !cell && !out.iter().any(|o| o == n) {
                        out.push(n.to_string());
                    }
                }
            }
        }
    }
    out.sort_by_key(|n| n.to_lowercase());
    out
}

/// Сохранить набор картинок отпечатка (первая — `<имя>.png`, следующие — `<имя>.2.png`…).
pub fn save_tips(name: &str, cells: &[crate::stroke::Stamp]) -> Result<String, Box<dyn std::error::Error>> {
    let dir = user_dir("tips").ok_or("нет папки настроек")?;
    save_tips_in(&dir, name, cells, &mut Vec::new())
}

/// Одиночный отпечаток не должен подхватывать продолжение другого набора.
pub fn save_tip(name: &str, s: &crate::stroke::Stamp) -> Result<String, Box<dyn std::error::Error>> {
    save_tips(name, std::slice::from_ref(s))
}

fn save_tips_in(dir: &Path, name: &str, cells: &[crate::stroke::Stamp], saved: &mut Vec<PathBuf>) -> Result<String, Box<dyn std::error::Error>> {
    use std::io::Write;
    if cells.is_empty() { return Err("нет картинок".into()); }
    std::fs::create_dir_all(dir)?;
    let clean: String = name.chars().map(|c| if c.is_alphanumeric() || " -_().".contains(c) { c } else { '_' }).collect();
    let mut base = if clean.trim().is_empty() { "tip".to_string() } else { clean.trim().to_string() };
    // A numeric suffix after a dot is reserved for frames of another tip.
    if base.rsplit_once('.').is_some_and(|(_, n)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())) {
        base.push('_');
    }
    let marker = cells.iter().any(|s| s.color.is_some()).then(|| {
        if cells.iter().all(|s| s.color.is_some()) {
            return Vec::new();
        }
        let mut flags = b"frames:".to_vec();
        flags.extend(cells.iter().map(|s| if s.color.is_some() { b'1' } else { b'0' }));
        flags
    });
    let earlier: Vec<_> = dirs("tips").into_iter().take_while(|d| d != dir).collect();
    for i in 1..=u32::MAX {
        let n = if i == 1 { base.clone() } else { format!("{base} {i}") };
        if earlier.iter().any(|d| png_path(d, &n).is_some()) { continue; }
        let path = |k: usize| {
            let stem = if k == 0 { n.clone() } else { format!("{n}.{}", k + 1) };
            png_path(dir, &stem).unwrap_or_else(|| dir.join(format!("{stem}.png")))
        };
        let meta = dir.join(format!("{n}.argb"));
        if path(cells.len()).try_exists()? { continue; }
        if meta.try_exists()? {
            if !path(0).try_exists()? || marker.is_none() || std::fs::read(&meta).ok() != marker { continue; }
        } else if marker.is_some() && path(0).try_exists()? {
            continue;
        }
        if path(0).try_exists()? {
            let same = cells.iter().enumerate().all(|(k, s)| {
                std::fs::read(path(k)).ok().and_then(|d| crate::io::decode_png(&d).ok())
                    .is_some_and(|(w, h, px)| (w as usize, h as usize) == (s.width, s.height) && px == s.to_rgba())
            });
            if same { return Ok(n); }
            continue;
        }
        // Never replace an orphaned frame. Publish the first image last.
        if (1..cells.len()).any(|k| path(k).exists()) { continue; }
        let mut created = Vec::new();
        let save = || -> Result<(), Box<dyn std::error::Error>> {
            if let Some(flags) = &marker {
                let mut output = std::fs::File::create_new(&meta)?;
                created.push(meta);
                output.write_all(flags)?;
            }
            for (k, s) in cells.iter().enumerate().rev() {
                let png = crate::io::encode_png(s.width as u32, s.height as u32, &s.to_rgba())?;
                let file = path(k);
                let mut output = std::fs::File::create_new(&file)?;
                created.push(file);
                output.write_all(&png)?;
            }
            Ok(())
        };
        if let Err(error) = save() {
            for file in created { let _ = std::fs::remove_file(file); }
            return Err(error);
        }
        saved.extend(created);
        return Ok(n);
    }
    Err("нет свободного имени".into())
}

/// Волоски щетины из папки `bristle` (BMP 63×63, 24 или 32 бита, как проверяет SAI 2017):
/// каждый чёрный пиксель — волосок, не больше 63. Координаты — (x − 31, y − 31) / 31, y вниз.
pub fn bristle_of(name: &str) -> Option<Arc<Vec<(f32, f32)>>> {
    let revision = {
        let cache = CACHE.lock().unwrap();
        if let Some(h) = cache.hairs.get(name) {
            return Some(h.clone());
        }
        cache.revision
    };
    let found = dirs("bristle").into_iter().find_map(|d| hairs_from_bmp(&std::fs::read(bmp_path(&d, name)?).ok()?)).map(Arc::new);
    if let Some(h) = &found {
        let mut cache = CACHE.lock().unwrap();
        if cache.revision == revision {
            cache.hairs.insert(name.to_string(), h.clone());
        }
    }
    found
}

/// Чёрные пиксели BMP 24/32 бита (63×63) как волоски.
pub fn hairs_from_bmp(d: &[u8]) -> Option<Vec<(f32, f32)>> {
    let u16_at = |o: usize| d.get(o..o + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let i32_at = |o: usize| d.get(o..o + 4).map(|b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    if d.get(..2) != Some(b"BM") {
        return None;
    }
    let off = i32_at(10)? as usize;
    let (w, h) = (i32_at(18)?, i32_at(22)?);
    let bpp = u16_at(28)? as usize;
    if w != 63 || h.abs() != 63 || !matches!(bpp, 24 | 32) {
        return None;
    }
    let px = bpp / 8;
    let row = (63 * px).div_ceil(4) * 4;
    let mut out = Vec::new();
    for y in 0..63usize {
        // строки BMP снизу вверх (высота > 0) или сверху вниз
        let src = if h > 0 { 62 - y } else { y };
        for x in 0..63usize {
            let o = off + src * row + x * px;
            let c = d.get(o..o + 3)?;
            if c.iter().all(|&v| v < 128) && out.len() < 63 {
                out.push(((x as f32 - 31.0) / 31.0, (y as f32 - 31.0) / 31.0));
            }
        }
    }
    (!out.is_empty()).then_some(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn tip_sequences_compare_every_frame_and_keep_older_files() {
        let root = std::env::temp_dir().join(format!("gs-tip-sequences-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let dir = root.join("tips");
        let save = |name: &str, alpha: &[u8]| {
            let cells: Vec<_> = alpha.iter().map(|&a| crate::stroke::Stamp {
                width: 1, height: 1, alpha: vec![a], color: None,
            }).collect();
            save_tips_in(&dir, name, &cells, &mut Vec::new()).unwrap()
        };
        let first = save("Ink", &[50, 100, 150]);
        let second = save("Ink", &[50, 200]);
        let single = save("Ink", &[50]);
        assert_eq!(save("Ink", &[50, 100, 150]), first);
        assert_eq!(save("Ink", &[50, 200]), second);
        assert_eq!(save("Ink", &[50]), single);
        assert_ne!(save("Ink.2", &[100]), "Ink.2");
        std::fs::write(dir.join("Orphan.2.png"), b"keep").unwrap();
        assert_ne!(save("Orphan", &[50, 200]), "Orphan");
        assert_eq!(std::fs::read(dir.join("Orphan.2.png")).unwrap(), b"keep");
        std::fs::write(dir.join("Color.argb"), b"").unwrap();
        assert_ne!(save("Color", &[50]), "Color");
        assert_ne!(first, second);
        assert_ne!(first, single);
        assert_ne!(single, second);
        let read = |file: &str| crate::io::decode_png(&std::fs::read(dir.join(file)).unwrap()).unwrap().2[3];
        assert_eq!(read(&format!("{first}.2.png")), 100);
        assert_eq!(read(&format!("{first}.3.png")), 150);
        assert_eq!(read(&format!("{second}.2.png")), 200);
        assert!(!dir.join(format!("{single}.2.png")).exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn failed_tip_sequence_removes_only_its_own_frames() {
        let dir = std::env::temp_dir().join(format!("gs-tip-rollback-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        std::fs::write(dir.join("Ink.png"), b"old").unwrap();
        let cells = [
            crate::stroke::Stamp { width: 0, height: 1, alpha: vec![], color: None },
            crate::stroke::Stamp { width: 1, height: 1, alpha: vec![128], color: Some(vec![[1, 2, 3]]) },
        ];
        assert!(save_tips_in(&dir, "Ink", &cells, &mut Vec::new()).is_err());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        assert_eq!(std::fs::read(dir.join("Ink.png")).unwrap(), b"old");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn gray_bmp_round_trip() {
        let t = super::PaperTexture { width: 3, height: 2, gray: vec![0, 10, 20, 200, 254, 255] };
        let back = super::PaperTexture::from_bmp(&t.to_bmp()).unwrap();
        assert_eq!((back.width, back.height, back.gray), (3, 2, t.gray));
    }

    use super::*;

    fn bmp8(w: usize, h: usize, px: &[u8]) -> Vec<u8> {
        let row = w.div_ceil(4) * 4;
        let off = 14 + 40 + 1024;
        let mut b = vec![0u8; off + row * h];
        b[0..2].copy_from_slice(b"BM");
        b[10..14].copy_from_slice(&(off as u32).to_le_bytes());
        b[14..18].copy_from_slice(&40u32.to_le_bytes());
        b[18..22].copy_from_slice(&(w as i32).to_le_bytes());
        b[22..26].copy_from_slice(&(h as i32).to_le_bytes());
        b[28..30].copy_from_slice(&8u16.to_le_bytes());
        // палитра не серая — значение всё равно номер цвета
        for i in 0..256 {
            b[54 + i * 4] = 255 - i as u8;
        }
        for y in 0..h {
            for x in 0..w {
                b[off + (h - 1 - y) * row + x] = px[y * w + x];
            }
        }
        b
    }

    #[test]
    fn bmp_takes_color_index_and_flips_rows() {
        let t = PaperTexture::from_bmp(&bmp8(3, 2, &[1, 2, 3, 4, 5, 6])).unwrap();
        assert_eq!((t.width, t.height, t.gray), (3, 2, vec![1, 2, 3, 4, 5, 6]));
    }

    #[test]
    fn full_scale_repeats_texture_exactly() {
        let t = PaperTexture { width: 4, height: 2, gray: (0..8).collect() };
        let v = sample(&t, 100, -2, 0, 8, 3);
        assert_eq!(&v[0..8], &[2, 3, 0, 1, 2, 3, 0, 1]);
        assert_eq!(&v[8..16], &[6, 7, 4, 5, 6, 7, 4, 5]);
        assert_eq!(&v[16..24], &v[0..8]);
        // вдвое крупнее: соседние точки — между значениями текстуры
        let t = PaperTexture { width: 2, height: 1, gray: vec![0, 200] };
        let v = sample(&t, 200, 0, 0, 4, 1);
        assert!(v.iter().any(|&g| g > 0 && g < 200), "{v:?}");
    }

    #[test]
    fn dark_paper_thickens_light_paper_lightens() {
        let one = 0x4000;
        let px = [one / 4, one / 2, one / 4, one / 2];
        // середина текстуры почти ничего не меняет, нулевая сила — ничего
        let mid = apply_q14(px, 128, 100);
        assert!((0..4).all(|i| (mid[i] - px[i]).abs() <= 16), "{mid:?}");
        assert_eq!(apply_q14(px, 0, 0), px);
        let dark = apply_q14(px, 0, 100);
        assert!(dark[3] > px[3], "{dark:?}");
        let light = apply_q14(px, 255, 100);
        assert_eq!(light[3], px[3]);
        assert!(light[0] > px[0] && light[0] <= light[3], "{light:?}");
        // прозрачное не трогается
        assert_eq!(apply_q14([0; 4], 0, 100), [0; 4]);
    }
}

#[test]
fn texture_listing_matches_search_order_and_extension_case() {
    let root = std::env::temp_dir().join(format!("gs-bmp-case-{}", std::process::id()));
    let folder = root.join("SAI");
    let nested = folder.join("papertex");
    let user = root.join("user");
    std::fs::create_dir_all(&nested).unwrap();
    std::fs::create_dir_all(user.join("papertex")).unwrap();
    let write = |dir: &Path, name: &str, value| {
        let tex = PaperTexture { width: 1, height: 1, gray: vec![value] };
        std::fs::write(dir.join(name), tex.to_bmp()).unwrap();
    };
    write(&folder, "TestLinen.BMP", 42);
    write(&nested, "TestLinen.bmp", 66);
    write(&nested, "TestSilk.BmP", 77);
    write(&user.join("papertex"), "TestCanvas.bmp", 99);
    std::fs::create_dir(folder.join("TestDirectory.bmp")).unwrap();
    set_folder(Some(folder));
    set_user_dir(Some(user));
    let list = names();
    let values = ["TestLinen", "TestSilk", "TestCanvas"].map(|n| texture(n).map(|t| t.gray[0]));
    set_folder(None);
    set_user_dir(None);
    std::fs::remove_dir_all(root).unwrap();
    assert_eq!(values, [Some(42), Some(77), Some(99)]);
    assert_eq!(list.iter().filter(|n| *n == "TestLinen").count(), 1);
    assert!(list.iter().any(|n| n == "TestSilk"));
    assert!(!list.iter().any(|n| n == "TestDirectory"));
}
