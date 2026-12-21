//! Resolve external buffers and textures relative to the selected model.
//! Store relative paths inside SAI2 so same-named textures stay distinct.
use crate::{collada, fbx, model::percent_decode, pmx, Error};
use std::{collections::HashSet, fs, io::Read, path::Path};

fn relative(raw: &str) -> Option<String> {
    if raw.starts_with(['/', '\\']) || raw.contains([':', '\0']) {
        return None;
    }
    let mut parts = Vec::new();
    for part in raw.split(['/', '\\']) {
        match part {
            "" | "." => (),
            ".." => {
                parts.pop()?;
            }
            _ => parts.push(part),
        }
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

fn leaf(raw: &str) -> &str {
    raw.rsplit(['/', '\\']).next().unwrap_or(raw)
}

pub(crate) fn find<'a>(files: &'a [(String, Vec<u8>)], uri: &str) -> Option<&'a (String, Vec<u8>)> {
    let decoded = percent_decode(uri.trim().trim_matches('"'));
    let path = relative(&decoded).unwrap_or_else(|| leaf(&decoded).to_owned());
    // Older SAI2 files stored only basenames. Never select the first of two
    // distinct subdirectories merely because their last components match.
    for key in [path.as_str(), leaf(&path)] {
        if let Some(file) = files.iter().find(|(name, _)| name == key) {
            return Some(file);
        }
        let folded = key.to_lowercase();
        let mut matches = files
            .iter()
            .filter(|(name, _)| name.to_lowercase() == folded);
        if let Some(file) = matches.next() {
            if matches.next().is_none() {
                return Some(file);
            }
        }
    }
    None
}

/// Skip standard Wavefront map options, retaining spaces within filenames.
pub(crate) fn map_path(mtl: &str, value: &str) -> String {
    let mut text = value.trim();
    while text.starts_with('-') {
        let Some((option, rest)) = text.split_once(char::is_whitespace) else {
            break;
        };
        let (limit, numeric) = match option {
            "-o" | "-s" | "-t" => (3, true),
            "-mm" => (2, true),
            "-blendu" | "-blendv" | "-cc" | "-clamp" | "-texres" | "-bm" | "-imfchan" | "-type"
            | "-boost" | "-colorspace" => (1, false),
            _ => break,
        };
        text = rest.trim_start();
        for _ in 0..limit {
            let Some((arg, rest)) = text.split_once(char::is_whitespace) else {
                break;
            };
            if numeric && arg.parse::<f32>().is_err() {
                break;
            }
            text = rest.trim_start();
        }
    }
    let text = text.trim_matches('"');
    if let Some((parent, _)) = mtl.rsplit_once('/') {
        if !text.starts_with(['/', '\\']) && !text.contains(':') {
            return format!("{parent}/{text}");
        }
    }
    text.to_owned()
}

fn read(path: &Path, limit: u64) -> Option<Vec<u8>> {
    if !path.is_file() {
        return None;
    }
    let file = fs::File::open(path).ok()?;
    let meta = file.metadata().ok()?;
    if !meta.is_file() || meta.len() > limit {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(limit + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= limit).then_some(bytes)
}

/// Read a model and its sidecars without following references outside its directory.
pub fn gather(path: &Path) -> Result<Vec<(String, Vec<u8>)>, Error> {
    const MAX: u64 = 2 << 30;
    let main =
        read(path, MAX).ok_or_else(|| Error(format!("не удалось прочитать {}", path.display())))?;
    let name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .canonicalize()
        .map_err(|e| Error(e.to_string()))?;
    let ext = path
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    let mut wanted = Vec::new();
    match ext.as_str() {
        "gltf" | "glb" | "vrm" => {
            let glb = main
                .starts_with(b"glTF")
                .then(|| gltf::Glb::from_slice(&main).ok())
                .flatten();
            let json = glb.as_ref().map_or(main.as_slice(), |g| g.json.as_ref());
            if let Ok(v) = serde_json::from_slice::<serde_json::Value>(json) {
                for k in ["buffers", "images"] {
                    for item in v.get(k).and_then(|x| x.as_array()).into_iter().flatten() {
                        if let Some(uri) = item
                            .get("uri")
                            .and_then(|u| u.as_str())
                            .filter(|u| !u.starts_with("data:"))
                        {
                            wanted.push(uri.to_owned());
                        }
                    }
                }
            }
        }
        "dae" => wanted = collada::texture_files(&main),
        "pmx" => wanted = pmx::texture_files(&main),
        "fbx" => wanted = fbx::texture_files(&main),
        "obj" => {
            for line in String::from_utf8_lossy(&main).lines() {
                if let Some(("mtllib", rest)) = line.trim().split_once(char::is_whitespace) {
                    wanted.push(rest.trim().to_owned());
                }
            }
        }
        _ => (),
    }
    let mut remaining = MAX - main.len() as u64;
    let mut seen = HashSet::from([name.clone()]);
    let mut files = vec![(name, main)];
    let mut i = 0;
    while i < wanted.len() && files.len() < 200 {
        let decoded = percent_decode(wanted[i].trim_matches('"'));
        i += 1;
        let Some(key) = relative(&decoded)
            .or_else(|| (ext == "fbx").then(|| relative(leaf(&decoded))).flatten())
        else {
            continue;
        };
        if !seen.insert(key.clone()) {
            continue;
        }
        let fetch = |candidate: &str| {
            let p = dir.join(candidate).canonicalize().ok()?;
            if !p.starts_with(&dir) {
                return None;
            }
            read(&p, remaining)
        };
        let flat = leaf(&key);
        let data = fetch(&key)
            .or_else(|| (flat != key).then(|| fetch(flat)).flatten())
            .or_else(|| {
                (ext == "fbx")
                    .then(|| {
                        fetch(&format!(
                            "{}.fbm/{flat}",
                            path.file_stem()?.to_string_lossy()
                        ))
                    })
                    .flatten()
            });
        let Some(data) = data else { continue };
        remaining -= data.len() as u64;
        if ext == "obj" && key.to_ascii_lowercase().ends_with(".mtl") {
            for line in String::from_utf8_lossy(&data).lines() {
                if let Some(("map_Kd", value)) = line.trim().split_once(char::is_whitespace) {
                    wanted.push(map_path(&key, value));
                }
            }
        }
        files.push((key, data));
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model;
    fn temp(label: &str) -> std::path::PathBuf {
        let path =
            std::env::temp_dir().join(format!("grazysai-paths-{}-{label}", std::process::id()));
        fs::create_dir(&path).unwrap();
        path
    }

    #[test]
    fn escaped_gltf_buffer_path() {
        let root = temp("buffer");
        fs::create_dir(root.join("3D parts")).unwrap();
        fs::write(
            root.join("3D parts/my mesh.bin"),
            include_bytes!("../tests/data/scene.bin"),
        )
        .unwrap();
        fs::write(root.join("my mesh.bin"), b"wrong").unwrap();
        let src = root.join("test.gltf");
        fs::write(
            &src,
            include_str!("../tests/data/scene.gltf")
                .replace("scene.bin", "./3D%20parts/my%20mesh.bin"),
        )
        .unwrap();
        let files = gather(&src).unwrap();
        let glb = gltf::Glb {
            header: gltf::binary::Header {
                magic: *b"glTF",
                version: 2,
                length: 0,
            },
            json: files[0].1.as_slice().into(),
            bin: None,
        };
        let binary = root.join("binary.glb");
        fs::write(&binary, glb.to_vec().unwrap()).unwrap();
        let packed = gather(&binary).unwrap();
        fs::remove_dir_all(root).unwrap();
        assert_eq!(packed[1], files[1]);
        assert_eq!(
            model::load(&packed).unwrap().triangles,
            model::load(&files).unwrap().triangles
        );
        assert_eq!(files[1].0, "3D parts/my mesh.bin");
        assert!(model::load(&files).unwrap().triangles > 0);
    }

    #[test]
    fn nested_mtl_preserves_textures_and_opacity() {
        let root = temp("mtl");
        for (sub, pixel) in [("left", [255, 0, 0, 255]), ("right", [0, 255, 0, 255])] {
            fs::create_dir(root.join(sub)).unwrap();
            fs::write(
                root.join(sub).join("my color.png"),
                paint_core::io::encode_png(1, 1, &pixel).unwrap(),
            )
            .unwrap();
        }
        fs::create_dir(root.join("materials")).unwrap();
        fs::write(root.join("materials/two colors.mtl"),"newmtl left\nd 0.25\nmap_Kd -s 1 1 1 ../left/my color.png\nnewmtl right\nTr 0.25\nmap_Kd -clamp on ../right/my color.png\n").unwrap();
        let src = root.join("mesh.obj");
        fs::write(&src,"mtllib materials/two colors.mtl\nv 0 0 0\nv 1 0 0\nv 0 1 0\nusemtl left\nf 1 2 3\nusemtl right\nf 1 3 2\n").unwrap();
        let files = gather(&src).unwrap();
        fs::remove_dir_all(root).unwrap();
        assert_eq!(files.len(), 4);
        let m = model::load(&files).unwrap();
        assert_eq!(m.images.len(), 2);
        for (i, color, alpha) in [(0, [255, 0, 0, 255], 0.25), (1, [0, 255, 0, 255], 0.75)] {
            let p = &m.meshes[i].prims[0];
            assert_eq!(m.images[p.tex.unwrap()].rgba, color);
            assert_eq!(p.color[3], alpha);
        }
        let back = model::load(&crate::export::encode(&m, "obj", "again").unwrap()).unwrap();
        assert_eq!(back.meshes[0].prims[0].color[3], 0.25);
        assert_eq!(back.images.len(), 2);
    }

    #[test]
    fn references_stay_in_model_directory() {
        let root = temp("scope");
        let folder = root.join("inside");
        fs::create_dir(&folder).unwrap();
        fs::write(root.join("outside.bin"), b"not part of model").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(root.join("outside.bin"), folder.join("link.bin")).unwrap();
        let src = folder.join("test.gltf");
        fs::write(
            &src,
            br#"{"buffers":[{"uri":"%2E%2E/outside.bin"},{"uri":"link.bin"}]}"#,
        )
        .unwrap();
        let files = gather(&src).unwrap();
        fs::remove_dir_all(root).unwrap();
        assert_eq!(files.len(), 1);
    }
}
