use paint_brush::{ToolKind, from_files, save};
use paint_core::{Stamp, paper};
use paint_formats::pack;

#[test]
fn color_tip_archive_round_trip() {
    let root = std::env::temp_dir().join(format!("gsbrush-color-{}", std::process::id()));
    let tips = root.join("tips");
    std::fs::create_dir(&root).unwrap();
    std::fs::create_dir(&tips).unwrap();
    paper::set_user_dir(Some(root.clone()));
    let pixels = [222, 10, 11, 255, 3, 144, 66, 72];
    let color = Stamp::from_rgba_color(2, 1, &pixels);
    let mask = Stamp::from_rgba(2, 1, &pixels);
    std::fs::write(tips.join("source.png"), paint_core::io::encode_png(2, 1, &pixels).unwrap()).unwrap();
    std::fs::write(tips.join("source.argb"), []).unwrap();
    let mut brush = ToolKind::Brush.new_brush();
    brush.grain.tip = Some("source".into());
    let path = root.join("single.gsbrush");
    save(&path, &[(&brush, "Single".into())]).unwrap();
    let imported = from_files(&pack::read(&path).unwrap(), "Brush").unwrap();
    let first = paper::stamp_of(imported[0].grain.tip.as_ref().unwrap()).unwrap();
    assert_eq!(first.color, color.color);
    assert_eq!(first.alpha, color.alpha);

    let cells = [mask.clone(), color];
    brush.grain.tip = Some(paper::save_tips("mixed", &cells).unwrap());
    let mut plain = ToolKind::Brush.new_brush();
    plain.grain.tip = Some(paper::save_tip("plain", &mask).unwrap());
    let path = root.join("pair.gsbrushes");
    save(&path, &[(&brush, "Pair".into()), (&plain, "Mask".into())]).unwrap();
    let files = pack::read(&path).unwrap();
    let pair = from_files(&files, "Brush").unwrap();
    let name = pair[0].grain.tip.as_ref().unwrap();
    assert_eq!(from_files(&files, "Brush").unwrap()[0].grain.tip.as_ref(), Some(name));
    let frames = paper::stamps_of(name);
    assert_eq!(frames.len(), 2);
    for (actual, expected) in frames.iter().zip(cells) {
        assert_eq!(actual.color, expected.color);
        assert_eq!(actual.alpha, expected.alpha);
    }
    assert!(paper::stamp_of(pair[1].grain.tip.as_ref().unwrap()).unwrap().color.is_none());
    let sequence: Vec<_> = (0..=255).map(|v| Stamp::from_rgba_color(1, 1, &[v, 0, 0, 255])).collect();
    brush.grain.tip = Some(paper::save_tips("hose", &sequence).unwrap());
    let hose = root.join("hose.gsbrush");
    save(&hose, &[(&brush, "Imported hose".into())]).unwrap();
    let restored = from_files(&pack::read(&hose).unwrap(), "Brush").unwrap();
    let frames = paper::stamps_of(restored[0].grain.tip.as_ref().unwrap());
    assert_eq!(frames.len(), sequence.len());
    for (got, expected) in frames.iter().zip(sequence) {
        assert_eq!(got.color, expected.color);
    }
    let external = root.join("external");
    let other = external.join("tips");
    std::fs::create_dir_all(&other).unwrap();
    let write = |dir: &std::path::Path, file: &str, alpha| {
        std::fs::write(dir.join(file), paint_core::io::encode_png(1, 1, &[0, 0, 0, alpha]).unwrap()).unwrap();
    };
    write(&other, "Ink.png", 10);
    write(&tips, "Ink.png", 20);
    write(&tips, "Ink.2.png", 30);
    write(&other, "Mixed.PNG", 40);
    write(&other, "Mixed.2.PnG", 50);
    paper::set_folder(Some(external));
    let ink = paper::stamps_of("Ink");
    let mixed = paper::stamps_of("Mixed");
    let imported_name = paper::save_tip("Mixed", &mask).unwrap();
    paper::set_folder(None);
    paper::set_user_dir(None);
    std::fs::remove_dir_all(root).unwrap();
    assert_eq!(ink.len(), 1);
    assert_eq!(ink[0].alpha, [10]);
    assert_eq!(mixed.len(), 2);
    assert_eq!(mixed[1].alpha, [50]);
    assert_ne!(imported_name, "Mixed");
}
