//! «Ликсеф» (#372): вытеснение пикселей слоя кистью по образцу Krita/CSP Liquify.
//! Обратное отображение с плавным спадом: каждый целевой пиксель берёт цвет из источника,
//! сдвинутого на смещение с весом спада — внутри одного дубля нет ни дыр, ни наложений.
//! Несколько дублей применяются последовательно (как в Krita: каждый деформирует
//! результат предыдущего). Снимки плиток для отмены собирает вызывающая сторона
//! (`originals` — первый снимок плитки за весь штрих).

use std::collections::HashMap;
use crate::pixel::{ONE, Px};
use crate::selection::Selection;

use crate::tile::{index_of, key_of, ColorMap, Key, Tile, TILE};

/// Плавный спад: 1 в центре, 0 на радиусе (квартика — как в Krita).
#[inline]
fn falloff(t: f32) -> f32 {
    let u = 1.0 - t * t;
    u * u
}

// Borrow only the tile pointers in the sampling footprint. No full canvas copy.
struct Source<'a> {
    map: &'a ColorMap,
    first: Key,
    width: usize,
    height: usize,
    rows: Vec<Option<&'a Tile<Px>>>,
}

impl Source<'_> {
    #[inline]
    fn tile(&self, x: i32, y: i32) -> Option<&Tile<Px>> {
        let (tx, ty) = key_of(x, y);
        let col = (tx - self.first.0) as usize;
        let row = (ty - self.first.1) as usize;
        if col >= self.width || row >= self.height {
            return self.map.tiles.get(&(tx, ty));
        }
        self.rows[row * self.width + col]
    }

    #[inline]
    fn get(&self, x: i32, y: i32) -> Px {
        self.tile(x, y).map_or([0; 4], |t| t.0[index_of(x, y)])
    }
}

/// Билинейная проба; вне плиток — прозрачно.
#[inline]
fn sample(pixels: &Source, fx: f32, fy: f32) -> Px {
    let x0 = fx.floor() as i32;
    let y0 = fy.floor() as i32;
    let ax = fx - x0 as f32;
    let ay = fy - y0 as f32;
    let samples = if x0.rem_euclid(TILE) < TILE - 1 && y0.rem_euclid(TILE) < TILE - 1 {
        let Some(tile) = pixels.tile(x0, y0) else { return [0; 4] };
        let i = index_of(x0, y0);
        let j = i + TILE as usize;
        [tile.0[i], tile.0[i + 1], tile.0[j], tile.0[j + 1]]
    } else {
        [pixels.get(x0, y0), pixels.get(x0 + 1, y0),
         pixels.get(x0, y0 + 1), pixels.get(x0 + 1, y0 + 1)]
    };
    let wa = (1.0 - ax) * (1.0 - ay);
    let wb = ax * (1.0 - ay);
    let wc = (1.0 - ax) * ay;
    let wd = ax * ay;
    blend_samples(samples, [wa, wb, wc, wd])
}

#[cfg(target_arch = "x86_64")]
#[inline]
fn blend_samples(samples: [Px; 4], weights: [f32; 4]) -> Px {
    use std::arch::x86_64::*;
    // SAFETY: SSE2 is baseline on x86_64. Each unaligned low-half load and
    // store transfers exactly one four-channel pixel (eight bytes).
    unsafe {
        let term = |i: usize| {
            let rgba = _mm_loadl_epi64(samples[i].as_ptr().cast());
            let channels = _mm_cvtepi32_ps(_mm_unpacklo_epi16(rgba, _mm_setzero_si128()));
            _mm_mul_ps(channels, _mm_set1_ps(weights[i]))
        };
        let v = _mm_add_ps(_mm_add_ps(_mm_add_ps(term(0), term(1)), term(2)), term(3));
        // All terms are nonnegative. Compare the fraction directly: adding
        // 0.5 before truncation can round a value just below a half upward.
        let whole = _mm_cvttps_epi32(v);
        let frac = _mm_sub_ps(v, _mm_cvtepi32_ps(whole));
        let up = _mm_castps_si128(_mm_cmpge_ps(frac, _mm_set1_ps(0.5)));
        let rounded = _mm_sub_epi32(whole, up);
        let signed = _mm_sub_epi32(rounded, _mm_set1_epi32(32768));
        let packed = _mm_xor_si128(_mm_packs_epi32(signed, signed), _mm_set1_epi16(i16::MIN));
        let mut out = [0u16; 4];
        _mm_storel_epi64(out.as_mut_ptr().cast(), packed);
        out
    }
}

#[cfg(not(target_arch = "x86_64"))]
#[inline]
fn blend_samples(samples: [Px; 4], weights: [f32; 4]) -> Px {
    scalar_samples(samples, weights)
}

#[cfg(any(test, not(target_arch = "x86_64")))]
#[inline]
fn scalar_samples([p00, p10, p01, p11]: [Px; 4], [wa, wb, wc, wd]: [f32; 4]) -> Px {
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
    liquify_selected(pixels, center, delta, radius, strength, originals, (&Selection::default(), false))
}

/// Apply a dab with the document selection and the layer's opacity lock.
pub fn liquify_selected(
    pixels: &mut ColorMap,
    center: [f32; 2],
    delta: [f32; 2],
    radius: f32,
    strength: f32,
    originals: &mut HashMap<Key, Option<Tile<Px>>>,
    (selection, preserve): (&Selection, bool),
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
    if pixels.tiles.is_empty() { return Vec::new(); }
    let min = key_of(cx - r, cy - r);
    let max = key_of(cx + r, cy + r);
    // Limit cache size even for an unusually large displacement. Samples outside
    // the cache fall back to the original sparse map.
    let pad = (dx.abs().max(dy.abs()).ceil() as i32).min(r) + 2;
    let first = key_of(cx - r - pad, cy - r - pad);
    let last = key_of(cx + r + pad, cy + r + pad);
    let width = (last.0 - first.0 + 1) as usize;
    let mut rows = Vec::with_capacity(width * (last.1 - first.1 + 1) as usize);
    for y in first.1..=last.1 {
        for x in first.0..=last.0 {
            rows.push(pixels.tiles.get(&(x, y)));
        }
    }
    if rows.iter().all(Option::is_none) && dx.abs().max(dy.abs()) <= radius { return Vec::new(); }
    let source = Source { map: pixels, first, width, height: rows.len() / width, rows };
    // A destination can only read samples between its own coordinates and the
    // full inverse displacement, plus one pixel for bilinear interpolation.
    let tile_span = |d: f32| ((d.abs().ceil() as i32).min(r) + TILE) / TILE;
    let (sx, sy) = (tile_span(dx), tile_span(dy));
    let mut jobs = Vec::new();
    // Filter out empty corners before splitting the work. Otherwise the
    // workers assigned the central columns get most of the circular dab.
    let distance = |k: i32, c: f32| {
        let first = (k * TILE) as f32 + 0.5;
        c - c.clamp(first, first + (TILE - 1) as f32)
    };
    for tx in min.0..=max.0 {
        for ty in min.1..=max.1 {
            let x = distance(tx, center[0]);
            let y = distance(ty, center[1]);
            if x * x + y * y >= r2 { continue; }
            let key = (tx, ty);
            let mask = selection.mask.tiles.get(&key);
            if mask.is_none() && !selection.mask.tiles.is_empty() { continue; }
            if !pixels.tiles.contains_key(&key) {
                if preserve { continue; }
                if dx.abs().max(dy.abs()) <= radius {
                    let xs = if dx >= 0. { tx - sx..=tx } else { tx..=tx + sx };
                    let mut ys = if dy >= 0. { ty - sy..=ty } else { ty..=ty + sy };
                    if !ys.any(|y| xs.clone().any(|x| pixels.tiles.contains_key(&(x, y)))) {
                        continue;
                    }
                }
            }
            jobs.push((key, mask, None));
        }
    }
    // Every worker sees the same immutable layer until the whole dab is ready.
    type Job<'a> = (Key, Option<&'a Tile<u16>>, Option<Tile<Px>>);
    let render = |jobs: &mut [Job<'_>]| {
        for &mut (key, mask, ref mut output) in jobs {
            let original = pixels.tiles.get(&key);
            let (left, top) = (key.0 * TILE, key.1 * TILE);
            for y in top.max(cy - r)..(top + TILE).min(cy + r + 1) {
                for x in left.max(cx - r)..(left + TILE).min(cx + r + 1) {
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
                    let index = index_of(x, y);
                    let amount = mask.map_or(ONE, |m| (m.0[index] as u32).min(ONE));
                    if amount == 0 { continue; }
                    let old = original.map_or([0; 4], |t| t.0[index]);
                    // sample() indexes pixel centres by integer coordinates.
                    let mut px = sample(&source, x as f32 - dx * w, y as f32 - dy * w);
                    if preserve {
                        let alpha = px[3] as u32;
                        if old[3] == 0 || alpha == 0 { continue; }
                        for c in &mut px[..3] {
                            *c = ((*c as u32 * old[3] as u32 + alpha / 2) / alpha) as u16;
                        }
                        px[3] = old[3];
                    }
                    if amount < ONE {
                        for c in 0..4 {
                            px[c] = ((old[c] as u32 * (ONE - amount) + px[c] as u32 * amount + ONE / 2) / ONE) as u16;
                        }
                    }
                    if px != old {
                        let tile = output.get_or_insert_with(|| original.cloned().unwrap_or_else(|| Tile::filled([0; 4])));
                        tile.0[index] = px;
                    }
                }
            }
        }
    };
    let workers = crate::threads().min(12).min(jobs.len().div_ceil(16));
    if workers < 2 {
        render(&mut jobs);
    } else {
        let chunk = jobs.len().div_ceil(workers);
        std::thread::scope(|scope| {
            let mut batches = jobs.chunks_mut(chunk);
            let local = batches.next().unwrap();
            for batch in batches { scope.spawn(move || render(batch)); }
            render(local);
        });
    }
    // Jobs are ordered by key. Move the replaced tile directly into undo history.
    let mut touched = Vec::new();
    for (key, _, output) in jobs {
        if let Some(tile) = output {
            let previous = pixels.tiles.insert(key, tile);
            originals.entry(key).or_insert(previous);
            touched.push(key);
        }
    }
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
    fn sample_rounding_matches_scalar_for_all_channels() {
        let half = 0.5_f32;
        let below = f32::from_bits(half.to_bits() - 1);
        let above = f32::from_bits(half.to_bits() + 1);
        let samples = [[1, 32767, 32768, 65535], [0, 0, 0, 0],
                       [32768, 1, 65535, 14], [65535, 65535, 0, 32768]];
        for x in [0., below, half, above, 0.99, 1.] {
            for y in (0..=256).map(|i| i as f32 / 256.) {
                let weights = [(1. - x) * (1. - y), x * (1. - y), (1. - x) * y, x * y];
                assert_eq!(blend_samples(samples, weights), scalar_samples(samples, weights));
            }
        }
    }

    #[test]
    fn sampling_matches_sparse_map_at_edges_and_corners() {
        let mut map = ColorMap::new();
        for y in -68..68 {
            for x in -68..68 {
                if key_of(x, y) != (0, -1) {
                    map.set(x, y, [(x + 68) as u16 * 197, (y + 68) as u16 * 211, 777, 32768]);
                }
            }
        }
        // Include the uncached path on both sides of the borrowed grid.
        let rows = [-1, 0].into_iter().flat_map(|y| [(-1, y), (0, y)])
            .map(|key| map.tiles.get(&key)).collect();
        let src = Source { map: &map, first: (-1, -1), width: 2, height: 2, rows };
        for x in -68..68 {
            for y in -68..68 {
                let direct = [map.get(x, y), map.get(x + 1, y), map.get(x, y + 1), map.get(x + 1, y + 1)];
                let expected = scalar_samples(direct, [0.1875, 0.0625, 0.5625, 0.1875]);
                assert_eq!(sample(&src, x as f32 + 0.25, y as f32 + 0.75), expected);
            }
        }
    }

    #[test]
    fn wide_dab_matches_dense_source_across_sparse_tile_seams() {
        // Explicit clear tiles and missing tiles must give identical samples,
        // including at negative coordinates and across the origin.
        let run = |dense: bool| {
            let (ox, oy) = (-17, 63);
            let mut layer = ColorMap::new();
            if dense {
                for y in -5..=6 {
                    for x in -6..=5 {
                        layer.tiles.insert((x, y), Tile::filled([0; 4]));
                    }
                }
            }
            for y in -60..75 {
                for x in -40..90 {
                    if (x + y) % 5 != 0 {
                        layer.set(x + ox, y + oy, opaque());
                    }
                }
            }
            let before = layer.clone();
            let mut undo = HashMap::new();
            for delta in [[70., -68.], [-35., 91.]] {
                let changed = liquify_dab(&mut layer, [ox as f32 + 0.25, oy as f32 + 0.5],
                    delta, 185., 0.9, &mut undo);
                assert!(!changed.is_empty());
                assert!(changed.windows(2).all(|w| w[0] < w[1]));
            }
            let result = layer.read_rect(ox - 200, oy - 200, 400, 400);
            for (key, tile) in undo {
                if let Some(tile) = tile { layer.tiles.insert(key, tile); }
                else { layer.tiles.remove(&key); }
            }
            assert!(layer == before);
            result
        };
        assert!(run(false) == run(true));
    }

    #[test]
    fn same_tile_refreshes_without_half_pixel_drift() {
        let mut pixels = ColorMap::new();
        pixels.set(30, 32, opaque());
        let mut originals = HashMap::new();
        for x in [32, 34] {
            let keys = liquify_dab(&mut pixels, [x as f32 + 0.5, 32.5], [2., 0.], 10., 1., &mut originals);
            assert_eq!(keys, vec![(0, 0)]);
            assert_eq!(pixels.get(x, 32), opaque());
            assert_eq!(pixels.get(x, 31), [0; 4]);
        }
        assert_eq!(originals[&(0, 0)].as_ref().unwrap().0[32 * TILE as usize + 30], opaque());
    }

    #[test]
    fn selection_opacity_and_empty_pixels_are_respected() {
        let mut pixels = ColorMap::new();
        let mut originals = HashMap::new();
        let mut selection = Selection::default();
        selection.mask.set(32, 32, (ONE / 2) as u16);
        let mut apply = |pixels: &mut ColorMap, preserve| {
            liquify_selected(pixels, [32.5, 32.5], [2., 0.], 10., 1., &mut originals, (&selection, preserve))
        };
        assert!(apply(&mut pixels, false).is_empty());
        assert!(pixels.tiles.is_empty());
        pixels.set(30, 32, opaque());
        assert!(apply(&mut pixels, true).is_empty());
        assert_eq!(apply(&mut pixels, false), vec![(0, 0)]);
        assert_eq!(pixels.get(32, 32)[3], (ONE / 2) as u16);
        assert_eq!(pixels.get(30, 32), opaque());
    }

    #[test]
    fn dab_moves_pixels_and_creates_tiles() {
        let mut pixels = ColorMap::new();
        pixels.tiles.insert((0, 0), Tile::filled(opaque()));
        let mut originals = HashMap::new();
        pixels.set(54, 32, [0; 4]);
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