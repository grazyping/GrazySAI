//! Вывод анимации: GIF, анимированный PNG (APNG), набор PNG по кадрам и видео через ffmpeg
//! (если он установлен). Кадры — готовые RGBA по 8 бит одного размера.

use std::io::Write;
use std::path::{Path, PathBuf};

type Res<T> = Result<T, String>;

// Не открывать прежний файл на усечение до завершения кодирования.
fn publish(path: &Path, write: impl FnOnce(&Path) -> Res<()>) -> Res<()> {
    paint_core::io::atomic_output(path, |tmp| write(tmp).map_err(Into::into))
        .map_err(|e| e.to_string())
}

/// GIF: 256 цветов на кадр (NeuQuant), задержка — по частоте кадров (в сотых секунды).
pub fn gif(path: &Path, w: u32, h: u32, fps: u16, looped: bool, frames: impl Iterator<Item = Vec<u8>>) -> Res<()> {
    publish(path, |tmp| write_gif(tmp, w, h, fps, looped, frames))
}

// Округляем границы кадров, перенося остаток на следующий кадр.
// Минимальная задержка — один тик формата.
fn frame_clock(fps: u16, ticks_per_second: u32) -> impl FnMut() -> u32 {
    let rate = u32::from(fps).clamp(1, ticks_per_second);
    let mut remainder = rate / 2;
    move || {
        remainder += ticks_per_second;
        let ticks = remainder / rate;
        remainder %= rate;
        ticks
    }
}

fn write_gif(path: &Path, w: u32, h: u32, fps: u16, looped: bool, frames: impl Iterator<Item = Vec<u8>>) -> Res<()> {
    if w > u16::MAX as u32 || h > u16::MAX as u32 {
        return Err("GIF: холст больше 65535 точек".into());
    }
    let file = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let mut enc = gif::Encoder::new(std::io::BufWriter::new(file), w as u16, h as u16, &[]).map_err(|e| e.to_string())?;
    enc.set_repeat(if looped { gif::Repeat::Infinite } else { gif::Repeat::Finite(0) }).map_err(|e| e.to_string())?;
    let mut delay = frame_clock(fps, 100);
    let mut any = false;
    for mut f in frames {
        if w as u64 * h as u64 * 4 != f.len() as u64 {
            return Err("GIF: неверный размер кадра".into());
        }
        any = true;
        let mut frame = gif::Frame::from_rgba_speed(w as u16, h as u16, &mut f, 10);
        frame.delay = delay() as u16;
        frame.dispose = gif::DisposalMethod::Background;
        enc.write_frame(&frame).map_err(|e| e.to_string())?;
    }
    if !any {
        return Err("GIF: нет кадров".into());
    }
    enc.into_inner().map_err(|e| e.to_string())?.flush().map_err(|e| e.to_string())
}

/// Анимированный PNG: полный цвет и прозрачность.
pub fn apng(path: &Path, w: u32, h: u32, fps: u16, looped: bool, frames: Vec<Vec<u8>>) -> Res<()> {
    apng_stream(path, w, h, fps, looped, frames.len(), frames.into_iter())
}

/// Таймлайн рендерит по одному кадру. Память не зависит от длины ролика.
pub fn apng_stream(path: &Path, w: u32, h: u32, fps: u16, looped: bool, count: usize, frames: impl Iterator<Item = Vec<u8>>) -> Res<()> {
    if count == 0 || count > u32::MAX as usize {
        return Err("APNG: неверное число кадров".into());
    }
    publish(path, |tmp| {
        let file = std::fs::File::create(tmp).map_err(|e| e.to_string())?;
        let mut out = std::io::BufWriter::new(file);
        let mut enc = png::Encoder::new(&mut out, w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_animated(count as u32, if looped { 0 } else { 1 }).map_err(|e| e.to_string())?;
        enc.set_frame_delay(1, fps.max(1)).map_err(|e| e.to_string())?;
        let mut wr = enc.write_header().map_err(|e| e.to_string())?;
        let mut written = 0;
        for f in frames {
            wr.write_image_data(&f).map_err(|e| e.to_string())?;
            written += 1;
        }
        if written != count {
            return Err("APNG: число кадров не совпадает".into());
        }
        wr.finish().map_err(|e| e.to_string())?;
        out.flush().map_err(|e| e.to_string())
    })
}

/// Кадры отдельными PNG: `<имя>_0001.png`, `<имя>_0002.png`… рядом с `path`. Возвращает пути.
pub fn png_sequence(path: &Path, w: u32, h: u32, frames: impl Iterator<Item = Vec<u8>>) -> Res<Vec<PathBuf>> {
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "frame".into());
    let dir = path.parent().map(Path::to_path_buf).unwrap_or_default();
    // Системный диалог проверяет имя без номера. Нумерованные файлы
    // резервируем отдельно и при ошибке убираем только свои результаты.
    let mut out = Vec::new();
    let result = (|| -> Res<()> {
        for (i, f) in frames.enumerate() {
            let p = dir.join(format!("{stem}_{:04}.png", i + 1));
            std::fs::File::create_new(&p).map_err(|e| format!("{}: {e}", p.display()))?;
            out.push(p.clone());
            paint_core::io::save_png(&p, w, h, &f).map_err(|e| e.to_string())?;
        }
        Ok(())
    })();
    if let Err(e) = result {
        for p in out {
            let _ = std::fs::remove_file(p);
        }
        return Err(e);
    }
    Ok(out)
}

/// Спрайт-лист для игровых движков: все кадры упаковываются в сеточный атлас (PNG), рядом
/// пишется JSON с прямоугольниками кадров (имя, координаты, размер, длительность).
/// `cols` — число колонок (0 — авто, близкое к квадрату); `padding` — зазор между кадрами
/// в пикселях (по краям атласа зазора нет); `first` — номер первого кадра таймлайна (для имён
/// в JSON. Возвращает размер атласа и число кадров.
#[allow(clippy::too_many_arguments, reason = "формат экспорта: путь к PNG, путь к JSON, размер холста, сетка, зазор, fps, первый кадр, кадры")]
pub fn sprite_sheet(png: &Path, json: &Path, w: u32, h: u32, cols: u32, padding: u32, fps: u16, first: u32, frames: impl Iterator<Item = Vec<u8>>) -> Res<(u32, u32, usize)> {
    if png == json { return Err("PNG = JSON".into()); }
    let sheet = build_sheet(png, (w, h), cols, padding, fps, first, frames)?;
    // Only the PNG name was approved in the save dialog.
    let mut meta = std::fs::File::create_new(json).map_err(|e| format!("{}: {e}", json.display()))?;
    let written = meta.write_all(sheet.json.as_bytes()).and_then(|_| meta.flush());
    drop(meta);
    let result = written.map_err(|e| e.to_string()).and_then(|_| {
        paint_core::io::save_png(png, sheet.width, sheet.height, &sheet.pixels).map_err(|e| e.to_string())
    });
    if let Err(e) = result {
        let _ = std::fs::remove_file(json);
        return Err(e);
    }
    Ok((sheet.width, sheet.height, sheet.count))
}

struct Sheet {
    width: u32,
    height: u32,
    count: usize,
    pixels: Vec<u8>,
    json: String,
}

fn build_sheet(png: &Path, (w, h): (u32, u32), cols: u32, padding: u32, fps: u16, first: u32, frames: impl Iterator<Item = Vec<u8>>) -> Res<Sheet> {
    let (n, upper) = frames.size_hint();
    if upper != Some(n) {
        return build_sheet(png, (w, h), cols, padding, fps, first, frames.collect::<Vec<_>>().into_iter());
    }
    if n == 0 || w == 0 || h == 0 {
        return Err("Спрайт-лист: нет кадров или пустой холст".into());
    }
    let fw = w as usize;
    let fh = h as usize;
    let cols = if cols == 0 { ((n as f64).sqrt().ceil() as usize).max(1) } else { cols as usize };
    let cols = cols.min(n);
    let rows = n.div_ceil(cols);
    let dimension = |cells: usize, size: u32| {
        let cells = u32::try_from(cells).ok()?;
        size.checked_mul(cells)?.checked_add(padding.checked_mul(cells - 1)?)
    };
    let too_big = "Спрайт-лист: атлас слишком велик";
    let atlas_w = dimension(cols, w).ok_or(too_big)?;
    let atlas_h = dimension(rows, h).ok_or(too_big)?;
    let area = u64::from(atlas_w) * u64::from(atlas_h);
    if area > (1u64 << 29) || area > isize::MAX as u64 / 4 {
        return Err(too_big.into());
    }
    let cell_w = if cols == 1 { fw } else { fw + padding as usize };
    let cell_h = if rows == 1 { fh } else { fh + padding as usize };
    let mut atlas = vec![0u8; area as usize * 4];
    let mut count = 0;
    for (i, f) in frames.enumerate() {
        if i >= n || fw * fh * 4 != f.len() {
            return Err("Спрайт-лист: неверный размер кадра".into());
        }
        count += 1;
        let ox = (i % cols) * cell_w;
        let oy = (i / cols) * cell_h;
        for y in 0..fh {
            let src = &f[y * fw * 4..(y + 1) * fw * 4];
            let start = ((oy + y) * atlas_w as usize + ox) * 4;
            atlas[start..start + src.len()].copy_from_slice(src);
        }
    }
    if count != n { return Err("Спрайт-лист: не хватает кадров".into()); }
    let mut delay = frame_clock(fps, 1000);
    let img = png.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "sheet.png".into());
    let mut escaped = String::new();
    for c in img.chars() {
        match c {
            '"' | '\\' => { escaped.push('\\'); escaped.push(c); }
            '\0'..='\x1f' => escaped.push_str(&format!("\\u{:04x}", c as u32)),
            _ => escaped.push(c),
        }
    }
    let img = escaped;
    let mut s = format!("{{\n  \"image\": \"{img}\",\n  \"size\": {{ \"width\": {atlas_w}, \"height\": {atlas_h} }},\n  \"fps\": {fps},\n  \"frame_count\": {n},\n  \"frames\": [\n");
    for i in 0..n {
        let x = (i % cols) * cell_w;
        let y = (i / cols) * cell_h;
        let dur = delay();
        let comma = if i + 1 < n { "," } else { "" };
        s.push_str(&format!("    {{ \"name\": \"frame_{:03}\", \"x\": {x}, \"y\": {y}, \"width\": {w}, \"height\": {h}, \"duration_ms\": {dur} }}{comma}\n", u64::from(first) + i as u64));
    }
    s.push_str("  ]\n}\n");
    Ok(Sheet { width: atlas_w, height: atlas_h, count: n, pixels: atlas, json: s })
}

/// Android SAF supplies one writable URI for a multi-file export.
pub fn animation_zip(path: &Path, sheet: bool, w: u32, h: u32, fps: u16, first: u32, frames: impl Iterator<Item = Vec<u8>>) -> Res<()> {
    publish(path, |tmp| {
        let file = std::fs::File::create(tmp).map_err(|e| e.to_string())?;
        let mut archive = zip::ZipWriter::new(std::io::BufWriter::new(file));
        let mut add = |name: &str, bytes: &[u8]| -> Res<()> {
            let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
            archive.start_file(name, options).map_err(|e| e.to_string())?;
            archive.write_all(bytes).map_err(|e| e.to_string())
        };
        if sheet {
            let s = build_sheet(Path::new("sheet.png"), (w, h), 0, 0, fps, first, frames)?;
            add("sheet.json", s.json.as_bytes())?;
            add("sheet.png", &paint_core::io::encode_png(s.width, s.height, &s.pixels).map_err(|e| e.to_string())?)?;
        } else {
            let mut count = 0;
            for f in frames {
                count += 1;
                let bytes = paint_core::io::encode_png(w, h, &f).map_err(|e| e.to_string())?;
                add(&format!("frame_{count:04}.png"), &bytes)?;
            }
            if count == 0 { return Err("PNG: нет кадров".into()); }
        }
        archive.finish().map_err(|e| e.to_string())?.flush().map_err(|e| e.to_string())
    })
}

/// Есть ли ffmpeg (для видео).
pub fn has_ffmpeg() -> bool {
    std::process::Command::new("ffmpeg").arg("-version").stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().is_ok_and(|s| s.success())
}

/// Видео MP4 (H.264) через ffmpeg: кадры идут ему по трубе; нечётный размер дополняется на точку.
pub fn video(path: &Path, w: u32, h: u32, fps: u16, frames: impl Iterator<Item = Vec<u8>>) -> Res<()> {
    publish(path, |tmp| write_video(tmp, w, h, fps, frames))
}

fn write_video(path: &Path, w: u32, h: u32, fps: u16, frames: impl Iterator<Item = Vec<u8>>) -> Res<()> {
    let child = std::process::Command::new("ffmpeg")
        .args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", &format!("{w}x{h}"), "-r", &fps.max(1).to_string(), "-i", "-"])
        .args(["-vf", "pad=ceil(iw/2)*2:ceil(ih/2)*2", "-c:v", "libx264", "-pix_fmt", "yuv420p", "-f", "mp4"])
        .arg(path)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("ffmpeg не запустился: {e}"))?;
    feed_video(child, frames)
}

fn feed_video(mut child: std::process::Child, mut frames: impl Iterator<Item = Vec<u8>>) -> Res<()> {
    use std::io::Read;
    // Читаем параллельно с записью кадров, иначе обе трубы могут заполниться.
    // Для сообщения об ошибке достаточно последних 16 КиБ.
    let mut stderr = child.stderr.take().expect("piped stderr");
    let reader = std::thread::Builder::new().spawn(move || {
        let mut tail = Vec::new();
        let mut buf = [0; 8192];
        loop {
            match stderr.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    tail.extend_from_slice(&buf[..n]);
                    tail.drain(..tail.len().saturating_sub(16384));
                }
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => break,
            }
        }
        tail
    }).map_err(|e| {
        let _ = child.kill();
        let _ = child.wait();
        e.to_string()
    })?;
    let mut stdin = child.stdin.take().expect("piped stdin");
    let written = frames.try_for_each(|f| stdin.write_all(&f));
    drop(stdin);
    let status = child.wait();
    let tail = reader.join().map_err(|_| "ffmpeg: stderr")?;
    let status = status.map_err(|e| e.to_string())?;
    if !status.success() {
        return Err(format!("ffmpeg ({status}): {}", String::from_utf8_lossy(&tail).trim()));
    }
    written.map_err(|e| format!("ffmpeg: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "linux")]
    #[test]
    fn video_drains_errors_while_feeding_frames() {
        use std::process::{Command, Stdio};
        let dir = std::env::temp_dir().join(format!("gs-video-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("old.mp4");
        std::fs::write(&path, b"old").unwrap();
        let error = publish(&path, |tmp| {
            let child = Command::new("timeout")
                .args(["5", "sh", "-c", r#"echo partial > "$1"
                    head -c 2097152 /dev/zero >&2
                    cat >/dev/null
                    echo encoder-failed >&2
                    exit 1"#, "encoder"])
                .arg(tmp).stdin(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
            feed_video(child, std::iter::once(vec![0; 2 << 20]))
        }).unwrap_err();
        assert_eq!(std::fs::read(&path).unwrap(), b"old");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        std::fs::remove_dir_all(dir).unwrap();
        assert!(error.contains("encoder-failed"));
        assert!(error.len() < 65536);
    }

    #[test]
    #[ignore = "requires ffmpeg with libx264 and ffprobe"]
    fn mp4_odd_canvas_roundtrip() {
        let path = std::env::temp_dir().join(format!("gs-video-{}.mp4", std::process::id()));
        video(&path, 17, 9, 24, (0..24).map(|i| vec![i; 17 * 9 * 4])).unwrap();
        let probe = std::process::Command::new("ffprobe")
            .args(["-v", "error", "-count_frames", "-show_entries", "stream=width,height,nb_read_frames,duration", "-of", "default=nw=1"])
            .arg(&path).output().unwrap();
        std::fs::remove_file(path).unwrap();
        assert!(probe.status.success());
        let info = String::from_utf8(probe.stdout).unwrap();
        for field in ["width=18", "height=10", "nb_read_frames=24", "duration=1.000000"] {
            assert!(info.lines().any(|line| line == field), "{info}");
        }
    }

    fn frames(n: usize) -> Vec<Vec<u8>> {
        (0..n).map(|k| (0..16 * 8).flat_map(|i| if i % 16 == k { [255, 0, 0, 255] } else { [255, 255, 255, 255] }).collect()).collect()
    }

    #[test]
    fn failed_export_preserves_existing_files() {
        let dir = std::env::temp_dir().join(format!("gs-export-check-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("a.gif");
        std::fs::write(&path, b"old").unwrap();
        assert!(gif(&path, 16, 8, 10, true, std::iter::once(vec![0; 3])).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"old");
        assert!(apng_stream(&path, 16, 8, 10, true, 2, frames(1).into_iter()).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"old");
        let occupied = dir.join("seq_0002.png");
        std::fs::write(&occupied, b"original").unwrap();
        assert!(png_sequence(&dir.join("seq.png"), 16, 8, frames(3).into_iter()).is_err());
        assert_eq!(std::fs::read(&occupied).unwrap(), b"original");
        assert!(!dir.join("seq_0001.png").exists());
        assert!(!dir.join("seq_0003.png").exists());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn one_second_exports_keep_duration() {
        for fps in [30, 24, 60] {
            let path = std::env::temp_dir().join(format!("gs-clock-{}-{fps}.gif", std::process::id()));
            let pixels = || (0..fps).map(|_| vec![255, 0, 0, 255, 0, 0, 0, 0]);
            gif(&path, 2, 1, fps, false, pixels()).unwrap();
            let data = std::fs::read(&path).unwrap();
            std::fs::remove_file(&path).unwrap();
            let mut opts = gif::DecodeOptions::new();
            opts.set_color_output(gif::ColorOutput::RGBA);
            let mut dec = opts.read_info(&data[..]).unwrap();
            let mut ticks = Vec::new();
            while let Some(f) = dec.read_next_frame().unwrap() {
                assert_eq!((f.buffer[3], f.buffer[7]), (255, 0));
                assert_eq!(f.dispose, gif::DisposalMethod::Background);
                ticks.push(f.delay);
            }
            let sheet = build_sheet(&path, (2, 1), 0, 0, fps, 1, pixels()).unwrap();
            let ms: Vec<u16> = sheet.json.split(r#""duration_ms": "#).skip(1)
                .map(|s| s.split_whitespace().next().unwrap().parse().unwrap()).collect();
            assert_eq!((ticks.len(), ms.len()), (fps as usize, fps as usize));
            assert_eq!((ticks.iter().sum::<u16>(), ms.iter().sum::<u16>()), (100, 1000));
        }
    }

    #[test]
    fn gif_and_apng_decode_back() {
        let dir = std::env::temp_dir().join(format!("gs-anim-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let g = dir.join("a.gif");
        gif(&g, 16, 8, 10, true, frames(5).into_iter()).unwrap();
        let mut opts = gif::DecodeOptions::new();
        opts.set_color_output(gif::ColorOutput::RGBA);
        let mut dec = opts.read_info(std::fs::File::open(&g).unwrap()).unwrap();
        let mut n = 0;
        while let Some(f) = dec.read_next_frame().unwrap() {
            assert_eq!(f.delay, 10);
            n += 1;
        }
        assert_eq!(n, 5);
        let a = dir.join("a.png");
        apng(&a, 16, 8, 12, true, frames(4)).unwrap();
        let dec = png::Decoder::new(std::fs::File::open(&a).unwrap());
        let r = dec.read_info().unwrap();
        let ac = r.info().animation_control().unwrap();
        assert_eq!((ac.num_frames, ac.num_plays), (4, 0));
        let seq = png_sequence(&dir.join("k.png"), 16, 8, frames(3).into_iter()).unwrap();
        assert_eq!(seq.len(), 3);
        assert!(seq[2].ends_with("k_0003.png"));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn multi_output_archives_decode_and_fail_atomically() {
        use std::io::Read;
        let dir = std::env::temp_dir().join(format!("gs-anim-zip-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("export.zip");
        for sheet in [true, false] {
            animation_zip(&path, sheet, 16, 8, 12, 7, frames(3).into_iter()).unwrap();
            let mut zip = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
            assert_eq!(zip.len(), if sheet { 2 } else { 3 });
            if sheet {
                let mut json = String::new();
                zip.by_name("sheet.json").unwrap().read_to_string(&mut json).unwrap();
                assert!(json.contains("sheet.png") && json.contains("frame_009"));
                let mut data = Vec::new();
                zip.by_name("sheet.png").unwrap().read_to_end(&mut data).unwrap();
                let (w,h,_) = paint_core::io::decode_png(&data).unwrap();
                assert_eq!((w,h), (32,16));
            } else {
                for (i, expected) in frames(3).into_iter().enumerate() {
                    let mut data = Vec::new();
                    zip.by_name(&format!("frame_{:04}.png", i+1)).unwrap().read_to_end(&mut data).unwrap();
                    assert_eq!(paint_core::io::decode_png(&data).unwrap().2, expected);
                }
            }
        }
        let original = std::fs::read(&path).unwrap();
        assert!(animation_zip(&path, true, 16, 8, 12, 7, std::iter::once(vec![])).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), original);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn sheet_preserves_unconfirmed_metadata_and_checks_dimensions() {
        let dir = std::env::temp_dir().join(format!("gs-anim-pair-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let png = dir.join("sheet.png");
        let json = dir.join("sheet.json");
        std::fs::write(&png, b"old").unwrap();
        std::fs::write(&json, b"notes").unwrap();
        assert!(sprite_sheet(&png, &json, 16, 8, 2, 0, 10, 0, frames(2).into_iter()).is_err());
        assert_eq!(std::fs::read(&png).unwrap(), b"old");
        assert_eq!(std::fs::read(&json).unwrap(), b"notes");
        std::fs::remove_file(&json).unwrap();
        assert!(sprite_sheet(&png, &json, 16, 8, 2, u32::MAX, 10, 0, frames(2).into_iter()).is_err());
        assert!(sprite_sheet(&dir, &json, 16, 8, 2, 0, 10, 0, frames(2).into_iter()).is_err());
        assert!(!json.exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn sprite_sheet_packs_grid_and_json() {
        let dir = std::env::temp_dir().join(format!("gs-sheet-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let png = dir.join("sheet.png");
        let json = dir.join("sheet.json");
        // 5 кадров 16×8, 2 колонки → 3 ряда, зазор 1 px. Кадр k красный в пикселе (k, 0).
        let (aw, ah, n) = sprite_sheet(&png, &json, 16, 8, 2, 1, 10, 3, frames(5).into_iter()).unwrap();
        assert_eq!((aw, ah, n), (33, 26, 5)); // 2×16+1=33; 3×8+2=26
        let (dw, dh, img) = paint_core::io::load_png(&png).unwrap();
        assert_eq!((dw, dh), (33, 26));
        let px = |x: u32, y: u32| &img[((y * aw + x) * 4) as usize..];
        // Кадр 0 — ячейка (0,0): красный в (0,0); кадр 1 — ячейка (17,0): красный в (18,0);
        // кадр 4 — ячейка (0,18): красный в (4,18).
        assert_eq!(&px(0, 0)[..3], &[255u8, 0, 0]);
        assert_eq!(&px(18, 0)[..3], &[255u8, 0, 0]);
        assert_eq!(&px(4, 18)[..3], &[255u8, 0, 0]);
        // Зазор между кадрами прозрачен.
        assert_eq!(&px(16, 0)[..4], &[0u8, 0, 0, 0]);
        // Фон ячеек — белый (кадры из frames() белые, кроме красного пикселя).
        assert_eq!(&px(5, 0)[..3], &[255u8, 255, 255]);
        // JSON: счётчик, имена от 3-го кадра таймлайна, координаты, длительность.
        let text = std::fs::read_to_string(&json).unwrap();
        assert!(text.contains("\"frame_count\": 5"));
        assert!(text.contains("\"name\": \"frame_003\""));
        assert!(text.contains("\"name\": \"frame_007\""));
        assert!(text.contains("\"x\": 17"));
        assert!(text.contains("\"y\": 18"));
        assert!(text.contains("\"duration_ms\": 100"));
        assert!(text.contains("\"image\": \"sheet.png\""));
        std::fs::remove_dir_all(dir).ok();
    }
}
