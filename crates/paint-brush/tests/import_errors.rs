use paint_brush::from_files;
use paint_core::paper::{self, PaperTexture};

#[test]
fn bad_resources_never_report_a_successful_import() {
    let root = std::env::temp_dir().join(format!("gs-import-errors-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    paper::set_user_dir(Some(root.clone()));
    let png = paint_core::io::encode_png(1, 1, &[0, 0, 0, 17]).unwrap();
    let bmp = PaperTexture { width: 1, height: 1, gray: vec![50] }.to_bmp();
    let import = |extra: &[(&str, &[u8])]| {
        let mut files = vec![("brush.txt".into(), b"name=Ink".to_vec())];
        files.extend(extra.iter().map(|(name, data)| (name.to_string(), data.to_vec())));
        from_files(&files, "Brush")
    };
    for (file, data) in [
        ("tip.2.png", &b"bad"[..]), ("tip.3.png", png.as_slice()),
        ("texture.bmp", &b"bad"[..]), ("tip.png", png.as_slice()),
        ("brush.txt", &b"name=Other"[..]),
    ] {
        assert!(import(&[("tip.png", &png), (file, data)]).is_err(), "{file}");
    }
    let mut invalid_offset = bmp.clone();
    invalid_offset[10..14].copy_from_slice(&(-1i32).to_le_bytes());
    assert!(import(&[("texture.bmp", &invalid_offset)]).is_err());
    assert!(import(&[("tip.2.png", &png)]).is_err());
    assert!(std::fs::read_dir(&root).unwrap().next().is_none());
    for folder in ["tips", "brushtex"] {
        std::fs::write(root.join(folder), b"keep").unwrap();
    }
    assert!(import(&[("tip.png", &png)]).is_err());
    assert!(import(&[("texture.bmp", &bmp)]).is_err());
    assert!(import(&[("preview.png", b"bad")]).is_ok());
    std::fs::remove_file(root.join("tips")).unwrap();
    assert!(import(&[("tip.png", &png), ("texture.bmp", &bmp)]).is_err());
    assert_eq!(std::fs::read_dir(root.join("tips")).unwrap().count(), 0);
    assert_eq!(std::fs::read(root.join("brushtex")).unwrap(), b"keep");
    std::fs::remove_file(root.join("brushtex")).unwrap();
    let mut set = Vec::new();
    for (prefix, name) in [("001", "Ink"), ("002", "New"), ("003", "New")] {
        set.push((format!("{prefix}/brush.txt"), format!("name={name}\ntip_argb.1=1").into_bytes()));
        set.push((format!("{prefix}/tip.png"), png.clone()));
        set.push((format!("{prefix}/tip.2.png"), png.clone()));
        set.push((format!("{prefix}/texture.bmp"), bmp.clone()));
    }
    from_files(&set[..4], "Brush").unwrap();
    let snapshot = || {
        let mut files = std::collections::BTreeMap::new();
        for folder in ["tips", "brushtex"] {
            for entry in std::fs::read_dir(root.join(folder)).unwrap() {
                let path = entry.unwrap().path();
                files.insert(path.clone(), std::fs::read(path).unwrap());
            }
        }
        files
    };
    let before = snapshot();
    assert_eq!(before.len(), 4);
    set.push(("004/brush.txt".into(), b"name=Broken".to_vec()));
    set.push(("004/tip.png".into(), b"bad".to_vec()));
    assert!(from_files(&set, "Brush").is_err());
    assert!(snapshot() == before, "failed set changed installed resources");
    assert_eq!(from_files(&set[..12], "Brush").unwrap().len(), 3);
    assert_eq!(snapshot().len(), 8);
    paper::set_user_dir(None);
    std::fs::remove_dir_all(root).unwrap();
}
