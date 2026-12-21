//! Библиотека кистей: сторонние кисти (Clip Studio, Krita, Photoshop, GIMP, файлы GrazySAI)
//! хранятся в своей папке программы, `library/`: каждая кисть — файл `<id>.gsbrush` и образец
//! мазка `<id>.png`; сведения (имя, откуда, набор, метки, избранное, «новая») — в `library.txt`.
//! Исходные файлы копируются в `library/originals/` — библиотека не зависит от того, где они
//! лежали. Окно библиотеки — в `main.rs`.

use crate::i18n::{tr, trf};
use paint_brush::{Brush, Kv};
use std::path::{Path, PathBuf};

/// Одна кисть библиотеки.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub id: String,
    pub name: String,
    /// Original import label, retained only when renamed by the user.
    pub import_name: Option<String>,
    /// Откуда: «Clip Studio», «Krita», «Photoshop», «GIMP», «GrazySAI».
    pub source: String,
    /// Набор — имя исходного файла без расширения.
    pub set: String,
    pub tags: Vec<String>,
    pub fav: bool,
    /// Добавлена и ещё не просмотрена.
    pub new: bool,
    /// Когда добавлена (секунды от 1970).
    pub added: u64,
}

pub struct Library {
    pub dir: PathBuf,
    pub entries: Vec<Entry>,
}

/// One directory scan per batch, including suffixes beyond gaps in the numbering.
#[derive(Default)]
pub struct Originals {
    names: std::collections::HashMap<String, std::collections::BTreeSet<u32>>,
    scanned: bool,
}

impl Originals {
    fn reserve(&mut self, stem: &str) {
        self.names.entry(stem.to_owned()).or_default().insert(1);
        if let Some((base, suffix)) = stem.strip_suffix(')').and_then(|s| s.rsplit_once(" (")) {
            if let Ok(n) = suffix.parse::<u32>() {
                if n > 1 && suffix == n.to_string() {
                    self.names.entry(base.to_owned()).or_default().insert(n);
                }
            }
        }
    }

    fn scan(&mut self, dir: &Path, entries: &[Entry]) -> std::io::Result<()> {
        if self.scanned { return Ok(()); }
        for file in std::fs::read_dir(dir)? {
            if let Some(stem) = file?.path().file_stem() {
                self.reserve(&stem.to_string_lossy());
            }
        }
        for e in entries { self.reserve(&e.set); }
        self.scanned = true;
        Ok(())
    }
}

/// Расширения файлов, которые принимает библиотека.
pub const EXTS: [&str; 11] = ["saitdat", "saitgrp", "sut", "bfps", "kpp", "bundle", "abr", "gbr", "gih", "gsbrush", "gsbrushes"];

pub fn is_brush_file(p: &Path) -> bool {
    let Some(ext) = p.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase) else { return false };
    // форма россыпи SAI 2: `.ini` с картинкой `.bmp` рядом
    if ext == "ini" {
        return p.with_extension("bmp").exists() && std::fs::read_to_string(p).is_ok_and(|t| t.contains("Scattering"));
    }
    EXTS.contains(&ext.as_str())
}

impl Library {
    /// Библиотека из своей папки программы (`None` — настройки выключены).
    pub fn open() -> Option<Self> {
        Some(Self::at(crate::settings::dir()?.join("library")))
    }

    pub fn at(dir: PathBuf) -> Self {
        let s = std::fs::read_to_string(dir.join("library.txt")).map(|t| Kv::from_text(&t)).unwrap_or_default();
        let count = s.str("count").and_then(|v| v.parse::<usize>().ok()).unwrap_or(0);
        // Read only actual rows, in numeric order, ignoring stale keys after deletion.
        let mut rows: Vec<_> = s.keys().filter_map(|key| {
            let index = key.strip_suffix(".id")?.parse::<usize>().ok()?;
            (index < count).then_some(index)
        }).collect();
        rows.sort_unstable();
        rows.dedup();
        let entries = rows.into_iter()
            .filter_map(|i| {
                let k = |f: &str| format!("{i}.{f}");
                let id = s.str(&k("id"))?.to_string();
                // id — только буквы и цифры: из него строится имя файла
                if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric()) {
                    return None;
                }
                Some(Entry {
                    name: s.str(&k("name")).unwrap_or("").to_string(),
                    import_name: s.str(&k("import_name")).map(str::to_owned),
                    source: s.str(&k("source")).unwrap_or("").to_string(),
                    set: s.str(&k("set")).unwrap_or("").to_string(),
                    tags: s.str(&k("tags")).unwrap_or("").split(',').map(str::trim).filter(|t| !t.is_empty()).map(str::to_string).collect(),
                    fav: s.bool(&k("fav")).unwrap_or(false),
                    new: s.bool(&k("new")).unwrap_or(false),
                    added: s.str(&k("added")).and_then(|v| v.parse().ok()).unwrap_or(0),
                    id,
                })
            })
            .filter(|e| dir.join(format!("{}.gsbrush", e.id)).is_file())
            .collect();
        Self { dir, entries }
    }

    pub fn save(&self) -> Result<(), String> {
        self.save_entries(self.entries.iter())
    }

    fn save_entries<'a>(&self, entries: impl Iterator<Item = &'a Entry>) -> Result<(), String> {
        let mut s = Kv::default();
        let mut count = 0;
        for (i, e) in entries.enumerate() {
            count += 1;
            let k = |f: &str| format!("{i}.{f}");
            s.set(&k("id"), &e.id);
            s.set(&k("name"), &e.name);
            if let Some(name) = &e.import_name { s.set(&k("import_name"), name); }
            s.set(&k("source"), &e.source);
            s.set(&k("set"), &e.set);
            s.set(&k("tags"), e.tags.join(", "));
            s.set(&k("fav"), e.fav as u8);
            s.set(&k("new"), e.new as u8);
            s.set(&k("added"), e.added);
        }
        s.set("count", count);
        let path = self.dir.join("library.txt");
        std::fs::create_dir_all(&self.dir)
            .and_then(|_| paint_core::io::write_atomic(&path, s.to_text().as_bytes()))
            .map_err(|e| trf("Не удалось сохранить {0}: {1}", &[&path.display(), &e]))
    }

    /// Revert only the uncommitted tail of a batch. Keep the original backups.
    pub fn rollback_import(&mut self, start: usize) {
        for entry in self.entries.drain(start..) {
            for ext in ["gsbrush", "png"] {
                let _ = std::fs::remove_file(self.dir.join(format!("{}.{ext}", entry.id)));
            }
        }
    }

    fn fresh_id(&self) -> String {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_micros());
        let mut n = 0u32;
        loop {
            let id = format!("b{t:x}{n}");
            if !self.entries.iter().any(|e| e.id == id) && !self.dir.join(format!("{id}.gsbrush")).exists()
                && !self.dir.join(format!("{id}.png")).exists() {
                return id;
            }
            n += 1;
        }
    }

    /// Добавить кисть: файл кисти и образец мазка; возвращает её id.
    pub fn add(&mut self, brush: &Brush, name: &str, source: &str, set: &str) -> Result<String, String> {
        std::fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        let id = self.fresh_id();
        paint_brush::save(&self.dir.join(format!("{id}.gsbrush")), &[(brush, name.to_string())]).map_err(crate::i18n::brush_error)?;
        let (w, h) = (240, 60);
        let rgba = brush.preview_layer_rgba(w, h);
        let _ = paint_core::io::save_image(&self.dir.join(format!("{id}.png")), w, h, &rgba);
        let added = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        self.entries.push(Entry { id: id.clone(), name: name.to_string(), import_name: None, source: source.to_string(), set: set.to_string(), tags: Vec::new(), fav: false, new: true, added });
        Ok(id)
    }

    /// Кисть из библиотеки (картинки отпечатков и текстуры — в свою папку программы).
    pub fn load(&self, id: &str) -> Option<Brush> {
        let files = paint_formats::pack::read(&self.dir.join(format!("{id}.gsbrush"))).ok()?;
        paint_brush::from_files(&files, tr("Кисть")).ok()?.into_iter().next()
    }

    /// Образец мазка: RGBA и размер.
    pub fn preview(&self, id: &str) -> Option<(u32, u32, Vec<u8>)> {
        paint_core::io::load_image(&self.dir.join(format!("{id}.png"))).ok()
    }

    pub fn remove(&mut self, id: &str) -> Result<(), String> {
        self.remove_matching(|entry| entry.id == id).map(|_| ())
    }

    /// Исходные файлы в originals/ сохраняются как резервные копии.
    pub fn remove_set(&mut self, set: &str) -> Result<Vec<String>, String> {
        self.remove_matching(|entry| !set.is_empty() && entry.set == set)
    }

    fn remove_matching(&mut self, matches: impl Fn(&Entry) -> bool) -> Result<Vec<String>, String> {
        let ids: Vec<_> = self.entries.iter().filter(|e| matches(e)).map(|e| e.id.clone()).collect();
        if ids.is_empty() { return Ok(ids); }
        // Publish the new index before changing the live list or deleting any files.
        self.save_entries(self.entries.iter().filter(|e| !matches(e)))?;
        self.entries.retain(|e| !matches(e));
        let retained: std::collections::HashSet<_> = self.entries.iter().map(|e| &e.id).collect();
        for id in &ids {
            if retained.contains(id) { continue; }
            for ext in ["gsbrush", "png"] {
                let _ = std::fs::remove_file(self.dir.join(format!("{id}.{ext}")));
            }
        }
        Ok(ids)
    }

    pub fn edit(&mut self, id: &str, change: impl FnOnce(&mut Entry)) -> Result<(), String> {
        let Some(i) = self.entries.iter().position(|e| e.id == id) else { return Ok(()) };
        let mut draft = self.entries[i].clone();
        change(&mut draft);
        if draft != self.entries[i] {
            self.save_entries(self.entries.iter().enumerate().map(|(j, e)| if i == j { &draft } else { e }))?;
            self.entries[i] = draft;
        }
        Ok(())
    }

    pub fn mark_seen(&mut self) -> Result<(), String> {
        let fresh: Vec<_> = self.entries.iter().enumerate().filter_map(|(i, e)| e.new.then_some(i)).collect();
        if fresh.is_empty() { return Ok(()); }
        for &i in &fresh { self.entries[i].new = false; }
        if let Err(error) = self.save() {
            for i in fresh { self.entries[i].new = true; }
            return Err(error);
        }
        Ok(())
    }

    #[cfg(test)]
    pub fn get_mut(&mut self, id: &str) -> Option<&mut Entry> {
        self.entries.iter_mut().find(|e| e.id == id)
    }

    /// Повторный импорт использует ту же копию. Для одноимённых файлов
    /// с другим содержимым возвращаем номер, общий для копии и набора.
    pub fn keep_original(&self, path: &Path, originals: &mut Originals) -> std::io::Result<u32> {
        use std::fs::File;
        use std::io::{ErrorKind, Read, Seek};
        let dir = self.dir.join("originals");
        let stem = path.file_stem().ok_or(ErrorKind::InvalidInput)?;
        std::fs::create_dir_all(&dir)?;
        let mut input = File::open(path)?;
        let len = input.metadata()?.len();
        originals.scan(&dir, &self.entries)?;
        let key = stem.to_string_lossy();
        let target = |number: u32| {
            let mut name = stem.to_os_string();
            if number > 1 { name.push(format!(" ({number})")); }
            if let Some(ext) = path.extension() {
                name.push(".");
                name.push(ext);
            }
            dir.join(name)
        };
        // Compare existing copies before filling a hole left by a removed backup.
        let used = originals.names.get(key.as_ref());
        for &number in used.into_iter().flatten() {
            let to = target(number);
            let info = match to.symlink_metadata() {
                Ok(info) => info,
                Err(e) if e.kind() == ErrorKind::NotFound => continue,
                Err(e) => return Err(e),
            };
            if !info.is_file() || info.len() != len { continue; }
            input.rewind()?;
            let mut previous = File::open(&to)?;
            let (mut left, mut right) = ([0; 16384], [0; 16384]);
            loop {
                let n = input.read(&mut left)?;
                if n == 0 { return Ok(number); }
                previous.read_exact(&mut right[..n])?;
                if left[..n] != right[..n] { break; }
            }
        }
        input.rewind()?;
        for number in 1..=u32::MAX {
            if used.is_some_and(|slots| slots.contains(&number)) { continue; }
            let to = target(number);
            // A literal name such as "Ink (2)" can itself have a numbered copy.
            let candidate = to.file_stem().ok_or(ErrorKind::InvalidInput)?.to_string_lossy();
            if originals.names.get(candidate.as_ref()).is_some_and(|slots| slots.contains(&1)) { continue; }
            let mut output = match File::create_new(&to) {
                Ok(file) => file,
                Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            };
            let copied = std::io::copy(&mut input, &mut output);
            drop(output);
            copied.inspect_err(|_| { let _ = std::fs::remove_file(&to); })?;
            originals.reserve(&candidate);
            return Ok(number);
        }
        Err(ErrorKind::AlreadyExists.into())
    }

    /// Count each brush just once per tag, even if a tag was entered twice.
    pub fn groups(&self) -> (GroupCounts, GroupCounts, GroupCounts) {
        use std::collections::HashMap;
        type Counts<'a> = HashMap<&'a str, (usize, Option<usize>)>;
        fn add<'a>(counts: &mut Counts<'a>, key: &'a str, index: usize) {
            if key.is_empty() { return; }
            let (n, last) = counts.entry(key).or_default();
            if *last != Some(index) {
                *n += 1;
                *last = Some(index);
            }
        }
        fn sorted(counts: Counts<'_>) -> GroupCounts {
            let mut rows: Vec<_> = counts.into_iter().map(|(k, (n, _))| (k.to_owned(), n)).collect();
            rows.sort_by_cached_key(|(name, _)| (name.to_lowercase(), name.clone()));
            rows
        }
        let (mut sources, mut sets, mut tags) = (Counts::new(), Counts::new(), Counts::new());
        for (i, e) in self.entries.iter().enumerate() {
            add(&mut sources, &e.source, i);
            add(&mut sets, &e.set, i);
            for tag in &e.tags { add(&mut tags, tag, i); }
        }
        (sorted(sources), sorted(sets), sorted(tags))
    }
}

type GroupCounts = Vec<(String, usize)>;

/// Что показывать в окне библиотеки.
#[derive(Clone, Debug, PartialEq, Default)]
pub enum Filter {
    #[default]
    All,
    Fav,
    New,
    Source(String),
    Set(String),
    Tag(String),
}

impl Filter {
    /// The caller trims and lowercases the search once per frame.
    pub fn matches(&self, e: &Entry, q: &str) -> bool {
        let ok = match self {
            Filter::All => true,
            Filter::Fav => e.fav,
            Filter::New => e.new,
            Filter::Source(s) => &e.source == s,
            Filter::Set(s) => &e.set == s,
            Filter::Tag(t) => e.tags.contains(t),
        };
        ok && (q.is_empty() || e.name.to_lowercase().contains(q) || e.set.to_lowercase().contains(q) || e.tags.iter().any(|t| t.to_lowercase().contains(q)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Кисть добавляется, сведения переживают перезапуск, удаление убирает файлы.
    #[test]
    fn add_save_reopen_remove() {
        let dir = std::env::temp_dir().join(format!("gs-library-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut lib = Library::at(dir.clone());
        let b = paint_brush::ToolKind::Pencil.new_brush();
        let id = lib.add(&b, "Проба", "Krita", "набор").unwrap();
        lib.get_mut(&id).unwrap().tags = vec!["линии".into()];
        lib.save().unwrap();
        let back = Library::at(dir.clone());
        assert_eq!(back.entries.len(), 1);
        assert_eq!(back.entries[0].tags, vec!["линии".to_string()]);
        assert!(back.entries[0].new);
        assert!(back.load(&id).is_some());
        assert!(back.preview(&id).is_some());
        assert!(Filter::Tag("линии".into()).matches(&back.entries[0], ""));
        assert!(Filter::All.matches(&back.entries[0], "проб"));
        assert!(!Filter::Fav.matches(&back.entries[0], ""));
        let mut back = back;
        back.remove(&id).unwrap();
        assert!(Library::at(dir.clone()).entries.is_empty());
        assert!(!dir.join(format!("{id}.gsbrush")).exists());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn failed_delete_preserves_library_and_files() {
        let dir = std::env::temp_dir().join(format!("gs-delete-failure-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let mut lib = Library::at(dir.clone());
        let brush = paint_brush::ToolKind::Pencil.new_brush();
        let a = lib.add(&brush, "a", "CSP", "A").unwrap();
        lib.add(&brush, "b", "CSP", "B").unwrap();
        lib.add(&brush, "c", "CSP", "A").unwrap();
        lib.save().unwrap();
        let before = lib.entries.clone();
        let index = dir.join("library.txt");
        let backup = dir.join("saved.txt");
        std::fs::rename(&index, &backup).unwrap();
        std::fs::create_dir(&index).unwrap();
        assert!(lib.remove(&a).is_err());
        assert_eq!(lib.entries, before);
        assert!(lib.remove_set("A").is_err());
        assert_eq!(lib.entries, before);
        for entry in &before {
            assert!(lib.load(&entry.id).is_some());
            assert!(lib.preview(&entry.id).is_some());
        }
        std::fs::remove_dir(&index).unwrap();
        std::fs::rename(backup, index).unwrap();
        assert_eq!(Library::at(dir.clone()).entries, before);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn remove_set_keeps_other_sets_and_originals() {
        let dir = std::env::temp_dir().join(format!("gs-library-set-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut lib = Library::at(dir.clone());
        let brush = paint_brush::ToolKind::Pencil.new_brush();
        let a = lib.add(&brush, "a", "CSP", "set A").unwrap();
        let b = lib.add(&brush, "b", "CSP", "set A").unwrap();
        let c = lib.add(&brush, "c", "Krita", "set B").unwrap();
        std::fs::create_dir_all(dir.join("originals")).unwrap();
        std::fs::write(dir.join("originals/source.sut"), b"backup").unwrap();
        assert!(lib.remove_set("").unwrap().is_empty());
        assert_eq!(lib.remove_set("set A").unwrap(), vec![a.clone(), b.clone()]);
        assert!(!dir.join(format!("{a}.gsbrush")).exists());
        assert!(!dir.join(format!("{b}.png")).exists());
        assert!(dir.join(format!("{c}.gsbrush")).exists());
        assert!(dir.join("originals/source.sut").exists());
        let reopened = Library::at(dir.clone());
        assert_eq!(reopened.entries.len(), 1);
        assert_eq!(reopened.entries[0].id, c);
        std::fs::remove_dir_all(dir).ok();
    }
}
