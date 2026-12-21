//! Shared model input and single-document OBJ package for Android SAF.
use paint_3d::Model;
use std::{
    io::{Cursor, Write},
    path::Path,
};

pub fn load(path: &Path) -> Result<Model, String> {
    if path
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("clip"))
    {
        return crate::clip_3d::load_model(path).map_err(|e| e.to_string());
    }
    let files = paint_3d::gather(path).map_err(|e| e.to_string())?;
    paint_3d::model::load(&files).map_err(|e| e.to_string())
}

/// Reserve each new file exclusively. Publish the main file last and roll back
/// sidecars created by this call if another export already owns any name.
pub fn write_new(dst: &Path, output: &paint_3d::export::OutputFiles) -> Result<(), String> {
    use std::fs;
    let mut created = Vec::new();
    for (i, (name, data)) in output.iter().enumerate().rev() {
        let path = if i == 0 {
            dst.to_owned()
        } else {
            dst.with_file_name(name)
        };
        let result = fs::File::create_new(&path).and_then(|mut f| {
            created.push(path.clone());
            f.write_all(data)?;
            f.sync_all()
        });
        if let Err(e) = result {
            for p in created {
                let _ = fs::remove_file(p);
            }
            return Err(format!("{} — {e}", path.display()));
        }
    }
    Ok(())
}

pub fn obj_zip(model: &Model) -> Result<Vec<u8>, String> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in
        paint_3d::export::encode(model, "obj", "model").map_err(|e| e.to_string())?
    {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .map_err(|e| e.to_string())?;
        zip.write_all(&data).map_err(|e| e.to_string())?;
    }
    zip.finish()
        .map(|c| c.into_inner())
        .map_err(|e| e.to_string())
}

#[test]
fn android_obj_package_reopens() {
    use std::io::Read;
    let model =
        load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../paint-3d/tests/data/scene.glb"))
            .unwrap();
    let mut zip = zip::ZipArchive::new(Cursor::new(obj_zip(&model).unwrap())).unwrap();
    let mut files = vec![];
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).unwrap();
        let mut data = vec![];
        entry.read_to_end(&mut data).unwrap();
        files.push((entry.name().unwrap().into_owned(), data));
    }
    assert_eq!(files[0].0, "model.obj");
    assert_eq!(files[1].0, "model.mtl");
    assert_eq!(
        paint_3d::model::load(&files).unwrap().triangles,
        model.triangles
    );
}

#[test]
fn conflict_rolls_back_only_new_files() {
    let dir = std::env::temp_dir().join(format!("grazy-model-test-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let dst = dir.join("test.obj");
    std::fs::write(&dst, b"original").unwrap();
    let files = vec![("test.obj".into(), vec![1]), ("test.mtl".into(), vec![2])];
    assert!(write_new(&dst, &files).is_err());
    assert_eq!(std::fs::read(&dst).unwrap(), b"original");
    assert!(!dir.join("test.mtl").exists());
    std::fs::remove_file(dst).unwrap();
    std::fs::remove_dir(dir).unwrap();
}

#[test]
fn material_collision_rolls_back_new_textures_and_keeps_originals() {
    let dir = std::env::temp_dir().join(format!("gs-obj-material-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let dst = dir.join("mesh.obj");
    let material = dir.join("mesh.mtl");
    let texture = dir.join("mesh_tex0.png");
    std::fs::write(&material, b"existing material").unwrap();
    let output = vec![
        ("mesh.obj".into(), vec![1]),
        ("mesh.mtl".into(), vec![2]),
        ("mesh_tex0.png".into(), vec![3]),
    ];
    let result = write_new(&dst, &output);
    assert!(result.is_err());
    assert!(!dst.exists());
    assert!(!texture.exists());
    assert_eq!(std::fs::read(&material).unwrap(), b"existing material");
    std::fs::remove_dir_all(dir).unwrap();
}
