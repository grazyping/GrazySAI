//! Своя настройка интерфейса (как в Clip Studio, Krita, Photoshop): поиск по всем командам
//! (Ctrl+Shift+P), панель «Быстрый доступ» с любыми командами (несколько наборов) и рабочие
//! пространства — сохранённые раскладки панелей.

use crate::FittedWindow as _;
use crate::actions::FILTERS;
use crate::i18n::{tr, trf};
use crate::{fit_win_size, filter_title, keys, menu_icons, FilterKind, MenuScrollExt, PaintApp};
use eframe::egui;

/// Команда для поиска и быстрого доступа.
#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    Key(keys::Action),
    Filter(FilterKind),
    /// Новый слой коррекции (номер вида в `layer_style::kinds`).
    Adjust(usize),
    /// Окно: 0 — стиль и коррекция слоя, 1 — автодействия, 2 — менеджер ресурсов, 3 — быстрые клавиши.
    Window(u8),
    /// Автодействие: набор и имя.
    Auto(String, String),
}

const WINDOWS: [&str; 4] = ["Стиль и коррекция слоя…", "Автодействия…", "Менеджер ресурсов…", "Быстрые клавиши…"];

impl Cmd {
    pub fn id(&self) -> String {
        match self {
            Cmd::Key(a) => format!("key:{}", keys::ALL.iter().find(|x| x.0 == *a).map_or("", |x| x.1)),
            Cmd::Filter(k) => format!("filter:{k:?}"),
            Cmd::Adjust(i) => format!("adjust:{i}"),
            Cmd::Window(w) => format!("win:{w}"),
            // Keep ordinary IDs compatible. Escape separators and line breaks
            // before the command list is joined into a single settings value.
            Cmd::Auto(s, n) if s.chars().chain(n.chars()).any(char::is_control) || n.trim_end() != n => {
                format!("auto2:{}", serde_json::json!([s, n]))
            }
            Cmd::Auto(s, n) => format!("auto:{s}\u{1e}{n}"),
        }
    }

    pub fn from_id(id: &str) -> Option<Cmd> {
        let (kind, rest) = id.split_once(':')?;
        Some(match kind {
            "key" => Cmd::Key(keys::ALL.iter().find(|x| x.1 == rest)?.0),
            "filter" => Cmd::Filter(*FILTERS.iter().find(|k| format!("{k:?}") == rest)?),
            "adjust" => Cmd::Adjust(rest.parse().ok().filter(|i| *i < crate::layer_style::kinds().len())?),
            "win" => Cmd::Window(rest.parse().ok().filter(|i| (*i as usize) < WINDOWS.len())?),
            "auto2" => {
                let [set, name] = serde_json::from_str::<[String; 2]>(rest).ok()?;
                Cmd::Auto(set, name)
            }
            "auto" => {
                let (s, n) = rest.split_once('\u{1e}')?;
                Cmd::Auto(s.to_string(), n.to_string())
            }
            _ => return None,
        })
    }

    /// Подпись (со знаком из меню, если есть).
    pub fn label(&self) -> (Option<&'static str>, String) {
        match self {
            Cmd::Key(a) => {
                let l = keys::ALL.iter().find(|x| x.0 == *a).map_or("", |x| x.2);
                (menu_icons::icon(l).or_else(|| menu_icons::icon(&format!("{l}…"))), tr(l).to_string())
            }
            Cmd::Filter(k) => (None, trf("Фильтр: {0}", &[&filter_title(*k)])),
            Cmd::Adjust(i) => (menu_icons::icon("Новый слой коррекции"), trf("Слой коррекции: {0}", &[&crate::layer_style::adjust_name(&crate::layer_style::kinds()[*i])])),
            Cmd::Window(w) => (menu_icons::icon(WINDOWS[*w as usize]), tr(WINDOWS[*w as usize]).to_string()),
            Cmd::Auto(s, n) => (menu_icons::icon("Автодействия…"), trf("Действие: {0}", &[&format!("{s} / {n}")])),
        }
    }
}

/// Набор быстрого доступа.
#[derive(Clone, Debug, PartialEq)]
pub struct QuickSet {
    pub name: String,
    pub cmds: Vec<String>,
}

/// Состояние окон настройки.
pub struct CustomUi {
    pub quick: Vec<QuickSet>,
    pub quick_set: usize,
    pub show_quick: bool,
    /// Поиск команд: строка, выбранная строка, добавлять ли в быстрый доступ.
    pub palette: Option<(String, usize, bool)>,
    /// Рабочие пространства: имя и раскладка.
    pub workspaces: Vec<(String, String)>,
    /// Имя для «Сохранить рабочее пространство…».
    pub ws_name: Option<String>,
    /// Команда клавиш, выбранная в поиске: сработает в следующем кадре, как нажатие.
    pub forced: Option<keys::Action>,
}

impl Default for CustomUi {
    fn default() -> Self {
        let ids = ["key:undo", "key:redo", "key:select_all", "key:deselect", "key:fill", "filter:GaussianBlur", "adjust:0", "win:0"];
        Self {
            quick: vec![QuickSet { name: tr("Основной").to_string(), cmds: ids.iter().map(|s| s.to_string()).collect() }],
            quick_set: 0,
            show_quick: false,
            palette: None,
            workspaces: Vec::new(),
            ws_name: None,
            forced: None,
        }
    }
}

pub(super) fn next_numbered_name<'a>(pattern: &'static str, names: impl ExactSizeIterator<Item = &'a str>) -> String {
    let mut n = names.len() + 1;
    let taken: std::collections::HashSet<_> = names.map(str::trim).collect();
    loop {
        let candidate = trf(pattern, &[&n]);
        if !taken.contains(candidate.trim()) {
            return candidate;
        }
        n += 1;
    }
}

impl CustomUi {
    /// Update one named action, or remove every link when its set is deleted.
    pub(super) fn update_action_links(&mut self, set: &str, old: Option<&str>, new: Option<&str>) -> bool {
        let mut changed = false;
        for panel in &mut self.quick {
            panel.cmds.retain_mut(|id| {
                if !id.starts_with("auto:") && !id.starts_with("auto2:") { return true; }
                let Some(Cmd::Auto(s, name)) = Cmd::from_id(id) else { return true };
                if s != set || old.is_some_and(|n| n != name) { return true; }
                changed = true;
                let Some(target) = new else { return false };
                *id = Cmd::Auto(s, target.to_string()).id();
                true
            });
        }
        changed
    }

    pub fn save(&self, s: &mut crate::settings::Settings) {
        s.set("quick.count", self.quick.len());
        for (i, q) in self.quick.iter().enumerate() {
            s.set(&format!("quick.{i}.name"), &q.name);
            s.set(&format!("quick.{i}.cmds"), q.cmds.join("\u{1f}"));
        }
        s.set("quick.set", self.quick_set);
        s.set("quick.show", self.show_quick as u8);
        s.set("ws.count", self.workspaces.len());
        for (i, (n, d)) in self.workspaces.iter().enumerate() {
            s.set(&format!("ws.{i}.name"), n);
            s.set(&format!("ws.{i}.data"), d);
        }
    }

    pub fn load(&mut self, s: &crate::settings::Settings) {
        // Enumerate stored entries, not the entire range of an untrusted count.
        // The count still excludes stale keys left after deleting the last entry.
        let indices = |prefix: &str, count: usize| {
            s.prefixed(prefix).into_iter().filter_map(|(key, _)| {
                let (index, field) = key.split_once('.')?;
                if !matches!(field, "name" | "cmds") { return None; }
                index.parse::<usize>().ok().filter(|&i| i < count)
            }).collect::<std::collections::BTreeSet<_>>()
        };
        if let Some(count) = s.str("quick.count").and_then(|v| v.parse().ok()) {
            let stored = indices("quick.", count);
            if !stored.is_empty() {
                let selected = s.str("quick.set").and_then(|v| v.parse().ok()).unwrap_or(0);
                self.quick_set = stored.range(..selected).count().min(stored.len() - 1);
                self.quick = stored.into_iter().map(|i| QuickSet {
                    name: s.str(&format!("quick.{i}.name")).unwrap_or("").to_string(),
                    cmds: s.str(&format!("quick.{i}.cmds")).unwrap_or("").split('\u{1f}').filter(|x| !x.is_empty()).map(str::to_string).collect(),
                }).collect();
            }
        }
        s.read_bool("quick.show", &mut self.show_quick);
        if let Some(count) = s.str("ws.count").and_then(|v| v.parse().ok()) {
            self.workspaces = indices("ws.", count).into_iter().filter_map(|i| {
                Some((s.str(&format!("ws.{i}.name"))?.to_string(), s.str(&format!("ws.{i}.data"))?.to_string()))
            }).collect();
        }
    }
}

impl PaintApp {
    /// Все команды для поиска.
    fn ensure_actions_loaded(&mut self) {
        if !self.actions.loaded {
            self.actions.sets = crate::actions::load();
            self.actions.loaded = true;
        }
    }

    fn all_commands(&mut self) -> Vec<Cmd> {
        self.ensure_actions_loaded();
        let mut v: Vec<Cmd> = keys::ALL.iter().map(|x| Cmd::Key(x.0)).collect();
        v.extend(FILTERS.iter().map(|k| Cmd::Filter(*k)));
        v.extend((0..crate::layer_style::kinds().len()).map(Cmd::Adjust));
        v.extend((0..WINDOWS.len() as u8).map(Cmd::Window));
        for s in &self.actions.sets {
            v.extend(s.actions.iter().map(|a| Cmd::Auto(s.name.clone(), a.name.clone())));
        }
        v
    }

    pub(crate) fn run_cmd(&mut self, c: &Cmd) {
        match c {
            Cmd::Key(a) => self.custom.forced = Some(*a),
            Cmd::Filter(k) => self.open_filter(*k),
            Cmd::Adjust(i) => {
                if let Some(a) = crate::layer_style::kinds().into_iter().nth(*i) {
                    self.add_adjust_layer(a);
                }
            }
            Cmd::Window(w) => match w {
                0 => self.show_style = true,
                1 => self.show_actions = true,
                2 => self.assets = Some(Default::default()),
                _ => self.show_keys = true,
            },
            Cmd::Auto(s, n) => {
                self.ensure_actions_loaded();
                let mut matches = self.actions.sets.iter().enumerate()
                    .filter(|(_, set)| set.name == *s)
                    .flat_map(|(si, set)| set.actions.iter().enumerate()
                        .filter(|(_, action)| action.name == *n)
                        .map(move |(ai, _)| (si, ai)));
                match (matches.next(), matches.next()) {
                    (Some((si, ai)), None) => self.play_action(si, ai, 0),
                    (_, Some(_)) => {
                        self.show_actions = true;
                        self.status = tr("В наборе есть действия с одинаковым именем. Измените имя.").to_string();
                    }
                    (None, None) => self.status = trf("Действие «{0}» не найдено", &[n]),
                }
            }
        }
    }

    /// Раскладка панелей одной строкой (для рабочего пространства).
    fn layout_text(&self) -> String {
        let w = &self.win;
        let b = |v: bool| if v { '1' } else { '0' };
        format!(
            "{} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {}",
            w.ui_scale,
            b(w.tools_right),
            b(w.layers_right),
            b(w.dot_cursor),
            b(w.brush_circle),
            b(w.size_numbers),
            b(w.size_list_top),
            w.hsv_mode,
            w.swatch_size,
            w.show.iter().map(|&v| b(v)).collect::<String>(),
            w.separate.iter().map(|&v| b(v)).collect::<String>(),
            b(self.dark_theme),
            b(self.custom.show_quick),
            b(w.dock),
            // в тексте JSON нет пробелов: имена вкладок — латиница
            self.dock_text(),
            w.menu_size,
        )
    }

    fn apply_layout(&mut self, t: &str) -> bool {
        let p: Vec<&str> = t.split_ascii_whitespace().collect();
        // Original layout, dock layout, dock layout with menu font.
        if !matches!(p.len(), 13 | 15 | 16) {
            return false;
        }
        let bits = |s: &str, len| s.len() == len && s.bytes().all(|b| matches!(b, b'0' | b'1'));
        if !p[1..7].iter().chain(&p[11..13]).all(|s| bits(s, 1))
            || !bits(p[9], self.win.show.len()) || !bits(p[10], self.win.separate.len())
            || !matches!(p[7], "0" | "1" | "2") || !matches!(p[8], "0" | "1" | "2")
        {
            return false;
        }
        let size = |s: &str| s.parse::<f32>().ok().filter(|v| v.is_finite());
        let Some(scale) = size(p[0]) else { return false };
        let font = match p.get(15) {
            Some(s) => match size(s) {
                Some(v) => v.clamp(12.0, 18.0),
                None => return false,
            },
            None => self.win.menu_size,
        };
        let dock = if p.len() >= 15 {
            if !bits(p[13], 1) { return false; }
            let Some(saved) = crate::dock::parse(p[14]) else { return false };
            Some(saved)
        } else {
            None
        };

        let one = |s: &str| s == "1";
        let w = &mut self.win;
        w.ui_scale = scale.clamp(1.0, 2.0);
        w.menu_size = font;
        w.tools_right = one(p[1]);
        w.layers_right = one(p[2]);
        w.dot_cursor = one(p[3]);
        w.brush_circle = one(p[4]);
        w.size_numbers = one(p[5]);
        w.size_list_top = one(p[6]);
        w.hsv_mode = p[7].parse::<u8>().unwrap_or(0).min(2);
        w.swatch_size = p[8].parse::<u8>().unwrap_or(2).min(2);
        for (i, c) in p[9].chars().take(w.show.len()).enumerate() {
            w.show[i] = c == '1';
        }
        for (i, c) in p[10].chars().take(w.separate.len()).enumerate() {
            w.separate[i] = c == '1';
        }
        self.dark_theme = one(p[11]);
        crate::sai_ui::set_dark(self.dark_theme);
        self.custom.show_quick = one(p[12]);
        // пространства, сохранённые до стыкуемых панелей, раскладку вкладок не меняют
        if let Some(t) = dock {
            self.win.dock = one(p[13]);
            self.dock = t.dock;
            self.dock_windows = t.windows;
        }
        true
    }

    /// Подменю «Окно → Рабочее пространство».
    pub(crate) fn workspace_menu(&mut self, ui: &mut egui::Ui) {
        ui.menu_button_scrolled(menu_icons::label("Рабочее пространство"), |ui| {
            let mut apply = None;
            for (i, (n, _)) in self.custom.workspaces.iter().enumerate() {
                if ui.button(n).clicked() {
                    apply = Some(i);
                    ui.close_menu();
                }
            }
            if let Some(i) = apply {
                let t = self.custom.workspaces[i].1.clone();
                if self.apply_layout(&t) {
                    self.save_settings();
                } else {
                    self.status = format!("✖ {} — {}", tr("Рабочее пространство"), self.custom.workspaces[i].0);
                }
            }
            if !self.custom.workspaces.is_empty() {
                ui.separator();
            }
            if ui.button(tr("Сохранить текущее…")).clicked() {
                self.custom.ws_name = Some(next_numbered_name("Пространство {0}", self.custom.workspaces.iter().map(|w| w.0.as_str())));
                ui.close_menu();
            }
            if !self.custom.workspaces.is_empty() {
                ui.menu_button_scrolled(tr("Удалить"), |ui| {
                    let mut del = None;
                    for (i, (n, _)) in self.custom.workspaces.iter().enumerate() {
                        if ui.button(n).clicked() {
                            del = Some(i);
                            ui.close_menu();
                        }
                    }
                    if let Some(i) = del {
                        self.custom.workspaces.remove(i);
                        self.save_settings();
                    }
                });
            }
        });
    }

    pub(crate) fn customize_windows(&mut self, ctx: &egui::Context) {
        // имя нового рабочего пространства
        if let Some(mut name) = self.custom.ws_name.take() {
            let mut keep = true;
            let mut ok = false;
            egui::Window::new(tr("Сохранить рабочее пространство")).collapsible(false).resizable(false).show_fitted(ctx, |ui| {
                let r = ui.text_edit_singleline(&mut name);
                r.request_focus();
                ui.horizontal(|ui| {
                    ok = ui.button("OK").clicked() || (r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
                    if ui.button(tr("Отмена")).clicked() {
                        keep = false;
                    }
                });
            });
            if ok && !name.trim().is_empty() {
                let data = self.layout_text();
                let n = name.trim().to_string();
                match self.custom.workspaces.iter_mut().find(|w| w.0 == n) {
                    Some(w) => w.1 = data,
                    None => self.custom.workspaces.push((n, data)),
                }
                self.save_settings();
            } else if keep && !ok {
                self.custom.ws_name = Some(name);
            }
        }
        self.palette_window(ctx);
        self.quick_window(ctx);
    }

    fn palette_window(&mut self, ctx: &egui::Context) {
        let Some((mut q, mut sel, add)) = self.custom.palette.take() else { return };
        let all = self.all_commands();
        let mut run: Option<Cmd> = None;
        let mut close = false;
        let title = if add { tr("Добавить в быстрый доступ") } else { tr("Поиск команд") };
        egui::Window::new(title).id(egui::Id::new("cmd_palette")).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_TOP, [0.0, 60.0]).fixed_size(fit_win_size(ctx, 420.0, 360.0)).show_fitted(ctx, |ui| {
            let r = ui.add(egui::TextEdit::singleline(&mut q).hint_text(tr("Начните вводить название команды")).desired_width(400.0));
            r.request_focus();
            if r.changed() {
                sel = 0;
            }
            let query = q.to_lowercase();
            let words: Vec<_> = query.split_whitespace().collect();
            let found: Vec<_> = all.into_iter().filter_map(|cmd| {
                let (icon, label) = cmd.label();
                let lower = label.to_lowercase();
                words.iter().all(|word| lower.contains(word)).then_some((cmd, icon, label))
            }).collect();
            sel = sel.min(found.len().saturating_sub(1));
            let (down, up, enter, esc) = ui.input(|i| (i.key_pressed(egui::Key::ArrowDown), i.key_pressed(egui::Key::ArrowUp), i.key_pressed(egui::Key::Enter), i.key_pressed(egui::Key::Escape)));
            if down {
                sel = (sel + 1).min(found.len().saturating_sub(1));
            }
            if up {
                sel = sel.saturating_sub(1);
            }
            if esc {
                close = true;
                return;
            }
            if enter {
                run = found.get(sel).map(|f| f.0.clone());
            }
            if found.is_empty() {
                ui.label(tr("Ничего не найдено"));
                return;
            }
            let height = ui.spacing().interact_size.y.max(ui.text_style_height(&egui::TextStyle::Button) + 2.0 * ui.spacing().button_padding.y);
            let pitch = height + ui.spacing().item_spacing.y;
            egui::ScrollArea::vertical().max_height(300.0).show_rows(ui, height, found.len(), |ui, rows| {
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                if down || up || r.changed() || r.gained_focus() {
                    let y = ui.max_rect().top() + (sel as f32 - rows.start as f32) * pitch;
                    let target = egui::Rect::from_min_size(egui::pos2(ui.max_rect().left(), y), egui::vec2(1.0, height));
                    ui.scroll_to_rect(target, None);
                }
                for k in rows {
                    let (cmd, icon, label) = &found[k];
                    let text = menu_icons::with_icon(*icon, label);
                    if ui.selectable_label(k == sel, text).on_hover_text(label).clicked() {
                        run = Some(cmd.clone());
                    }
                }
            });
        });
        match run {
            Some(c) if add => {
                let id = c.id();
                if let Some(set) = self.custom.quick.get_mut(self.custom.quick_set) {
                    if !set.cmds.contains(&id) {
                        set.cmds.push(id);
                    }
                }
                self.save_settings();
            }
            Some(c) => self.run_cmd(&c),
            None if !close => self.custom.palette = Some((q, sel, add)),
            None => {}
        }
    }

    fn quick_window(&mut self, ctx: &egui::Context) {
        if !self.custom.show_quick {
            return;
        }
        let mut open = true;
        let mut run: Option<Cmd> = None;
        let mut changed = false;
        let mut add = false;
        egui::Window::new(tr("Быстрый доступ")).id(egui::Id::new("quick_access")).open(&mut open).default_width(240.0).resizable(true).show_fitted(ctx, |ui| {
            let c = &mut self.custom;
            ui.horizontal(|ui| {
                let cur = c.quick.get(c.quick_set).map(|s| s.name.clone()).unwrap_or_default();
                egui::ComboBox::from_id_salt("quick_set").selected_text(cur).width(120.0).show_ui(ui, |ui| {
                    for (i, s) in c.quick.iter().enumerate() {
                        if ui.selectable_label(i == c.quick_set, &s.name).clicked() {
                            c.quick_set = i;
                            changed = true;
                        }
                    }
                });
                if ui.small_button("+").on_hover_text(tr("Добавить команду")).clicked() {
                    add = true;
                }
                ui.menu_button_scrolled("…", |ui| {
                    if ui.button(tr("Новый набор")).clicked() {
                        let name = next_numbered_name("Набор {0}", c.quick.iter().map(|q| q.name.as_str()));
                        c.quick.push(QuickSet { name, cmds: Vec::new() });
                        c.quick_set = c.quick.len() - 1;
                        changed = true;
                        ui.close_menu();
                    }
                    if ui.add_enabled(c.quick.len() > 1, egui::Button::new(tr("Удалить набор"))).clicked() {
                        c.quick.remove(c.quick_set);
                        c.quick_set = 0;
                        changed = true;
                        ui.close_menu();
                    }
                    if let Some(s) = c.quick.get_mut(c.quick_set) {
                        ui.label(tr("Имя набора:"));
                        changed |= ui.text_edit_singleline(&mut s.name).changed();
                    }
                });
            });
            ui.separator();
            let Some(set) = c.quick.get_mut(c.quick_set) else { return };
            let mut remove = None;
            let mut swap = None;
            let n = set.cmds.len();
            ui.horizontal_wrapped(|ui| {
                for (k, id) in set.cmds.iter().enumerate() {
                    let Some(cmd) = Cmd::from_id(id) else { continue };
                    let (icon, label) = cmd.label();
                    let r = ui.button(menu_icons::with_icon(icon, &label));
                    if r.clicked() {
                        run = Some(cmd.clone());
                    }
                    r.context_menu(|ui| {
                        if ui.add_enabled(k > 0, egui::Button::new(tr("Левее"))).clicked() {
                            swap = Some((k, k - 1));
                            ui.close_menu();
                        }
                        if ui.add_enabled(k + 1 < n, egui::Button::new(tr("Правее"))).clicked() {
                            swap = Some((k, k + 1));
                            ui.close_menu();
                        }
                        if ui.button(tr("Убрать")).clicked() {
                            remove = Some(k);
                            ui.close_menu();
                        }
                    });
                }
            });
            if set.cmds.is_empty() {
                ui.label(egui::RichText::new(tr("Пусто: «+» добавляет любую команду")).small());
            }
            if let Some((a, b)) = swap {
                set.cmds.swap(a, b);
                changed = true;
            }
            if let Some(k) = remove {
                set.cmds.remove(k);
                changed = true;
            }
        });
        if !open {
            self.custom.show_quick = false;
            changed = true;
        }
        if add {
            self.custom.palette = Some((String::new(), 0, true));
        }
        if changed {
            self.save_settings();
        }
        if let Some(c) = run {
            self.run_cmd(&c);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_workspace_does_not_partially_replace_live_layout() {
        let mut app = PaintApp::new(None, crate::pen::new_feed());
        let saved = app.layout_text();
        app.win.tools_right = !app.win.tools_right;
        app.win.ui_scale = 1.5;
        app.custom.show_quick = !app.custom.show_quick;
        let before = app.layout_text();
        for (index, value) in [
            (1, ""), (3, "false"), (7, "3"), (8, "x"), (9, "101"),
            (10, "010x"), (11, "?"), (13, "2"), (14, "{}"), (15, "NaN"),
        ] {
            let mut fields: Vec<_> = saved.split_ascii_whitespace().collect();
            fields[index] = value;
            assert!(!app.apply_layout(&fields.join(" ")));
            assert!(app.layout_text() == before, "field {index}");
        }
        for count in [13, 15, 16] {
            let valid = saved.split_ascii_whitespace().take(count).collect::<Vec<_>>().join(" ");
            app.win.ui_scale = 1.5;
            assert!(app.apply_layout(&valid));
            assert_eq!(app.win.ui_scale, 1.0);
        }
    }

    #[test]
    fn workspace_restores_menu_font_independently_of_scale() {
        let mut app = PaintApp::new(None, crate::pen::new_feed());
        app.win.ui_scale = 1.25;
        app.win.menu_size = 18.;
        let saved = app.layout_text();
        app.win.ui_scale = 1.;
        app.win.menu_size = 12.;
        app.apply_layout(&saved);
        assert_eq!(app.win.ui_scale, 1.25);
        assert_eq!(app.win.menu_size, 18.);
        for fields in [13, 15] {
            let legacy = saved.split_ascii_whitespace().take(fields).collect::<Vec<_>>().join(" ");
            app.win.menu_size = 14.;
            app.apply_layout(&legacy);
            assert_eq!(app.win.menu_size, 14.);
        }
    }

    #[test]
    fn workspace_rejects_non_finite_sizes() {
        let mut app = PaintApp::new(None, crate::pen::new_feed());
        app.win.ui_scale = 1.5;
        app.win.menu_size = 16.;
        let saved = app.layout_text();
        let mut fields: Vec<_> = saved.split_ascii_whitespace().take(15).collect();
        fields[0] = "NaN";
        fields.push("inf");
        app.apply_layout(&fields.join(" "));
        assert_eq!(app.win.ui_scale, 1.5);
        assert_eq!(app.win.menu_size, 16.);
    }

    #[test]
    fn workspace_keeps_floating_window_before_first_frame() {
        let mut app = PaintApp::new(None, crate::pen::new_feed());
        app.win.dock = true;
        let original = app.layout_text();
        let idx = app.dock.add_window(vec![crate::dock::Tab::Timeline]);
        let rect = (idx.0, [120., 80., 350., 210.]);
        app.dock_windows = vec![rect];
        let floating = app.layout_text();
        app.dock_windows = vec![(idx.0, [10., 12., 50., 60.])];
        app.apply_layout(&floating);
        assert_eq!(app.dock_windows, [rect]);
        let saved = app.layout_text();
        app.apply_layout(&original);
        assert!(app.dock_windows.is_empty());
        app.apply_layout(&saved);
        assert_eq!(app.dock_windows, [rect]);
    }

    #[test]
    fn suggested_names_skip_survivors_after_deletion() {
        for pattern in ["Пространство {0}", "Набор {0}"] {
            let name = |n: usize| trf(pattern, &[&n]);
            let mut names = vec![name(1), name(2)];
            names.remove(0);
            assert_eq!(next_numbered_name(pattern, names.iter().map(String::as_str)), name(3));
            names.extend([name(4), name(5)]);
            assert_eq!(next_numbered_name(pattern, names.iter().map(String::as_str)), name(6));
            names.clear();
            assert_eq!(next_numbered_name(pattern, names.iter().map(String::as_str)), name(1));
        }
    }

    #[test]
    fn custom_lists_survive_the_hundredth_entry() {
        for count in [99, 100, 101] {
            let original = CustomUi {
                quick: (0..count).map(|i| QuickSet {
                    name: format!("panel {i}"), cmds: vec![Cmd::Window(1).id()],
                }).collect(),
                quick_set: count - 1,
                workspaces: (0..count).map(|i| (format!("space {i}"), format!("data {i}"))).collect(),
                ..Default::default()
            };
            let mut settings = crate::settings::Settings::default();
            original.save(&mut settings);
            let mut restored = CustomUi::default();
            restored.load(&crate::settings::Settings::from_text(&settings.to_text()));
            assert_eq!(restored.quick.len(), count);
            assert_eq!(restored.quick_set, count - 1);
            assert_eq!(restored.quick, original.quick);
            assert_eq!(restored.workspaces, original.workspaces);
        }
    }

    #[test]
    fn custom_lists_ignore_missing_and_deleted_rows() {
        let mut settings = crate::settings::Settings::default();
        settings.set("quick.count", usize::MAX);
        settings.set("quick.set", 10);
        settings.set("quick.2.name", "two");
        settings.set("quick.10.name", "ten");
        settings.set("ws.count", 2);
        settings.set("ws.1.name", "keep");
        settings.set("ws.1.data", "layout");
        settings.set("ws.2.name", "deleted");
        settings.set("ws.2.data", "old");
        let mut restored = CustomUi::default();
        restored.load(&settings);
        assert_eq!(restored.quick.len(), 2);
        assert_eq!(restored.quick[0].name, "two");
        assert_eq!(restored.quick_set, 1);
        assert_eq!(restored.workspaces, [("keep".into(), "layout".into())]);
        settings.set("ws.count", 0);
        restored.load(&settings);
        assert!(restored.workspaces.is_empty());
    }

    #[test]
    fn recording_blocks_quick_and_direct_play_until_stopped() {
        let mut app = PaintApp::new(None, crate::pen::new_feed());
        app.doc = paint_core::Document::new(8, 8);
        app.selected = vec![0];
        let pixel = paint_core::pixel::from_rgba8([255, 0, 0, 255]);
        app.doc.layers[0].pixels.set(2, 3, pixel);
        let set = crate::actions::ActionSet::from_text("A", "gsact 1\naction X\nstep 1 layer Clear\n");
        app.actions.loaded = true;
        app.actions.sets = vec![set.clone()];
        app.actions.sel = (0, Some(0), Some(0));
        app.actions.recording = true;
        let cmd = Cmd::Auto("A".into(), "X".into());
        app.run_cmd(&cmd);
        assert_eq!(app.doc.layers[0].pixels.get(2, 3), pixel);
        app.play_action(0, 0, 0);
        assert_eq!(app.doc.layers[0].pixels.get(2, 3), pixel);
        assert_eq!(app.status, tr("Перед запуском действия остановите запись"));
        assert!(app.actions.recording && !app.doc.can_undo() && !app.dirty);
        assert_eq!(app.actions.sel, (0, Some(0), Some(0)));
        assert_eq!(app.actions.sets, [set]);
        app.actions.recording = false;
        app.run_cmd(&cmd);
        assert_eq!(app.doc.layers[0].pixels.get(2, 3)[3], 0);
        app.undo();
        assert_eq!(app.doc.layers[0].pixels.get(2, 3), pixel);
    }

    #[test]
    fn ambiguous_action_command_never_runs_the_first_match() {
        let mut app = PaintApp::new(None, crate::pen::new_feed());
        app.actions.loaded = true;
        app.actions.sets = vec![
            crate::actions::ActionSet::from_text("A", "gsact 1\naction X\nstep 1 new 0\naction X\nstep 1 fill\n"),
            crate::actions::ActionSet::from_text("B", "gsact 1\naction X\nstep 1 new 0\n"),
        ];
        let a = Cmd::Auto("A".into(), "X".into());
        let b = Cmd::Auto("B".into(), "X".into());
        let before = app.doc.layers.len();
        app.run_cmd(&a);
        assert_eq!(app.doc.layers.len(), before);
        assert!(!app.doc.can_undo());
        assert_ne!(a.label().1, b.label().1);
        app.run_cmd(&b);
        assert_eq!(app.doc.layers.len(), before + 1);
    }

    #[test]
    fn palette_scrolls_to_results_after_the_first_two_hundred() {
        let mut app = PaintApp::new(None, crate::pen::new_feed());
        app.actions.loaded = true;
        let text: String = (0..220).map(|i| format!("action many125-{i}\n")).collect();
        app.actions.sets = vec![crate::actions::ActionSet::from_text("A", &text)];
        app.custom.palette = Some(("many125".into(), 201, false));
        let ctx = egui::Context::default();
        let mut frame = |events| {
            let input = egui::RawInput { events, ..Default::default() };
            ctx.run(input, |ctx| app.palette_window(ctx))
        };
        frame(vec![]);
        frame(vec![]);
        frame(vec![egui::Event::Key {
            key: egui::Key::ArrowDown, physical_key: None, pressed: true, repeat: false, modifiers: Default::default(),
        }]);
        for _ in 0..30 {
            if frame(vec![]).shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text().contains("many125-202"))) {
                return;
            }
        }
        panic!("selected row was never drawn");
    }

    #[test]
    fn palette_uses_current_frame_query_and_escape_cancels_enter() {
        let mut app = PaintApp::new(None, crate::pen::new_feed());
        app.actions.loaded = true;
        app.actions.sets = vec![crate::actions::ActionSet::from_text("A", "gsact 1\naction unique125\nstep 1 new 0\n")];
        let before = app.doc.layers.len();
        let key = |key| egui::Event::Key {
            key, physical_key: None, pressed: true, repeat: false, modifiers: Default::default(),
        };
        for cancel in [false, true] {
            let ctx = egui::Context::default();
            app.custom.palette = Some((String::new(), 3, false));
            let mut frame = |events| {
                let input = egui::RawInput { events, ..Default::default() };
                let _ = ctx.run(input, |ctx| app.palette_window(ctx));
            };
            frame(vec![]);
            frame(vec![]);
            let mut events = vec![egui::Event::Paste("unique125".into()), key(egui::Key::Enter)];
            if cancel { events.push(key(egui::Key::Escape)); }
            frame(events);
            assert_eq!(app.doc.layers.len(), before + 1);
            assert!(app.custom.palette.is_none() && app.custom.forced.is_none());
        }
    }

    #[test]
    fn quick_action_names_cannot_split_or_redirect_buttons() {
        let mut ui = CustomUi::default();
        let set = "Набор\u{1e}A";
        let name = "Линия: = \"1\"\u{1f}key:undo";
        let cmd = Cmd::Auto(set.into(), name.into());
        let normal = Cmd::Auto("B".into(), "Цвет = синий".into());
        assert_eq!(normal.id(), "auto:B\u{1e}Цвет = синий");
        ui.quick[0].cmds = vec![Cmd::Window(1).id(), cmd.id(), normal.id()];
        let mut settings = crate::settings::Settings::default();
        ui.save(&mut settings);
        let mut restored = CustomUi::default();
        restored.load(&crate::settings::Settings::from_text(&settings.to_text()));
        let ids = &restored.quick[0].cmds;
        assert_eq!(ids.len(), 3);
        assert_eq!(Cmd::from_id(&ids[1]), Some(cmd));
        assert_eq!(restored.quick, ui.quick);
        assert!(restored.update_action_links(set, Some(name), Some("новое")));
        assert_eq!(Cmd::from_id(&restored.quick[0].cmds[1]), Some(Cmd::Auto(set.into(), "новое".into())));
        assert!(restored.update_action_links(set, None, None));
        assert_eq!(restored.quick[0].cmds, [Cmd::Window(1).id(), normal.id()]);
    }

    #[test]
    fn command_ids_round_trip() {
        let mut cmds: Vec<Cmd> = keys::ALL.iter().map(|x| Cmd::Key(x.0)).collect();
        cmds.extend(FILTERS.iter().map(|k| Cmd::Filter(*k)));
        cmds.extend((0..crate::layer_style::kinds().len()).map(Cmd::Adjust));
        cmds.extend((0..WINDOWS.len() as u8).map(Cmd::Window));
        cmds.push(Cmd::Auto("Мои действия".into(), "Действие 1".into()));
        for c in cmds {
            assert_eq!(Cmd::from_id(&c.id()), Some(c.clone()), "{}", c.id());
        }
        assert_eq!(Cmd::from_id("key:нет"), None);
        assert!(CustomUi::default().quick[0].cmds.iter().all(|id| Cmd::from_id(id).is_some()));
    }
}
