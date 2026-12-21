//! PSD: сохранить и прочитать обратно; папки, имена, режимы, видимость.

use paint_core::blend::BlendMode;
use paint_core::pixel::from_rgba8;
use paint_core::{Document, Layer};

fn sample() -> Document {
    let mut doc = Document::new(64, 40);
    doc.layers[0].name = "Фон слой".into();
    for y in 0..40 {
        for x in 0..64 {
            doc.layers[0].pixels.set(x, y, from_rgba8([200, 220, 240, 255]));
        }
    }
    let mut a = Layer::new("Линии");
    for x in 5..50 {
        a.pixels.set(x, 10, from_rgba8([10, 20, 30, 200]));
    }
    a.mode = BlendMode::Multiply;
    a.opacity = 0.5;
    let mut b = Layer::new("Внутри");
    b.pixels.set(30, 30, from_rgba8([255, 0, 0, 255]));
    b.visible = false;
    let mut folder = Layer::folder("Папка", vec![b]);
    folder.pass_through = true;
    doc.layers.push(a);
    doc.layers.push(folder);
    doc
}

#[test]
fn psd_round_trip_keeps_layers_and_picture() {
    let doc = sample();
    let dir = std::env::temp_dir().join(format!("grazysai-psd-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("проба.psd");
    paint_formats::psd::save(&doc, &path).unwrap();
    let back = paint_formats::psd::load(&path).unwrap();
    assert_eq!((back.width, back.height), (64, 40));
    let names: Vec<&str> = back.layers.iter().map(|l| l.name.as_str()).collect();
    assert_eq!(names, ["Фон слой", "Линии", "Папка"]);
    assert_eq!(back.layers[1].mode, BlendMode::Multiply);
    assert!((back.layers[1].opacity - 0.5).abs() < 0.01);
    let f = &back.layers[2];
    assert!(f.pass_through);
    let inner = &f.children.as_ref().unwrap()[0];
    assert_eq!(inner.name, "Внутри");
    assert!(!inner.visible);
    // внутри 15 бит на канал, в PSD — 8: допустима разница в 1 уровень
    let worst = back.flatten().iter().zip(doc.flatten()).map(|(a, b)| (*a as i32 - b as i32).abs()).max().unwrap();
    assert!(worst <= 1, "наибольшая разница {worst}");
    if let Ok(keep) = std::env::var("PSD_KEEP") {
        std::fs::copy(&path, keep).unwrap();
    }
    std::fs::remove_dir_all(dir).ok();
}

/// PSB (большой документ): версия 2 в заголовке, длины по 8 байт — слои и картинка те же, что
/// у PSD; один и тот же документ читается обратно одинаково из обоих форматов.
#[test]
fn psb_round_trip_matches_psd() {
    let doc = sample();
    let dir = std::env::temp_dir().join(format!("grazysai-psb-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (psd, psb) = (dir.join("проба.psd"), dir.join("проба.psb"));
    paint_formats::psd::save(&doc, &psd).unwrap();
    paint_formats::psd::save_psb(&doc, &psb).unwrap();
    let raw = std::fs::read(&psb).unwrap();
    assert_eq!(&raw[..6], b"8BPS\0\x02", "версия PSB");
    let (a, b) = (paint_formats::psd::load(&psd).unwrap(), paint_formats::psd::load(&psb).unwrap());
    let names = |d: &Document| d.layers.iter().map(|l| l.name.clone()).collect::<Vec<_>>();
    assert_eq!(names(&a), names(&b));
    assert_eq!(b.layers[1].mode, BlendMode::Multiply);
    assert!(b.layers[2].pass_through);
    assert_eq!(a.flatten(), b.flatten());
    if let Ok(keep) = std::env::var("PSB_KEEP") {
        std::fs::copy(&psb, keep).unwrap();
    }
    std::fs::remove_dir_all(dir).ok();
}

/// Маска слоя уходит в PSD (канал −2 на весь холст) и читается обратно; сведение то же.
#[test]
fn psd_keeps_layer_mask() {
    let mut doc = Document::new(48, 32);
    for y in 0..32 {
        for x in 0..48 {
            doc.layers[0].pixels.set(x, y, from_rgba8([40, 90, 200, 255]));
        }
    }
    let mut hide = paint_core::tile::MaskMap::new();
    for y in 0..32 {
        for x in 0..24 {
            hide.set(x, y, 0x4000);
        }
        hide.set(30, y, 0x2000);
    }
    doc.layers[0].mask = Some(paint_core::layer::LayerMask { hide, flags: [1, 1, 1, 0] });
    let dir = std::env::temp_dir().join(format!("grazysai-psdmask-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("маска.psd");
    paint_formats::psd::save(&doc, &path).unwrap();
    let back = paint_formats::psd::load(&path).unwrap();
    let m = &back.layers[0].mask.as_ref().expect("маска прочитана").hide;
    assert_eq!((m.get(5, 5), m.get(40, 5)), (0x4000, 0));
    assert!((m.get(30, 7) as i32 - 0x2000).abs() <= 0x4000 / 255 + 1, "{}", m.get(30, 7));
    let worst = back.flatten().iter().zip(doc.flatten()).map(|(a, b)| (*a as i32 - b as i32).abs()).max().unwrap();
    assert!(worst <= 2, "наибольшая разница {worst}");
    if let Ok(keep) = std::env::var("PSD_MASK_KEEP") {
        std::fs::copy(&path, keep).unwrap();
    }
    std::fs::remove_dir_all(dir).ok();
}

/// PSD, записанный другой программой (photocraft-cli): слои и папка читаются.
#[test]
fn reads_psd_written_by_another_program() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data");
    let doc = paint_formats::psd::load(&dir.join("photocraft-layers.psd")).unwrap();
    let names: Vec<&str> = doc.layers.iter().map(|l| l.name.as_str()).collect();
    assert_eq!(names, ["Фон слой", "Линии", "Папка"]);
    assert_eq!(doc.layers[1].mode, BlendMode::Multiply);
    assert!(doc.layers[2].children.as_ref().is_some_and(|c| c[0].name == "Внутри" && !c[0].visible));
    let want = sample().flatten();
    let worst = doc.flatten().iter().zip(want).map(|(a, b)| (*a as i32 - b as i32).abs()).max().unwrap();
    assert!(worst <= 1, "наибольшая разница {worst}");
    // однослойный PSD из PNG
    let flat = paint_formats::psd::load(&dir.join("photocraft-flat.psd")).unwrap();
    assert_eq!((flat.width, flat.height), (360, 256));
    assert!(!flat.layers.is_empty());
}

/// PSD из Krita 5.2.9 (8 и 16 бит): слои, маска прозрачности, папка с умножением; сведение
/// сверяется с картинкой, которую сохранила сама Krita (скрипт `make_psd.py` навыка krita).
#[test]
fn reads_krita_psd_with_mask_and_16_bits() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data");
    for bits in [8, 16] {
        let doc = paint_formats::psd::load(&dir.join(format!("krita-probe-{bits}.psd"))).unwrap();
        let top = doc.layers.iter().find(|l| l.name == "top").expect("слой top");
        assert!(top.mask.is_some(), "{bits} бит: маска слоя не прочитана");
        let (w, h, want) = paint_core::io::load_png(&dir.join(format!("krita-probe-{bits}.png"))).unwrap();
        assert_eq!((w, h), (doc.width, doc.height));
        let got = doc.flatten();
        // 16 бит у Krita по умолчанию — линейный профиль: цвета переводятся в sRGB, но слои Krita
        // смешивает в линейном свете, а GrazySAI (как SAI) — в sRGB; поэтому для 16 бит сверяются
        // точки вне полупрозрачного слоя top (8..48 × 8..38)
        let skip = |i: usize| bits == 16 && (8..48).contains(&(i / 4 % w as usize)) && (8..38).contains(&(i / 4 / w as usize));
        let worst = got.iter().zip(&want).enumerate().filter(|(i, _)| !skip(*i)).map(|(_, (a, b))| (*a as i32 - *b as i32).abs()).max().unwrap();
        assert!(worst <= 2, "{bits} бит: наибольшая разница {worst}");
    }
}

/// 16 бит на канал: в заголовке глубина 16, пиксели слоёв (15 бит внутри) возвращаются без потерь
/// 8-битного PSD — плавный переход тоньше 1/255 сохраняется; маска и PSB — тоже.
#[test]
fn psd_16_bit_keeps_fine_steps() {
    let mut doc = sample();
    // переход, который в 8 битах слился бы в один уровень
    for x in 0..64 {
        doc.layers[0].pixels.set(x, 0, [16000 + x as u16 * 3, 8000, 4000, paint_core::pixel::ONE as u16]);
    }
    let mut hide = paint_core::tile::MaskMap::new();
    hide.set(3, 3, 0x1234);
    doc.layers[1].mask = Some(paint_core::layer::LayerMask { hide, flags: [1, 1, 1, 0] });
    let dir = std::env::temp_dir().join(format!("grazysai-psd16-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for big in [false, true] {
        let path = dir.join(if big { "16.psb" } else { "16.psd" });
        paint_formats::psd::save_with(&doc, &path, paint_formats::psd::SaveOptions { big, deep: true, exact: false }).unwrap();
        let raw = std::fs::read(&path).unwrap();
        assert_eq!(u16::from_be_bytes([raw[22], raw[23]]), 16, "глубина в заголовке");
        let back = paint_formats::psd::load(&path).unwrap();
        for x in 0..64 {
            let (a, b) = (back.layers[0].pixels.get(x, 0), doc.layers[0].pixels.get(x, 0));
            assert!((a[0] as i32 - b[0] as i32).abs() <= 1, "x={x}: {a:?} против {b:?}");
        }
        let m = back.layers[1].mask.as_ref().expect("маска").hide.get(3, 3);
        assert!((m as i32 - 0x1234).abs() <= 1, "маска {m:#x}");
        let worst = back.flatten().iter().zip(doc.flatten()).map(|(a, b)| (*a as i32 - b as i32).abs()).max().unwrap();
        assert!(worst <= 1, "сведение: {worst}");
        if let Ok(keep) = std::env::var("PSD16_KEEP") {
            std::fs::copy(&path, format!("{keep}.{}", if big { "psb" } else { "psd" })).unwrap();
        }
    }
    std::fs::remove_dir_all(dir).ok();
}

/// «Сохранить вид точно»: слой «Сияние» (режима нет в PSD) пишется обычным слоем с готовым
/// результатом — PSD сводится так же, как исходник; без этого вид заметно другой.
#[test]
fn psd_exact_look_keeps_sai_modes() {
    let mut doc = Document::new(32, 16);
    for y in 0..16 {
        for x in 0..32 {
            doc.layers[0].pixels.set(x, y, from_rgba8([(x * 8) as u8, 90, 160, 255]));
        }
    }
    let mut glow = Layer::new("Сияние");
    for y in 2..14 {
        for x in 4..28 {
            glow.pixels.set(x, y, from_rgba8([200, 120, 40, if x < 10 { 120 } else { 255 }]));
        }
    }
    glow.mode = BlendMode::Shine;
    glow.opacity = 0.6;
    doc.layers.push(glow);
    let mut top = Layer::new("Сверху");
    top.pixels.set(20, 8, from_rgba8([0, 0, 0, 255]));
    doc.layers.push(top);
    let dir = std::env::temp_dir().join(format!("grazysai-psdexact-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let worst = |exact: bool| {
        let path = dir.join(format!("{exact}.psd"));
        paint_formats::psd::save_with(&doc, &path, paint_formats::psd::SaveOptions { exact, ..Default::default() }).unwrap();
        let back = paint_formats::psd::load(&path).unwrap();
        assert_eq!(back.layers.len(), 3, "слои на месте");
        back.flatten().iter().zip(doc.flatten()).map(|(a, b)| (*a as i32 - b as i32).abs()).max().unwrap()
    };
    let (exact, plain) = (worst(true), worst(false));
    assert!(exact <= 1, "точный вид: {exact}");
    assert!(plain > 4, "без точного вида разница должна быть видна: {plain}");
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn folder_mask_survives_resave() {
    use paint_formats::psd::{load, save_with, SaveOptions};
    let dir = std::env::temp_dir().join(format!("grazysai-folder-mask-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for big in [false, true] {
        for deep in [false, true] {
            let path = dir.join(if big { "group.psb" } else { "group.psd" });
            let mut doc = Document::new(17, 11);
            let mut ink = Layer::new("Ink");
            ink.pixels.set(16, 10, from_rgba8([255, 0, 0, 255]));
            let mut folder = Layer::folder("Group", vec![ink]);
            folder.pass_through = big;
            let mut hide = paint_core::tile::MaskMap::new();
            hide.set(16, 10, 0x4000);
            folder.mask = Some(paint_core::layer::LayerMask { hide, flags: [1, 1, 1, 0] });
            doc.layers.push(folder);
            for expected in [0x4000, 0x2000] {
                doc.layers[1].mask.as_mut().unwrap().hide.set(16, 10, expected);
                let before = doc.flatten();
                save_with(&doc, &path, SaveOptions { big, deep, exact: false }).unwrap();
                doc = load(&path).unwrap();
                let group = &doc.layers[1];
                assert_eq!(group.pass_through, big);
                assert!(group.children.as_ref().unwrap()[0].mask.is_none());
                let mask = &group.mask.as_ref().expect("missing group mask").hide;
                assert!(mask.get(16, 10).abs_diff(expected) <= 65);
                assert_eq!(mask.get(0, 0), 0);
                assert!(before.iter().zip(doc.flatten()).all(|(a, b)| a.abs_diff(b) <= 1));
            }
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn resolution_survives_psd_and_psb_resave() {
    use paint_formats::psd::{load, save_with, SaveOptions};
    let dir = std::env::temp_dir().join(format!("grazysai-psd-dpi-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for big in [false, true] {
        for deep in [false, true] {
            let path = dir.join(if big { "dpi.psb" } else { "dpi.psd" });
            let mut doc = Document::new(17, 11);
            for dpi in [300.0_f64, 150.5] {
                let resolution = (dpi / 2.54 * 65536.0).round() as u32;
                doc.resolution = resolution;
                save_with(&doc, &path, SaveOptions { big, deep, exact: false }).unwrap();
                doc = load(&path).unwrap();
                assert_eq!(doc.resolution, resolution);
                let raw = std::fs::read(&path).unwrap();
                let pos = raw.windows(6).position(|w| w == b"8BIM\x03\xed").unwrap();
                for offset in [12, 20] {
                    let fixed = u32::from_be_bytes(raw[pos + offset..pos + offset + 4].try_into().unwrap());
                    assert!(fixed.abs_diff((dpi * 65536.0) as u32) <= 1);
                }
            }
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn exact_export_applies_ancestor_masks_once() {
    use paint_formats::psd::{load, save_with, SaveOptions};
    let mut doc = Document::new(4, 1);
    let mut light = Layer::new("Glow");
    light.mode = BlendMode::Shine;
    for x in 0..4 {
        doc.layers[0].pixels.set(x, 0, from_rgba8([40, 60, 80, 255]));
        light.pixels.set(x, 0, from_rgba8([160, 120, 100, 255]));
    }
    let mut own_mask = paint_core::tile::MaskMap::new();
    own_mask.set(0, 0, 0x2000);
    light.mask = Some(paint_core::layer::LayerMask { hide: own_mask, flags: [1, 1, 1, 0] });
    for x in [1, 2] {
        let mut hide = paint_core::tile::MaskMap::new();
        hide.set(x, 0, 0x2000);
        hide.set(3, 0, 0x2000);
        light = Layer::folder("Through", vec![light]);
        light.mask = Some(paint_core::layer::LayerMask { hide, flags: [1, 1, 1, 0] });
        light.pass_through = true;
    }
    doc.layers.push(light);
    let before = doc.flatten();
    assert_eq!([before[0], before[4], before[8], before[12]], [120, 120, 120, 80]);
    let dir = std::env::temp_dir().join(format!("gs-exact-mask-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let sai = dir.join("source.sai2");
    paint_formats::sai2_write::save(&doc, &sai).unwrap();
    let source = paint_formats::sai2_doc::load(&sai).unwrap().document;
    assert_eq!(source.flatten(), before);
    for big in [false, true] {
        for deep in [false, true] {
            let path = dir.join(if big { "out.psb" } else { "out.psd" });
            save_with(&doc, &path, SaveOptions { big, deep, exact: true }).unwrap();
            let back = load(&path).unwrap();
            let after = back.flatten();
            assert!(before.iter().zip(&after).all(|(a, b)| a.abs_diff(*b) <= 1),
                "big={big} deep={deep}: {before:?} -> {after:?}");
            for group in [&back.layers[1], back.layer(&[1, 0]).unwrap()] {
                assert!(group.pass_through && group.mask.is_some());
            }
        }
    }
    assert_eq!(doc.flatten(), before);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn exact_export_does_not_composite_translucent_backdrop_twice() {
    use paint_formats::psd::{load, save_with, SaveOptions};
    let mut doc = Document::new(5, 1);
    let mut light = Layer::new("Light");
    light.mode = BlendMode::Shine;
    light.opacity = 0.5;
    let mut hide = paint_core::tile::MaskMap::new();
    hide.set(2, 0, 0x2000);
    hide.set(3, 0, 0x4000);
    light.mask = Some(paint_core::layer::LayerMask { hide, flags: [1, 1, 1, 0] });
    for x in 0..5 {
        doc.layers[0].pixels.set(x, 0, from_rgba8([60, 80, 100, if x == 0 { 0 } else { 128 }]));
        light.pixels.set(x, 0, from_rgba8([90, 60, 30, 128]));
    }
    light.pixels.set(4, 0, from_rgba8([255, 255, 255, 128]));
    doc.layers.push(light);
    let dir = std::env::temp_dir().join(format!("gs-alpha-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for opacity in [0.5, 0.0] {
        doc.layers[1].opacity = opacity;
        let before = doc.flatten_clear();
        for big in [false, true] {
            for deep in [false, true] {
                let path = dir.join(if big { "out.psb" } else { "out.psd" });
                save_with(&doc, &path, SaveOptions { big, deep, exact: true }).unwrap();
                let back = load(&path).unwrap();
                let after = back.flatten_clear();
                assert_eq!(back.layers.len(), 2);
                for i in 0..5 {
                    let a = i * 4 + 3;
                    assert!(before[a].abs_diff(after[a]) <= 1, "alpha at {i}: {before:?} -> {after:?}");
                }
                assert!(before[..16].iter().zip(&after).all(|(a, b)| a.abs_diff(*b) <= 1));
            }
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn exact_export_preserves_clipping_chain_on_translucent_base() {
    use paint_formats::psd::{load, save_with, SaveOptions};
    let mut doc = Document::new(4, 1);
    let mut base = Layer::new("Base");
    base.opacity = 0.8;
    base.mode = BlendMode::Multiply;
    let mut tint = Layer::new("Tint");
    tint.clipping = true;
    let mut light = Layer::new("Light");
    light.clipping = true;
    light.mode = BlendMode::Shine;
    light.opacity = 0.5;
    let mut hide = paint_core::tile::MaskMap::new();
    hide.set(2, 0, 0x2000);
    base.mask = Some(paint_core::layer::LayerMask { hide, flags: [1, 1, 1, 0] });
    for x in 0..4 {
        doc.layers[0].pixels.set(x, 0, from_rgba8([110, 80, 200, 100]));
        if x != 3 { base.pixels.set(x, 0, from_rgba8([100, 40, 120, 128])); }
        tint.pixels.set(x, 0, from_rgba8([20, 120, 220, 64]));
        light.pixels.set(x, 0, from_rgba8([255, 100, 60, 180]));
    }
    doc.layers.extend([base, tint, light]);
    let before = doc.flatten_clear();
    let dir = std::env::temp_dir().join(format!("gs-exact-clip-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for big in [false, true] {
        for deep in [false, true] {
            let path = dir.join(if big { "out.psb" } else { "out.psd" });
            save_with(&doc, &path, SaveOptions { big, deep, exact: true }).unwrap();
            let mut back = load(&path).unwrap();
            let after = back.flatten_clear();
            assert!(before.iter().zip(&after).all(|(a, b)| a.abs_diff(*b) <= 1), "{before:?} -> {after:?}");
            assert!(back.layers[2].clipping && back.layers[3].clipping);
            assert!(back.layers[3].pixels.get(3, 0)[3] > 0);
            let moved = back.layers[1].pixels.get(0, 0);
            back.layers[1].pixels = Default::default();
            assert_eq!(back.flatten_clear(), [110, 80, 200, 100].repeat(4));
            back.layers[1].pixels.set(3, 0, moved);
            assert_ne!(&back.flatten_clear()[12..], &[110, 80, 200, 100]);
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
}
