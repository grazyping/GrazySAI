//! Filter across texture boundaries as if the canvas were one image.
use super::{DisplayMap, Key, DT, SUB, TILE};
use eframe::egui::{Color32, ColorImage, TextureOptions};

// Two texels keep the first mip level aligned with the document grid.
const PAD: i32 = 2;

pub(super) fn uv(value: f32, options: Option<TextureOptions>) -> f32 {
    if options == Some(TextureOptions::NEAREST) {
        value
    } else {
        (value * DT as f32 + PAD as f32) / (DT + 2 * PAD) as f32
    }
}

// The adjacent texture owns a copy of these pixels. Refresh just its touching
// sub-block, including the diagonal at a corner. Never create offscreen tiles.
pub(super) fn dirty_neighbors(map: &mut DisplayMap, key: Key, x: i32, y: i32, side: i32) {
    let edge = |p| {
        if p < PAD {
            -1
        } else if p + side > DT - PAD {
            1
        } else {
            0
        }
    };
    let (dx, dy) = (edge(x), edge(y));
    if dx == 0 && dy == 0 {
        return;
    }
    for (a, b) in [(dx, 0), (0, dy), (dx, dy)]
        .into_iter()
        .take(if dx != 0 && dy != 0 { 3 } else { 2 })
    {
        if a == 0 && b == 0 {
            continue;
        }
        if let Some(t) = map.get_mut(&(key.0 + a, key.1 + b)) {
            if t.texture.is_some() && t.options != Some(TextureOptions::NEAREST) {
                let block = |p: i32, d: i32| (p / TILE - d * SUB).clamp(0, SUB - 1);
                t.dirty |= 1 << (block(y, b) * SUB + block(x, a));
            }
        }
    }
}

pub(super) fn patch(
    map: &DisplayMap,
    key: Key,
    options: TextureOptions,
    x: i32,
    y: i32,
    side: i32,
) -> ([usize; 2], ColorImage) {
    let pad = if options == TextureOptions::NEAREST {
        0
    } else {
        PAD
    };
    let range = |p| {
        let start = if p == 0 { -pad } else { p };
        let end = if p + side == DT { DT + pad } else { p + side };
        (start, end)
    };
    let (x0, x1) = range(x);
    let (y0, y1) = range(y);
    let width = (x1 - x0) as usize;
    let height = (y1 - y0) as usize;
    let mut pixels = vec![Color32::TRANSPARENT; width * height];
    let own = &map[&key].pixels;
    for dy in y0.div_euclid(DT)..=(y1 - 1).div_euclid(DT) {
        for dx in x0.div_euclid(DT)..=(x1 - 1).div_euclid(DT) {
            let left = x0.max(dx * DT);
            let right = x1.min((dx + 1) * DT);
            let source = map.get(&(key.0 + dx, key.1 + dy));
            let count = (right - left) as usize;
            for row in y0.max(dy * DT)..y1.min((dy + 1) * DT) {
                let start = (row - y0) as usize * width + (left - x0) as usize;
                let dst = &mut pixels[start..start + count];
                if let Some(tile) = source {
                    let src = ((row - dy * DT) * DT + left - dx * DT) as usize;
                    dst.copy_from_slice(&tile.pixels[src..src + count]);
                } else {
                    // Canvas edge or a neighbor which hasn't been rendered yet.
                    for (out, col) in dst.iter_mut().zip(left..right) {
                        *out = own[(row.clamp(0, DT - 1) * DT + col.clamp(0, DT - 1)) as usize];
                    }
                }
            }
        }
    }
    (
        [(x0 + pad) as usize, (y0 + pad) as usize],
        ColorImage {
            size: [width, height],
            pixels,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DisplayTile;

    #[test]
    fn linear_patches_match_full_texture_including_diagonal_neighbors() {
        let mut map = DisplayMap::new();
        for y in -1..=1 {
            for x in -1..=1 {
                let pixels = (0..DT * DT)
                    .map(|i| {
                        Color32::from_rgb((i % DT) as u8, (i / DT) as u8, (4 + x + 3 * y) as u8)
                    })
                    .collect();
                map.insert(
                    (x, y),
                    DisplayTile {
                        pixels,
                        texture: None,
                        options: None,
                        dirty: 0,
                    },
                );
            }
        }
        let linear = TextureOptions::LINEAR;
        let (_, full) = patch(&map, (0, 0), linear, 0, 0, DT);
        assert_eq!(full.size, [260, 260]);
        assert_eq!(full[(1, 1)], Color32::from_rgb(255, 255, 0));
        assert_eq!(full[(258, 2)], Color32::from_rgb(0, 0, 5));
        assert_eq!(full[(259, 259)], Color32::from_rgb(1, 1, 8));
        for y in 0..SUB {
            for x in 0..SUB {
                let ([sx, sy], part) = patch(&map, (0, 0), linear, x * TILE, y * TILE, TILE);
                for j in 0..part.height() {
                    for i in 0..part.width() {
                        assert_eq!(part[(i, j)], full[(sx + i, sy + j)]);
                    }
                }
            }
        }
        let (_, raw) = patch(&map, (0, 0), TextureOptions::NEAREST, 0, 0, DT);
        assert!(raw.pixels == map[&(0, 0)].pixels);
        let ctx = eframe::egui::Context::default();
        let texture = ctx.load_texture("border", full, linear);
        for t in map.values_mut() {
            t.texture = Some(texture.clone());
            t.options = Some(linear);
        }
        dirty_neighbors(&mut map, (0, 0), DT - 1, DT - 1, 1);
        assert_eq!(map.values().filter(|t| t.dirty != 0).count(), 3);
        assert_eq!(map[&(1, 1)].dirty, 1);
        assert_eq!(map[&(1, 0)].dirty, 1 << 12);
        assert_eq!(map[&(0, 1)].dirty, 1 << 3);
    }
}
