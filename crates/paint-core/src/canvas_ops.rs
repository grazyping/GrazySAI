//! Действия над всем холстом и над слоем: отражение, поворот на 90°, размер и разрешение.

use crate::layer::Layer;
use crate::pixel::ONE;
use crate::resample::{TileResize, Mode};
use crate::tile::{TileMap, TILE};

/// Перенос пикселей по правилу `f(x, y) -> (x', y')` (целые координаты).
pub fn remap<T: Copy + Default + PartialEq>(src: &TileMap<T>, f: impl Fn(i32, i32) -> (i32, i32)) -> TileMap<T> {
    let mut out = TileMap::new();
    for (&(tx, ty), t) in &src.tiles {
        for (i, &p) in t.0.iter().enumerate() {
            if p == T::default() {
                continue;
            }
            let (x, y) = f(tx * TILE + i as i32 % TILE, ty * TILE + i as i32 / TILE);
            out.set(x, y, p);
        }
    }
    out
}

/// Применить перенос ко всем слоям дерева.
pub fn remap_layers(layers: &mut [Layer], f: &dyn Fn(i32, i32) -> (i32, i32)) {
    for l in layers {
        if let Some(m) = l.mask.as_mut() {
            m.hide = remap(&m.hide, f);
        }
        match l.children.as_mut() {
            Some(ch) => remap_layers(ch, f),
            None => l.pixels = remap(&l.pixels, f),
        }
    }
}

/// Пересэмплировать все слои холста `w`×`h` в `nw`×`nh`.
pub fn resample_layers(layers: &mut [Layer], w: u32, h: u32, nw: u32, nh: u32, mode: Mode) {
    let plan = TileResize::new(w, h, nw, nh, mode);
    resize_tree(layers, &plan);
}

fn resize_tree(layers: &mut [Layer], plan: &TileResize) {
    for l in layers {
        if let Some(m) = l.mask.as_mut() {
            m.hide = plan.apply(&m.hide, |v| [0., 0., 0., v as f32 / 16384.0],
                |v| (v[3] * 16384.0).round() as u16);
        }
        if let Some(ch) = l.children.as_mut() {
            resize_tree(ch, plan);
        } else {
            l.pixels = plan.apply(&l.pixels, |p| p.map(|c| c as f32 / ONE as f32),
                |v| v.map(|c| (c * ONE as f32 + 0.5) as u16));
        }
    }
}

/// Сдвиг для нового размера холста по привязке: `anchor` — 0, 1 или 2 по каждой оси
/// (лево/центр/право, верх/центр/низ).
pub fn anchor_offset(w: u32, h: u32, nw: u32, nh: u32, anchor: (u8, u8)) -> (i32, i32) {
    let d = |old: u32, new: u32, a: u8| (new as i32 - old as i32) * a as i32 / 2;
    (d(w, nw, anchor.0), d(h, nh, anchor.1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{layer::LayerMask, resample::resize};

    #[test]
    fn tiled_scale_matches_dense_pixels_and_masks() {
        let (w, h) = (331, 205);
        let mut layer = Layer::new("test");
        let mut hide = TileMap::new();
        for (x, y) in [(0, 0), (63, 63), (64, 64), (129, 78), (330, 204), (-1, 0), (331, 205)] {
            layer.pixels.set(x, y, [1234, 999, 0, 23456]);
            hide.set(x, y, 10321);
        }
        let color: Vec<_> = layer.pixels.read_rect(0, 0, w, h).into_iter()
            .map(|p| p.map(|c| c as f32 / ONE as f32)).collect();
        let mask: Vec<_> = hide.read_rect(0, 0, w, h).into_iter()
            .map(|c| [0., 0., 0., c as f32 / 16384.]).collect();
        let mut group = Layer::folder("group", vec![layer]);
        group.mask = Some(LayerMask { hide, flags: [1; 4] });
        for mode in (0..5).map(|i| Mode::from_index(i).unwrap()) {
            for (nw, nh) in [(419, 97), (116, 212), (15, 14)] {
                let mut layers = [group.clone()];
                resample_layers(&mut layers, w as u32, h as u32, nw, nh, mode);
                let pixels = &layers[0].children.as_ref().unwrap()[0].pixels;
                let hide = &layers[0].mask.as_ref().unwrap().hide;
                let colors = resize(&color, w, h, nw as usize, nh as usize, mode);
                let masks = resize(&mask, w, h, nw as usize, nh as usize, mode);
                for (i, v) in colors.into_iter().enumerate() {
                    let (x, y) = ((i as u32 % nw) as i32, (i as u32 / nw) as i32);
                    assert_eq!(pixels.get(x, y), v.map(|c| (c * ONE as f32 + 0.5) as u16));
                    assert_eq!(hide.get(x, y), (masks[i][3] * 16384.).round() as u16);
                }
            }
        }
    }

    #[test]
    fn sparse_scale_large_canvas_undo() {
        let mut doc = crate::Document::new(30000, 30000);
        let mut hide = TileMap::new();
        hide.set(29999, 29999, 16384);
        doc.layers[0].mask = Some(LayerMask { hide, flags: [1; 4] });
        doc.layers[0].pixels.set(29999, 29999, [0, 0, 0, 32768]);
        doc.resample_canvas(15000, 15000, Mode::Bilinear);
        assert_eq!(doc.layers[0].pixels.get(14999, 14999)[3], 8192);
        assert_eq!(doc.layers[0].mask.as_ref().unwrap().hide.get(14999, 14999), 4096);
        doc.undo();
        assert_eq!(doc.layers[0].pixels.get(29999, 29999)[3], 32768);
        assert_eq!(doc.layers[0].mask.as_ref().unwrap().hide.get(29999, 29999), 16384);
    }

    #[test]
    fn thumbnail_skips_empty_tiles_and_preserves_edge_weights() {
        let reads = std::cell::Cell::new(0);
        let mut src = TileMap::new();
        src.set(0, 0, 1u16);
        src.set(1023, 1023, 1);
        let plan = TileResize::new(1024, 1024, 1, 1, Mode::Bilinear);
        let result = plan.apply(&src, |v| {
            reads.set(reads.get() + 1);
            [0., 0., 0., v as f32]
        }, |v| (v[3] * 1024. * 1024.).round() as u16);
        assert_eq!(result.get(0, 0), 2);
        assert!(reads.get() <= 2 * crate::tile::TILE_LEN);
    }

    #[test]
    #[ignore = "замер сильного уменьшения разреженного холста"]
    fn thumbnail_sparse() {
        let side = std::env::var("THUMB_SIDE").map_or(2048, |s| s.parse::<u32>().unwrap());
        let mut layer = Layer::new("thumbnail");
        let start = side as i32 / 2;
        for y in start..start + 64 {
            for x in start..start + 64 {
                layer.pixels.set(x, y, [1234, 999, 0, 23456]);
            }
        }
        let now = std::time::Instant::now();
        resample_layers(std::slice::from_mut(&mut layer), side, side, 64, 64, Mode::Lanczos3);
        eprintln!("{side} {:?} {:?}", now.elapsed(), layer.pixels.get(32, 32));
        assert!(layer.pixels.get(32, 32)[3] > 0);
    }
}
