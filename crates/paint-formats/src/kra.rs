//! Krita (`.kra`) — нативный импорт документа со слоями.
//!
//! `.kra` — zip-архив (нативный формат Krita): `mimetype` (`application/x-krita`),
//! `maindoc.xml` (дерево слоёв/групп/масок), файл тайлов на каждый paint-слой
//! (`VERSION 2`, тайлы 64×64, LZF-сжатие, byte-planes, порядок пикселя B,G,R,A),
//! `.defaultpixel`, `mergedimage.png` (flatten). Здесь читаются **настоящие слои**:
//! дерево из `maindoc.xml` + пиксели из тайлов (LZF и raw), группы, видимость,
//! непрозрачность, режим наложения и смещение слоя.
//!
//! Покрыты цветовые пространства 8 бит: `RGBA` (B,G,R,A → R,G,B,A) и оттенки
//! серого (`GRAYA`/`GRAY`/`GRAYA8`). Прочие (16/32-бит float, CMYK, LAB) и нерастровые
//! типы слоёв (векторный/фильтр/генератор/клон/файл) пока пропускаются с пометкой —
//! это отдельная большая работа. Маски пока не переносятся.

use paint_core::blend::BlendMode;
use paint_core::pixel::from_rgba8;
use paint_core::{Document, Layer};
use std::path::Path;

type Res<T> = Result<T, Box<dyn std::error::Error>>;

// --- LZF (liblzf) -----------------------------------------------------------

/// Декомпрессия LZF в ровно `expected` байт (алгоритм liblzf, как в Krita).
fn lzf_decompress(src: &[u8], expected: usize) -> Res<Vec<u8>> {
    let bad = || -> Box<dyn std::error::Error> { "повреждённые LZF-данные тайла".into() };
    let mut out = Vec::with_capacity(expected.min(1 << 26));
    let mut ip = 0;
    while ip < src.len() {
        let ctrl = usize::from(*src.get(ip).ok_or_else(bad)?);
        ip += 1;
        if ctrl < 32 {
            let len = ctrl + 1;
            let lit = src.get(ip..ip + len).ok_or_else(bad)?;
            if out.len() + len > expected {
                return Err(bad());
            }
            out.extend_from_slice(lit);
            ip += len;
        } else {
            let mut len = ctrl >> 5;
            if len == 7 {
                len += usize::from(*src.get(ip).ok_or_else(bad)?);
                ip += 1;
            }
            len += 2;
            let back = ((ctrl & 0x1f) << 8) + usize::from(*src.get(ip).ok_or_else(bad)?) + 1;
            ip += 1;
            let start = out.len().checked_sub(back).ok_or_else(bad)?;
            if out.len() + len > expected {
                return Err(bad());
            }
            // Обратная ссылка может перекрывать записываемые байты — копируем по байту.
            for i in start..start + len {
                let b = *out.get(i).ok_or_else(bad)?;
                out.push(b);
            }
        }
    }
    if out.len() != expected {
        return Err(format!("LZF-тайл: {} байт, ожидалось {expected}", out.len()).into());
    }
    Ok(out)
}

// --- Файл тайлов слоя -------------------------------------------------------

struct TileFile {
    tw: usize,
    th: usize,
    /// Байт на пиксель цветового пространства слоя.
    ps: usize,
    /// (x, y, данные тайла: флаг-байт + payload).
    tiles: Vec<(i32, i32, Vec<u8>)>,
}

fn parse_tiles(bytes: &[u8]) -> Res<TileFile> {
    // Заголовок — текстовые строки «КЛЮЧ ЧИСЛО» до строки тайлов «x,y,LZF,size».
    let mut tw = 0usize;
    let mut th = 0usize;
    let mut ps = 0usize;
    let mut count = None;
    let mut i = 0;
    // Версия 2: строки заголовка, затем записи тайлов.
    while i < bytes.len() {
        let nl = bytes[i..].iter().position(|&b| b == b'\n').map(|p| i + p).unwrap_or(bytes.len());
        let line = &bytes[i..nl];
        let s = String::from_utf8_lossy(line);
        let s = s.trim();
        if s.is_empty() {
            i = nl + 1;
            continue;
        }
        i = nl + 1;
        let mut it = s.split_whitespace();
        let key = it.next().unwrap_or("");
        let val = it.next().unwrap_or("0");
        match key {
            "TILEWIDTH" => tw = val.parse()?,
            "TILEHEIGHT" => th = val.parse()?,
            "PIXELSIZE" => ps = val.parse()?,
            "DATA" => { count = Some(val.parse::<usize>()?); break; }
            _ => {}
        }
    }
    if !(1..=64).contains(&tw) || !(1..=64).contains(&th) || !(1..=32).contains(&ps) {
        return Err("файл тайлов: нет заголовка VERSION 2".into());
    }
    let count = count.ok_or(".kra: отсутствует число тайлов DATA")?;
    let mut tiles = Vec::new();
    while i < bytes.len() && tiles.len() < count {
        let nl = bytes[i..].iter().position(|&b| b == b'\n').map(|p| i + p).unwrap_or(bytes.len());
        let head = String::from_utf8_lossy(&bytes[i..nl]).trim().to_string();
        i = nl + 1;
        if head.is_empty() {
            continue;
        }
        // «x,y,LZF,size»
        let mut f = head.split(',');
        let mut field = || f.next().map(str::trim).ok_or(".kra: неполный заголовок тайла");
        let x: i32 = field()?.parse()?;
        let y: i32 = field()?.parse()?;
        if field()? != "LZF" { return Err(".kra: неизвестный кодек тайла".into()); }
        let size: usize = field()?.parse()?;
        let data = bytes.get(i..).and_then(|s| s.get(..size)).ok_or("файл тайлов: обрезан тайл")?;
        i += size;
        tiles.push((x, y, data.to_vec()));
    }
    if tiles.len() != count { return Err(".kra: не все тайлы прочитаны".into()); }
    Ok(TileFile { tw, th, ps, tiles })
}

/// Декодировать один тайл в interleaved RGBA 8 бит (`tw*th*4` байт, R,G,B,A).
/// `None` — цветовое пространство не 8-битное (пропускаем тайл).
fn decode_tile_rgba(tf: &TileFile, data: &[u8]) -> Res<Option<Vec<u8>>> {
    let n = tf.tw * tf.th;
    let expected = n * tf.ps;
    let Some((&flag, payload)) = data.split_first() else {
        return Err("пустой тайл".into());
    };
    // Interleaved-байты в порядке каналов Krita (для RGBA это B,G,R,A).
    let mut inter = vec![0u8; expected];
    if flag == 1 {
        // LZF: byte-planes — байт k пикселя i лежит по индексу k*n + i.
        let planar = lzf_decompress(payload, expected)?;
        for k in 0..tf.ps {
            for p in 0..n {
                inter[p * tf.ps + k] = planar[k * n + p];
            }
        }
    } else {
        // Raw: уже interleaved.
        if flag != 0 { return Err(".kra: неизвестный флаг тайла".into()); }
        let src = payload.get(..expected).ok_or("короткий raw-тайл")?;
        inter[..src.len()].copy_from_slice(src);
    }
    // Приведение к RGBA 8 бит по размеру пикселя.
    Ok(match tf.ps {
        4 => {
            // RGBA (8 бит): Krita хранит B,G,R,A → меняем местами B и R.
            let mut out = vec![0u8; n * 4];
            for p in 0..n {
                let b = inter[p * 4];
                let g = inter[p * 4 + 1];
                let r = inter[p * 4 + 2];
                let a = inter[p * 4 + 3];
                out[p * 4] = r;
                out[p * 4 + 1] = g;
                out[p * 4 + 2] = b;
                out[p * 4 + 3] = a;
            }
            Some(out)
        }
        2 => {
            // GRAYA (8 бит): серый + альфа → R=G=B=серый.
            let mut out = vec![0u8; n * 4];
            for p in 0..n {
                let g = inter[p * 2];
                let a = inter[p * 2 + 1];
                out[p * 4] = g;
                out[p * 4 + 1] = g;
                out[p * 4 + 2] = g;
                out[p * 4 + 3] = a;
            }
            Some(out)
        }
        1 => {
            // GRAY (8 бит) или маска: серый, непрозрачный.
            let mut out = vec![0u8; n * 4];
            for p in 0..n {
                let g = inter[p];
                out[p * 4] = g;
                out[p * 4 + 1] = g;
                out[p * 4 + 2] = g;
                out[p * 4 + 3] = 255;
            }
            Some(out)
        }
        _ => None, // 16/32-бит и прочие — пока пропускаем.
    })
}

// --- Режимы наложения Krita -------------------------------------------------

fn kra_mode(op: &str) -> BlendMode {
    use BlendMode::*;
    match op {
        "normal" => Normal,
        "multiply" => Multiply,
        "screen" => Screen,
        "overlay" => Overlay,
        "darken" => Darken,
        "lighten" => Lighten,
        "color-dodge" | "dodge" => ColorDodge,
        "color-burn" | "burn" => ColorBurn,
        "linear-dodge" | "add" => LinearDodge,
        "linear-burn" => LinearBurn,
        "hard-light" => HardLight,
        "soft-light" => SoftLight,
        "difference" => Difference,
        "exclusion" => Exclusion,
        "subtract" => Subtract,
        "divides" | "divide" => Divide,
        "vivid-light" => VividLight,
        "linear-light" => LinearLight,
        "pin-light" => PinLight,
        "hard-mix" => HardMix,
        "darker-color" => DarkerColor,
        "lighter-color" => LighterColor,
        _ => Normal,
    }
}

// --- Дерево слоёв из maindoc.xml -------------------------------------------

fn parse_xml(s: &str) -> Res<roxmltree::Document<'_>> {
    // Krita записывает DOCTYPE DOC PUBLIC. Внешние ресурсы не загружаем.
    let options = roxmltree::ParsingOptions { allow_dtd: true, nodes_limit: 500_000, entity_resolver: None };
    Ok(roxmltree::Document::parse_with_options(s, options).map_err(|e| format!("maindoc.xml: {e}"))?)
}

/// Найти файл тайлов слоя: `<IMAGE name>/layers/<filename>` (имя папки — из атрибута).
fn layer_file<'a>(files: &'a [(String, Vec<u8>)], image_name: &str, filename: &str) -> Option<&'a [u8]> {
    let a = format!("{image_name}/layers/{filename}");
    let b = format!("layers/{filename}");
    files.iter().find(|(n, _)| *n == a).or_else(|| files.iter().find(|(n, _)| *n == b)).map(|(_, d)| d.as_slice())
}

struct Import<'a> {
    width: u32,
    height: u32,
    color_space: &'a str,
    filled_pixels: u64,
    raster_count: usize,
}

impl Import<'_> {
    fn fill(&mut self, layer: &mut Layer, rgba: [u8; 4]) -> Res<()> {
        if rgba[3] == 0 { return Ok(()); }
        self.filled_pixels += u64::from(self.width) * u64::from(self.height);
        if self.filled_pixels > 128 * 1024 * 1024 {
            return Err(".kra: слишком большой объём сплошных заливок".into());
        }
        let row = vec![from_rgba8(rgba); self.width as usize];
        for y in 0..self.height {
            layer.pixels.write_rect(0, y as i32, row.len(), 1, &row);
        }
        Ok(())
    }

    fn projection_background(&self, image: roxmltree::Node<'_, '_>) -> Option<[u8; 4]> {
        use base64::Engine;
        let data = image.children().find(|n| n.tag_name().name() == "ProjectionBackgroundColor")?.attribute("ColorData")?;
        let mut bytes = [0; 4];
        let len = base64::engine::general_purpose::STANDARD.decode_slice(data, &mut bytes).ok()?;
        match (self.color_space, &bytes[..len]) {
            ("RGBA" | "RGBA8", [b, g, r, a]) => Some([*r, *g, *b, *a]),
            ("GRAYA" | "GRAYA8", [g, a]) => Some([*g, *g, *g, *a]),
            _ => None,
        }
    }
}

fn read_layers(
    import: &mut Import<'_>,
    node: roxmltree::Node<'_, '_>,
    files: &[(String, Vec<u8>)],
    image_name: &str,
    out: &mut Vec<Layer>,
    skipped: &mut Vec<String>,
    depth: usize,
) -> Res<()> {
    if depth > 256 { return Err("maindoc.xml: слишком много вложенных групп".into()); }
    // В maindoc.xml слои идут сверху вниз; в GrazySAI стек — снизу вверх, поэтому реверс.
    for n in node.children().rev() {
        if n.tag_name().name() != "layer" && n.tag_name().name() != "layer-set" {
            continue;
        }
        let nodetype = n.attribute("nodetype").unwrap_or("paintlayer");
        let name = n.attribute("name").unwrap_or("").to_string();
        let visible = n.attribute("visible") != Some("0");
        let opacity = n.attribute("opacity").and_then(|v| v.parse::<f32>().ok()).map(|v| (v / 255.0).clamp(0.0, 1.0)).unwrap_or(1.0);
        let mode = kra_mode(n.attribute("compositeop").unwrap_or("normal"));
        let x0 = n.attribute("x").and_then(|v| v.parse::<i32>().ok()).unwrap_or(0);
        let y0 = n.attribute("y").and_then(|v| v.parse::<i32>().ok()).unwrap_or(0);

        if n.children().any(|c| c.tag_name().name() == "masks") {
            skipped.push(format!("{name} (masks)"));
        }
        let mut layer = match nodetype {
            "grouplayer" | "layer-set" => {
                let mut ch = Vec::new();
                if let Some(inner) = n.children().find(|c| c.tag_name().name() == "layers") {
                    read_layers(import, inner, files, image_name, &mut ch, skipped, depth + 1)?;
                }
                let mut f = Layer::folder(&name, ch);
                f.pass_through = n.attribute("passthrough") == Some("1");
                f
            }
            "paintlayer" => {
                let mut l = Layer::new(&name);
                match n.attribute("filename").and_then(|fn_| layer_file(files, image_name, fn_)) {
                    Some(data) => {
                        let tf = parse_tiles(data)?;
                        let space = n.attribute("colorspacename").unwrap_or(import.color_space);
                        if !matches!((space, tf.ps), ("RGBA" | "RGBA8", 4) | ("GRAYA" | "GRAYA8", 2) | ("GRAY" | "GRAY8", 1)) {
                            skipped.push(format!("{name} ({space})"));
                            continue;
                        }
                        import.raster_count += 1;
                        // Krita stores solid backgrounds as a default pixel with zero tiles.
                        // Explicit transparent pixels in a tile must overwrite this background.
                        let pixel_file = format!("{}.defaultpixel", n.attribute("filename").unwrap_or_default());
                        let default = match layer_file(files, image_name, &pixel_file) {
                            Some([b, g, r, a]) if tf.ps == 4 => [*r, *g, *b, *a],
                            Some([g, a]) if tf.ps == 2 => [*g, *g, *g, *a],
                            Some([g]) if tf.ps == 1 => [*g, *g, *g, 255],
                            _ => [0; 4],
                        };
                        import.fill(&mut l, default)?;
                        let tw = tf.tw as i32;
                        let th = tf.th as i32;
                        // ColorMap — разреженная тайловая карта 64×64 (как тайлы .kra):
                        // set сам создаёт тайлы, явный размер не нужен. Пиксель тайла
                        // (tx,ty) кладём в (x0+tx+px, y0+ty+py) — смещение узла Krita.
                        for (tx, ty, td) in &tf.tiles {
                            let x = x0.checked_add(*tx).ok_or(".kra: координата X вне диапазона")?;
                            let y = y0.checked_add(*ty).ok_or(".kra: координата Y вне диапазона")?;
                            if x.unsigned_abs() > 1 << 28 || y.unsigned_abs() > 1 << 28 {
                                return Err(".kra: тайл вне диапазона".into());
                            }
                            if let Some(rgba) = decode_tile_rgba(&tf, td)? {
                                for py in 0..th {
                                    for px in 0..tw {
                                        let o = ((py * tw + px) as usize) * 4;
                                        let a = rgba[o + 3];
                                        if a > 0 || default[3] != 0 {
                                            l.pixels.set(
                                                x + px,
                                                y + py,
                                                from_rgba8([rgba[o], rgba[o + 1], rgba[o + 2], a]),
                                            );
                                        }
                                    }
                                }
                            }
                        }
                    }
                    None => { skipped.push(name); continue; }
                }
                l
            }
            other => {
                skipped.push(format!("{name} ({other})"));
                continue;
            }
        };
        layer.name = name;
        layer.visible = visible;
        layer.opacity = opacity;
        layer.mode = mode;
        // Смещение слоя: Krita хранит x/y узла; пиксели уже сдвинут относительно (0,0)
        // габарита тайлов, поэтому перенос не требуется для типичного x0=y0=0.

        out.push(layer);
    }
    Ok(())
}

/// Открыть `.kra`: дерево слоёв из `maindoc.xml` + пиксели из тайлов каждого слоя.
pub fn load(path: &Path) -> Res<Document> {
    Ok(load_with_warnings(path)?.0)
}

pub fn load_with_warnings(path: &Path) -> Res<(Document, Vec<String>)> {
    load_bytes(&std::fs::read(path)?)
}

fn load_bytes(data: &[u8]) -> Res<(Document, Vec<String>)> {
    let files = crate::ora::unzip(data)?;
    let xml = &files
        .iter()
        .find(|(n, _)| n == "maindoc.xml")
        .ok_or(".kra: в архиве нет maindoc.xml")?
        .1;
    let tree = parse_xml(std::str::from_utf8(xml)?)?;
    let root = tree.root_element();
    let image = root
        .children()
        .find(|n| n.tag_name().name() == "IMAGE" || n.tag_name().name() == "image")
        .ok_or(".kra: в maindoc.xml нет <IMAGE>")?;
    let w: u32 = image.attribute("width").and_then(|v| v.parse().ok()).ok_or(".kra: нет ширины холста")?;
    let h: u32 = image.attribute("height").and_then(|v| v.parse().ok()).ok_or(".kra: нет высоты холста")?;
    if w == 0 || h == 0 {
        return Err(".kra: нулевой размер холста".into());
    }
    if w > 30_000 || h > 30_000 { return Err(".kra: размер холста превышает 30000".into()); }
    let mut import = Import { width: w, height: h, color_space: image.attribute("colorspacename").unwrap_or("RGBA"), filled_pixels: 0, raster_count: 0 };
    let image_name = image.attribute("name").unwrap_or("");
    let mut doc = Document::new(w, h);
    doc.layers.clear();
    let mut skipped: Vec<String> = Vec::new();
    if let Some(layers) = image.children().find(|c| c.tag_name().name() == "layers") {
        read_layers(&mut import, layers, &files, image_name, &mut doc.layers, &mut skipped, 0)?;
    }
    if let Some(dpi) = image.attribute("x-res").and_then(|v| v.parse::<f64>().ok()).filter(|d| *d > 0.0) {
        doc.resolution = (dpi / 2.54 * 65536.0).round() as u32;
    }
    let mut warnings = Vec::new();
    if !skipped.is_empty() {
        warnings.push(format!("Krita — пропущены: {}", skipped.join(", ")));
    }
    if import.raster_count == 0 {
        let png = files.iter().find(|(n, _)| n == "mergedimage.png")
            .ok_or(".kra: нет поддерживаемых слоёв или сведённого изображения")?;
        let (pw, ph, rgba) = paint_core::io::decode_png(&png.1)?;
        if (pw, ph) != (w, h) { return Err(".kra: размер сведения не совпадает с холстом".into()); }
        let resolution = doc.resolution;
        doc = Document::from_rgba(w, h, &rgba);
        doc.resolution = resolution;
        warnings.push("Krita — открыто сведение mergedimage.png без отдельных слоёв".into());
    } else if let Some(color) = import.projection_background(image).filter(|c| c[3] != 0) {
        // Сведение уже содержит фон. Для отдельных слоёв сохраняем его и при экспорте.
        let mut background = Layer::new("Background");
        import.fill(&mut background, color)?;
        doc.layers.insert(0, background);
    }
    doc.set_background(0, [255; 3]);
    Ok((doc, warnings))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// LZF только из литеральных прогонов (валидный вывод liblzf).
    fn lzf_literal(data: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        for run in data.chunks(32) {
            out.push((run.len() - 1) as u8);
            out.extend_from_slice(run);
        }
        out
    }

    #[test]
    fn lzf_literals_and_overlapping_references() {
        // Векторы из эталона craft-kra.
        assert_eq!(lzf_decompress(&[2, b'a', b'b', b'c', 0x80, 2], 9).unwrap(), b"abcabcabc");
        assert_eq!(lzf_decompress(&[0, b'x', 0xe0, 3, 0], 13).unwrap(), vec![b'x'; 13]);
        for bad in [&[0x20, 5][..], &[5, 1, 2], &[0xe0], &[2, 1, 2, 3, 0x20]] {
            assert!(lzf_decompress(bad, 64).is_err());
        }
    }

    /// Синтетический файл тайлов RGBA 8 бит: тайлы (x,y,interleaved BGRA), нечётные — LZF.
    fn tile_file_bgra(tiles: &[(i32, i32, Vec<u8>)]) -> Vec<u8> {
        let (tw, th) = (2usize, 2usize);
        let n = tw * th;
        let mut out = format!("VERSION 2\nTILEWIDTH {tw}\nTILEHEIGHT {th}\nPIXELSIZE 4\nDATA {}\n", tiles.len()).into_bytes();
        for (i, (x, y, px)) in tiles.iter().enumerate() {
            // px — interleaved BGRA (n*4 байт). Собрать byte-planes для LZF.
            let mut planar = vec![0u8; n * 4];
            for p in 0..n {
                for k in 0..4 {
                    planar[k * n + p] = px[p * 4 + k];
                }
            }
            let body: Vec<u8> = if i % 2 == 1 {
                [vec![1], lzf_literal(&planar)].concat()
            } else {
                [&[0][..], px].concat() // raw — уже interleaved
            };
            out.extend(format!("{x},{y},LZF,{}\n", body.len()).into_bytes());
            out.extend(body);
        }
        out
    }

    #[test]
    fn tile_decodes_bgra_to_rgba_lzf_and_raw() {
        // Один пиксель красный: BGRA = (0,0,255,255) → RGBA (255,0,0,255).
        let mut px = vec![0u8; 2 * 2 * 4];
        px[0..4].copy_from_slice(&[0, 0, 255, 255]); // B,G,R,A
        let tf = parse_tiles(&tile_file_bgra(&[(0, 0, px)])).unwrap();
        assert_eq!(tf.ps, 4);
        let rgba = decode_tile_rgba(&tf, &tf.tiles[0].2).unwrap().unwrap();
        assert_eq!(&rgba[0..4], &[255, 0, 0, 255]); // R,G,B,A
    }

    #[test]
    fn kra_mode_maps_krita_names() {
        assert!(matches!(kra_mode("multiply"), BlendMode::Multiply));
        assert!(matches!(kra_mode("screen"), BlendMode::Screen));
        assert!(matches!(kra_mode("hard-light"), BlendMode::HardLight));
        assert!(matches!(kra_mode("nonsense"), BlendMode::Normal));
    }

    #[test]
    fn parse_xml_reads_attributes_and_nesting() {
        let tree = parse_xml(r#"<?xml version="1.0"?><!DOCTYPE DOC><DOC syntaxVersion="2.0"><IMAGE name="i" width="4" height="3"><layers><layer name="L&amp;X" nodetype="paintlayer" filename="l"/></layers></IMAGE></DOC>"#).unwrap();
        let n = tree.root_element();
        assert_eq!(n.tag_name().name(), "DOC");
        let image = n.children().find(|c| c.tag_name().name() == "IMAGE").unwrap();
        assert_eq!(image.attribute("width"), Some("4"));
        let layers = image.children().find(|c| c.tag_name().name() == "layers").unwrap();
        let layer = layers.children().find(|c| c.tag_name().name() == "layer").unwrap();
        assert_eq!(layer.attribute("name"), Some("L&X"));
        assert_eq!(layer.attribute("filename"), Some("l"));
    }

    #[test]
    fn first_tile_can_have_a_negative_origin() {
        let data = tile_file_bgra(&[(-64, -128, vec![123; 16])]);
        let tf = parse_tiles(&data).unwrap();
        assert_eq!((tf.tiles[0].0, tf.tiles[0].1), (-64, -128));
        assert!(parse_tiles(&data[..data.len() - 1]).is_err());
        assert!(parse_tiles(b"VERSION 2\nTILEWIDTH 64\nTILEHEIGHT 64\nPIXELSIZE 4\n").is_err());
    }

    #[test]
    fn kra_default_pixel_fills_gaps_but_not_explicit_transparency() {
        use paint_core::pixel::to_rgba8;
        let xml = r#"<DOC><IMAGE name="i" width="3" height="2"><layers><layer filename="l" nodetype="paintlayer"/></layers></IMAGE></DOC>"#;
        let kra = crate::ora::zip(&[
            ("maindoc.xml".into(), xml.as_bytes().to_vec()),
            ("i/layers/l".into(), tile_file_bgra(&[(0, 0, vec![0; 16])])),
            ("i/layers/l.defaultpixel".into(), vec![1, 0, 20, 255]),
        ]);
        let (doc, warnings) = load_bytes(&kra).unwrap();
        assert!(warnings.is_empty());
        let pix = &doc.layers[0].pixels;
        assert_eq!(to_rgba8(pix.get(2, 1)), [20, 0, 1, 255]);
        assert_eq!(to_rgba8(pix.get(0, 0))[3], 0);
        assert_eq!(to_rgba8(pix.get(3, 1))[3], 0);
    }

    #[test]
    fn kra_projection_background_is_applied_once() {
        for (data, alpha) in [("ESM5/w==", 255), ("ESM5gA==", 128)] {
            let xml = format!(r#"<DOC><IMAGE name="i" width="1" height="1"><layers><layer filename="l" nodetype="paintlayer"/></layers><ProjectionBackgroundColor ColorData="{data}"/></IMAGE></DOC>"#);
            let kra = crate::ora::zip(&[
                ("maindoc.xml".into(), xml.into_bytes()),
                ("i/layers/l".into(), tile_file_bgra(&[(0, 0, vec![0; 16])])),
            ]);
            let (doc, _) = load_bytes(&kra).unwrap();
            assert_eq!(doc.flatten(), [57, 35, 17, alpha]);
            assert_eq!(doc.flatten_clear(), doc.flatten());
        }
    }

    #[test]
    fn unsupported_kra_uses_merged_image_and_reports_loss() {
        let xml = r#"<DOC><IMAGE name="i" width="1" height="1"><layers><layer name="shape" nodetype="shapelayer"/></layers><ProjectionBackgroundColor ColorData="ESM5gA=="/></IMAGE></DOC>"#;
        let mut files = vec![("maindoc.xml".into(), xml.as_bytes().to_vec())];
        assert!(load_bytes(&crate::ora::zip(&files)).is_err());
        files.push(("mergedimage.png".into(), paint_core::io::encode_png(1, 1, &[20, 0, 1, 255]).unwrap()));
        let (doc, warnings) = load_bytes(&crate::ora::zip(&files)).unwrap();
        assert!(warnings.iter().any(|w| w.contains("shape")));
        assert_eq!(doc.flatten(), [20, 0, 1, 255]);
        files[1].1 = paint_core::io::encode_png(1, 1, &[255, 0, 0, 128]).unwrap();
        let (doc, _) = load_bytes(&crate::ora::zip(&files)).unwrap();
        assert_eq!(doc.flatten(), [255, 0, 0, 128]);
        for name in ["test.kra", "test.KRA"] {
            assert!(crate::convert::can_read(Path::new(name)));
            assert!(crate::preview::supported(Path::new(name)));
        }
    }

    #[test]
    fn kra_xml_names_and_layer_paths() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE DOC PUBLIC '-//KDE//DTD krita 2.0//EN' 'http://www.calligra.org/DTD/krita-2.0.dtd'>
<DOC xmlns="http://www.calligra.org/DTD/krita">
  <IMAGE name="&#x41F;роект" width="2" height="2">
    <layers><layer name="A > B &amp; C" nodetype="grouplayer">
      <layers><layer name='&#1057;лой&#10;1' filename="layer1"/></layers>
    </layer></layers>
  </IMAGE>
</DOC>"#;
        let kra = crate::ora::zip(&[
            ("maindoc.xml".into(), xml.as_bytes().to_vec()),
            ("Проект/layers/layer1".into(), tile_file_bgra(&[(0, 0, vec![255; 16])])),
        ]);
        let (doc, warnings) = load_bytes(&kra).unwrap();
        assert!(warnings.is_empty());
        assert_eq!(doc.layers[0].name, "A > B & C");
        let layer = doc.layer(&[0, 0]).unwrap();
        assert_eq!(layer.name, "Слой\n1");
        assert_eq!(paint_core::pixel::to_rgba8(layer.pixels.get(0, 0)), [255; 4]);
    }

    #[test]
    fn kra_load_builds_layers_from_tiles() {
        use paint_core::pixel::to_rgba8;
        // Слой 2×2, пиксель (0,0) красный (BGRA = 0,0,255,255).
        let mut px = vec![0u8; 2 * 2 * 4];
        px[0..4].copy_from_slice(&[0, 0, 255, 255]);
        px[4..8].copy_from_slice(&[0, 0, 255, 128]);
        let tile_bytes = tile_file_bgra(&[(0, 0, px)]);
        let maindoc = "<?xml version=\"1.0\"?><DOC syntaxVersion=\"2.0\"><IMAGE name=\"img\" width=\"2\" height=\"2\" colorspacename=\"RGBA\" x-res=\"300\" y-res=\"300\"><layers><layer name=\"L1\" filename=\"layer1\" nodetype=\"paintlayer\" compositeop=\"multiply\" opacity=\"255\" visible=\"1\" x=\"0\" y=\"0\" colorspacename=\"RGBA\"/></layers></IMAGE></DOC>";
        let kra = crate::ora::zip(&[
            ("mimetype".to_string(), b"application/x-krita".to_vec()),
            ("maindoc.xml".to_string(), maindoc.as_bytes().to_vec()),
            ("img/layers/layer1".to_string(), tile_bytes),
        ]);
        let (doc, warnings) = load_bytes(&kra).unwrap();
        assert!(warnings.is_empty());
        assert_eq!(doc.width, 2);
        assert_eq!(doc.height, 2);
        assert_eq!(doc.layers.len(), 1);
        assert_eq!(doc.layers[0].name, "L1");
        assert_eq!(&doc.flatten()[4..12], &[255, 0, 0, 128, 0, 0, 0, 0]);
        assert!(matches!(doc.layers[0].mode, BlendMode::Multiply));
        // Пиксель (0,0) — красный (непрозрачный, to_rgba8 безопасен).
        assert_eq!(to_rgba8(doc.layers[0].pixels.get(0, 0)), [255, 0, 0, 255]);
    }
}