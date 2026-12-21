//! Чтение и запись картинок.

use image::metadata::Orientation;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

/// Резервируем имя рядом с оригиналом. После сбоя или при двух запусках
/// .tmp может быть занят, тогда берём следующее свободное имя.
fn reserve_tmp(path: &Path) -> std::io::Result<PathBuf> {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".tmp");
    let mut tmp = path.with_file_name(&name);
    let mut n = 0u64;
    loop {
        match File::create_new(&tmp) {
            Ok(_) => return Ok(tmp),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                n += 1;
                let mut numbered = name.clone();
                numbered.push(format!(".{n}"));
                tmp = path.with_file_name(numbered);
            }
            Err(e) => return Err(e),
        }
    }
}

/// Подменить `path` готовым временным файлом: сначала данные — на диск (`sync_all`), потом
/// переименование. Сбой или пропажа питания посреди записи оставляют прежний файл целым.
pub fn replace_with(tmp: &Path, path: &Path) -> std::io::Result<()> {
    // открыть для записи: в Windows сброс на диск (FlushFileBuffers) без права записи — «Доступ
    // запрещён» (os error 5), и сохранение не проходило (с 0.9.13 до 1.0.22; найдено самопроверкой)
    std::fs::OpenOptions::new().write(true).open(tmp)?.sync_all()?;
    std::fs::rename(tmp, path)?;
    #[cfg(unix)]
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        // и сама запись о переименовании — тоже на диск
        let _ = File::open(dir).and_then(|d| d.sync_all());
    }
    Ok(())
}

/// Записать файл целиком так, что прежний не пострадает при сбое (`replace_with`).
pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    write_atomic_with(path, |file| file.write_all(bytes))
}

/// Запись по частям с той же гарантией замены, что у write_atomic.
pub fn write_atomic_with(path: &Path, write: impl FnOnce(&mut File) -> std::io::Result<()>) -> std::io::Result<()> {
    let tmp = reserve_tmp(path)?;
    File::create(&tmp).and_then(|mut file| write(&mut file)).and_then(|_| replace_with(&tmp, path)).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

#[test]
fn failed_atomic_stream_preserves_original_and_other_temporary_files() {
    let dir = std::env::temp_dir().join(format!("gs-atomic-stream-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join("doc.sai2");
    let other = dir.join("doc.sai2.tmp");
    std::fs::write(&path, b"original").unwrap();
    std::fs::write(&other, b"other").unwrap();
    let error = write_atomic_with(&path, |file| {
        file.write_all(b"partial")?;
        Err(std::io::ErrorKind::WriteZero.into())
    }).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::WriteZero);
    assert_eq!(std::fs::read(path).unwrap(), b"original");
    assert_eq!(std::fs::read(other).unwrap(), b"other");
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
    std::fs::remove_dir_all(dir).unwrap();
}

pub fn save_png(path: &Path, width: u32, height: u32, rgba: &[u8]) -> Result<(), Box<dyn std::error::Error>> {
    atomic_output(path, |tmp| write_png(tmp, width, height, rgba))
}

fn write_png(path: &Path, width: u32, height: u32, rgba: &[u8]) -> Result<(), Box<dyn std::error::Error>> {
    let mut out = BufWriter::new(File::create(path)?);
    let mut enc = png::Encoder::new(&mut out, width, height);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut writer = enc.write_header()?;
    writer.write_image_data(rgba)?;
    writer.finish()?;
    out.flush()?;
    Ok(())
}

/// Прочитать PNG как RGBA по 8 бит (палитра и серый разворачиваются).
pub fn load_png(path: &Path) -> Result<(u32, u32, Vec<u8>), Box<dyn std::error::Error>> {
    decode_png(&std::fs::read(path)?)
}

/// Буфер под картинку PNG — только если размер правдоподобен: не больше 2^29 точек и не больше,
/// чем могут дать сжатые данные (Deflate — до ~1032:1). Иначе испорченный заголовок требует
/// гигабайты (в Windows это сразу падение программы).
fn png_buffer<R: std::io::BufRead + std::io::Seek>(reader: &png::Reader<R>, data_len: usize) -> Res<Vec<u8>> {
    let info = reader.info();
    let need = reader.output_buffer_size().ok_or("PNG: слишком большой")?;
    if info.width as u64 * info.height as u64 > 1 << 29 || need > data_len.saturating_mul(1100).saturating_add(1 << 16) {
        return Err(format!("PNG: неверный размер {}×{}", info.width, info.height).into());
    }
    Ok(vec![0; need])
}

/// Прочитать JPEG как RGBA по 8 бит.
pub fn load_jpeg(path: &Path) -> Result<(u32, u32, Vec<u8>), Box<dyn std::error::Error>> {
    decode_jpeg(&std::fs::read(path)?)
}

fn orient(w: u32, h: u32, pixels: Vec<u8>, orientation: Option<Orientation>) -> Res<Image> {
    let Some(transform) = orientation.filter(|v| *v != Orientation::NoTransforms) else {
        return Ok((w, h, pixels));
    };
    let rgba = image::RgbaImage::from_raw(w, h, pixels).ok_or("Неверный размер изображения")?;
    let mut image = image::DynamicImage::ImageRgba8(rgba);
    image.apply_orientation(transform);
    Ok((image.width(), image.height(), image.into_rgba8().into_raw()))
}

fn decode_jpeg(data: &[u8]) -> Res<Image> {
    let opts = zune_core::options::DecoderOptions::default().jpeg_set_out_colorspace(zune_core::colorspace::ColorSpace::RGBA);
    let mut dec = zune_jpeg::JpegDecoder::new_with_options(data, opts);
    let pixels = dec.decode()?;
    let (w, h) = dec.dimensions().ok_or("JPEG: нет размеров")?;
    orient(w as u32, h as u32, pixels, dec.exif().and_then(|exif| Orientation::from_exif_chunk(exif)))
}

type Image = (u32, u32, Vec<u8>);
type Res<T> = Result<T, Box<dyn std::error::Error>>;

/// Расширения плоских картинок, которые программа открывает и сохраняет.
pub const IMAGE_EXTS: [&str; 9] = ["png", "jpg", "jpeg", "bmp", "tga", "tif", "tiff", "webp", "qoi"];

/// Прочитать картинку по расширению (RGBA по 8 бит без предумножения).
pub fn load_image(path: &Path) -> Res<Image> {
    match path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref() {
        Some("jpg") | Some("jpeg") => load_jpeg(path),
        Some("bmp") => decode_bmp(&std::fs::read(path)?),
        Some("tga") => decode_tga(&std::fs::read(path)?),
        Some("tif") | Some("tiff") => load_tiff(path),
        Some("webp") => load_webp(path),
        Some("qoi") => decode_qoi(&std::fs::read(path)?),
        _ => load_png(path),
    }
}

/// Прочитать картинку из байтов по первым байтам (PNG, JPEG, WebP, BMP, QOI) — для текстур моделей.
pub fn decode_image(data: &[u8]) -> Res<Image> {
    if data.starts_with(b"\x89PNG") {
        decode_png(data)
    } else if data.starts_with(&[0xFF, 0xD8]) {
        decode_jpeg(data)
    } else if data.len() > 12 && &data[0..4] == b"RIFF" && &data[8..12] == b"WEBP" {
        decode_webp(std::io::Cursor::new(data), data.len())
    } else if data.starts_with(b"BM") {
        decode_bmp(data)
    } else if data.starts_with(b"qoif") {
        decode_qoi(data)
    } else {
        Err("картинка неизвестного вида".into())
    }
}

/// Сохранить картинку по расширению: PNG, JPEG (92), BMP, TGA, TIFF, WebP (без потерь), QOI.
pub fn save_image(path: &Path, width: u32, height: u32, rgba: &[u8]) -> Res<()> {
    let ext = path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase());
    atomic_output(path, |tmp| save_image_as(tmp, ext.as_deref(), width, height, rgba))
}

/// Рабочий файл рядом с назначением. Не используем занятые имена.
pub fn with_temp<T>(path: &Path, write: impl FnOnce(&Path) -> Res<T>) -> Res<T> {
    let tmp = reserve_tmp(path)?;
    let result = write(&tmp);
    let _ = std::fs::remove_file(tmp);
    result
}

// Все публичные способы экспорта заменяют оригинал только после успешного
// завершения кодировщика и сброса буфера. Чужой .tmp не трогаем.
pub fn atomic_output<T>(path: &Path, write: impl FnOnce(&Path) -> Res<T>) -> Res<T> {
    let tmp = reserve_tmp(path)?;
    let r = write(&tmp).and_then(|value| {
        replace_with(&tmp, path)?;
        Ok(value)
    });
    if r.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    r
}

fn save_image_as(path: &Path, ext: Option<&str>, width: u32, height: u32, rgba: &[u8]) -> Res<()> {
    match ext {
        Some("jpg") | Some("jpeg") => write_jpeg(path, width, height, rgba, 92),
        Some("bmp") => Ok(std::fs::write(path, encode_bmp(width, height, rgba))?),
        Some("tga") => Ok(std::fs::write(path, encode_tga(width, height, rgba)?)?),
        Some("tif") | Some("tiff") => write_tiff(path, width, height, rgba),
        Some("webp") => write_webp(path, width, height, rgba),
        Some("qoi") => Ok(std::fs::write(path, encode_qoi(width, height, rgba))?),
        _ => write_png(path, width, height, rgba),
    }
}

/// PNG в память.
pub fn encode_png(width: u32, height: u32, rgba: &[u8]) -> Res<Vec<u8>> {
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, width, height);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()?.write_image_data(rgba)?;
    Ok(out)
}

/// PNG из памяти.
pub fn decode_png(data: &[u8]) -> Res<Image> {
    let mut dec = png::Decoder::new(std::io::Cursor::new(data));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = dec.read_info()?;
    let mut buf = png_buffer(&reader, data.len())?;
    let info = reader.next_frame(&mut buf)?;
    buf.truncate(info.buffer_size());
    let orientation = reader.info().exif_metadata.as_deref().and_then(Orientation::from_exif_chunk);
    orient(info.width, info.height, expand(info.color_type, buf)?, orientation)
}

fn expand(color: png::ColorType, buf: Vec<u8>) -> Res<Vec<u8>> {
    Ok(match color {
        png::ColorType::Rgba => buf,
        png::ColorType::Rgb => buf.chunks(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect(),
        png::ColorType::GrayscaleAlpha => buf.chunks(2).flat_map(|c| [c[0], c[0], c[0], c[1]]).collect(),
        png::ColorType::Grayscale => buf.iter().flat_map(|&v| [v, v, v, 255]).collect(),
        png::ColorType::Indexed => return Err("палитра не развёрнута".into()),
    })
}

/// BMP: 32 бита с альфой (заголовок BITMAPV4, маски каналов), строки сверху вниз.
pub fn encode_bmp(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let data_len = width * height * 4;
    let mut out = Vec::with_capacity(122 + data_len as usize);
    out.extend(b"BM");
    out.extend((122 + data_len).to_le_bytes());
    out.extend([0u8; 4]);
    out.extend(122u32.to_le_bytes());
    out.extend(108u32.to_le_bytes());
    out.extend((width as i32).to_le_bytes());
    out.extend((-(height as i32)).to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(32u16.to_le_bytes());
    out.extend(3u32.to_le_bytes()); // BI_BITFIELDS
    out.extend(data_len.to_le_bytes());
    out.extend(2835u32.to_le_bytes());
    out.extend(2835u32.to_le_bytes());
    out.extend([0u8; 8]);
    for m in [0x00ff_0000u32, 0x0000_ff00, 0x0000_00ff, 0xff00_0000] {
        out.extend(m.to_le_bytes());
    }
    out.extend(b"BGRs");
    out.extend([0u8; 48]);
    for p in rgba.chunks(4) {
        out.extend([p[2], p[1], p[0], p[3]]);
    }
    out
}

/// BMP: 24 и 32 бита (без сжатия или с масками каналов), 8 бит с палитрой.
pub fn decode_bmp(d: &[u8]) -> Res<Image> {
    let u16_at = |i: usize| -> Res<u16> { Ok(u16::from_le_bytes(d.get(i..i + 2).ok_or("BMP: обрезан")?.try_into()?)) };
    let u32_at = |i: usize| -> Res<u32> { Ok(u32::from_le_bytes(d.get(i..i + 4).ok_or("BMP: обрезан")?.try_into()?)) };
    if d.get(..2) != Some(b"BM") {
        return Err("не BMP".into());
    }
    let off = u32_at(10)? as usize;
    let hsize = u32_at(14)?;
    let w = u32_at(18)? as i32;
    let h = u32_at(22)? as i32;
    let bpp = u16_at(28)?;
    let comp = u32_at(30)?;
    if w <= 0 || h == 0 || !matches!(comp, 0 | 3) || !matches!(bpp, 8 | 24 | 32) {
        return Err(format!("BMP: такой вид не поддержан ({bpp} бит, сжатие {comp})").into());
    }
    let (w, top_down, h) = (w as usize, h < 0, h.unsigned_abs() as usize);
    let masks = if comp == 3 {
        let base = if hsize >= 52 { 54 } else { 14 + hsize as usize };
        [u32_at(base)?, u32_at(base + 4)?, u32_at(base + 8)?, if hsize >= 56 { u32_at(base + 12)? } else { 0 }]
    } else {
        [0x00ff_0000, 0x0000_ff00, 0x0000_00ff, 0]
    };
    // Only a missing alpha mask means opaque. An explicit zero sample is transparent.
    let channels = masks.map(|mask| {
        let shift = if mask == 0 { 0 } else { mask.trailing_zeros() };
        (shift, mask >> shift)
    });
    let palette = |i: u8| -> [u8; 4] {
        let p = 14 + hsize as usize + i as usize * 4;
        d.get(p..p + 3).map_or([0, 0, 0, 255], |c| [c[2], c[1], c[0], 255])
    };
    let row = (w * bpp as usize).div_ceil(32) * 4;
    // все строки должны быть в файле — до того, как выделять память под картинку
    if row.checked_mul(h).and_then(|n| n.checked_add(off)).is_none_or(|end| end > d.len()) {
        return Err("BMP: обрезан".into());
    }
    let mut out = vec![0u8; w * h * 4];
    for y in 0..h {
        let src = off + row * if top_down { y } else { h - 1 - y };
        let line = d.get(src..src + row).ok_or("BMP: обрезан")?;
        for x in 0..w {
            let px = match bpp {
                8 => palette(line[x]),
                24 => [line[x * 3 + 2], line[x * 3 + 1], line[x * 3], 255],
                _ => {
                    let v = u32::from_le_bytes(line[x * 4..x * 4 + 4].try_into()?);
                    channels.map(|(shift, max)| {
                        let sample = (v >> shift) & max;
                        match max {
                            0 => 255,
                            255 => sample as u8,
                            _ => ((u64::from(sample) * 255 + u64::from(max / 2)) / u64::from(max)) as u8,
                        }
                    })
                }
            };
            out[(y * w + x) * 4..][..4].copy_from_slice(&px);
        }
    }
    Ok((w as u32, h as u32, out))
}

/// JPEG и TGA хранят каждую сторону в двух байтах.
pub fn dimensions16(width: u32, height: u32) -> Res<(u16, u16)> {
    match (u16::try_from(width), u16::try_from(height)) {
        (Ok(w), Ok(h)) if w > 0 && h > 0 => Ok((w, h)),
        _ => Err(format!("JPEG/TGA: размер {width}×{height} вне диапазона 1–65535").into()),
    }
}

/// TGA: 32 бита с альфой, без сжатия, строки сверху вниз.
pub fn encode_tga(width: u32, height: u32, rgba: &[u8]) -> Res<Vec<u8>> {
    let (width, height) = dimensions16(width, height)?;
    let mut out = vec![0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    out.extend(width.to_le_bytes());
    out.extend(height.to_le_bytes());
    out.extend([32, 0x28]);
    for p in rgba.chunks(4) {
        out.extend([p[2], p[1], p[0], p[3]]);
    }
    Ok(out)
}

/// TGA: цветной 24/32 и серый 8 бит, без сжатия и RLE.
pub fn decode_tga(d: &[u8]) -> Res<Image> {
    if d.len() < 18 {
        return Err("TGA: обрезан".into());
    }
    let (idlen, cmap, kind) = (d[0] as usize, d[1], d[2]);
    let w = u16::from_le_bytes([d[12], d[13]]) as usize;
    let h = u16::from_le_bytes([d[14], d[15]]) as usize;
    let (bpp, desc) = (d[16], d[17]);
    if cmap != 0 || !matches!(kind, 2 | 3 | 10 | 11) || !matches!(bpp, 8 | 24 | 32) || w == 0 || h == 0 {
        return Err(format!("TGA: такой вид не поддержан (вид {kind}, {bpp} бит)").into());
    }
    let bytes = bpp as usize / 8;
    // данных должно хватать: без сжатия — на все точки, с RLE — пакет даёт не больше 128 точек
    let body = d.len().saturating_sub(18 + idlen);
    let enough = if kind >= 9 { w * h <= body.saturating_mul(128) } else { w * h * bytes <= body };
    if !enough {
        return Err("TGA: обрезан".into());
    }
    let mut px = Vec::with_capacity(w * h * bytes);
    let mut i = 18 + idlen;
    if kind >= 9 {
        while px.len() < w * h * bytes {
            let head = *d.get(i).ok_or("TGA: обрезан")?;
            i += 1;
            let n = (head & 0x7f) as usize + 1;
            if head & 0x80 != 0 {
                let p = d.get(i..i + bytes).ok_or("TGA: обрезан")?;
                for _ in 0..n {
                    px.extend_from_slice(p);
                }
                i += bytes;
            } else {
                px.extend_from_slice(d.get(i..i + n * bytes).ok_or("TGA: обрезан")?);
                i += n * bytes;
            }
        }
        px.truncate(w * h * bytes);
    } else {
        px.extend_from_slice(d.get(i..i + w * h * bytes).ok_or("TGA: обрезан")?);
    }
    let top = desc & 0x20 != 0;
    let right = desc & 0x10 != 0;
    let mut out = vec![0u8; w * h * 4];
    for y in 0..h {
        let sy = if top { y } else { h - 1 - y };
        for x in 0..w {
            let sx = if right { w - 1 - x } else { x };
            let p = &px[(sy * w + sx) * bytes..][..bytes];
            let c = match bytes {
                1 => [p[0], p[0], p[0], 255],
                3 => [p[2], p[1], p[0], 255],
                _ => [p[2], p[1], p[0], p[3]],
            };
            out[(y * w + x) * 4..][..4].copy_from_slice(&c);
        }
    }
    Ok((w as u32, h as u32, out))
}

// Undo association before reducing 16-bit samples, especially near zero alpha.
fn straight_tiff_rgba<T: Copy + Into<u32>>(samples: &[T], shift: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity(samples.len());
    for pixel in samples.as_chunks::<4>().0 {
        let a = pixel[3].into();
        for &channel in &pixel[..3] {
            let value = (channel.into() * 255).checked_div(a).unwrap_or(0);
            out.push(value.min(255) as u8);
        }
        out.push((a >> shift) as u8);
    }
    out
}

/// TIFF: RGBA 8 бит, сжатие Deflate.
pub fn save_tiff(path: &Path, width: u32, height: u32, rgba: &[u8]) -> Res<()> {
    atomic_output(path, |tmp| write_tiff(tmp, width, height, rgba))
}

fn write_tiff(path: &Path, width: u32, height: u32, rgba: &[u8]) -> Res<()> {
    let mut out = BufWriter::new(File::create(path)?);
    let mut enc = tiff::encoder::TiffEncoder::new(&mut out)?;
    let mut image = enc.new_image_with_compression::<tiff::encoder::colortype::RGBA8, _>(
        width, height, tiff::encoder::compression::Deflate::default(),
    )?;
    image.encoder().write_tag(tiff::tags::Tag::ExtraSamples, 2u16)?;
    image.write_data(rgba)?;
    out.flush()?;
    Ok(())
}

/// TIFF: RGB/RGBA/серый 8 и 16 бит (первая страница).
pub fn load_tiff(path: &Path) -> Res<Image> {
    use tiff::decoder::{Decoder, DecodingResult};
    use tiff::ColorType;
    let mut dec = Decoder::new(std::io::BufReader::new(File::open(path)?))?;
    let (w, h) = dec.dimensions()?;
    let color = dec.colortype()?;
    let orientation = dec.find_tag_unsigned::<u8>(tiff::tags::Tag::Orientation).ok().flatten().and_then(Orientation::from_exif);
    // Older GrazySAI files have straight alpha without an ExtraSamples tag.
    let associated = matches!(color, ColorType::RGBA(_))
        && dec.find_tag_unsigned::<u16>(tiff::tags::Tag::ExtraSamples)? == Some(1);
    let samples: Vec<u8> = match dec.read_image()? {
        DecodingResult::U8(v) if associated => straight_tiff_rgba(&v, 0),
        DecodingResult::U16(v) if associated => straight_tiff_rgba(&v, 8),
        DecodingResult::U8(v) => v,
        DecodingResult::U16(v) => v.iter().map(|x| (x >> 8) as u8).collect(),
        _ => return Err("TIFF: такая глубина не поддержана".into()),
    };
    let out = match color {
        ColorType::RGBA(_) => samples,
        ColorType::RGB(_) => samples.chunks(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect(),
        ColorType::GrayA(_) => samples.chunks(2).flat_map(|c| [c[0], c[0], c[0], c[1]]).collect(),
        ColorType::Gray(_) => samples.iter().flat_map(|&v| [v, v, v, 255]).collect(),
        c => return Err(format!("TIFF: цвет {c:?} не поддержан").into()),
    };
    if out.len() != (w * h * 4) as usize {
        return Err("TIFF: размер данных не сходится".into());
    }
    orient(w, h, out, orientation)
}

/// WebP без потерь.
pub fn save_webp(path: &Path, width: u32, height: u32, rgba: &[u8]) -> Res<()> {
    atomic_output(path, |tmp| write_webp(tmp, width, height, rgba))
}

fn write_webp(path: &Path, width: u32, height: u32, rgba: &[u8]) -> Res<()> {
    let mut out = BufWriter::new(File::create(path)?);
    let enc = image_webp::WebPEncoder::new(&mut out);
    enc.encode(rgba, width, height, image_webp::ColorType::Rgba8)?;
    out.flush()?;
    Ok(())
}

pub fn load_webp(path: &Path) -> Res<Image> {
    let file = File::open(path)?;
    let len = file.metadata()?.len() as usize;
    decode_webp(std::io::BufReader::new(file), len)
}

fn decode_webp<R: std::io::BufRead + std::io::Seek>(reader: R, len: usize) -> Res<Image> {
    let mut dec = image_webp::WebPDecoder::new(reader)?;
    let (w, h) = dec.dimensions();
    let need = dec.output_buffer_size().ok_or("WebP: слишком большой")?;
    // 42-байтный файл, заявивший 16383×16383, разбирался 46 с: размер должен сходиться с данными
    if w as u64 * h as u64 > 1 << 29 || need > len.saturating_mul(1100).saturating_add(1 << 20) {
        return Err(format!("WebP: неверный размер {w}×{h}").into());
    }
    let mut buf = vec![0u8; need];
    dec.read_image(&mut buf)?;
    let out = if dec.has_alpha() { buf } else { buf.chunks(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect() };
    // Limit optional metadata independently of the already decoded pixels.
    dec.set_memory_limit(len.min(16 << 20));
    let orientation = dec.exif_metadata().ok().flatten().and_then(|data| {
        Orientation::from_exif_chunk(data.strip_prefix(b"Exif\0\0").unwrap_or(&data))
    });
    orient(w, h, out, orientation)
}

fn qoi_hash(p: [u8; 4]) -> usize {
    (p[0] as usize * 3 + p[1] as usize * 5 + p[2] as usize * 7 + p[3] as usize * 11) % 64
}

/// QOI (qoiformat.org): быстрый сжатый формат без потерь.
pub fn encode_qoi(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(14 + rgba.len() / 2);
    out.extend(b"qoif");
    out.extend(width.to_be_bytes());
    out.extend(height.to_be_bytes());
    out.extend([4, 0]);
    let mut seen = [[0u8; 4]; 64];
    let mut prev = [0u8, 0, 0, 255];
    let mut run = 0u8;
    let px: Vec<[u8; 4]> = rgba.chunks(4).map(|c| [c[0], c[1], c[2], c[3]]).collect();
    for (i, &p) in px.iter().enumerate() {
        if p == prev {
            run += 1;
            if run == 62 || i == px.len() - 1 {
                out.push(0xc0 | (run - 1));
                run = 0;
            }
            continue;
        }
        if run > 0 {
            out.push(0xc0 | (run - 1));
            run = 0;
        }
        let h = qoi_hash(p);
        if seen[h] == p {
            out.push(h as u8);
        } else {
            seen[h] = p;
            if p[3] == prev[3] {
                let d = [0, 1, 2].map(|c| p[c].wrapping_sub(prev[c]) as i8);
                let (dr_dg, db_dg) = (d[0].wrapping_sub(d[1]), d[2].wrapping_sub(d[1]));
                if d.iter().all(|v| (-2..=1).contains(v)) {
                    out.push(0x40 | (((d[0] + 2) as u8) << 4) | (((d[1] + 2) as u8) << 2) | (d[2] + 2) as u8);
                } else if (-32..=31).contains(&d[1]) && (-8..=7).contains(&dr_dg) && (-8..=7).contains(&db_dg) {
                    out.push(0x80 | (d[1] + 32) as u8);
                    out.push((((dr_dg + 8) as u8) << 4) | (db_dg + 8) as u8);
                } else {
                    out.extend([0xfe, p[0], p[1], p[2]]);
                }
            } else {
                out.extend([0xff, p[0], p[1], p[2], p[3]]);
            }
        }
        prev = p;
    }
    out.extend([0, 0, 0, 0, 0, 0, 0, 1]);
    out
}

pub fn decode_qoi(d: &[u8]) -> Res<Image> {
    if d.len() < 22 || &d[..4] != b"qoif" {
        return Err("не QOI".into());
    }
    let w = u32::from_be_bytes(d[4..8].try_into()?);
    let h = u32::from_be_bytes(d[8..12].try_into()?);
    if w == 0 || h == 0 || !matches!(d[12], 3 | 4) || d[13] > 1 {
        return Err("QOI: неверный заголовок".into());
    }
    let d = d[14..].strip_suffix(&[0, 0, 0, 0, 0, 0, 0, 1]).ok_or("QOI: нет метки конца")?;
    let n = (w as usize).checked_mul(h as usize).filter(|n| *n <= 1 << 28).ok_or("QOI: слишком большой")?;
    // байт данных даёт не больше 62 точек (QOI_OP_RUN) — иначе размер ложный
    if n > d.len().saturating_mul(62) {
        return Err("QOI: размер не сходится с данными".into());
    }
    let mut out = Vec::with_capacity(n * 4);
    let mut seen = [[0u8; 4]; 64];
    let mut p = [0u8, 0, 0, 255];
    let mut i = 0;
    while out.len() < n * 4 {
        let b = *d.get(i).ok_or("QOI: обрезан")?;
        i += 1;
        let mut run = 1;
        match b {
            0xfe => {
                p[..3].copy_from_slice(d.get(i..i + 3).ok_or("QOI: обрезан")?);
                i += 3;
            }
            0xff => {
                p.copy_from_slice(d.get(i..i + 4).ok_or("QOI: обрезан")?);
                i += 4;
            }
            _ => match b >> 6 {
                0 => p = seen[b as usize],
                1 => {
                    p[0] = p[0].wrapping_add((b >> 4) & 3).wrapping_sub(2);
                    p[1] = p[1].wrapping_add((b >> 2) & 3).wrapping_sub(2);
                    p[2] = p[2].wrapping_add(b & 3).wrapping_sub(2);
                }
                2 => {
                    let b2 = *d.get(i).ok_or("QOI: обрезан")?;
                    i += 1;
                    let dg = (b & 0x3f).wrapping_sub(32);
                    p[0] = p[0].wrapping_add(dg).wrapping_add(b2 >> 4).wrapping_sub(8);
                    p[1] = p[1].wrapping_add(dg);
                    p[2] = p[2].wrapping_add(dg).wrapping_add(b2 & 15).wrapping_sub(8);
                }
                _ => run = (b & 0x3f) as usize + 1,
            },
        }
        seen[qoi_hash(p)] = p;
        if run > n - out.len() / 4 {
            return Err("QOI: слишком много пикселей".into());
        }
        for _ in 0..run {
            out.extend(p);
        }
    }
    if i != d.len() {
        return Err("QOI: лишние данные после пикселей".into());
    }
    Ok((w, h, out))
}

/// Сохранить JPEG с качеством 1–100 (прозрачность ложится на белый).
pub fn save_jpeg(path: &Path, width: u32, height: u32, rgba: &[u8], quality: u8) -> Result<(), Box<dyn std::error::Error>> {
    atomic_output(path, |tmp| write_jpeg(tmp, width, height, rgba, quality))
}

fn write_jpeg(path: &Path, width: u32, height: u32, rgba: &[u8], quality: u8) -> Result<(), Box<dyn std::error::Error>> {
    let (width, height) = dimensions16(width, height)?;
    let rgb: Vec<u8> = rgba
        .chunks(4)
        .flat_map(|p| {
            let a = p[3] as u32;
            [0, 1, 2].map(|c| ((p[c] as u32 * a + 255 * (255 - a) + 127) / 255) as u8)
        })
        .collect();
    let mut out = BufWriter::new(File::create(path)?);
    let enc = jpeg_encoder::Encoder::new(&mut out, quality.clamp(1, 100));
    enc.encode(&rgb, width, height, jpeg_encoder::ColorType::Rgb)?;
    out.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> (u32, u32, Vec<u8>) {
        let (w, h) = (13u32, 7u32);
        let mut v = Vec::new();
        for y in 0..h {
            for x in 0..w {
                v.extend([(x * 19) as u8, (y * 33) as u8, if (x + y) % 3 == 0 { 7 } else { 200 }, if x < 4 { 255 } else { (x * 20) as u8 }]);
            }
        }
        (w, h, v)
    }

    #[test]
    fn large_dimensions_do_not_wrap_or_replace_an_existing_file() {
        assert_eq!(dimensions16(65535, 65535).unwrap(), (65535, 65535));
        let dir = std::env::temp_dir().join(format!("gs-side-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for ext in ["jpg", "tga"] {
            let path = dir.join(format!("wide.{ext}"));
            std::fs::write(&path, b"original").unwrap();
            for (w, h) in [(65536, 1), (1, 65538), (65538, 1)] {
                assert!(save_image(&path, w, h, &vec![255; (w * h * 4) as usize]).is_err());
                assert_eq!(std::fs::read(&path).unwrap(), b"original");
            }
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn unrelated_temporary_file_survives_export() {
        let dir = std::env::temp_dir().join(format!("gs-stale-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let old = dir.join("image.png.tmp");
        let path = dir.join("image.png");
        std::fs::write(&old, b"existing").unwrap();
        save_png(&path, 2, 2, &[255; 16]).unwrap();
        assert_eq!(load_png(&path).unwrap().0, 2);
        assert_eq!(std::fs::read(old).unwrap(), b"existing");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn buffered_encoders_report_final_write_failure() {
        let full = Path::new("/dev/full");
        if !full.exists() {
            return;
        }
        for ext in ["png", "jpg", "webp", "tiff"] {
            assert!(save_image_as(full, Some(ext), 2, 2, &[255; 16]).is_err(), "{ext}");
        }
    }

    #[test]
    fn bmp_zero_alpha_depends_on_explicit_mask() {
        let rgba = [200, 40, 50, 0, 0, 0, 0, 0];
        let mut bmp = encode_bmp(2, 1, &rgba);
        assert_eq!(decode_image(&bmp).unwrap(), (2, 1, rgba.to_vec()));
        bmp[66..70].fill(0); // BI_BITFIELDS with RGB masks only
        let opaque = [200, 40, 50, 255, 0, 0, 0, 255];
        assert_eq!(decode_bmp(&bmp).unwrap().2, opaque);
        bmp[30..34].fill(0); // BI_RGB with unused high bytes
        assert_eq!(decode_bmp(&bmp).unwrap().2, opaque);
    }

    #[test]
    fn bmp_scales_bitfields_to_eight_bits() {
        let mut bmp = encode_bmp(1, 1, &[0; 4]);
        let masks = [0x3ff0_0000_u32, 0x000f_fc00, 0x0000_03ff, 0xc000_0000];
        for (slot, mask) in bmp[54..70].as_chunks_mut::<4>().0.iter_mut().zip(masks) {
            slot.copy_from_slice(&mask.to_le_bytes());
        }
        let pixel = (2_u32 << 30) | (512 << 20) | (1023 << 10) | 256;
        bmp[122..126].copy_from_slice(&pixel.to_le_bytes());
        assert_eq!(decode_bmp(&bmp).unwrap().2, [128, 255, 64, 170]);
    }

    #[test]
    fn png_webp_exif_preserves_alpha_and_ignores_invalid_metadata() {
        // Little-endian TIFF with Orientation = 6.
        let exif = b"II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0";
        let pixels = [10, 20, 30, 128, 40, 50, 60, 255];
        for metadata in [exif.as_slice(), b"invalid"] {
            let mut png = Vec::new();
            let mut info = png::Info::with_size(2, 1);
            info.color_type = png::ColorType::Rgba;
            info.exif_metadata = Some(metadata.into());
            let enc = png::Encoder::with_info(&mut png, info).unwrap();
            enc.write_header().unwrap().write_image_data(&pixels).unwrap();
            let mut webp = Vec::new();
            let mut enc = image_webp::WebPEncoder::new(&mut webp);
            enc.set_exif_metadata([b"Exif\0\0", metadata].concat());
            enc.encode(&pixels, 2, 1, image_webp::ColorType::Rgba8).unwrap();
            let (w, h) = if metadata == exif { (1, 2) } else { (2, 1) };
            for data in [png, webp] {
                assert_eq!(decode_image(&data).unwrap(), (w, h, pixels.to_vec()));
            }
        }
    }

    #[test]
    fn tiff_orientation_maps_all_corners() {
        let path = std::env::temp_dir().join(format!("gs-orient-{}.tif", std::process::id()));
        for (tag, order) in [
            (1u16, [1, 2, 3, 4, 5, 6]), (2, [3, 2, 1, 6, 5, 4]),
            (3, [6, 5, 4, 3, 2, 1]), (4, [4, 5, 6, 1, 2, 3]),
            (5, [1, 4, 2, 5, 3, 6]), (6, [4, 1, 5, 2, 6, 3]),
            (7, [6, 3, 5, 2, 4, 1]), (8, [3, 6, 2, 5, 1, 4]),
        ] {
            let mut enc = tiff::encoder::TiffEncoder::new(File::create(&path).unwrap()).unwrap();
            let mut image = enc.new_image::<tiff::encoder::colortype::Gray8>(3, 2).unwrap();
            image.encoder().write_tag(tiff::tags::Tag::Orientation, tag).unwrap();
            image.write_data(&[1, 2, 3, 4, 5, 6]).unwrap();
            let (w, h, pixels) = load_tiff(&path).unwrap();
            assert_eq!((w, h), if tag < 5 { (3, 2) } else { (2, 3) });
            assert_eq!(pixels.iter().step_by(4).copied().collect::<Vec<_>>(), order, "tag={tag}");
        }
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn jpeg_exif_rotation_from_file_and_memory() {
        let path = std::env::temp_dir().join(format!("gs-orient-{}.jpg", std::process::id()));
        save_jpeg(&path, 3, 2, &[255; 24], 95).unwrap();
        let mut data = std::fs::read(&path).unwrap();
        // APP1, big-endian TIFF, one SHORT entry: Orientation = 6.
        data.splice(2..2, *b"\xff\xe1\0\x22Exif\0\0MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0");
        std::fs::write(&path, &data).unwrap();
        let image = load_jpeg(&path).unwrap();
        std::fs::remove_file(path).unwrap();
        assert_eq!((image.0, image.1), (2, 3));
        assert_eq!(decode_image(&data).unwrap(), image);
    }

    #[test]
    fn tiff_distinguishes_associated_and_straight_alpha() {
        use tiff::encoder::{colortype, TiffEncoder};
        use tiff::tags::Tag;
        let path = std::env::temp_dir().join(format!("gs-alpha-{}.tif", std::process::id()));
        let raw = [100, 50, 25, 128];
        for tag in [None, Some(2u16), Some(1)] {
            let mut enc = TiffEncoder::new(File::create(&path).unwrap()).unwrap();
            let mut image = enc.new_image::<colortype::RGBA8>(1, 1).unwrap();
            if let Some(value) = tag {
                image.encoder().write_tag(Tag::ExtraSamples, value).unwrap();
            }
            image.write_data(&raw).unwrap();
            let expected = if tag == Some(1) { [199, 99, 49, 128] } else { raw };
            assert_eq!(load_tiff(&path).unwrap().2, expected);
        }
        {
            let mut enc = TiffEncoder::new(File::create(&path).unwrap()).unwrap();
            let mut image = enc.new_image::<colortype::RGBA16>(2, 1).unwrap();
            image.encoder().write_tag(Tag::ExtraSamples, 1u16).unwrap();
            image.write_data(&[128, 64, 256, 256, 0, 0, 0, 0]).unwrap();
        }
        assert_eq!(load_tiff(&path).unwrap().2, [127, 63, 255, 1, 0, 0, 0, 0]);
        save_tiff(&path, 1, 1, &raw).unwrap();
        let mut dec = tiff::decoder::Decoder::new(File::open(&path).unwrap()).unwrap();
        assert_eq!(dec.find_tag_unsigned::<u16>(Tag::ExtraSamples).unwrap(), Some(2));
        drop(dec);
        assert_eq!(load_tiff(&path).unwrap().2, raw);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn qoi_checks_header_and_exact_pixel_stream() {
        let valid = encode_qoi(1, 1, &[0, 0, 0, 255]);
        for body in [&[][..], &[0xff, 17], &[0xfe, 17], &[0x80], &[0xc1], &[0xc0, 0xc0]] {
            let mut data = valid[..14].to_vec();
            data.extend_from_slice(body);
            data.extend_from_slice(&valid[valid.len() - 8..]);
            assert!(decode_qoi(&data).is_err(), "body={body:?}");
        }
        for (offset, value) in [(7, 0), (11, 0), (12, 2), (13, 2), (valid.len() - 1, 0)] {
            let mut data = valid.clone();
            data[offset] = value;
            assert!(decode_qoi(&data).is_err(), "offset={offset}");
        }
        let pixels = [0, 0, 0, 255].repeat(63);
        let mut rgb = encode_qoi(63, 1, &pixels);
        rgb[12..14].copy_from_slice(&[3, 1]);
        assert_eq!(decode_qoi(&rgb).unwrap(), (63, 1, pixels));
    }

    #[test]
    fn tga_respects_all_four_origins_with_and_without_rle() {
        // Grayscale rows in file order: [1, 1, 2], [3, 3, 4].
        for (origin, expected) in [
            (0x20, [1, 1, 2, 3, 3, 4]),
            (0x30, [2, 1, 1, 4, 3, 3]),
            (0x00, [3, 3, 4, 1, 1, 2]),
            (0x10, [4, 3, 3, 2, 1, 1]),
        ] {
            for kind in [3, 11] {
                let mut data = vec![0; 18];
                data[2] = kind;
                data[12..].copy_from_slice(&[3, 0, 2, 0, 8, origin]);
                if kind == 3 {
                    data.extend_from_slice(&[1, 1, 2, 3, 3, 4]);
                } else {
                    data.extend_from_slice(&[0x81, 1, 0, 2, 0x81, 3, 0, 4]);
                }
                let rgba = expected.into_iter().flat_map(|v| [v, v, v, 255]).collect();
                assert_eq!(decode_tga(&data).unwrap(), (3, 2, rgba), "origin={origin:#x}, kind={kind}");
            }
        }
    }

    /// Каждый формат без потерь: записали — прочитали то же самое.
    #[test]
    fn lossless_formats_round_trip() {
        let (w, h, rgba) = sample();
        let dir = std::env::temp_dir().join(format!("grazysai-io-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for ext in ["png", "bmp", "tga", "tiff", "webp", "qoi"] {
            let p = dir.join(format!("t.{ext}"));
            save_image(&p, w, h, &rgba).unwrap();
            let back = load_image(&p).unwrap();
            assert_eq!((back.0, back.1), (w, h), "{ext}");
            assert!(back.2 == rgba, "{ext}: пиксели отличаются");
        }
        // RLE-TGA и 24-битный BMP снизу вверх, собранные вручную
        let tga = [0u8, 0, 10, 0, 0, 0, 0, 0, 0, 0, 0, 0, 3, 0, 1, 0, 24, 0, 0x82, 1, 2, 3];
        assert_eq!(decode_tga(&tga).unwrap().2, [3, 2, 1, 255, 3, 2, 1, 255, 3, 2, 1, 255]);
        std::fs::remove_dir_all(dir).ok();
    }
}
