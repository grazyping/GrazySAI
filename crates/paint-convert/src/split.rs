//! Separate layer and model exports use a fresh directory for each CLIP.
use super::*;
use paint_core::{Document, Layer};
use paint_formats::{clip_3d, clip_doc};
use std::fs;

fn layers(
    doc: &mut Document,
    items: Vec<Layer>,
    folder: &Path,
    picture: &str,
    count: &mut usize,
) -> Result<(), String> {
    for mut layer in items {
        if let Some(children) = layer.children.take() {
            layers(doc, children, folder, picture, count)?;
            continue;
        }
        if layer.pixels.tiles.is_empty() || layer.scene3d.is_some() {
            continue;
        }
        let name = layer
            .name
            .chars()
            .take(48)
            .map(|c| {
                if c.is_alphanumeric() || "-_".contains(c) {
                    c
                } else {
                    '_'
                }
            })
            .collect::<String>();
        layer.visible = true;
        layer.clipping = false;
        layer.mode = paint_core::blend::BlendMode::Normal;
        doc.layers = vec![layer];
        let file = folder.join(format!("layer-{:04}-{name}.{picture}", *count + 1));
        save_picture(doc, &file, Default::default())?;
        *count += 1;
    }
    Ok(())
}

fn models(
    src: &Path,
    folder: &Path,
    model: &str,
    notes: &mut Vec<String>,
    errors: &mut Vec<String>,
) -> usize {
    let mut count = 0;
    let result = clip_3d::visit_models(src, |id, object| {
        let object = match object {
            Ok(object) => object,
            Err(e) => {
                errors.push(e.to_string());
                return Ok(());
            }
        };
        let dst = folder.join(format!("model-{:04}.{model}", count + 1));
        let saved = clip_3d::decode_model(object)
            .map_err(|e| e.to_string())
            .and_then(|m| save_model(&m, &dst, &HashSet::new()));
        match saved {
            Ok(warnings) => {
                for note in warnings {
                    if !notes.contains(&note) {
                        notes.push(note);
                    }
                }
                count += 1;
            }
            Err(e) => errors.push(format!("3D #{id} — {e}")),
        }
        Ok(())
    });
    if let Err(e) = result {
        errors.push(e.to_string());
    }
    count
}

pub(super) fn run(
    src: &Path,
    dst: &Path,
    picture: &str,
    model: &str,
) -> Result<Vec<String>, String> {
    if kind(src) != Some(Kind::Clip)
        || !PICTURE_OUT.contains(&picture)
        || !MODEL_OUT.contains(&model)
    {
        return Err(format!("CLIP → {picture} + {model} ?"));
    }
    let mode = ext(dst);
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?
    }
    fs::create_dir(dst).map_err(|e| format!("{} — {e}", dst.display()))?;
    let mut notes = vec![];
    let mut pictures = 0;
    let mut meshes = 0;
    let mut errors = vec![];
    if mode != "layers" {
        meshes = models(src, dst, model, &mut notes, &mut errors);
        if meshes == 0 {
            notes.push(tr("Встроенные 3D-модели не извлечены").into());
        }
    }
    if mode != "models" {
        let result = clip_doc::load_layers(src)
            .map_err(|e| e.to_string())
            .and_then(|(mut doc, warnings)| {
                notes.extend(warnings);
                let items = std::mem::take(&mut doc.layers);
                layers(&mut doc, items, dst, picture, &mut pictures)
            });
        if let Err(e) = result {
            errors.push(e)
        }
    }
    notes.insert(0, format!("{picture} × {pictures} · {model} × {meshes}"));
    if pictures + meshes == 0 || !errors.is_empty() {
        let _ = fs::remove_dir(dst);
        notes.extend(errors);
        return Err(format!("{} — {}", dst.display(), notes.join(" · ")));
    }
    Ok(notes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_layers_keep_alpha_and_do_not_replace_a_late_file() {
        let dir = std::env::temp_dir().join(format!("gs-split-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let mut doc = Document::new(2, 2);
        doc.background = None;
        let mut layer = Layer::new("same");
        layer.visible = false;
        layer.pixels.set(0, 0, paint_core::pixel::from_rgba8([255, 0, 0, 255]));
        let items = vec![Layer::folder("folder", vec![layer.clone(), Layer::new("empty"), layer])];
        let occupied = dir.join("layer-0002-same.png");
        fs::write(&occupied, b"unrelated").unwrap();
        let mut count = 0;
        let result = layers(&mut doc, items, &dir, "png", &mut count);
        let (w, h, png) = paint_core::io::load_png(&dir.join("layer-0001-same.png")).unwrap();
        let kept = fs::read(occupied).unwrap();
        fs::remove_dir_all(dir).unwrap();
        assert_eq!((w, h), (2, 2));
        assert_eq!(&png[..4], &[255, 0, 0, 255]);
        assert_eq!(png[7], 0);
        assert!(result.is_err());
        assert_eq!(count, 1);
        assert_eq!(kept, b"unrelated");
    }

    #[test]
    #[ignore = "set CLIP_SAMPLE to the local Bar Counter CLIP fixture"]
    fn mixed_clip_to_png_and_obj() {
        let src = PathBuf::from(std::env::var_os("CLIP_SAMPLE").unwrap());
        let root = std::env::temp_dir().join(format!("gs-mixed-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let dst = root.join("mixed.split");
        run_job(&src, &dst, &HashSet::new(), "png", "obj").unwrap();
        let model = paint_formats::model_convert::load(&dst.join("model-0001.obj")).unwrap();
        assert_eq!(model.triangles, 154_944);
        assert!(dst.join("model-0001.mtl").is_file());
        assert!(dst.join("layer-0001-Paper.png").is_file());
        assert!(!fs::read_dir(&dst)
            .unwrap()
            .any(|f| ext(&f.unwrap().path()) == "psd"));
        assert!(run_job(&src, &dst, &HashSet::new(), "png", "obj").is_err());
        fs::remove_dir_all(root).unwrap();
    }
}
