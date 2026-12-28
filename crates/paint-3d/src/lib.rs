//! Слой 3D GrazySAI: модели glTF/GLB и OBJ, сцена (положение, поза, морфы, камера), отрисовка на
//! процессоре в обычные пиксели слоя. План — `docs/39-3d-reference.md`.

pub mod collada;
pub mod export;
mod mesh_io;
mod mesh_export;
pub mod fbx;
pub mod pmx;
pub mod model;
pub mod pose;
pub mod render;
pub mod lines;
pub mod scene;
pub mod vp;

pub use model::{Error, Model};
pub use scene::{Camera, Display, Object, Scene};

use paint_core::layer::{Asset3d, Scene3dData};
use paint_core::tile::ColorMap;
use std::sync::{Arc, Mutex};

/// Номер модели уникален только внутри проекта. Слабая ссылка различает
/// документы и не удерживает исходные файлы после закрытия слоя.
pub fn model_of(a: &Arc<Asset3d>) -> Result<Arc<Model>, Error> {
    type Entry = (std::sync::Weak<Asset3d>, Arc<Model>);
    static CACHE: Mutex<Vec<Entry>> = Mutex::new(Vec::new());
    let key = Arc::downgrade(a);
    let lookup = |entries: &mut Vec<Entry>| {
        entries.retain(|(asset, _)| asset.strong_count() != 0);
        let idx = entries.iter().position(|(asset, _)| asset.ptr_eq(&key))?;
        let entry = entries.remove(idx);
        let model = entry.1.clone();
        entries.push(entry);
        Some(model)
    };
    if let Some(model) = lookup(&mut CACHE.lock().unwrap()) {
        return Ok(model);
    }
    let m = Arc::new(model::load(&a.files)?);
    let mut cache = CACHE.lock().unwrap();
    if let Some(existing) = lookup(&mut cache) {
        return Ok(existing);
    }
    cache.push((key, m.clone()));
    if cache.len() > 8 {
        cache.remove(0);
    }
    Ok(m)
}

/// Модели предметов сцены по порядку (нет файла — пустая модель, предмет не рисуется).
pub fn models_for(scene: &Scene, data: &Scene3dData) -> Result<Vec<Arc<Model>>, Error> {
    scene
        .objects
        .iter()
        .map(|o| match data.assets.iter().find(|a| a.id == o.asset) {
            Some(a) => model_of(a),
            None => Ok(Arc::new(Model::default())),
        })
        .collect()
}

/// Новый номер модели.
pub fn new_asset_id() -> u64 {
    paint_core::layer::next_uid()
}

/// Сцена слоя → пиксели слоя размером с холст.
pub fn render_layer(data: &Scene3dData, w: u32, h: u32, ss: u32) -> Result<ColorMap, Error> {
    let scene = Scene::parse(&data.state);
    let models = models_for(&scene, data)?;
    Ok(to_colormap(&render::render(&scene, &models, w, h, ss), w, h))
}

/// RGBA без предумножения → плитки слоя (пустые плитки не создаются).
pub fn to_colormap(rgba: &[u8], w: u32, h: u32) -> ColorMap {
    ColorMap::from_rgba_fn(w, h, |x, y| {
        let i = (y * w as usize + x) * 4;
        rgba[i..i + 4].try_into().unwrap()
    })
}

/// Nearest-neighbour preview directly into layer tiles, without a full-size RGBA copy.
pub fn preview_colormap(rgba: &[u8], sw: u32, sh: u32, w: u32, h: u32) -> ColorMap {
    preview_strided(rgba, sw as usize * 4, sw, sh, w, h)
}

/// Read RGBA8 with GPU row padding. The stride is measured in bytes.
pub fn preview_strided(rgba: &[u8], stride: usize, sw: u32, sh: u32, w: u32, h: u32) -> ColorMap {
    if (sw, sh) == (w, h) {
        return ColorMap::from_rgba_fn(w, h, |x, y| {
            let i = y * stride + x * 4;
            rgba[i..i + 4].try_into().unwrap()
        });
    }
    let xs: Vec<_> = (0..w).map(|x| (x as u64 * sw as u64 / w as u64) as usize).collect();
    let ys: Vec<_> = (0..h).map(|y| (y as u64 * sh as u64 / h as u64) as usize * stride).collect();
    ColorMap::from_rgba_fn(w, h, |x, y| {
        let i = ys[y] + xs[x] * 4;
        rgba[i..i + 4].try_into().unwrap()
    })
}

/// Поставить камеру так, чтобы все предметы были видны целиком (вид чуть сбоку и сверху).
pub fn frame(scene: &mut Scene, models: &[Arc<Model>]) {
    let (mut lo, mut hi) = (glam::Vec3::splat(f32::MAX), glam::Vec3::splat(f32::MIN));
    for (o, m) in scene.objects.iter().zip(models) {
        let g = o.globals(m);
        for (ni, n) in m.nodes.iter().enumerate() {
            let Some(mi) = n.mesh else { continue };
            for p in &m.meshes[mi].prims {
                for v in &p.pos {
                    let w = g[ni].transform_point3(*v);
                    lo = lo.min(w);
                    hi = hi.max(w);
                }
            }
        }
    }
    if lo.x > hi.x {
        return;
    }
    let c = &mut scene.camera;
    c.target = (lo + hi) / 2.0;
    let r = ((hi - lo).length() / 2.0).max(1e-3);
    c.distance = r / (c.fov.to_radians() / 2.0).sin() * 1.05;
}

/// Слой 3D из файла модели: главный файл и соседние (буферы, текстуры).
pub fn new_layer_data(files: Vec<(String, Vec<u8>)>) -> Result<(Scene3dData, String), Error> {
    let name = files.first().map(|f| f.0.clone()).unwrap_or_default();
    let asset = Arc::new(Asset3d { id: new_asset_id(), name: name.clone(), files });
    let m = model_of(&asset)?;
    let mut scene = Scene::default();
    scene.objects.push(Object::new(asset.id));
    frame(&mut scene, std::slice::from_ref(&m));
    Ok((Scene3dData { assets: vec![asset], state: scene.to_text() }, name))
}

/// Расширения файлов моделей.
pub const MODEL_EXTS: [&str; 9] = ["glb", "gltf", "vrm", "obj", "fbx", "pmx", "dae", "stl", "ply"];

mod resources;
pub use resources::gather;

pub const MODEL_OUT: [&str; 8] = ["glb","obj","gltf","fbx","dae","pmx","ply","stl"];

#[test]
fn tiled_preview_matches_nearest_neighbour_at_odd_dimensions() {
    let (sw, sh) = (411, 355);
    let rgba: Vec<u8> = (0..sw * sh).flat_map(|i| {
        let alpha = if i % sw < 130 { 0 } else { (i % 256) as u8 };
        [i as u8, 8, 250, alpha]
    }).collect();
    for (w, h) in [(sw, sh), (823, 711)] {
        let pixels = render::upscale(&rgba, sw, sh, w, h);
        let mut reference = ColorMap::new();
        for (i, p) in pixels.as_chunks::<4>().0.iter().enumerate() {
            if p[3] != 0 {
                reference.set((i as u32 % w) as i32, (i as u32 / w) as i32, paint_core::pixel::from_rgba8(*p));
            }
        }
        assert!(preview_colormap(&rgba, sw, sh, w, h) == reference);
        let row = sw as usize * 4;
        let stride = row.next_multiple_of(256);
        let mut padded = vec![255; stride * sh as usize];
        for (src, dst) in rgba.chunks(row).zip(padded.chunks_mut(stride)) {
            dst[..row].copy_from_slice(src);
        }
        assert!(preview_strided(&padded, stride, sw, sh, w, h) == reference);
    }
}
