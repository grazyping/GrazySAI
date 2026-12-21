use super::*;
use std::fs;
use std::path::Path;

fn dir(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("gs-{name}-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    root
}

fn app() -> PaintApp {
    let mut a = PaintApp::new(None, pen::new_feed());
    a.recovery_found.clear();
    a.new_canvas(41, 23);
    a.dirty = true;
    a
}

fn size(path: &Path) -> (u32, u32) {
    let doc = paint_formats::sai2_doc::load(path).unwrap().document;
    (doc.width, doc.height)
}

fn wait_for_save(a: &mut PaintApp) {
    let errors = a.recovery_job.take().unwrap().join().unwrap();
    assert!(errors.is_empty(), "{errors:?}");
}

#[test]
fn background_canvas_survives_switch_crash_and_restore() {
    let root = dir("multi-recover");
    let mut a = app();
    a.file = Some(root.join("first.sai2"));
    a.new_canvas(17, 9);
    assert!(!a.dirty && a.any_dirty());
    a.autosave_to(&root, Duration::from_secs(60));
    wait_for_save(&mut a);
    let first = root.join("recovery.sai2");
    assert_eq!(size(&first), (41, 23));
    a.dirty = true;
    a.autosave_to(&root, Duration::from_secs(60));
    wait_for_save(&mut a);
    let second = a.canvas.slot.as_ref().unwrap().file.clone();
    assert_ne!(first, second);
    assert_eq!(size(&second), (17, 9));
    assert!(recovery::pending(&root).is_empty());
    drop(a); // имитация прерывания без on_exit
    let mut b = app();
    b.recovery_found = recovery::pending(&root);
    assert_eq!(b.recovery_found.len(), 2);
    b.answer_recovery(true);
    b.answer_recovery(true);
    assert_eq!(b.tabs.len(), 3);
    let mut widths = vec![b.doc.width];
    widths.extend(b.tabs.iter().flatten().map(|t| t.doc.width));
    widths.sort();
    assert_eq!(widths, [17, 41, 41]);
    assert!(first.exists() && second.exists());
    let saved = root.join("saved.sai2");
    let current = b.canvas.slot.as_ref().unwrap().file.clone();
    b.save_to(saved.clone());
    assert_eq!(size(&saved), (b.doc.width, b.doc.height));
    assert!(!current.exists());
    assert!(first.exists() || second.exists());
    b.finish_recovery();
    assert!(!first.exists() && !second.exists());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn failed_restore_preserves_both_files_until_explicit_deletion() {
    let root = dir("bad-recovery");
    let file = root.join("recovery.sai2");
    let info = root.join("recovery.txt");
    fs::write(&file, b"broken").unwrap();
    fs::write(&info, b"first.sai2").unwrap();
    let mut a = app();
    a.recovery_found = recovery::pending(&root);
    a.answer_recovery(true);
    a.finish_recovery();
    assert_eq!(fs::read(&file).unwrap(), b"broken");
    assert_eq!(fs::read(&info).unwrap(), b"first.sai2");
    assert!(a.dirty);
    a.recovery_found = recovery::pending(&root);
    a.answer_recovery(false);
    assert!(!file.exists() && !info.exists());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn close_during_autosave_does_not_resurrect_a_backup() {
    let root = dir("close-recover");
    let mut a = app();
    a.autosave_to(&root, Duration::from_secs(60));
    a.close_tab(0);
    wait_for_save(&mut a);
    assert!(!root.join("recovery.sai2").exists());
    assert!(!root.join("recovery.txt").exists());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn save_as_follows_canvas_after_switch_and_renumbering() {
    let root = dir("owner");
    let file = root.join("chosen.sai2");
    let mut a = app();
    a.new_canvas(27, 18);
    a.dirty = true;
    let owner = a.canvas.id;
    a.track_dialog(files::test_reply(files::Ask::SaveAs, Some(file.clone())));
    a.new_canvas(17, 9);
    a.dirty = true;
    a.close_tab(0);
    a.poll_file_dialog();
    assert_eq!(size(&file), (27, 18));
    assert_eq!(a.canvas.id, owner);
    assert!(!a.dirty && a.any_dirty());
    assert_eq!(a.file.as_ref(), Some(&file));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn answers_for_closed_canvases_and_cancelled_exports_do_not_write() {
    let root = dir("late-dialog");
    let mut a = app();
    a.file = Some(root.join("art.sai2"));
    let path = a.export_default("png");
    fs::write(&path, b"previous").unwrap();
    a.track_dialog(files::test_reply(files::Ask::Export("png"), None));
    a.poll_file_dialog();
    assert_eq!(fs::read(&path).unwrap(), b"previous");
    for ask in [files::Ask::SaveAs, files::Ask::Export("png")] {
        let owner = a.canvas.id;
        a.track_dialog(files::test_reply(ask, Some(path.clone())));
        a.close_tab(0);
        assert_ne!(owner, a.canvas.id);
        a.poll_file_dialog();
        assert!(!path.with_extension("png.sai2").exists());
        assert_eq!(fs::read(&path).unwrap(), b"previous");
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn overwrite_check_uses_the_final_extension() {
    let root = dir("extension");
    let base = root.join("drawing");
    let path = base.with_extension("sai2");
    fs::write(&path, b"previous").unwrap();
    let mut a = app();
    assert_eq!(save_target(base.to_str().unwrap()), path);
    assert_eq!(save_target("Drawing.PSD"), PathBuf::from("Drawing.PSD"));
    a.picked_write(a.canvas.id, files::Ask::SaveAs, base);
    assert_eq!(a.confirm_write.unwrap().1, path);
    assert_eq!(fs::read(&path).unwrap(), b"previous");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn fallback_export_waits_for_confirmation() {
    let root = dir("fallback-confirm");
    let path = root.join("existing.png");
    fs::write(&path, b"original").unwrap();
    let mut a = app();
    a.export_fallback(files::Ask::Export("png"), path.clone());
    assert_eq!(fs::read(&path).unwrap(), b"original");
    assert_eq!(a.confirm_write.as_ref().unwrap().1, path);
    a.answer_write(true);
    let (w, h, _) = paint_core::io::load_image(&path).unwrap();
    assert_eq!((w, h), (41, 23));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn late_model_dialog_follows_the_original_canvas_and_layer() {
    let root = dir("model-dialog");
    let path = root.join("triangle.obj");
    fs::write(&path, b"v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n").unwrap();
    let mut a = app();
    let owner = a.canvas.id;
    let uid = a.selected_uid().unwrap();
    a.track_dialog(files::test_reply(files::Ask::Model3d(false), Some(path.clone())));
    a.doc.insert_layer(&[0], Layer::new("other"));
    a.selected = vec![0];
    a.new_canvas(32, 32);
    a.poll_file_dialog();
    assert_eq!(a.canvas.id, owner);
    assert_eq!(a.doc.layers[1].uid, uid);
    assert!(a.doc.layers[2].scene3d.is_some());
    a.track_dialog(files::test_reply(files::Ask::Model3d(true), Some(path.clone())));
    a.selected = vec![0];
    a.poll_file_dialog();
    assert_eq!(a.selected, [2]);
    assert!(a.scene_pending());
    a.track_dialog(files::test_reply(files::Ask::Model3d(false), Some(path)));
    a.close_tab(a.active_tab);
    let count = a.doc.layers.len();
    a.poll_file_dialog();
    assert_eq!(a.doc.layers.len(), count);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn brush_export_survives_grid_changes_while_dialog_is_open() {
    let root = dir("brush-dialog");
    let mut a = app();
    let path = root.join("brush.gsbrush");
    let expected = root.join("expected.gsbrush");
    a.save_brush_file(expected.clone(), a.brush_snapshot(Some(0)));
    a.track_dialog(files::test_reply(files::Ask::SaveBrush(0), Some(path.clone())));
    a.brushes.clear();
    a.poll_file_dialog();
    assert_eq!(fs::read(&path).unwrap(), fs::read(&expected).unwrap());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn added_brush_extension_requires_confirmation_and_keeps_snapshot() {
    let root = dir("brush-confirm");
    let mut a = app();
    let base = root.join("set");
    let path = base.with_extension("gsbrushes");
    fs::write(&path, b"original").unwrap();
    for yes in [false, true] {
        a.track_dialog(files::test_reply(files::Ask::SaveBrushSet, Some(base.clone())));
        a.poll_file_dialog();
        assert_eq!(a.confirm_write.as_ref().unwrap().1, path);
        assert_eq!(fs::read(&path).unwrap(), b"original");
        if yes { a.brushes.clear(); }
        a.answer_write(yes);
    }
    assert!(!paint_formats::pack::read(&path).unwrap().is_empty());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn large_settings_lists_survive_restart() {
    let mut original = app();
    original.tool_groups = (0..65).map(|i| format!("group {i}")).collect();
    original.tool_group = 64;
    original.brushes.resize(1000, original.brushes[0].clone());
    original.brushes[999].custom = Some("last brush".into());
    original.brushes[999].group = 64;
    original.brush = 999;
    original.canvas_presets = (1..=201).map(|i| (format!("preset {i}"), i, i + 1)).collect();
    original.swatch_sets = (0..101).map(|i| (format!("palette {i}"), vec![None; SWATCHES])).collect();
    original.swatch_sets[99].1[0] = Some(Color32::RED);
    original.swatch_set = 100;
    original.swatches[1] = Some(Color32::BLUE);
    let saved = original.collect_settings(settings::Settings::default()).to_text();
    let mut restored = app();
    restored.apply_settings(settings::Settings::from_text(&saved));
    assert_eq!(restored.brushes.len(), 1000);
    assert_eq!(restored.brushes[999].custom.as_deref(), Some("last brush"));
    assert_eq!(restored.brushes[999].group, 64);
    assert_eq!(restored.tool_groups, original.tool_groups);
    assert_eq!(restored.tool_group, 64);
    assert_eq!(restored.canvas_presets, original.canvas_presets);
    assert_eq!(restored.swatch_sets.len(), 101);
    assert_eq!(restored.swatch_sets[99].1[0], Some(Color32::RED));
    assert_eq!(restored.swatch_set, 100);
    assert_eq!(restored.swatches[1], Some(Color32::BLUE));
}

#[test]
fn settings_counts_are_bounded_by_actual_entries() {
    let mut restored = app();
    let mut s = settings::Settings::default();
    for key in ["tools.count", "tool_groups.count", "swatch_set.count", "canvas_preset.count"] {
        s.set(key, usize::MAX);
    }
    s.set("tool_groups.0", "first");
    s.set("tool_groups.5", "last");
    s.set("tool_group", 5);
    s.set("canvas_preset.4", "kept|120|240");
    s.set("swatch_set.3.name", "kept");
    s.set("swatch_set.7.name", "active");
    s.set("swatch_set.cur", 7);
    restored.apply_settings(s);
    assert_eq!(restored.tool_groups, ["first", "last"]);
    assert_eq!(restored.tool_group, 1);
    assert_eq!(restored.canvas_presets, [("kept".into(), 120, 240)]);
    assert_eq!(restored.swatch_sets.len(), 2);
    assert_eq!(restored.swatch_set, 1);
    assert_eq!(restored.swatch_sets[1].0, "active");
}

#[test]
fn removing_another_palette_keeps_live_colors_after_restart() {
    for removed in [0, 2] {
        let mut a = app();
        a.swatch_sets = ["A", "B", "C"].map(|name| (name.into(), vec![None; SWATCHES])).to_vec();
        a.swatch_set = 1;
        a.swatches[0] = Some(Color32::RED);
        a.remove_swatch_set(removed);
        assert_eq!(a.swatch_sets[a.swatch_set].0, "B");
        assert_eq!(a.swatches[0], Some(Color32::RED));
        let saved = a.collect_settings(settings::Settings::default()).to_text();
        let mut restored = app();
        restored.apply_settings(settings::Settings::from_text(&saved));
        assert_eq!(restored.swatch_sets[restored.swatch_set].0, "B");
        assert_eq!(restored.swatches[0], Some(Color32::RED));
    }
}

#[test]
fn removing_active_palette_selects_neighbor_and_keeps_last_set() {
    let mut a = app();
    a.swatch_sets = ["A", "B", "C"].map(|name| (name.into(), vec![None; SWATCHES])).to_vec();
    a.swatch_sets[1].1[0] = Some(Color32::BLUE);
    a.swatch_set = 0;
    a.remove_swatch_set(0);
    assert_eq!(a.swatch_sets[a.swatch_set].0, "B");
    assert_eq!(a.swatches[0], Some(Color32::BLUE));
    a.remove_swatch_set(0);
    a.remove_swatch_set(0);
    assert_eq!(a.swatch_sets.len(), 1);
    assert_eq!(a.swatch_sets[a.swatch_set].0, "C");
}

#[test]
fn new_palette_does_not_reuse_a_surviving_name() {
    let mut a = app();
    let second = a.add_swatch_set();
    let existing = a.swatch_sets[second].0.clone();
    a.remove_swatch_set(0);
    let new = a.add_swatch_set();
    assert_ne!(a.swatch_sets[new].0, existing);
    a.switch_swatch_set(new);
    a.remove_swatch_set(new);
    assert_eq!(a.swatch_set, 0);
    assert_eq!(a.swatch_sets[0].0, existing);
}

#[test]
fn library_import_rolls_back_when_index_cannot_be_written() {
    let root = dir("library-index-write");
    let folder = root.join("library");
    let index = folder.join("library.txt");
    fs::create_dir_all(&index).unwrap();
    let src = root.join("new.gsbrush");
    let mut a = app();
    let mut lib = library::Library::at(folder.clone());
    let old = lib.add(&a.brushes[0].brush, "existing", "test", "set").unwrap();
    paint_brush::save(&src, &[(&a.brushes[0].brush, "new".into())]).unwrap();
    let original = fs::read(&src).unwrap();
    a.lib = Some(lib);
    a.import_to_library(&src);
    let lib = a.lib.as_ref().unwrap();
    assert_eq!(lib.entries.len(), 1);
    assert_eq!(lib.entries[0].id, old);
    assert!(lib.load(&old).is_some() && lib.preview(&old).is_some());
    assert_eq!(fs::read_dir(&folder).unwrap().flatten().filter(|e| e.path().is_file()).count(), 2);
    assert!(a.status.contains("library.txt"));
    assert_eq!(fs::read(&src).unwrap(), original);
    fs::remove_dir(index).unwrap();
    a.import_to_library(&src);
    assert_eq!(library::Library::at(folder).entries.len(), 2);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn library_import_reports_unwritable_storage() {
    let root = dir("library-write-fail");
    let folder = root.join("library");
    fs::write(&folder, b"occupied").unwrap();
    let mut a = app();
    let src = root.join("test.gsbrush");
    paint_brush::save(&src, &[(&a.brushes[0].brush, "test".into())]).unwrap();
    a.lib = Some(library::Library::at(folder.clone()));
    a.import_to_library(&src);
    assert!(a.status.contains("test.gsbrush"));
    assert!(a.lib.as_ref().unwrap().entries.is_empty());
    assert_eq!(fs::read(&folder).unwrap(), b"occupied");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn library_import_keeps_distinct_same_named_sources() {
    let root = dir("library-same-name");
    let folder = root.join("library");
    let mut a = app();
    a.lib = Some(library::Library::at(folder.clone()));
    let mut sources = Vec::new();
    for (name, size) in [("A", 13.0), ("B", 27.0)] {
        let dir = root.join(name);
        fs::create_dir(&dir).unwrap();
        let path = dir.join("sample.gsbrush");
        let mut brush = a.brushes[0].brush.clone();
        brush.params.size = size;
        paint_brush::save(&path, &[(&brush, "sample".into())]).unwrap();
        sources.push(path);
    }
    a.import_batch(sources.clone());
    assert_eq!(a.lib.as_ref().unwrap().entries.len(), 2);
    a.lib = Some(library::Library::at(folder.clone()));
    a.import_batch(sources.clone());
    let saved = library::Library::at(folder.clone());
    assert_eq!(saved.entries.len(), 2);
    assert_eq!(saved.load(&saved.entries[0].id).unwrap().params.size, 13.0);
    assert_eq!(saved.load(&saved.entries[1].id).unwrap().params.size, 27.0);
    let backups: Vec<_> = fs::read_dir(folder.join("originals")).unwrap()
        .map(|entry| fs::read(entry.unwrap().path()).unwrap()).collect();
    assert_eq!(backups.len(), 2);
    for src in sources { assert!(backups.contains(&fs::read(src).unwrap())); }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn library_sparse_index_preserves_order_and_exact_dates() {
    let root = dir("library-sparse");
    let mut kv = settings::Settings::default();
    kv.set("count", 100001);
    for i in [2, 10, 100000, 100001] {
        kv.set(&format!("{i}.id"), format!("b{i}"));
        kv.set(&format!("{i}.added"), 1700000001u64);
        fs::write(root.join(format!("b{i}.gsbrush")), []).unwrap();
    }
    fs::write(root.join("library.txt"), kv.to_text()).unwrap();
    let lib = library::Library::at(root.clone());
    assert_eq!(lib.entries.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), ["b2", "b10", "b100000"]);
    assert!(lib.entries.iter().all(|e| e.added == 1700000001));
    lib.save().unwrap();
    assert_eq!(library::Library::at(root.clone()).entries, lib.entries);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn library_view_only_loads_visible_previews() {
    let root = dir("library-scroll");
    let mut a = app();
    let mut lib = library::Library::at(root.clone());
    for i in 0..150 {
        let id = format!("b{i}");
        paint_core::io::save_png(&root.join(format!("{id}.png")), 1, 1, &[255; 4]).unwrap();
        lib.entries.push(library::Entry {
            id, name: format!("brush {i}"), import_name: None, source: "test".into(), set: "set".into(),
            tags: vec![], fav: false, new: false, added: 0,
        });
    }
    lib.entries[0].tags = vec!["ink".into(), "ink".into(), "Ink".into()];
    lib.entries[1].tags = vec!["ink".into()];
    let (sources, sets, tags) = lib.groups();
    assert_eq!(sources, [("test".into(), 150)]);
    assert_eq!(sets, [("set".into(), 150)]);
    assert_eq!(tags, [("Ink".into(), 1), ("ink".into(), 2)]);
    a.lib = Some(lib);
    a.lib_win.card = 160.;
    for list in [true, false] {
        a.lib_win.list = list;
        a.lib_tex.clear();
        let ctx = egui::Context::default();
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800., 500.))),
            ..Default::default()
        };
        let _ = ctx.run(raw, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| a.library_ui(ui));
        });
        assert!(a.lib_tex.contains_key("b0"));
        assert!(a.lib_tex.len() < 40, "loaded {} previews", a.lib_tex.len());
        assert!(!a.lib_tex.contains_key("b149"));
        a.lib_win.search = " BRUSH 149 ".into();
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| a.library_ui(ui));
        });
        assert!(a.lib_tex.contains_key("b149"));
        a.lib_win.search.clear();
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn library_can_clear_last_tag_across_frames() {
    let root = dir("library-clear-tag");
    let mut a = app();
    let mut lib = library::Library::at(root.clone());
    let id = lib.add(&a.brushes[0].brush, "A", "test", "set").unwrap();
    lib.get_mut(&id).unwrap().tags = vec!["ink".into()];
    lib.save().unwrap();
    a.lib = Some(lib);
    a.lib_win.sel = Some(id.clone());
    let ctx = egui::Context::default();
    let field = egui::Id::new(("library_tags", &id));
    let mut frame = |events| {
        let _ = ctx.run(egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1000., 560.))),
            events, ..Default::default()
        }, |ctx| { egui::CentralPanel::default().show(ctx, |ui| a.library_ui(ui)); });
    };
    let key = |key, modifiers| egui::Event::Key {
        key, physical_key: None, pressed: true, repeat: false, modifiers,
    };
    frame(vec![]);
    ctx.memory_mut(|m| m.request_focus(field));
    frame(vec![key(egui::Key::A, egui::Modifiers::COMMAND), egui::Event::Cut]);
    frame(vec![]);
    frame(vec![key(egui::Key::Enter, egui::Modifiers::NONE)]);
    assert!(library::Library::at(root.clone()).entries[0].tags.is_empty());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn library_switch_commits_only_the_previous_card() {
    let root = dir("library-edit-switch");
    let mut a = app();
    let mut lib = library::Library::at(root.clone());
    let first = lib.add(&a.brushes[0].brush, "A", "test", "set").unwrap();
    let second = lib.add(&a.brushes[0].brush, "B", "test", "set").unwrap();
    a.lib = Some(lib);
    a.select_library_entry(first);
    a.lib_win.rename = Some(" Updated ".into());
    a.lib_win.tag = Some("ink, , pen".into());
    a.select_library_entry(second.clone());
    assert_eq!(a.lib_win.sel, Some(second));
    assert!(a.lib_win.rename.is_none() && a.lib_win.tag.is_none());
    let saved = library::Library::at(root.clone());
    assert_eq!(saved.entries[0].name, "Updated");
    assert_eq!(saved.entries[0].tags, ["ink", "pen"]);
    assert_eq!(saved.entries[1].name, "B");
    assert!(saved.entries[1].tags.is_empty());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn library_same_named_brushes_survive_rename_and_repeat_import() {
    let root = dir("library-duplicate-names");
    let folder = root.join("library");
    let src = root.join("ink.gsbrushes");
    let mut a = app();
    a.lib = Some(library::Library::at(folder.clone()));
    let mut brushes = vec![a.brushes[0].brush.clone(); 3];
    for (i, b) in brushes.iter_mut().enumerate() { b.params.size = 10.0 + i as f32; }
    paint_brush::save(&src, &[
        (&brushes[0], "Ink".into()), (&brushes[1], "Ink".into()), (&brushes[2], "Ink (2)".into()),
    ]).unwrap();
    a.import_to_library(&src);
    let lib = a.lib.as_ref().unwrap();
    assert_eq!(lib.entries.len(), 3);
    assert_eq!(lib.entries.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), ["Ink", "Ink (3)", "Ink (2)"]);
    a.select_library_entry(lib.entries[0].id.clone());
    a.lib_win.rename = Some("My pen".into());
    a.finish_library_edits();
    a.lib = Some(library::Library::at(folder.clone()));
    a.import_to_library(&src);
    let saved = library::Library::at(folder);
    assert_eq!(saved.entries.len(), 3);
    assert_eq!(saved.entries[0].name, "My pen");
    for (i, entry) in saved.entries.iter().enumerate() {
        assert_eq!(saved.load(&entry.id).unwrap().params.size, 10.0 + i as f32);
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn saf_readonly_and_numbered_saves_ask_for_destination() {
    files::with_saf_documents("app", |a, b| {
        let mut app = crate::PaintApp::new(None, crate::pen::new_feed());
        app.file = Some(b.clone());
        app.always_viewer = true;
        app.dirty = true;
        app.save();
        assert!(app.viewer.take().is_some() && app.dirty);
        assert_eq!(fs::read(b).unwrap(), b"second");
        app.file = Some(a.clone());
        app.dirty = true;
        app.save_numbered();
        assert!(app.viewer.is_some() && app.dirty);
        assert!(!a.with_file_name("drawing_001.sai2").exists());
        assert_eq!(app.file.as_ref(), Some(a));
    });
}

#[test]
fn renamed_assets_follow_brushes_and_saved_settings() {
    let mut a = app();
    for tool in &mut a.brushes[..2] {
        tool.grain.tip = Some("Ink".into());
        tool.grain.form = Some("Ink".into());
        tool.grain.tex = TexChoice::File("Ink".into());
        tool.reserved = Some(tool.brush.clone());
        tool.before_restore = Some(tool.brush.clone());
    }
    a.brushes[2].grain.tip = Some("Ink 2".into());
    a.confirm_write = Some((ConfirmWrite::Brushes(a.brush_snapshot(Some(0))), "brush.gsbrush".into()));
    a.asset_groups.insert("tips/Ink".into(), "A".into());
    a.asset_renamed(assets::Kind::Tip, "Ink", "Nib");
    assert_eq!(a.brushes[0].grain.tip.as_deref(), Some("Nib"));
    assert_eq!(a.brushes[0].grain.form.as_deref(), Some("Ink"));
    assert!(a.brushes[0].grain.tex == TexChoice::File("Ink".into()));
    assert_eq!(a.asset_groups["tips/Nib"], "A");
    assert_eq!(a.brushes[2].grain.tip.as_deref(), Some("Ink 2"));
    a.asset_renamed(assets::Kind::Form, "Ink", "Soft");
    a.asset_renamed(assets::Kind::Texture, "Ink", "Canvas");
    let check = |b: &paint_brush::Brush| {
        assert_eq!(b.grain.tip.as_deref(), Some("Nib"));
        assert_eq!(b.grain.form.as_deref(), Some("Soft"));
        assert!(b.grain.tex == TexChoice::File("Canvas".into()));
    };
    let Some((ConfirmWrite::Brushes(pending), _)) = &a.confirm_write else { panic!() };
    check(&pending[0].0);
    check(a.brushes[1].before_restore.as_ref().unwrap());
    let mut restored = app();
    restored.apply_settings(a.collect_settings(settings::Settings::default()));
    for tool in &restored.brushes[..2] {
        check(&tool.brush);
        check(tool.reserved.as_ref().unwrap());
    }
}

#[test]
fn library_failed_edit_keeps_draft_on_original_card() {
    let root = dir("library-retry-edit");
    let mut a = app();
    let mut lib = library::Library::at(root.clone());
    let first = lib.add(&a.brushes[0].brush, "A", "test", "set").unwrap();
    let second = lib.add(&a.brushes[0].brush, "B", "test", "set").unwrap();
    let initial = lib.entries.clone();
    a.lib = Some(lib);
    a.select_library_entry(first.clone());
    a.lib_win.rename = Some("New".into());
    a.lib_win.tag = Some("ink, pen".into());
    let index = root.join("library.txt");
    fs::create_dir(&index).unwrap();
    a.select_library_entry(second.clone());
    assert_eq!(a.lib_win.sel.as_ref(), Some(&first));
    assert_eq!(a.lib_win.rename.as_deref(), Some("New"));
    assert_eq!(a.lib_win.tag.as_deref(), Some("ink, pen"));
    let lib = a.lib.as_mut().unwrap();
    assert!(lib.edit(&first, |e| e.fav = true).is_err());
    assert!(lib.mark_seen().is_err());
    assert_eq!(lib.entries, initial);
    fs::remove_dir(index).unwrap();
    a.select_library_entry(second.clone());
    assert_eq!(a.lib_win.sel, Some(second));
    let saved = library::Library::at(root.clone());
    assert_eq!(saved.entries[0].name, "New");
    assert_eq!(saved.entries[0].import_name.as_deref(), Some("A"));
    assert_eq!(saved.entries[0].tags, ["ink", "pen"]);
    assert_eq!(saved.entries[1], initial[1]);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn library_distinguishes_same_stem_archives_and_reuses_number_after_gap() {
    let root = dir("library-extensions");
    let folder = root.join("library");
    let mut a = app();
    let mut single = a.brushes[0].brush.clone();
    single.params.size = 11.0;
    let mut other = single.clone();
    other.params.size = 42.0;
    let first = root.join("sample.gsbrush");
    let second = root.join("sample.gsbrushes");
    paint_brush::save(&first, &[(&single, "Ink".into())]).unwrap();
    paint_brush::save(&second, &[(&other, "Ink".into()), (&other, "Pen".into())]).unwrap();
    a.lib = Some(library::Library::at(folder.clone()));
    a.import_batch(vec![first.clone(), second.clone()]);
    let mut lib = library::Library::at(folder.clone());
    assert_eq!(lib.entries.len(), 3);
    let ink = lib.entries.iter().find(|e| e.name == "Ink" && e.set == "sample (2)").unwrap();
    assert_eq!(lib.load(&ink.id).unwrap().params.size, 42.0);
    assert_eq!(lib.remove_set("sample").unwrap().len(), 1);
    fs::remove_file(folder.join("originals/sample.gsbrush")).unwrap();
    a.lib = Some(library::Library::at(folder.clone()));
    a.import_batch(vec![second.clone()]);
    assert_eq!(a.lib.as_ref().unwrap().entries.len(), 2);
    a.import_batch(vec![first, second]);
    let reopened = library::Library::at(folder.clone());
    assert_eq!(reopened.entries.len(), 3);
    assert_eq!(fs::read_dir(folder.join("originals")).unwrap().count(), 2);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn palette_import_preserves_live_colors_and_all_pages() {
    let root = dir("palette-pages");
    let file = root.join("swatches.gpl");
    let mut a = app();
    a.swatches[0] = Some(Color32::RED);
    let old = a.swatches.clone();
    for input in ["GIMP Palette\n", "GIMP Palette\n999 0 0\n", "GIMP Palette\n1 2\n"] {
        fs::write(&file, input).unwrap();
        a.load_palette(&file);
        assert_eq!(a.swatches, old);
        assert_eq!(a.swatch_sets.len(), 1);
    }
    let kpl = root.join("empty.kpl");
    for xml in ["<ColorSet><ColorSetEntry><CMYK/></ColorSetEntry></ColorSet>", "<ColorSet>"] {
        paint_formats::pack::write(&kpl, &[("colorset.xml".into(), xml.as_bytes().to_vec())]).unwrap();
        a.load_palette(&kpl);
        assert_eq!(a.swatches, old);
        assert_eq!(a.swatch_sets.len(), 1);
    }
    a.swatch_sets[0].0 = "Colors".into();
    let mut gpl = String::from("GIMP Palette\nName: Colors\n");
    for i in 0..=SWATCHES { gpl.push_str(&format!("{i} 22 33\n")); }
    fs::write(&file, gpl).unwrap();
    a.load_palette(&file);
    let mut restored = app();
    restored.apply_settings(a.collect_settings(settings::Settings::default()));
    assert_eq!(restored.swatch_sets.len(), 3);
    assert_eq!(restored.swatch_sets[1].0, "Colors (2)");
    assert_eq!(restored.swatch_sets[2].0, "Colors (3)");
    assert_eq!(restored.swatch_sets[0].1, old);
    assert_eq!(restored.swatch_set, 1);
    assert_eq!(restored.swatches[0], Some(Color32::from_rgb(0, 22, 33)));
    assert_eq!(restored.swatch_sets[2].1[0], Some(Color32::from_rgb(SWATCHES as u8, 22, 33)));
    assert!(restored.swatch_sets[2].1[1].is_none());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn named_palette_recovers_when_legacy_slots_or_selected_row_are_missing() {
    let mut a = app();
    let mut s = settings::Settings::default();
    s.set("swatch.0", "ff0000");
    a.apply_settings(s.clone());
    assert_eq!(a.swatches[0], Some(Color32::RED));
    s.set("swatch_set.count", 4);
    s.set("swatch_set.cur", 1);
    s.set("swatch_set.3.name", "Stored");
    s.set("swatch_set.3.colors", "0000ff,,00ff00");
    a.apply_settings(s.clone());
    assert_eq!(a.swatches[0], Some(Color32::BLUE));
    assert_eq!(a.swatches[1], None);
    assert_eq!(a.swatches[2], Some(Color32::GREEN));
    s.remove("swatch.0");
    s.set("swatch_set.cur", 3);
    a.apply_settings(s.clone());
    assert_eq!(a.swatches, a.swatch_sets[0].1);
    assert_eq!(a.swatches[0], Some(Color32::BLUE));
    s.remove("swatch_set.3.colors");
    s.set("swatch.0", "ff0000");
    a.apply_settings(s);
    assert_eq!(a.swatches[0], Some(Color32::RED));
}

#[test]
fn saved_resource_groups_do_not_resurrect_deleted_links() {
    let mut a = app();
    a.asset_groups.insert("tips/Ink".into(), "A".into());
    a.asset_groups.insert("brushtex/Ink".into(), "B".into());
    let mut previous = a.collect_settings(settings::Settings::default());
    previous.set("unrelated.key", "keep");
    a.asset_renamed(assets::Kind::Tip, "Ink", "Pen");
    a.asset_groups.remove("brushtex/Ink");
    let saved = a.collect_settings(previous);
    assert_eq!(saved.str("unrelated.key"), Some("keep"));
    let mut restored = app();
    restored.apply_settings(saved);
    assert_eq!(restored.asset_groups, a.asset_groups);
    assert_eq!(restored.asset_groups["tips/Pen"], "A");
    restored.apply_settings(settings::Settings::default());
    assert!(restored.asset_groups.is_empty());
}

#[test]
fn pause_reports_failed_slot_and_recovers_same_named_documents_independently() {
    let root = dir("pause-recovery");
    let mut a = app();
    let first = root.join("a/art.sai2");
    let second = root.join("b/art.sai2");
    a.file = Some(first.clone());
    a.new_canvas(17, 9);
    a.file = Some(second.clone());
    a.dirty = true;
    a.save_on_pause_in(|| Some(root.clone()));
    let file = a.canvas.slot.as_ref().unwrap().file.clone();
    assert_eq!(size(&file), (17, 9));
    fs::remove_file(&file).unwrap();
    fs::create_dir(&file).unwrap();
    a.status.clear();
    a.save_on_pause_in(|| Some(root.clone()));
    let reported = a.status.contains(&file.display().to_string());
    assert!(a.dirty && a.recovery_job.is_none());
    fs::remove_dir(&file).unwrap();
    a.save_on_pause_in(|| Some(root.clone()));
    drop(a);
    let mut b = app();
    b.recovery_found = recovery::pending(&root);
    assert_eq!(b.recovery_found.len(), 2);
    b.answer_recovery(true);
    assert_eq!(b.file, Some(second));
    assert_eq!(b.doc.width, 17);
    b.answer_recovery(true);
    assert_eq!(b.file, Some(first));
    assert_eq!(b.doc.width, 41);
    b.finish_recovery();
    fs::remove_dir_all(root).unwrap();
    assert!(reported, "pause swallowed the failed write");
}

#[test]
fn failed_exit_write_keeps_stroke_backup_and_error_until_retry() {
    let root = dir("exit-write");
    let folder = root.join("drawings");
    fs::create_dir(&folder).unwrap();
    let path = folder.join("art.sai2");
    let mut a = app();
    a.save_to(path.clone());
    let before = fs::read(&path).unwrap();
    let blank = a.doc.render_tile((0, 0));
    let owner = a.canvas.id;
    a.begin_stroke(InputPoint { x: 10.0, y: 10.0, pressure: 1.0 }, false);
    assert!(a.stroke_in_progress() && a.active_dirty());
    a.close_all_views();
    assert!(!a.closing_all && a.close_ask.is_none() && a.stroke_in_progress());
    a.end_stroke();
    a.close_all_views();
    assert_eq!(a.close_ask, Some(a.active_tab));
    a.cancel_close_tab();
    assert!(!a.closing_all && a.close_ask.is_none() && a.dirty);
    a.autosave_to(&root, Duration::from_secs(60));
    wait_for_save(&mut a);
    let backup = a.canvas.slot.as_ref().unwrap().file.clone();
    let copy = fs::read(&backup).unwrap();
    a.begin_stroke(InputPoint { x: 32.0, y: 10.0, pressure: 1.0 }, false);
    let moved = root.join("moved");
    fs::rename(&folder, &moved).unwrap();
    fs::write(&folder, b"blocked").unwrap();
    let ctx = egui::Context::default();
    a.exit_saving = true;
    a.check_exit(&ctx);
    let error = a.status.clone();
    assert!(error.contains(&path.display().to_string()), "{error}");
    a.check_exit(&ctx);
    let next_status = a.status.clone();
    assert!(!a.exit_saving && !a.exit_ok && a.dirty && !a.stroke_in_progress());
    assert_eq!(a.canvas.id, owner);
    assert_eq!(fs::read(&backup).unwrap(), copy);
    fs::remove_file(&folder).unwrap();
    fs::rename(&moved, &folder).unwrap();
    assert_eq!(fs::read(&path).unwrap(), before);
    let pixels = a.doc.render_tile((0, 0));
    assert!(pixels != blank);
    assert!(pixels != paint_formats::sai2_doc::load(&backup).unwrap().document.render_tile((0, 0)));
    a.save();
    assert!(!a.dirty && !backup.exists());
    assert!(pixels == paint_formats::sai2_doc::load(&path).unwrap().document.render_tile((0, 0)));
    fs::remove_dir_all(root).unwrap();
    assert_eq!(next_status, error);
}

#[test]
fn straight_preview_wraps_across_canvas_edge_before_release() {
    let mut a = app();
    a.straight = true;
    a.wrap_around = true;
    a.symmetry = 0;
    a.zoom = 1.0;
    a.brushes[a.brush].params.size = 4.0;
    let p = InputPoint { x: 35.0, y: 10.0, pressure: 1.0 };
    a.begin_stroke(p, false);
    a.continue_stroke(InputPoint { x: 48.0, ..p });
    let ctx = egui::Context::default();
    ctx.begin_pass(Default::default());
    a.draw_straight_preview(&ctx.debug_painter(), |x, y| Pos2::new(x + 100.0, y + 100.0));
    let out = ctx.end_pass();
    let shown = |x, y| out.shapes.iter().any(|s| {
        let p = Pos2::new(x, y);
        s.clip_rect.contains(p) && s.shape.visual_bounding_rect().contains(p)
    });
    assert!(a.doc.layers[0].pixels.tiles.is_empty());
    a.end_stroke();
    let pixels = a.doc.render_tile((0, 0));
    assert_ne!(a.doc.layers[0].pixels.get(3, 10)[3], 0);
    a.doc.undo().unwrap();
    assert!(a.doc.layers[0].pixels.tiles.is_empty());
    a.doc.redo().unwrap();
    assert!(pixels == a.doc.render_tile((0, 0)));
    for x in [62.0, 103.0, 144.0, 180.0] {
        for y in [87.0, 110.0, 133.0] {
            assert!(shown(x, y), "missing preview at {x}, {y}");
        }
    }
    assert!(!shown(120.0, 110.0));
}

#[test]
fn library_index_failure_removes_new_stamp() {
    // The resource directory is process-global. Isolate this test from parallel imports.
    if std::env::var_os("GS_TEST_INDEX_STAMP").is_none() {
        assert!(std::process::Command::new(std::env::current_exe().unwrap())
            .env("GS_TEST_INDEX_STAMP", "1")
            .arg("library_index_failure_removes_new_stamp").status().unwrap().success());
        return;
    }
    let root = dir("library-index-stamp");
    let mut a = app();
    paint_core::paper::set_user_dir(Some(root.clone()));
    let tips = root.join("tips");
    fs::create_dir(&tips).unwrap();
    fs::write(tips.join("old.png"), b"old").unwrap();
    let folder = root.join("library");
    let index = folder.join("library.txt");
    fs::create_dir_all(&index).unwrap();
    a.lib = Some(library::Library::at(folder));
    let src = root.join("stamp.gsbrush");
    let png = paint_core::io::encode_png(3, 3, &[255; 36]).unwrap();
    paint_formats::pack::write(&src, &[("brush.txt".into(), b"name=stamp".to_vec()), ("tip.png".into(), png)]).unwrap();
    a.import_to_library(&src);
    assert!(a.status.contains("library.txt"), "{}", a.status);
    assert_eq!(fs::read_dir(&tips).unwrap().count(), 1);
    let gbr = root.join("dot.gbr");
    let mut data = Vec::new();
    for word in [32u32, 2, 3, 2, 1] { data.extend(word.to_be_bytes()); }
    data.extend(b"GIMP");
    data.extend(25u32.to_be_bytes());
    data.extend(b"Dot\0");
    data.extend([0, 128, 255, 10, 20, 30]);
    fs::write(&gbr, data).unwrap();
    let ini = root.join("scatter.ini");
    fs::write(&ini, "[Parameters]\nAngle = +30\nScaling = 50\nSpacing = 50\nScattering = 100\nCount = 3\n").unwrap();
    let tex = paint_core::paper::PaperTexture { width: 4, height: 4, gray: vec![128; 16] };
    fs::write(ini.with_extension("bmp"), tex.to_bmp()).unwrap();
    for path in [&gbr, &ini] {
        a.import_to_library(path);
        assert!(a.status.contains("library.txt"), "{}", a.status);
        assert_eq!(fs::read_dir(&tips).unwrap().count(), 1, "{}", path.display());
    }
    fs::remove_dir(index).unwrap();
    a.import_to_library(&src);
    assert_eq!(a.lib.as_ref().unwrap().entries.len(), 1);
    assert_eq!(fs::read_dir(&tips).unwrap().count(), 2);
    a.import_batch(vec![gbr, ini]);
    assert_eq!(a.lib.as_ref().unwrap().entries.len(), 3, "{}", a.status);
    assert_eq!(fs::read_dir(&tips).unwrap().count(), 4);
    assert_eq!(fs::read(tips.join("old.png")).unwrap(), b"old");

    // A failure on the second grid brush must also roll back the first texture.
    fs::rename(&tips, root.join("saved-tips")).unwrap();
    fs::write(&tips, b"occupied").unwrap();
    let before = a.brushes.len();
    let mut first = paint_formats::brush_tip::ImportedBrush::new("paper", 15.);
    first.texture = Some(tex);
    let mut second = paint_formats::brush_tip::ImportedBrush::new("blocked", 20.);
    second.tip = Some(paint_core::Stamp { color: None, width: 2, height: 2, alpha: vec![128; 4] });
    a.add_imported(&[first, second], "Krita");
    assert_eq!(a.brushes.len(), before);
    assert!(a.status.contains("blocked"), "{}", a.status);
    assert_eq!(fs::read_dir(root.join("brushtex")).unwrap().count(), 0);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn phone_defaults_respect_empty_palettes_across_restart() {
    let mut first = app();
    first.init_phone_swatches();
    assert_eq!(first.swatches.iter().flatten().copied().collect::<Vec<_>>(), DEFAULT_PALETTE);

    let mut desktop = app();
    let empty = desktop.add_swatch_set();
    desktop.switch_swatch_set(empty);
    let saved = desktop.collect_settings(settings::Settings::default()).to_text();
    desktop.init_phone_swatches();
    assert!(desktop.swatches.iter().all(Option::is_none));

    let mut restored = app();
    restored.apply_settings(settings::Settings::from_text(&saved));
    restored.init_phone_swatches();
    assert_eq!(restored.swatch_set, empty);
    assert!(restored.swatches.iter().all(Option::is_none));

    let mut single = app();
    single.apply_settings(settings::Settings::from_text(&app().collect_settings(Default::default()).to_text()));
    single.init_phone_swatches();
    assert!(single.swatches.iter().all(Option::is_none));
}

#[test]
fn settings_failures_preserve_palettes_and_allow_retry() {
    let root = dir("settings-retry");
    let path = root.join("profile/settings.txt");
    let mut a = app();
    a.swatches[0] = Some(Color32::RED);
    a.save_settings();
    assert!(a.settings_error.borrow().is_none());
    settings::TEST_FILE.with(|p| p.replace(Some(path.clone())));
    let profile = path.parent().unwrap();
    fs::write(profile, b"occupied").unwrap();
    a.save_settings();
    assert!(a.settings_warning.get());
    assert_eq!(fs::read(profile).unwrap(), b"occupied");
    fs::remove_file(profile).unwrap();
    a.save_settings();
    assert!(!a.settings_warning.get());
    fs::remove_file(&path).unwrap();
    fs::create_dir_all(&path).unwrap();
    a.panels_busy.set(true);
    a.save_settings();
    assert!(a.save_later.get() && !a.settings_warning.get());
    a.finish_panels();
    assert!(a.settings_warning.get());
    assert!(a.settings_error.borrow().as_ref().unwrap().contains("settings.txt"));
    assert_eq!(a.swatches[0], Some(Color32::RED));
    fs::remove_dir(&path).unwrap();
    fs::write(&path, [0xff]).unwrap();
    a.save_settings();
    assert_eq!(fs::read(&path).unwrap(), [0xff]);
    assert!(a.settings_warning.get());
    a.exit_saving = true;
    a.dirty = false;
    a.check_exit(&egui::Context::default());
    assert!(a.exit_ask && !a.exit_ok);
    fs::write(&path, "other=keep\nlang=es\n").unwrap();
    a.swatches[1] = Some(Color32::BLUE);
    a.save_settings();
    assert!(!a.settings_warning.get() && a.settings_error.borrow().is_none());
    let saved = settings::Settings::load();
    assert_eq!(saved.str("other"), Some("keep"));
    assert_eq!(saved.str("lang"), Some("es"));
    settings::TEST_FILE.with(|p| p.take());
    let mut restored = app();
    restored.apply_settings(saved);
    assert_eq!(restored.swatches, a.swatches);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn long_settings_error_keeps_retry_visible_in_every_language() {
    // Language is process-wide. Keep layout probes separate from other tests.
    if std::env::var_os("GS_TEST_WARNING_LAYOUT").is_none() {
        assert!(std::process::Command::new(std::env::current_exe().unwrap())
            .env("GS_TEST_WARNING_LAYOUT", "1")
            .arg("long_settings_error_keeps_retry_visible_in_every_language").status().unwrap().success());
        return;
    }
    let mut a = app();
    a.settings_warning.set(true);
    a.dirty = true;
    let path = format!("/{}settings.txt", "資料 folder with spaces/".repeat(85));
    for (code, _, _) in i18n::LANGS {
        i18n::set(code);
        let ctx = egui::Context::default();
        i18n::install_fonts(&ctx);
        a.settings_error.replace(Some(trf("Не удалось сохранить {0}: {1}", &[&path, &"Permission denied"])));
        for (w, h, font, zoom) in [(800., 600., 20., 1.), (320., 568., 16., 1.5), (640., 320., 20., 2.), (320., 568., 20., 2.), (568., 260., 20., 1.5)] {
            ctx.set_zoom_factor(zoom);
            let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(w, h));
            ctx.style_mut(|s| PaintApp::menu_font(s, font));
            let mut visible = false;
            for _ in 0..5 {
                let raw = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
                let output = ctx.run(raw, |ctx| a.dialogs(ctx));
                visible = output.shapes.iter().any(|shape| {
                    let egui::Shape::Text(text) = &shape.shape else { return false };
                    text.galley.text() == tr("Сохранить") &&
                        shape.clip_rect.intersect(screen).expand(1.).contains_rect(text.visual_bounding_rect())
                });
            }
            assert_eq!(ctx.zoom_factor(), zoom);
            assert!(visible, "{code} {w}x{h} font {font} zoom {zoom}");
            for _ in 0..4 {
                let raw = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
                let _ = ctx.run(raw, |ctx| a.exit_window(ctx));
            }
            let raw = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
            let output = ctx.run(raw, |ctx| a.exit_window(ctx));
            for label in ["Сохранить", "Не сохранять", "Отмена"] {
                assert!(output.shapes.iter().any(|shape| {
                    let egui::Shape::Text(text) = &shape.shape else { return false };
                    text.galley.text() == tr(label) &&
                        shape.clip_rect.intersect(screen).expand(1.).contains_rect(text.visual_bounding_rect())
                }), "exit {code} {w}x{h} {label}");
            }
        }
    }
}

#[test]
fn library_reselect_reveals_linked_brush_after_restart() {
    let root = dir("library-grid");
    let folder = root.join("library");
    let mut a = app();
    a.lib = Some(library::Library::at(folder.clone()));
    for (file, name, size) in [("A_B", "A/B", 15.), ("A_B-2", "A:B", 37.)] {
        let path = root.join(format!("{file}.gsbrush"));
        let mut brush = a.brushes[0].brush.clone();
        brush.params.size = size;
        paint_brush::save(&path, &[(&brush, name.into())]).unwrap();
        a.import_to_library(&path);
    }
    let ids: Vec<_> = a.lib.as_ref().unwrap().entries.iter().map(|e| e.id.clone()).collect();
    assert_eq!(ids.len(), 2);
    for id in &ids { a.take_from_library(id); }
    let count = a.brushes.len();
    let saved = a.collect_settings(Default::default()).to_text();
    let mut restored = app();
    restored.apply_settings(settings::Settings::from_text(&saved));
    restored.lib = Some(library::Library::at(folder));
    let ctx = egui::Context::default();
    let draw_tabs = |app: &mut PaintApp| {
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| app.tool_group_tabs(ui));
        });
    };
    for (id, size) in ids.iter().zip([15., 37.]) {
        restored.take_from_library(id);
        draw_tabs(&mut restored);
        let active = restored.brush;
        let group = restored.brushes[active].group;
        assert_ne!(group, 0);
        assert_eq!(restored.brushes[active].params.size, size);
        restored.tool_group = 0;
        draw_tabs(&mut restored);
        assert_eq!(restored.tool_group, 0);
        restored.take_from_library(id);
        draw_tabs(&mut restored);
        assert_eq!(restored.tool_group, group);
        assert_eq!(restored.brush, active);
        assert_eq!(restored.brushes.len(), count);
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn long_document_confirmations_keep_cancel_visible() {
    if std::env::var_os("GS_TEST_CONFIRM_LAYOUT").is_none() {
        assert!(std::process::Command::new(std::env::current_exe().unwrap())
            .env("GS_TEST_CONFIRM_LAYOUT", "1")
            .arg("long_document_confirmations_keep_cancel_visible").status().unwrap().success());
        return;
    }
    let mut a = app();
    a.dirty = true;
    let path = PathBuf::from(format!("/{}{}.sai2", "長い folder/".repeat(80), "W".repeat(240)));
    a.file = Some(path.clone());
    let mut errors = Vec::new();
    for (code, _, _) in i18n::LANGS {
        i18n::set(code);
        let ctx = egui::Context::default();
        i18n::install_fonts(&ctx);
        ctx.style_mut(|s| PaintApp::menu_font(s, 20.));
        for (w, h) in [(320., 568.), (568., 260.), (800., 600.)] {
            let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(w, h));
            for replace in [false, true] {
                a.close_ask = (!replace).then_some(a.active_tab);
                a.confirm_write = replace.then(|| (ConfirmWrite::Canvas(a.canvas.id, files::Ask::SaveAs), path.clone()));
                let mut render = || ctx.run(egui::RawInput {
                    screen_rect: Some(screen), ..Default::default()
                }, |ctx| a.dialogs(ctx));
                for _ in 0..4 { let _ = render(); }
                let output = render();
                for label in [if replace { "Заменить" } else { "Закрыть без сохранения" }, "Отмена"] {
                    if !output.shapes.iter().any(|shape| {
                        let egui::Shape::Text(text) = &shape.shape else { return false };
                        text.galley.text() == tr(label) &&
                            shape.clip_rect.intersect(screen).expand(1.).contains_rect(text.visual_bounding_rect())
                    }) {
                        errors.push(format!("{code} {w}x{h} replace={replace} {label}"));
                    }
                }
            }
        }
    }
    assert!(errors.is_empty(), "{} clipped: {:?}", errors.len(), &errors[..errors.len().min(6)]);
}

#[test]
fn studio_exports_do_not_replay_unchanged_brushes() {
    let root = dir("studio-updates");
    let ctx = egui::Context::default();
    let mut a = app();
    let mut brush = a.brushes[0].brush.clone();
    let mut export = |name: &str, size, seconds: u64| {
        let when = std::time::UNIX_EPOCH + Duration::from_secs(1_700_000_000 + seconds);
        let path = root.join(format!("{name}.gsbrush"));
        brush.params.size = size;
        paint_brush::save(&path, &[(&brush, name.into())]).unwrap();
        fs::File::options().write(true).open(path).unwrap().set_modified(when).unwrap();
        fs::File::create(root.join(".changed")).unwrap().set_modified(when).unwrap();
    };
    export("BeforeLaunch", 9., 0);
    a.dev_brushes = StudioBrushFiles::snapshot(&root).unwrap();
    let initial = a.brushes.len();
    a.receive_studio_brushes(&ctx, &root);
    assert_eq!(a.brushes.len(), initial);
    export("Ink", 15., 1);
    a.started = Instant::now();
    a.receive_studio_brushes(&ctx, &root);
    let ink = a.brush;
    assert_eq!(a.brushes.len(), initial + 1);
    assert_eq!(a.brushes[ink].params.size, 15.);
    a.brushes[ink].params.size = 63.;
    export("Water", 27., 2);
    a.receive_studio_brushes(&ctx, &root);
    assert_eq!(a.brushes[ink].params.size, 63.);
    assert_eq!(a.brushes[a.brush].params.size, 27.);
    let count = a.brushes.len();
    export("Ink", 32., 3);
    export("Chalk", 54., 20);
    a.receive_studio_brushes(&ctx, &root);
    assert_eq!(a.brushes[ink].params.size, 32.);
    assert_eq!(a.brushes.len(), count + 1);
    assert_eq!(a.brushes[a.brush].params.size, 54.);
    fs::remove_dir_all(root).unwrap();
}
