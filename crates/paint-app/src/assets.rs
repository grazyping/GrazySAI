//! «Менеджер ресурсов» (Asset Manager, SAI 2 2020+): свои бумаги слоя, формы кисти, текстуры
//! кисти, отпечатки (и формы россыпи), черновики — файлами в своей папке программы; наборы
//! образцов — в настройках. Ресурс можно сделать из слоя: «чёрное на белом», «белое на чёрном»
//! или по прозрачности слоя, отпечаток — ещё и в цвете (ARGB), как в окне «New … » SAI.

use crate::i18n::{tr, trf};
use std::path::PathBuf;

/// Вид ресурса-файла: папка в своей папке программы и расширение.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Paper,
    Form,
    Texture,
    Tip,
    Scratch,
}

impl Kind {
    pub const ALL: [Kind; 5] = [Kind::Paper, Kind::Form, Kind::Texture, Kind::Tip, Kind::Scratch];

    pub fn dir(self) -> &'static str {
        match self {
            Kind::Paper => "papertex",
            Kind::Form => "blotmap",
            Kind::Texture => "brushtex",
            Kind::Tip => "tips",
            Kind::Scratch => "scratch",
        }
    }

    fn ext(self) -> &'static str {
        match self {
            Kind::Tip | Kind::Scratch => "png",
            _ => "bmp",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Kind::Paper => "Бумага слоя",
            Kind::Form => "Формы кисти",
            Kind::Texture => "Текстуры кисти",
            Kind::Tip => "Отпечатки и формы россыпи",
            Kind::Scratch => "Черновики",
        }
    }

    pub fn path(self, name: &str) -> Option<PathBuf> {
        let dir = paint_core::paper::user_dir(self.dir())?;
        let lookup = if self.ext() == "bmp" { paint_core::paper::bmp_path } else { paint_core::paper::png_path };
        Some(lookup(&dir, name).unwrap_or_else(|| dir.join(format!("{name}.{}", self.ext()))))
    }

    /// Свои ресурсы этого вида (в своей папке программы), по алфавиту; у отпечатков — без
    /// следующих картинок набора (`имя.2.png`).
    pub fn items(self) -> Vec<String> {
        let Some(dir) = paint_core::paper::user_dir(self.dir()) else { return Vec::new() };
        let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
        let mut out: Vec<String> = rd
            .flatten()
            .filter_map(|e| {
                let p = e.path();
                (p.extension().is_some_and(|x| x.eq_ignore_ascii_case(self.ext())) && p.is_file()).then(|| p.file_stem()?.to_str().map(str::to_string)).flatten()
            })
            .filter(|n| !(self == Kind::Tip && n.rsplit_once('.').is_some_and(|(_, k)| k.parse::<u32>().is_ok())))
            .collect();
        out.sort();
        out.dedup();
        out.sort_by_cached_key(|n| n.to_lowercase());
        out
    }
}

/// Как понимать картинку слоя при создании ресурса.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ImageType {
    /// Чёрное на белом: тёмное — краска.
    BlackOnWhite,
    /// Белое на чёрном: светлое — краска.
    WhiteOnBlack,
    /// Только прозрачность слоя.
    Alpha,
    /// В цвете (ARGB, только отпечатки): цвет и прозрачность слоя как есть.
    Argb,
}

/// Имя файла без запрещённых знаков.
pub fn clean_name(name: &str) -> String {
    let n: String = name.chars().take(64).map(|c| if c.is_alphanumeric() || " -_()".contains(c) { c } else { '_' }).collect();
    let n = n.trim().to_string();
    if n.is_empty() { tr("ресурс").to_string() } else { n }
}

/// «Краска» (0..255) точки `px` слоя (8 бит RGBA, без предумножения) по виду картинки.
fn ink(px: [u8; 4], t: ImageType) -> u8 {
    let a = px[3] as u32;
    // на белом или на чёрном фоне — как видно на холсте
    let lum = (px[0] as u32 * 77 + px[1] as u32 * 150 + px[2] as u32 * 29 + 128) >> 8;
    match t {
        ImageType::Alpha | ImageType::Argb => px[3],
        ImageType::BlackOnWhite => (255 - (lum * a + 255 * (255 - a)) / 255) as u8,
        ImageType::WhiteOnBlack => ((lum * a) / 255) as u8,
    }
}

fn frame_suffix(primary: &std::path::Path, index: usize) -> String {
    let extension = primary.parent().zip(primary.file_stem()).and_then(|(dir, stem)| {
        paint_core::paper::png_path(dir, &format!("{}.{index}", stem.to_str()?))
    }).and_then(|path| path.extension()?.to_str().map(str::to_owned));
    format!("{index}.{}", extension.as_deref().unwrap_or("png"))
}

// A missing primary file does not imply that its sidecars are free.
fn occupied(kind: Kind, path: &std::path::Path, frames: usize) -> std::io::Result<bool> {
    let exists = |p: &std::path::Path| match p.symlink_metadata() {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    };
    if exists(path)? { return Ok(true); }
    if kind == Kind::Tip {
        if exists(&path.with_extension("argb"))? { return Ok(true); }
        // The next frame would silently extend the renamed sequence.
        for i in 2..=frames + 1 {
            if exists(&path.with_extension(frame_suffix(path, i)))? { return Ok(true); }
        }
    }
    Ok(false)
}

fn resource_files(kind: Kind, primary: &std::path::Path) -> std::io::Result<Vec<String>> {
    let extension = primary.extension().and_then(|s| s.to_str()).unwrap_or(kind.ext());
    let mut suffixes = vec![extension.to_owned()];
    let check = |suffix: &str| {
        let file = primary.with_extension(suffix);
        match file.symlink_metadata() {
            Ok(m) if m.is_file() => Ok(true),
            Ok(_) => Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, file.display().to_string())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(e),
        }
    };
    if !check(extension)? { return Err(std::io::ErrorKind::NotFound.into()); }
    if kind == Kind::Tip {
        for i in 2.. {
            let suffix = frame_suffix(primary, i);
            if !check(&suffix)? { break; }
            suffixes.push(suffix);
        }
        if check("argb")? { suffixes.push("argb".into()); }
    }
    Ok(suffixes)
}

/// Сделать ресурс вида `kind` из картинки `rgba` (`w`×`h`, без предумножения). Бумаги, формы и
/// текстуры — серые BMP: краска — тёмное; отпечатки — PNG с прозрачностью; черновик — как есть.
/// Возвращает имя (свободное: с номером, если такое уже есть).
pub fn create(kind: Kind, name: &str, w: usize, h: usize, rgba: &[u8], t: ImageType) -> Result<String, String> {
    if w == 0 || h == 0 || w > 4096 || h > 4096 {
        return Err(trf("Размер {0}×{1}: нужно от 1 до 4096 точек по стороне", &[&w, &h]));
    }
    let dir = paint_core::paper::user_dir(kind.dir()).ok_or(tr("нет папки настроек"))?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let base = clean_name(name);
    let mut n = base.clone();
    let mut i = 2;
    while occupied(kind, &kind.path(&n).ok_or(tr("нет папки настроек"))?, 1).map_err(|e| e.to_string())? {
        n = format!("{base} {i}");
        i += 1;
    }
    let path = dir.join(format!("{n}.{}", kind.ext()));
    let inks: Vec<u8> = rgba.as_chunks::<4>().0.iter().map(|p| ink(*p, t)).collect();
    let res = match kind {
        Kind::Scratch => paint_core::io::save_image(&path, w as u32, h as u32, rgba).map_err(|e| e.to_string()),
        Kind::Tip => {
            use std::io::Write;
            let mask;
            let pixels = if t == ImageType::Argb { rgba } else {
                mask = inks.iter().flat_map(|&a| [0, 0, 0, a]).collect::<Vec<u8>>();
                &mask
            };
            let png = paint_core::io::encode_png(w as u32, h as u32, pixels).map_err(|e| e.to_string())?;
            let marker = path.with_extension("argb");
            if t == ImageType::Argb {
                std::fs::File::create_new(&marker).map_err(|e| e.to_string())?;
            }
            let result = std::fs::File::create_new(&path).and_then(|mut out| {
                let result = out.write_all(&png).and_then(|_| out.flush());
                drop(out);
                if result.is_err() { let _ = std::fs::remove_file(&path); }
                result
            });
            if result.is_err() && t == ImageType::Argb { let _ = std::fs::remove_file(marker); }
            result.map_err(|e| e.to_string())
        }
        _ => {
            let tex = paint_core::paper::PaperTexture { width: w, height: h, gray: inks.iter().map(|&v| 255 - v).collect() };
            paint_core::io::write_atomic(&path, &tex.to_bmp()).map_err(|e| e.to_string())
        }
    };
    res.map(|_| {
        paint_core::paper::invalidate_resource(kind.dir(), &n);
        n
    })
}

/// Переименовать ресурс (у отпечатков — со всем набором картинок).
pub fn rename(kind: Kind, from: &str, to: &str) -> Result<String, String> {
    let to = clean_name(to);
    let (a, b) = (kind.path(from).ok_or(tr("нет папки настроек"))?, kind.path(&to).ok_or(tr("нет папки настроек"))?);
    let files = resource_files(kind, &a).map_err(|e| e.to_string())?;
    let frames = files.iter().filter(|s| *s != "argb").count();
    if occupied(kind, &b, frames).map_err(|e| e.to_string())? {
        return Err(trf("«{0}» уже есть", &[&to]));
    }
    for (i, suffix) in files.iter().enumerate().rev() {
        if let Err(e) = std::fs::rename(a.with_extension(suffix), b.with_extension(suffix)) {
            let mut error = e.to_string();
            for moved in &files[i + 1..] {
                if let Err(rollback) = std::fs::rename(b.with_extension(moved), a.with_extension(moved)) {
                    error.push_str(&format!(" ({rollback})"));
                }
            }
            paint_core::paper::invalidate_resource(kind.dir(), from);
            paint_core::paper::invalidate_resource(kind.dir(), &to);
            return Err(error);
        }
    }
    paint_core::paper::invalidate_resource(kind.dir(), from);
    paint_core::paper::invalidate_resource(kind.dir(), &to);
    Ok(to)
}

/// Удалить ресурс (у отпечатков — со всем набором картинок).
pub fn delete(kind: Kind, name: &str) -> Result<(), String> {
    let primary = kind.path(name).ok_or(tr("нет папки настроек"))?;
    let files = resource_files(kind, &primary).map_err(|e| e.to_string())?;
    let result = files.iter().rev().try_for_each(|suffix| std::fs::remove_file(primary.with_extension(suffix)));
    paint_core::paper::invalidate_resource(kind.dir(), name);
    result.map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Чёрное на белом и белое на чёрном дают одно и то же; по прозрачности — сама прозрачность.
    #[test]
    fn image_types() {
        assert_eq!(ink([0, 0, 0, 255], ImageType::BlackOnWhite), 255);
        assert_eq!(ink([255, 255, 255, 255], ImageType::BlackOnWhite), 0);
        assert_eq!(ink([0, 0, 0, 0], ImageType::BlackOnWhite), 0);
        assert_eq!(ink([255, 255, 255, 255], ImageType::WhiteOnBlack), 255);
        assert_eq!(ink([10, 20, 30, 128], ImageType::Alpha), 128);
    }

    #[test]
    fn create_rename_delete() {
        let dir = std::env::temp_dir().join(format!("gs-assets-{}", std::process::id()));
        paint_core::paper::set_user_dir(Some(dir.clone()));
        let rgba: Vec<u8> = (0..16).flat_map(|i| [0, 0, 0, if i % 2 == 0 { 255 } else { 0 }]).collect();
        let n = create(Kind::Texture, "проба/1", 4, 4, &rgba, ImageType::Alpha).unwrap();
        assert_eq!(n, "проба_1");
        let t = paint_core::paper::texture_of("brushtex", &n).unwrap();
        assert_eq!((t.gray[0], t.gray[1]), (0, 255));
        assert_eq!(create(Kind::Texture, "проба/1", 4, 4, &rgba, ImageType::Alpha).unwrap(), "проба_1 2");
        let r = rename(Kind::Texture, "проба_1 2", "другое").unwrap();
        assert_eq!(Kind::Texture.items(), vec!["другое".to_string(), "проба_1".to_string()]);
        delete(Kind::Texture, &r).unwrap();
        // отпечаток в цвете сохраняет цвет и становится цветным
        let col: Vec<u8> = (0..16).flat_map(|i| if i % 2 == 0 { [200, 30, 10, 255] } else { [9, 9, 9, 0] }).collect();
        let tn = create(Kind::Tip, "цвет", 4, 4, &col, ImageType::Argb).unwrap();
        let st = paint_core::paper::stamp_of(&tn).unwrap();
        assert_eq!((st.alpha[0], st.alpha[1]), (255, 0));
        assert_eq!(st.color.as_ref().map(|c| c[0]), Some([200, 30, 10]));
        assert_eq!(paint_core::paper::stamps_of(&tn).len(), 1);
        let tn2 = rename(Kind::Tip, &tn, "цвет2").unwrap();
        assert!(paint_core::paper::user_dir("tips").unwrap().join("цвет2.argb").exists());
        assert!(paint_core::paper::stamp_of(&tn).is_none());
        assert!(paint_core::paper::stamps_of(&tn).is_empty());
        assert_eq!(create(Kind::Tip, &tn, 4, 4, &rgba, ImageType::Alpha).unwrap(), tn);
        assert!(paint_core::paper::stamps_of(&tn)[0].color.is_none());
        assert!(paint_core::paper::stamps_of(&tn2)[0].color.is_some());
        delete(Kind::Tip, &tn2).unwrap();
        assert!(paint_core::paper::stamps_of(&tn2).is_empty());
        delete(Kind::Texture, &n).unwrap();
        assert!(paint_core::paper::texture_of("brushtex", &n).is_none());
        assert_eq!(create(Kind::Texture, &n, 4, 4, &[0; 64], ImageType::Alpha).unwrap(), n);
        assert_eq!(paint_core::paper::texture_of("brushtex", &n).unwrap().gray[0], 255);
        assert!(!paint_core::paper::user_dir("tips").unwrap().join("цвет2.argb").exists());
        assert_eq!(Kind::Texture.items(), vec!["проба_1".to_string()]);
        let bmp = Kind::Texture.path(&n).unwrap();
        std::fs::copy(&bmp, bmp.with_file_name("Upper.BmP")).unwrap();
        let duplicate = create(Kind::Texture, "Upper", 4, 4, &rgba, ImageType::Alpha).unwrap();
        assert_eq!(duplicate, "Upper 2");
        assert!(rename(Kind::Texture, &duplicate, "Upper").is_err());
        let moved_bmp = rename(Kind::Texture, "Upper", "MovedBmp").unwrap();
        assert_eq!(paint_core::paper::texture_of("brushtex", &moved_bmp).unwrap().gray[0], 255);
        delete(Kind::Texture, &moved_bmp).unwrap();
        assert!(!bmp.with_file_name("MovedBmp.BmP").exists());
        let cells = [11, 77].map(|a| paint_core::Stamp::from_rgba(1, 1, &[0, 0, 0, a]));
        let seq = paint_core::paper::save_tips("seq", &cells).unwrap();
        assert_eq!(paint_core::paper::stamps_of(&seq)[1].alpha, [77]);
        let tips = dir.join("tips");
        for suffix in ["2.png", "3.png", "argb"] {
            let occupied = tips.join(format!("busy.{suffix}"));
            std::fs::write(&occupied, b"keep").unwrap();
            assert!(rename(Kind::Tip, &seq, "busy").is_err());
            assert_eq!(std::fs::read(&occupied).unwrap(), b"keep");
            assert!(tips.join("seq.png").is_file() && tips.join("seq.2.png").is_file());
            if suffix != "3.png" {
                let new = create(Kind::Tip, "busy", 4, 4, &col, ImageType::Argb).unwrap();
                assert_ne!(new, "busy");
                delete(Kind::Tip, &new).unwrap();
                assert_eq!(std::fs::read(&occupied).unwrap(), b"keep");
            }
            std::fs::remove_file(occupied).unwrap();
        }
        std::fs::create_dir(tips.join("seq.3.png")).unwrap();
        assert!(delete(Kind::Tip, &seq).is_err());
        assert!(tips.join("seq.png").exists() && tips.join("seq.2.png").exists());
        std::fs::remove_dir(tips.join("seq.3.png")).unwrap();
        std::fs::rename(tips.join("seq.png"), tips.join("seq.PNG")).unwrap();
        std::fs::rename(tips.join("seq.2.png"), tips.join("seq.2.PnG")).unwrap();
        std::fs::write(tips.join("conflict.2.PNG"), b"keep").unwrap();
        assert!(rename(Kind::Tip, &seq, "conflict").is_err());
        let moved = rename(Kind::Tip, &seq, "moved").unwrap();
        assert!(tips.join("moved.PNG").is_file() && tips.join("moved.2.PnG").is_file());
        assert_eq!(paint_core::paper::stamps_of(&moved)[1].alpha, [77]);
        delete(Kind::Tip, &moved).unwrap();
        assert!(!tips.join("moved.2.PnG").exists());
        assert!(paint_core::paper::stamp_of("seq.2").is_none());
        paint_core::paper::set_user_dir(Some(dir.join("other")));
        assert!(paint_core::paper::texture_of("brushtex", &n).is_none());
        create(Kind::Texture, &n, 4, 4, &rgba, ImageType::Alpha).unwrap();
        assert_eq!(paint_core::paper::texture_of("brushtex", &n).unwrap().gray[0], 0);
        paint_core::paper::set_user_dir(Some(dir.clone()));
        assert_eq!(paint_core::paper::texture_of("brushtex", &n).unwrap().gray[0], 255);
        std::fs::remove_dir_all(dir).ok();
        paint_core::paper::set_user_dir(None);
    }
}
