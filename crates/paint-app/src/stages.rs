//! Optional stroke checkpoints. Keep the newest pending snapshot while a save runs.
use paint_core::Document;
use std::path::{Path, PathBuf};

type Stage = (PathBuf, String, Document);

#[derive(Default)]
pub struct Writer {
    running: Option<std::thread::JoinHandle<Result<(), String>>>,
    pending: Option<Stage>,
}

impl Writer {
    pub fn busy(&self) -> bool {
        self.running.is_some()
    }

    pub fn submit(&mut self, dir: PathBuf, title: String, doc: Document) {
        let stage = (dir, title, doc);
        if self.running.is_some() {
            self.pending = Some(stage);
        } else {
            self.running = Some(std::thread::spawn(move || save(stage)));
        }
    }

    pub fn poll(&mut self) -> Option<String> {
        if !self.running.as_ref()?.is_finished() {
            return None;
        }
        let result = self
            .running
            .take()?
            .join()
            .unwrap_or_else(|_| Err("SAI2: worker failed".into()));
        if let Some(stage) = self.pending.take() {
            self.running = Some(std::thread::spawn(move || save(stage)));
        }
        result.err()
    }
}

impl Drop for Writer {
    fn drop(&mut self) {
        if let Some(job) = self.running.take() {
            let _ = job.join();
        }
        if let Some(stage) = self.pending.take() {
            let _ = save(stage);
        }
    }
}

pub fn list(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut paths: Vec<_> = entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .map(|e| e.path())
        .filter(|p| {
            let Some(name) = p.file_name().and_then(|s| s.to_str()) else {
                return false;
            };
            let mut parts = name.splitn(4, '-');
            name.ends_with(".sai2")
                && parts.next() == Some("gs")
                && parts
                    .next()
                    .is_some_and(|s| s.len() == 20 && s.parse::<u128>().is_ok())
                && parts.next().is_some_and(|s| s.parse::<u32>().is_ok())
                && parts.next().is_some()
        })
        .collect();
    paths.sort_unstable_by(|a, b| b.cmp(a));
    paths
}

fn save((dir, title, doc): Stage) -> Result<(), String> {
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_nanos();
    let safe: String = title
        .chars()
        .take(40)
        .map(|c| {
            if c.is_alphanumeric() || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let path = dir.join(format!("gs-{stamp:020}-{}-{safe}.sai2", std::process::id()));
    paint_formats::sai2_write::save(&doc, &path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut total = 0u64;
    for (i, item) in list(&dir).into_iter().enumerate() {
        total = total.saturating_add(item.metadata().map_err(|e| e.to_string())?.len());
        if i >= 20 || (i > 0 && total > 2_147_483_648) {
            std::fs::remove_file(item).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

#[test]
fn versions_roundtrip_and_retain_unrelated_files() {
    let dir = std::env::temp_dir().join(format!(
        "gs-stage-{}-{:?}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&dir).unwrap();
    std::fs::write(dir.join("other.sai2"), b"ignore").unwrap();
    for i in 0..21 {
        std::fs::write(dir.join(format!("gs-{i:020}-1-test.sai2")), b"test").unwrap();
    }
    save((dir.clone(), "../sample".into(), Document::new(16, 24))).unwrap();
    let paths = list(&dir);
    assert_eq!(paths.len(), 20);
    assert_eq!(
        paint_formats::sai2_doc::load(&paths[0])
            .unwrap()
            .document
            .height,
        24
    );
    assert!(dir.join("other.sai2").exists());
    std::fs::remove_dir_all(dir).unwrap();
}

#[derive(Default)]
pub(super) struct Panel {
    entries: Option<Vec<(PathBuf, String)>>,
    selected: usize,
    preview: Option<(usize, Option<eframe::egui::TextureHandle>)>,
    pending: Option<(usize, std::thread::JoinHandle<Option<eframe::egui::ColorImage>>)>,
}

impl Panel {
    pub(super) fn show(&mut self, ui: &mut eframe::egui::Ui) -> Option<PathBuf> {
        use crate::i18n::tr;
        use eframe::egui;
        let paths = self.entries.get_or_insert_with(|| crate::settings::dir()
            .map(|d| list(&d.join("stroke-versions"))).unwrap_or_default().into_iter().enumerate().map(|(i, path)| {
                let label = crate::PaintApp::stage_entry_label(i+1, &path);
                (path, label)
            }).collect());
        if paths.is_empty() {
            ui.weak(tr("Нет сохранённых версий"));
            return None;
        }
        let mut accept = false;
        egui::ScrollArea::vertical().max_height((ui.ctx().screen_rect().height() * 0.32).min(280.)).show(ui, |ui| {
            for (i, (_, label)) in paths.iter().enumerate() {
                let r = ui.selectable_label(i == self.selected, label);
                if r.clicked() { self.selected = i; }
                accept |= r.double_clicked();
            }
        });
        let path = &paths[self.selected].0;
        if self.pending.as_ref().is_some_and(|(_, worker)| worker.is_finished()) {
            let (i, worker) = self.pending.take().unwrap();
            let tex = worker.join().ok().flatten().map(|image| ui.ctx().load_texture("restore", image, Default::default()));
            self.preview = Some((i, tex));
        }
        ui.separator();
        ui.vertical_centered(|ui| {
            if let Some((_, tex)) = self.preview.as_ref().filter(|(i, _)| *i == self.selected) {
                if let Some(tex) = tex {
                    ui.add(egui::Image::new(tex).max_height(150.).max_width(ui.available_width()));
                } else { ui.weak("—"); }
            } else {
                if self.pending.is_none() {
                    let file = path.clone();
                    self.pending = Some((self.selected, std::thread::spawn(move || {
                        let (w,h,rgba) = paint_formats::preview::thumbnail(&file, 256)?;
                        Some(egui::ColorImage::from_rgba_unmultiplied([w as usize,h as usize], &rgba))
                    })));
                }
                ui.spinner();
            }
        });
        crate::dialog_actions(ui, |ui| { accept |= ui.button(tr("Восстановить")).clicked(); });
        accept.then(|| path.clone())
    }
}
