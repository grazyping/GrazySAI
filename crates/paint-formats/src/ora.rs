//! OpenRaster (`.ora`) — открытый формат со слоями (Krita, GIMP, MyPaint): zip-архив с
//! `mimetype`, `stack.xml`, PNG каждого слоя, сведённой картинкой и миниатюрой.
//!
//! Пишется: слои и папки (имя, видимость, непрозрачность, режим `composite-op`, положение),
//! «насквозь» у папки — `isolation="auto"`. Прикрепление в OpenRaster не описано: слой с ним
//! получает свой признак `grazysai:clipping` (его читает только GrazySAI), а при обычном режиме —
//! ещё и `svg:src-atop`, чтобы в других программах выглядел так же. Маска растрового слоя применяется к альфе PNG.
//! Маска папки — верхний слой svg:dst-out в изолированной группе. Для сквозной папки
//! восстанавливаем режим по своему атрибуту: иначе стирание затронуло бы внешний фон.
//! В других редакторах смешивание такой группы с фоном может отличаться.
//! Отдельные маски растровых слоёв, бумага, эффекты и кривые
//! в OpenRaster не попадают (слой пишется пикселями).

use paint_core::blend::BlendMode;
use paint_core::pixel::from_rgba8;
use paint_core::{Document, Layer};
use std::path::Path;

type Res<T> = Result<T, Box<dyn std::error::Error>>;

fn op_of(mode: BlendMode) -> &'static str {
    use BlendMode::*;
    match mode {
        Normal => "svg:src-over",
        Multiply => "svg:multiply",
        Screen => "svg:screen",
        Overlay => "svg:overlay",
        Darken => "svg:darken",
        Lighten => "svg:lighten",
        ColorDodge | Dodge => "svg:color-dodge",
        ColorBurn | Burn => "svg:color-burn",
        LinearDodge | Shine => "svg:plus",
        HardLight => "svg:hard-light",
        SoftLight => "svg:soft-light",
        Difference => "svg:difference",
        // не из стандарта OpenRaster — имена Krita
        LinearBurn | Shade => "krita:linear_burn",
        Exclusion => "krita:exclusion",
        Subtract => "krita:subtract",
        Divide => "krita:divide",
        DarkerColor => "krita:darker color",
        LighterColor => "krita:lighter color",
        VividLight | BurnDodge => "krita:vivid_light",
        LinearLight | ShadeShine => "krita:linear light",
        PinLight => "krita:pin_light",
        HardMix => "krita:hard mix",
    }
}

fn mode_of(op: &str) -> BlendMode {
    use BlendMode::*;
    BlendMode::ALL.into_iter().find(|m| op_of(*m) == op && !matches!(m, Dodge | Burn | Shine | Shade | BurnDodge | ShadeShine)).unwrap_or(match op {
        "krita:linear_dodge" | "krita:add" => LinearDodge,
        _ => Normal,
    })
}

// --- zip: запись без сжатия (PNG уже сжаты), чтение — без сжатия и Deflate ---

fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (i, t) in table.iter_mut().enumerate() {
        let mut c = i as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
        }
        *t = c;
    }
    !data.iter().fold(!0u32, |c, &b| table[((c ^ b as u32) & 0xff) as usize] ^ (c >> 8))
}

pub(crate) fn zip(entries: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, data) in entries {
        let offset = out.len() as u32;
        let crc = crc32(data);
        let head = |sig: u32| {
            let mut h = Vec::new();
            h.extend(sig.to_le_bytes());
            if sig == 0x0201_4b50 {
                h.extend(20u16.to_le_bytes());
            }
            h.extend(20u16.to_le_bytes());
            h.extend(0x0800u16.to_le_bytes()); // имена в UTF-8
            h.extend(0u16.to_le_bytes()); // без сжатия
            h.extend([0u8; 4]); // время и дата
            h.extend(crc.to_le_bytes());
            h.extend((data.len() as u32).to_le_bytes());
            h.extend((data.len() as u32).to_le_bytes());
            h.extend((name.len() as u16).to_le_bytes());
            h.extend(0u16.to_le_bytes());
            h
        };
        out.extend(head(0x0403_4b50));
        out.extend(name.as_bytes());
        out.extend(data);
        let mut c = head(0x0201_4b50);
        c.extend([0u8; 6]); // комментарий, диск, внутренние атрибуты
        c.extend(0u32.to_le_bytes());
        c.extend(offset.to_le_bytes());
        c.extend(name.as_bytes());
        central.extend(c);
    }
    let start = out.len() as u32;
    out.extend(&central);
    out.extend(0x0605_4b50u32.to_le_bytes());
    out.extend([0u8; 4]);
    out.extend((entries.len() as u16).to_le_bytes());
    out.extend((entries.len() as u16).to_le_bytes());
    out.extend((central.len() as u32).to_le_bytes());
    out.extend(start.to_le_bytes());
    out.extend(0u16.to_le_bytes());
    out
}

pub(crate) fn unzip(d: &[u8]) -> Res<Vec<(String, Vec<u8>)>> {
    unzip_selected(d, |_| true, usize::MAX)
}

pub(crate) fn unzip_selected(d: &[u8], include: impl Fn(&str) -> bool, mut remaining: usize) -> Res<Vec<(String, Vec<u8>)>> {
    let u16_at = |i: usize| -> Res<usize> { Ok(u16::from_le_bytes(d.get(i..i + 2).ok_or("zip: обрезан")?.try_into()?) as usize) };
    let u32_at = |i: usize| -> Res<usize> { Ok(u32::from_le_bytes(d.get(i..i + 4).ok_or("zip: обрезан")?.try_into()?) as usize) };
    let end = (0..d.len().saturating_sub(21)).rev().find(|&i| d[i..].starts_with(&[0x50, 0x4b, 5, 6])).ok_or("не zip")?;
    let (count, mut p) = (u16_at(end + 10)?, u32_at(end + 16)?);
    let mut out = Vec::new();
    for _ in 0..count {
        if u32_at(p)? != 0x0201_4b50 {
            return Err("zip: испорчено оглавление".into());
        }
        let (method, csize, nlen, xlen, clen, local) = (u16_at(p + 10)?, u32_at(p + 20)?, u16_at(p + 28)?, u16_at(p + 30)?, u16_at(p + 32)?, u32_at(p + 42)?);
        let name = String::from_utf8_lossy(d.get(p + 46..p + 46 + nlen).ok_or("zip: обрезан")?).into_owned();
        p += 46 + nlen + xlen + clen;
        if !include(&name) { continue; }
        let data_at = local + 30 + u16_at(local + 26)? + u16_at(local + 28)?;
        let raw = d.get(data_at..data_at + csize).ok_or("zip: обрезан")?;
        let data = match method {
            0 if raw.len() > remaining => return Err("zip: слишком много данных".into()),
            0 => raw.to_vec(),
            8 => miniz_oxide::inflate::decompress_to_vec_with_limit(raw, remaining).map_err(|e| format!("zip: {e:?}"))?,
            m => return Err(format!("zip: сжатие {m} не поддержано").into()),
        };
        remaining -= data.len();
        out.push((name, data));
    }
    Ok(out)
}

// --- запись ---

fn esc(s: &str) -> Res<String> {
    if !s.chars().all(|c| matches!(c, '\t' | '\n' | '\r' | ' '..='\u{d7ff}' | '\u{e000}'..='\u{fffd}' | '\u{10000}'..)) {
        return Err("stack.xml: недопустимый символ в имени слоя".into());
    }
    Ok(s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
        .replace('\n', "&#10;").replace('\r', "&#13;").replace('\t', "&#9;"))
}

const NS: &str = "https://github.com/grazyping/GrazySAI";

fn write_folder_mask(mask: &paint_core::tile::MaskMap, files: &mut Vec<(String, Vec<u8>)>) -> Res<String> {
    let Some((x, y, right, bottom)) = paint_core::selection::mask_bounds(mask) else { return Ok(String::new()) };
    let (w, h) = (right.abs_diff(x), bottom.abs_diff(y));
    if u64::from(w) * u64::from(h) > paint_core::document::MAX_FLAT {
        return Err("ORA: слишком большая маска папки".into());
    }
    let mut rgba = vec![0; w as usize * h as usize * 4];
    for (i, px) in rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let hidden = mask.get(x + (i % w as usize) as i32, y + (i / w as usize) as i32);
        // dst-out умножает уже сведённую группу на (1 - альфа).
        px[3] = ((u32::from(hidden.min(0x4000)) * 255 + 0x1fff) >> 14) as u8;
    }
    let src = format!("data/mask{}.png", files.len());
    files.push((src.clone(), paint_core::io::encode_png(w, h, &rgba)?));
    Ok(format!("<layer name=\"Mask\" composite-op=\"svg:dst-out\" grazysai:folder-mask=\"true\" src=\"{src}\" x=\"{x}\" y=\"{y}\"/>\n"))
}

fn write_stack(layers: &[Layer], depth: usize, xml: &mut String, files: &mut Vec<(String, Vec<u8>)>) -> Res<()> {
    if depth > 257 { return Err("stack.xml: слишком много вложенных групп".into()); }
    let pad = " ".repeat(depth + 1);
    // в OpenRaster первый — верхний, у нас первый — нижний
    for l in layers.iter().rev() {
        let common = format!(
            "name=\"{}\" visibility=\"{}\" opacity=\"{:.3}\"",
            esc(&l.name)?,
            if l.visible { "visible" } else { "hidden" },
            l.opacity.clamp(0.0, 1.0)
        );
        let op = if l.clipping && l.mode == BlendMode::Normal { "svg:src-atop" } else { op_of(l.mode) };
        let clip = if l.clipping { " grazysai:clipping=\"true\"" } else { "" };
        match &l.children {
            Some(ch) => {
                let mask = match &l.mask {
                    Some(m) => write_folder_mask(&m.hide, files)?,
                    None => String::new(),
                };
                let iso = if l.pass_through && mask.is_empty() { "auto" } else { "isolate" };
                let pass = if l.pass_through && !mask.is_empty() { " grazysai:pass-through=\"true\"" } else { "" };
                xml.push_str(&format!("{pad}<stack {common} composite-op=\"{op}\" isolation=\"{iso}\"{clip}{pass}>\n"));
                if !mask.is_empty() { xml.push_str(&format!("{pad} {mask}")); }
                write_stack(ch, depth + 1, xml, files)?;
                xml.push_str(&format!("{pad}</stack>\n"));
            }
            None => {
                let (x, y, w, h, mut rgba) = crate::psd::layer_rgba(&l.pixels);
                // PNG хранит прямую альфу. Координаты маски заданы относительно холста.
                if let Some(mask) = &l.mask {
                    for (i, pixel) in rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                        let hidden = mask.hide.get(x + (i % w) as i32, y + (i / w) as i32);
                        let visible = 0x4000 - u32::from(hidden.min(0x4000));
                        pixel[3] = ((u32::from(pixel[3]) * visible + 0x2000) >> 14) as u8;
                        if pixel[3] == 0 {
                            pixel.fill(0);
                        }
                    }
                }
                let src = format!("data/layer{}.png", files.len());
                let png = if w == 0 { paint_core::io::encode_png(1, 1, &[0; 4])? } else { paint_core::io::encode_png(w as u32, h as u32, &rgba)? };
                files.push((src.clone(), png));
                xml.push_str(&format!("{pad}<layer {common} composite-op=\"{op}\" src=\"{src}\" x=\"{x}\" y=\"{y}\"{clip}/>\n"));
            }
        }
    }
    Ok(())
}

/// Сохранить в OpenRaster.
pub fn save(doc: &Document, path: &Path) -> Res<()> {
    if doc.width == 0 || doc.height == 0 { return Err("ORA: пустой размер холста".into()); }
    let mut files = Vec::new();
    let dpi = doc.resolution as f64 / 65536.0 * 2.54;
    let mut xml = format!(
        "<?xml version='1.0' encoding='UTF-8'?>\n<image version=\"0.0.5\" w=\"{}\" h=\"{}\" xres=\"{:.0}\" yres=\"{:.0}\" xmlns:grazysai=\"https://github.com/grazyping/GrazySAI\">\n <stack>\n",
        doc.width, doc.height, dpi, dpi
    );
    write_stack(&doc.layers, 1, &mut xml, &mut files)?;
    xml.push_str(" </stack>\n</image>\n");
    let flat = doc.flatten();
    // миниатюра — не больше 256 по большей стороне
    let k = (doc.width.max(doc.height) as f64 / 256.0).max(1.0);
    let (tw, th) = (((doc.width as f64 / k).round() as u32).max(1), ((doc.height as f64 / k).round() as u32).max(1));
    let mut thumb = Vec::with_capacity((tw * th * 4) as usize);
    for y in 0..th {
        for x in 0..tw {
            let sx = ((x as f64 + 0.5) * k) as usize;
            let sy = ((y as f64 + 0.5) * k) as usize;
            let i = (sy.min(doc.height as usize - 1) * doc.width as usize + sx.min(doc.width as usize - 1)) * 4;
            thumb.extend_from_slice(&flat[i..i + 4]);
        }
    }
    let mut entries = vec![("mimetype".to_string(), b"image/openraster".to_vec()), ("stack.xml".to_string(), xml.into_bytes())];
    entries.extend(files);
    entries.push(("mergedimage.png".to_string(), paint_core::io::encode_png(doc.width, doc.height, &flat)?));
    entries.push(("Thumbnails/thumbnail.png".to_string(), paint_core::io::encode_png(tw, th, &thumb)?));
    paint_core::io::write_atomic(path, &zip(&entries))?;
    Ok(())
}

// --- чтение ---

fn read_stack(node: roxmltree::Node<'_, '_>, files: &[(String, Vec<u8>)], out: &mut Vec<Layer>, depth: usize) -> Res<Option<paint_core::layer::LayerMask>> {
    let mut folder_mask = None;
    if depth > 256 { return Err("stack.xml: слишком много вложенных групп".into()); }
    for n in node.children().rev().filter(|n| n.is_element()) {
        let mut layer = match n.tag_name().name() {
            "stack" => {
                let mut ch = Vec::new();
                let mask = read_stack(n, files, &mut ch, depth + 1)?;
                let mut f = Layer::folder("", ch);
                f.pass_through = n.attribute("isolation") == Some("auto")
                    || (mask.is_some() && n.attribute((NS, "pass-through")) == Some("true"));
                f.mask = mask;
                f
            }
            "layer" => {
                let mut l = Layer::new("");
                let src = n.attribute("src").filter(|v| !v.trim().is_empty()).ok_or("stack.xml: у слоя нет src")?;
                let data = &files.iter().find(|(name, _)| name == src).ok_or_else(|| format!("нет {src}"))?.1;
                let (w, h, rgba) = paint_core::io::decode_png(data)?;
                let offset = |axis: &str, extent: u32| -> Res<i32> {
                    let start = n.attribute(axis).unwrap_or("0").trim().parse::<i32>()
                        .map_err(|_| format!("stack.xml: неверная координата {axis} слоя {src}"))?;
                    if i64::from(start) + i64::from(extent) > i64::from(i32::MAX) {
                        return Err(format!("stack.xml: слой {src} выходит за диапазон координат {axis}").into());
                    }
                    Ok(start)
                };
                let (x0, y0) = (offset("x", w)?, offset("y", h)?);
                // Krita при перезаписи удаляет собственные атрибуты GrazySAI.
                // Только верхний стирающий слой изолированной группы действует
                // на всю папку, не затрагивая внешний фон.
                let marked = n.attribute((NS, "folder-mask")) == Some("true");
                let top = depth > 0 && node.first_element_child() == Some(n);
                let group_eraser = top && node.attribute("isolation") == Some("isolate")
                    && n.attribute("visibility") != Some("hidden");
                if (marked || group_eraser) && n.attribute("composite-op") == Some("svg:dst-out") {
                    if !top {
                        return Err("stack.xml: неверное положение маски папки".into());
                    }
                    let mut hide = paint_core::tile::MaskMap::new();
                    let opacity = n.attribute("opacity").unwrap_or("1").parse::<f32>()?.clamp(0.0, 1.0);
                    if n.attribute("visibility") == Some("hidden") { continue; }
                    for (i, p) in rgba.as_chunks::<4>().0.iter().enumerate() {
                        if p[3] != 0 {
                            let x = x0 + (i % w as usize) as i32;
                            let y = y0 + (i / w as usize) as i32;
                            hide.set(x, y, (f32::from(p[3]) * opacity * 16384.0 / 255.0).round() as u16);
                        }
                    }
                    folder_mask = Some(paint_core::layer::LayerMask { hide, flags: [1, 1, 1, 0] });
                    continue;
                }
                for (i, p) in rgba.as_chunks::<4>().0.iter().enumerate() {
                    if p[3] > 0 {
                        let x = x0 + (i % w as usize) as i32;
                        let y = y0 + (i / w as usize) as i32;
                        l.pixels.set(x, y, from_rgba8([p[0], p[1], p[2], p[3]]));
                    }
                }
                l
            }
            _ => continue,
        };
        layer.name = n.attribute("name").unwrap_or("").to_string();
        layer.visible = n.attribute("visibility") != Some("hidden");
        layer.opacity = n.attribute("opacity").and_then(|v| v.parse().ok()).unwrap_or(1.0f32).clamp(0.0, 1.0);
        let op = n.attribute("composite-op").unwrap_or("svg:src-over");
        layer.clipping = n.attribute((NS, "clipping")) == Some("true") || op == "svg:src-atop";
        layer.mode = mode_of(op);
        out.push(layer);
    }
    Ok(folder_mask)
}

/// Миниатюра OpenRaster (`Thumbnails/thumbnail.png`, иначе `mergedimage.png`).
pub fn thumbnail(path: &Path) -> Res<(u32, u32, Vec<u8>)> {
    // При просмотре каталога не распаковываем все слои ради одного PNG.
    let archive = std::fs::read(path)?;
    for name in ["Thumbnails/thumbnail.png", "preview.png", "mergedimage.png"] {
        if let Some((_, png)) = unzip_selected(&archive, |n| n == name, 64 << 20)?.first() {
            return paint_core::io::decode_png(png);
        }
    }
    Err("в архиве нет миниатюры".into())
}

/// Открыть OpenRaster.
pub fn load(path: &Path) -> Res<Document> {
    let files = unzip(&std::fs::read(path)?)?;
    let xml = &files.iter().find(|(n, _)| n == "stack.xml").ok_or("в архиве нет stack.xml")?.1;
    let options = roxmltree::ParsingOptions { nodes_limit: 500_000, ..Default::default() };
    let tree = roxmltree::Document::parse_with_options(std::str::from_utf8(xml)?, options)?;
    let image = tree.root_element();
    if !image.has_tag_name("image") { return Err("stack.xml: нет <image>".into()); }
    let w: u32 = image.attribute("w").and_then(|v| v.parse().ok()).ok_or("stack.xml: нет ширины")?;
    let h: u32 = image.attribute("h").and_then(|v| v.parse().ok()).ok_or("stack.xml: нет высоты")?;
    if w == 0 || h == 0 { return Err("stack.xml: пустой размер холста".into()); }
    let mut doc = Document::new(w, h);
    doc.layers.clear();
    let root = image.children().find(|n| n.has_tag_name("stack")).ok_or("stack.xml: нет <stack>")?;
    read_stack(root, &files, &mut doc.layers, 0)?;
    if let Some(dpi) = image.attribute("xres").and_then(|v| v.parse::<f64>().ok()).filter(|d| *d > 0.0) {
        doc.resolution = (dpi / 2.54 * 65536.0).round() as u32;
    }
    if doc.layers.is_empty() {
        doc.layers.push(Layer::new("Слой 1"));
    }
    Ok(doc)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ora_invalid_layer_and_canvas() {
        let path = std::env::temp_dir().join(format!("gs-ora-invalid-{}.ora", std::process::id()));
        let png = paint_core::io::encode_png(2, 1, &[11, 22, 33, 255, 44, 55, 66, 255]).unwrap();
        let read = |size: &str, attrs: &str| {
            let xml = format!("<image {size}><stack><layer src='a.png'/><stack><layer {attrs}/></stack></stack></image>");
            std::fs::write(&path, zip(&[
                ("stack.xml".into(), xml.into_bytes()), ("a.png".into(), png.clone()),
            ])).unwrap();
            load(&path)
        };
        let size = "w='1' h='2'";
        let doc = read(size, "src='a.png' x='-1' y='1'").unwrap();
        let ink = doc.layer(&[0, 0]).unwrap();
        assert_eq!(paint_core::pixel::to_rgba8(ink.pixels.get(0, 1)), [44, 55, 66, 255]);
        for attrs in ["", "src=''", "src='missing.png'", "src='a.png' x='bad'", "src='a.png' x='2147483647'"] {
            assert!(read(size, attrs).is_err(), "accepted layer [{attrs}]");
        }
        for size in ["w='0' h='1'", "w='1' h='0'"] {
            assert!(read(size, "src='a.png'").is_err(), "accepted {size}");
        }
        let before = std::fs::read(&path).unwrap();
        assert!(save(&Document::new(0, 2), &path).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), before);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn ora_xml_names_survive_external_attributes_and_resave() {
        let path = std::env::temp_dir().join(format!("gs-ora-xml-{}.ora", std::process::id()));
        let xml = r#"<image w="3" h="2" xmlns:gs="https://github.com/grazyping/GrazySAI">
            <stack><!-- sample > ignored -->
              <stack name="A > B &amp; C">
                <layer name='&#x41F;&#1086;&#10;Ink&#9;&quot;1&quot;&#13;' src="a.png"
                       gs:clipping="true" composite-op="svg:multiply"/>
              </stack>
            </stack></image>"#;
        let png = paint_core::io::encode_png(1, 1, &[11, 22, 33, 255]).unwrap();
        let write = |s: &str| std::fs::write(&path, zip(&[
            ("stack.xml".into(), s.as_bytes().to_vec()), ("a.png".into(), png.clone()),
        ])).unwrap();
        write(xml);
        for _ in 0..2 {
            let doc = load(&path).unwrap();
            assert_eq!(doc.layers[0].name, "A > B & C");
            let ink = doc.layer(&[0, 0]).unwrap();
            assert_eq!(ink.name, "По\nInk\t\"1\"\r");
            assert!(ink.clipping);
            assert_eq!(ink.mode, BlendMode::Multiply);
            assert_eq!(paint_core::pixel::to_rgba8(ink.pixels.get(0, 0)), [11, 22, 33, 255]);
            save(&doc, &path).unwrap();
        }
        let mut invalid = load(&path).unwrap();
        invalid.layers[0].name.push('\0');
        let before = std::fs::read(&path).unwrap();
        assert!(save(&invalid, &path).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), before);
        write(&xml.replace("</image>", "</stack>"));
        assert!(load(&path).is_err());
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn ora_krita_resave_keeps_group_eraser_without_custom_attributes() {
        let path = std::env::temp_dir().join(format!("gs-ora-krita-{}.ora", std::process::id()));
        let xml = r#"<image w="3" h="1"><stack>
            <stack isolation="isolate" name="Group">
                <layer name="Стирание" src="erase.png" composite-op="svg:dst-out" x="1"/>
                <layer name="Red" src="red.png"/>
                <layer name="Blue" src="blue.png"/>
            </stack>
        </stack></image>"#;
        let write = |xml: &str| {
            let png = paint_core::io::encode_png;
            std::fs::write(&path, zip(&[
                ("stack.xml".into(), xml.as_bytes().to_vec()),
                ("erase.png".into(), png(2, 1, &[0, 0, 0, 127, 0, 0, 0, 255]).unwrap()),
                ("red.png".into(), png(3, 1, &[255, 0, 0, 255].repeat(3)).unwrap()),
                ("blue.png".into(), png(3, 1, &[0, 0, 255, 255].repeat(3)).unwrap()),
            ])).unwrap();
        };
        write(xml);
        let doc = load(&path).unwrap();
        assert_eq!(doc.flatten_clear(), [255, 0, 0, 255, 255, 0, 0, 128, 0, 0, 0, 0]);
        assert_eq!(doc.layers[0].children.as_ref().unwrap().len(), 2);
        write(&xml.replace("x=\"1\"", "x=\"1\" opacity=\"0.5\""));
        let half = load(&path).unwrap();
        assert_eq!(&half.flatten_clear()[8..], &[255, 0, 0, 128]);
        write(&xml.replace("svg:dst-out", "svg:src-over"));
        let normal = load(&path).unwrap();
        assert!(normal.layers[0].mask.is_none());
        assert_eq!(&normal.flatten_clear()[8..], &[0, 0, 0, 255]);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn ora_folder_mask_applies_after_compositing_overlapping_children() {
        let mut doc = Document::new(3, 1);
        let mut bottom = Layer::new("Blue");
        let mut top = Layer::new("Red");
        for x in 0..3 {
            bottom.pixels.set(x, 0, from_rgba8([0, 0, 255, 255]));
            top.pixels.set(x, 0, from_rgba8([255, 0, 0, 255]));
        }
        let mut folder = Layer::folder("Group", vec![bottom, top]);
        let mut hide = paint_core::tile::MaskMap::new();
        hide.set(1, 0, 0x2000);
        hide.set(2, 0, 0x4000);
        folder.mask = Some(paint_core::layer::LayerMask { hide, flags: [1, 1, 1, 0] });
        doc.layers = vec![folder];
        let path = std::env::temp_dir().join(format!("gs-ora-folder-{}.ora", std::process::id()));
        let before = doc.flatten_clear();
        assert_eq!(before, [255, 0, 0, 255, 255, 0, 0, 128, 0, 0, 0, 0]);
        for pass in [false, true] {
            doc.layers[0].pass_through = pass;
            save(&doc, &path).unwrap();
            let back = load(&path).unwrap();
            assert_eq!(back.flatten_clear(), before);
            assert_eq!(back.layers[0].pass_through, pass);
            assert!(back.layers[0].mask.is_some());
            assert_eq!(back.layers[0].children.as_ref().unwrap().len(), 2);
            save(&back, &path).unwrap();
            assert_eq!(load(&path).unwrap().flatten_clear(), before);
        }
        std::fs::remove_file(path).unwrap();
        assert_eq!(doc.flatten_clear(), before);
    }

    #[test]
    fn ora_applies_raster_mask_at_layer_offset() {
        let mut doc = Document::new(65, 39);
        let mut ink = Layer::new("Ink");
        for x in 62..=64 {
            ink.pixels.set(x, 38, from_rgba8([255, 0, 0, 200]));
        }
        let mut hide = paint_core::tile::MaskMap::new();
        hide.set(63, 38, 0x2000);
        hide.set(64, 38, 0x4000);
        ink.mask = Some(paint_core::layer::LayerMask { hide, flags: [1, 1, 1, 0] });
        doc.layers = vec![Layer::folder("Group", vec![ink])];
        let path = std::env::temp_dir().join(format!("grazysai-mask-{}.ora", std::process::id()));
        let before = doc.flatten();
        save(&doc, &path).unwrap();
        let back = load(&path).unwrap();
        assert_eq!(doc.flatten(), before);
        let source = &doc.layers[0].children.as_ref().unwrap()[0];
        assert!(source.mask.is_some());
        assert_eq!(source.pixels.get(64, 38), source.pixels.get(62, 38));
        let pixels = &back.layers[0].children.as_ref().unwrap()[0].pixels;
        for (x, alpha) in [(62, 200), (63, 100), (64, 0)] {
            assert_eq!(paint_core::pixel::to_rgba8(pixels.get(x, 38))[3], alpha);
        }
        save(&back, &path).unwrap();
        assert_eq!(load(&path).unwrap().flatten(), before);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn ora_round_trip_keeps_tree_and_picture() {
        let mut doc = Document::new(48, 32);
        doc.layers[0].name = "Фон & <низ>".into();
        for y in 0..32 {
            for x in 0..48 {
                doc.layers[0].pixels.set(x, y, from_rgba8([200, 210, 230, 255]));
            }
        }
        let mut a = Layer::new("Линии");
        for x in 5..40 {
            a.pixels.set(x, 9, from_rgba8([10, 20, 30, 200]));
        }
        a.mode = BlendMode::Multiply;
        a.opacity = 0.5;
        let mut c = Layer::new("Тень");
        c.pixels.set(7, 9, from_rgba8([255, 0, 0, 255]));
        c.clipping = true;
        let mut b = Layer::new("Внутри");
        b.pixels.set(30, 20, from_rgba8([0, 255, 0, 255]));
        b.visible = false;
        let mut f = Layer::folder("Папка", vec![b]);
        f.pass_through = true;
        doc.layers.extend([a, c, f]);
        let dir = std::env::temp_dir().join(format!("grazysai-ora-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("проба.ora");
        save(&doc, &p).unwrap();
        let back = load(&p).unwrap();
        let names: Vec<&str> = back.layers.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(names, ["Фон & <низ>", "Линии", "Тень", "Папка"]);
        assert_eq!(back.layers[1].mode, BlendMode::Multiply);
        assert!((back.layers[1].opacity - 0.5).abs() < 0.01);
        assert!(back.layers[2].clipping);
        assert!(back.layers[3].pass_through);
        assert!(!back.layers[3].children.as_ref().unwrap()[0].visible);
        let worst = back.flatten().iter().zip(doc.flatten()).map(|(a, b)| (*a as i32 - b as i32).abs()).max().unwrap();
        assert!(worst <= 1, "наибольшая разница {worst}");
        if let Ok(keep) = std::env::var("ORA_KEEP") {
            std::fs::copy(&p, keep).unwrap();
        }
        std::fs::remove_dir_all(dir).ok();
    }
}
