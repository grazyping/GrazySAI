//! «Ликсеф» (#372): вытеснение пикселей слоя кистью по образцу Krita/CSP Liquify.
//! Обратное отображение с плавным спадом: каждый целевой пиксель берёт цвет из источника,
//! сдвинутого на смещение с весом спада — внутри одного дубля нет ни дыр, ни наложений.
//! Несколько дублей применяются последовательно (как в Krita: каждый деформирует
//! результат предыдущего). Снимки плиток для отмены собирает вызывающая сторона
//! (`originals` — первый снимок плитки за весь штрих).

use std::collections::HashMap;
use std::collections::hash_map::Entry;

use crate::pixel::Px;
use crate::tile::{key_of, ColorMap, Key, Tile};

/// Плавный спад: 1 в центре, 0 на радиусе (квартика — как в Krita).
#[inline]
fn falloff(t: f32) -> f32 {
    let u = 1.0 - t * t;
    u * u
}

/// Билинейная проба; вне плиток — прозрачно.
#[inline]
fn sample(pixels: &ColorMap, fx: f32, fy: f32) -> Px {
    let x0 = fx.floor() as i32;
    let y0 = fy.floor() as i32;
    let ax = fx - x0 as f32;
    let ay = fy - y0 as f32;
    let p00 = pixels.get(x0, y0);
    let p10 = pixels.get(x0 + 1, y0);
    let p01 = pixels.get(x0, y0 + 1);
    let p11 = pixels.get(x0 + 1, y0 + 1);
    let wa = (1.0 - ax) * (1.0 - ay);
    let wb = ax * (1.0 - ay);
    let wc = (1.0 - ax) * ay;
    let wd = ax * ay;
    let mut out = [0u16; 4];
    for c in 0..4 {
        let v = p00[c] as f32 * wa + p10[c] as f32 * wb + p01[c] as f32 * wc + p11[c] as f32 * wd;
        out[c] = v.round().clamp(0.0, u16::MAX as f32) as u16;
    }
    out
}

/// Смещает пиксели в радиусе `radius` вокруг `center` на `delta * strength` с плавным
/// спадом. Плитки, задетые впервые, снимаются в `originals` (первый снимок за штрих —
/// для одной записи отмены). Возвращает список тронутых плиток (отсортированный).
pub fn liquify_dab(
    pixels: &mut ColorMap,
    center: [f32; 2],
    delta: [f32; 2],
    radius: f32,
    strength: f32,
    originals: &mut HashMap<Key, Option<Tile<Px>>>,
) -> Vec<Key> {
    let dx = delta[0] * strength;
    let dy = delta[1] * strength;
    if radius < 1.0 || dx * dx + dy * dy < 1e-4 {
        return Vec::new();
    }
    let r = radius.ceil() as i32;
    let cx = center[0].floor() as i32;
    let cy = center[1].floor() as i32;
    let r2 = radius * radius;
    // Фаза 1 (только чтение): целевые пиксели и их цвета из источника — внутри дубля
    // нет размаза от уже записанных пикселей.
    let mut ops: Vec<(i32, i32, Px)> = Vec::new();
    for y in (cy - r)..=(cy + r) {
        for x in (cx - r)..=(cx + r) {
            let fx = x as f32 + 0.5 - center[0];
            let fy = y as f32 + 0.5 - center[1];
            let d2 = fx * fx + fy * fy;
            if d2 >= r2 {
                continue;
            }
            let w = falloff((d2 / r2).sqrt());
            if w < 0.004 {
                continue;
            }
            ops.push((x, y, sample(pixels, x as f32 + 0.5 - dx * w, y as f32 + 0.5 - dy * w)));
        }
    }
    // Фаза 2: запись со снимками исходных плиток.
    let mut touched: Vec<Key> = Vec::new();
    for (x, y, px) in ops {
        let key = key_of(x, y);
        if let Entry::Vacant(e) = originals.entry(key) {
            e.insert(pixels.tiles.get(&key).cloned());
            touched.push(key);
        }
        pixels.set(x, y, px);
    }
    touched.sort_unstable();
    touched.dedup();
    touched
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pixel::from_rgba8;
    use crate::tile::TILE;

    fn opaque() -> Px {
        from_rgba8([255, 0, 0, 255])
    }

    #[test]
    fn dab_moves_pixels_and_creates_tiles() {
        let mut pixels = ColorMap::new();
        pixels.tiles.insert((0, 0), Tile::filled(opaque()));
        let mut originals = HashMap::new();
        // Центр (56,32) у правого края плитки: смещённые пиксели должны создать плитку (1,0).
        let keys = liquify_dab(&mut pixels, [56.0, 32.0], [10.0, 0.0], 24.0, 1.0, &mut originals);
        assert!(pixels.tiles.contains_key(&(1, 0)), "новая плитка создана");
        // Дальний пиксель не тронут.
        assert_eq!(pixels.get(0, 0), opaque());
        // Снимок исходной плитки собран.
        assert_eq!(originals.get(&(0, 0)).and_then(|t| t.as_ref()).map(|t| t.0.len()), Some((TILE * TILE) as usize));
        assert!(keys.contains(&(0, 0)) && keys.contains(&(1, 0)));
    }

    #[test]
    fn dab_leaves_no_holes_in_opaque_area() {
        let mut pixels = ColorMap::new();
        for ty in 0..4 {
            for tx in 0..4 {
                pixels.tiles.insert((tx, ty), Tile::filled(opaque()));
            }
        }
        let mut originals = HashMap::new();
        liquify_dab(&mut pixels, [128.0, 128.0], [30.0, 10.0], 60.0, 1.0, &mut originals);
        // Источник (со сдвигом до 30/10 px) целиком внутри непрозрачного квадрата —
        // каждый пиксель круга остаётся непрозрачным: дыр нет.
        for y in 68..188 {
            for x in 68..188 {
                let d2 = (x as f32 + 0.5 - 128.0).powi(2) + (y as f32 + 0.5 - 128.0).powi(2);
                if d2 < 3600.0 {
                    assert_eq!(pixels.get(x, y), opaque(), "дыра в ({x},{y})");
                }
            }
        }
    }

    #[test]
    fn empty_delta_or_tiny_radius_is_noop() {
        let mut pixels = ColorMap::new();
        pixels.tiles.insert((0, 0), Tile::filled(opaque()));
        let mut originals = HashMap::new();
        assert!(liquify_dab(&mut pixels, [32.0, 32.0], [0.0, 0.0], 24.0, 1.0, &mut originals).is_empty());
        assert!(liquify_dab(&mut pixels, [32.0, 32.0], [10.0, 0.0], 0.5, 1.0, &mut originals).is_empty());
        assert!(liquify_dab(&mut pixels, [32.0, 32.0], [10.0, 0.0], 24.0, 0.0, &mut originals).is_empty());
        assert!(originals.is_empty());
        assert_eq!(pixels.tiles.len(), 1);
        assert_eq!(pixels.get(32, 32), opaque());
    }
}