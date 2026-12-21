//! Палитры других программ: GIMP (`.gpl`, текст) и Krita (`.kpl`, zip с `colorset.xml`).
//! Читаются цвета RGB с именами; остальное (группы, раскладка, другие цветовые пространства) —
//! пропускается.

use std::path::Path;

type Res<T> = Result<T, Box<dyn std::error::Error>>;

/// Палитра: имя и цвета (RGB 0..255, имя цвета).
#[derive(Debug, Default, PartialEq)]
pub struct Palette {
    pub name: String,
    pub colors: Vec<([u8; 3], String)>,
}

/// Открыть `.gpl` или `.kpl` по расширению.
pub fn load(path: &Path) -> Res<Palette> {
    let ext = path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    let data = std::fs::read(path)?;
    let mut p = match ext.as_str() {
        "gpl" => parse_gpl(&String::from_utf8_lossy(&data))?,
        "kpl" => parse_kpl(&data)?,
        _ => return Err("палитра: нужен файл .gpl или .kpl".into()),
    };
    if p.name.is_empty() {
        p.name = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    }
    Ok(p)
}

/// GIMP: первая строка `GIMP Palette`, затем `Name:`/`Columns:`, комментарии `#`, строки
/// `R G B имя`.
pub fn parse_gpl(text: &str) -> Res<Palette> {
    let mut lines = text.lines();
    if !lines.next().is_some_and(|l| l.trim_start_matches('\u{feff}').trim() == "GIMP Palette") {
        return Err("палитра GIMP: нет заголовка «GIMP Palette»".into());
    }
    let mut p = Palette::default();
    for l in lines {
        let t = l.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        if let Some(n) = t.strip_prefix("Name:") {
            p.name = n.trim().to_string();
            continue;
        }
        if t.starts_with("Columns:") {
            continue;
        }
        let mut it = t.split_whitespace();
        let mut rgb = [0u8; 3];
        let mut ok = true;
        for c in &mut rgb {
            match it.next().and_then(|v| v.parse::<u8>().ok()) {
                Some(v) => *c = v,
                None => ok = false,
            }
        }
        if ok {
            p.colors.push((rgb, it.collect::<Vec<_>>().join(" ")));
        }
    }
    Ok(p)
}

/// Krita stores RGB entries inside colorset.xml, including entries nested in groups.
pub fn parse_kpl(data: &[u8]) -> Res<Palette> {
    let files = crate::ora::unzip_selected(data, |n| n == "colorset.xml", 32 << 20)?;
    let [(_, xml)] = files.as_slice() else { return Err("файл повреждён".into()) };
    let text = std::str::from_utf8(xml)?;
    // Accept an empty ColorSet declaration without enabling custom entities.
    let mut declarations = text.match_indices("<!DOCTYPE");
    let simple = declarations.next().is_some_and(|(i, _)| text[i..].starts_with("<!DOCTYPE ColorSet>"))
        && declarations.next().is_none();
    let options = roxmltree::ParsingOptions { allow_dtd: simple, nodes_limit: 500_000, ..Default::default() };
    let doc = roxmltree::Document::parse_with_options(text, options)?;
    let root = doc.root_element();
    if !root.has_tag_name("ColorSet") { return Err("файл повреждён".into()); }
    let mut p = Palette { name: root.attribute("name").unwrap_or_default().to_owned(), colors: Vec::new() };
    for entry in root.descendants().filter(|n| n.has_tag_name("ColorSetEntry")) {
        let Some(rgb) = entry.children().find(|n| n.has_tag_name("RGB")) else { continue };
        let channel = |key: &str| {
            let v = rgb.attribute(key)?.parse::<f32>().ok()?;
            (0.0..=1.0).contains(&v).then(|| (v * 255.0).round() as u8)
        };
        if let (Some(r), Some(g), Some(b)) = (channel("r"), channel("g"), channel("b")) {
            p.colors.push(([r, g, b], entry.attribute("name").unwrap_or_default().to_owned()));
        }
    }
    Ok(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gimp_palette() {
        let p = parse_gpl("GIMP Palette\nName: Тест\nColumns: 4\n# комментарий\n255   0   0\tКрасный\n  0 128 255 Синий цвет\n\n1 2\n").unwrap();
        assert_eq!(p.name, "Тест");
        assert_eq!(p.colors, vec![([255, 0, 0], "Красный".to_string()), ([0, 128, 255], "Синий цвет".to_string())]);
        assert!(parse_gpl("не палитра").is_err());
    }

    #[test]
    fn krita_ignores_comments_and_rejects_broken_xml() {
        let parse = |text: &str| parse_kpl(&crate::ora::zip(&[("colorset.xml".into(), text.as_bytes().to_vec())]));
        let p = parse(r#"<ColorSet name='A &amp; B'>
            <!-- <ColorSetEntry><RGB r="1" g="1" b="1"/></ColorSetEntry> -->
            <Group><ColorSetEntry name='Blue'><RGB
                r='0' g='0.5' b='1'/></ColorSetEntry></Group>
            <ColorSetEntry><RGB r="NaN" g="0" b="1"/></ColorSetEntry>
            <ColorSetEntry><CMYK/></ColorSetEntry>
        </ColorSet>"#).unwrap();
        assert_eq!(p.name, "A & B");
        assert_eq!(p.colors, vec![([0, 128, 255], "Blue".into())]);
        assert!(parse("<ColorSet><ColorSetEntry><RGB r='1' g='1' b='1'/>").is_err());
        assert!(parse("<Other/>").is_err());
        assert!(parse("<!DOCTYPE ColorSet><ColorSet/>").is_ok());
        assert!(parse("<!DOCTYPE ColorSet [<!ENTITY x 'text'>]><ColorSet/>").is_err());
    }

    #[test]
    fn krita_palette() {
        let xml = r#"<?xml version="1.0"?><ColorSet name="Набор" columns="8" version="1.0"><ColorSetEntry name="Красный" spot="false" bitdepth="U8"><RGB r="1" g="0" b="0" space="sRGB-elle-V2-srgbtrc.icc"/><Position row="0" column="0"/></ColorSetEntry><ColorSetEntry name="Серый" bitdepth="U8"><RGB r="0.5" g="0.5" b="0.5"/></ColorSetEntry><ColorSetEntry name="CMYK"><CMYK c="1" m="0" y="0" k="0"/></ColorSetEntry></ColorSet>"#;
        // zip из одного несжатого файла
        let mut z = Vec::new();
        let name = b"colorset.xml";
        let crc = {
            let mut c = !0u32;
            for &b in xml.as_bytes() {
                c ^= b as u32;
                for _ in 0..8 {
                    c = if c & 1 != 0 { (c >> 1) ^ 0xEDB8_8320 } else { c >> 1 };
                }
            }
            !c
        };
        let n = xml.len() as u32;
        z.extend(b"PK\x03\x04\x14\0\0\0\0\0\0\0\0\0");
        z.extend(crc.to_le_bytes());
        z.extend(n.to_le_bytes());
        z.extend(n.to_le_bytes());
        z.extend((name.len() as u16).to_le_bytes());
        z.extend(0u16.to_le_bytes());
        z.extend(name);
        z.extend(xml.as_bytes());
        let cd = z.len() as u32;
        z.extend(b"PK\x01\x02\x14\0\x14\0\0\0\0\0\0\0\0\0");
        z.extend(crc.to_le_bytes());
        z.extend(n.to_le_bytes());
        z.extend(n.to_le_bytes());
        z.extend((name.len() as u16).to_le_bytes());
        z.extend([0u8; 12]);
        z.extend(0u32.to_le_bytes());
        z.extend(name);
        let cd_len = z.len() as u32 - cd;
        z.extend(b"PK\x05\x06\0\0\0\0\x01\0\x01\0");
        z.extend(cd_len.to_le_bytes());
        z.extend(cd.to_le_bytes());
        z.extend(0u16.to_le_bytes());
        let p = parse_kpl(&z).unwrap();
        assert_eq!(p.name, "Набор");
        assert_eq!(p.colors, vec![([255, 0, 0], "Красный".to_string()), ([128, 128, 128], "Серый".to_string())]);
    }
}
