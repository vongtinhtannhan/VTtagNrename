//! Work modes: one mode bar over the table chooses what the right-hand panel does
//! (edit tags / rename / tags from file name / album lookup), and the table shows the
//! result of the current mode as extra "→ …" columns before anything is written.

use crate::app::{RenameStep, App};
use crate::dialogs::*;
use crate::fields::{self, Field};
use crate::i18n::{tr, trf};
use eframe::egui::{self, Color32, Context, RichText, Ui};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use crate::theme;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Mode {
    #[default]
    Tags,
    Rename,
    Parse,
    Album,
}

impl Mode {
    pub const ALL: [Mode; 4] = [Mode::Tags, Mode::Rename, Mode::Parse, Mode::Album];
    pub fn label(self) -> &'static str {
        match self {
            Mode::Tags => tr("✎ Edit Tags"),
            Mode::Rename => tr("Ab Rename"),
            Mode::Parse => tr("⇢ Tags from File Name"),
            Mode::Album => tr("🌐 Album Lookup"),
        }
    }
    pub fn shortcut(self) -> &'static str {
        match self {
            Mode::Tags => "Ctrl+1 / F5",
            Mode::Rename => "Ctrl+2 / F4",
            Mode::Parse => "Ctrl+3 / Shift+F4",
            Mode::Album => "Ctrl+4 / F10",
        }
    }
}

/// How a preview cell should look.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cell {
    /// Will change.
    Ok,
    /// Stays the same.
    Same,
    /// Will change, but read the note.
    Warn,
    /// Can't be done.
    Err,
}

/// The extra table columns for the current mode, cached until something they depend on changes.
#[derive(Default)]
pub struct Preview {
    pub(crate) key: String,
    pub files: Vec<usize>,
    totals: (usize, usize, usize, usize),
    pub rename: Option<Vec<RenameStep>>,
    pub headers: Vec<String>,
    pub parse_fields:Vec<Field>,
    /// File index → one (text, state, note) per header.
    pub cells: HashMap<usize, Vec<(String, Cell, String)>>,
}

impl Preview {
    /// How many files are in each state (by their first cell).
    pub fn counts(&self) -> (usize, usize, usize, usize) { self.totals }

    fn count_cells(&self) -> (usize, usize, usize, usize) {
        let (mut ok, mut same, mut warn, mut err) = (0, 0, 0, 0);
        for v in self.cells.values() {
            match v.first().map(|c| c.1) {
                Some(Cell::Ok) => ok += 1,
                Some(Cell::Same) | None => same += 1,
                Some(Cell::Warn) => warn += 1,
                Some(Cell::Err) => err += 1,
            }
        }
        (ok, same, warn, err)
    }
}

pub fn cell_color(c: Cell, dark: bool) -> Option<Color32> {
    let p = theme::palette(dark);
    match c {
        Cell::Ok => Some(p.accent_fg),
        Cell::Same => None,
        Cell::Warn => Some(p.warn),
        Cell::Err => Some(p.err),
    }
}

impl App {
    pub fn set_mode(&mut self, m: Mode) {
        if m!=Mode::Album {
            if let Some(d)=self.dlg.web.as_mut(){
                d.cancel=Default::default();
                d.job=None;
                d.busy.clear();
                d.consent=false;
            }
        }
        self.s.mode = m;
        self.s.show_inspector = true;
        if m == Mode::Album && self.dlg.web.is_none() {
            let files = self.selection_or_focus();
            if !files.is_empty() {
                self.open_web(false, files, false);
            }
        }
    }

    /// Ctrl+Enter: do what the current mode's main button does.
    pub fn apply_current_mode(&mut self) {
        match self.s.mode {
            Mode::Tags => self.inspector_save(),
            Mode::Rename => self.cmd_rename(),
            Mode::Parse => self.cmd_parse_write(),
            Mode::Album => self.apply_requested = true,
        }
    }

    pub fn mode_bar(&mut self, ui: &mut Ui) {
        ui.add_space(2.0);
        theme::segmented_frame(ui, |ui| {
            ui.horizontal(|ui| {
                for m in Mode::ALL {
                    let on = self.s.mode == m;
                    if theme::add_pill(ui, on, m.label()).on_hover_text(m.shortcut()).clicked() {
                        self.set_mode(m);
                    }
                }
            });
        });
        ui.add_space(4.0);
    }

    /// The right-hand panel for the current mode.
    pub fn side_panel(&mut self, ui: &mut Ui, ctx: &Context) {
        if self.s.mode == Mode::Tags {
            self.inspector_panel(ui, ctx);
            return;
        }
        ui.set_max_width(ui.available_width());
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            theme::panel_title(ui, self.s.mode.label());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(egui::Button::new(RichText::new("✕").color(theme::pal(ui).muted)).frame(false).small()).on_hover_text(tr("Hide this panel (F8 shows it again)")).clicked() {
                    self.s.show_inspector = false;
                }
            });
        });
        ui.add_space(2.0);
        ui.separator();
        ui.add_space(4.0);
        match self.s.mode {
            Mode::Rename => self.rename_panel(ui),
            Mode::Parse => self.parse_panel(ui),
            Mode::Album => self.album_panel(ui, ctx),
            Mode::Tags => {}
        }
    }

    /// Mask text box with its history drop-down and the Mask Editor button.
    fn mask_box(&mut self, ui: &mut Ui, parse: bool) {
        ui.label(RichText::new(tr("File name mask:")).strong());
        ui.horizontal(|ui| {
            let list = if parse { self.s.parse_masks.clone() } else { self.s.rename_masks.clone() };
            // Leave room for the history drop-down and the "…" button so the panel never grows.
            let w = (ui.available_width() - 88.0).max(80.0);
            let mask = if parse { &mut self.s.parse_mask } else { &mut self.s.rename_mask };
            if ui.add(egui::TextEdit::singleline(mask).desired_width(w).font(egui::TextStyle::Monospace).min_size(egui::vec2(0.0, 28.0))).changed() && self.tracks.len()>=1000 {
                self.preview_due=Some(std::time::Instant::now()+std::time::Duration::from_millis(120));
                self.preview=None;
                ui.ctx().request_repaint();
            }
            egui::ComboBox::from_id_salt(if parse { "parse_hist" } else { "rename_hist" }).width(18.0).selected_text("").show_ui(ui, |ui| {
                for m in list {
                    ui.selectable_value(mask, m.clone(), RichText::new(m).monospace());
                }
            });
            if ui.add(egui::Button::new("…").min_size(egui::vec2(26.0, 26.0))).on_hover_text(tr("Mask Editor")).clicked() {
                let (target, mask) = if parse { (MaskTarget::Parse, self.s.parse_mask.clone()) } else { (MaskTarget::Rename, self.s.rename_mask.clone()) };
                self.dlg.mask_editor = Some(MaskEditor { target, mask, selected_saved: None });
            }
        });
    }

    /// Clickable variables that are added to the mask.
    fn variable_buttons(&mut self, ui: &mut Ui, parse: bool) {
        let quick = [
            (Field::Title.label(), "%2"),
            (Field::Artist.label(), "%1"),
            (Field::Album.label(), "%3"),
            (Field::Year.label(), "%4"),
            (Field::Track.label(), "%6"),
            (Field::Genre.label(), "%5"),
        ];
        ui.horizontal_wrapped(|ui| {
            for (label, v) in quick {
                if ui.small_button(format!("{} {v}", tr(label))).clicked() {
                    let m = if parse { &mut self.s.parse_mask } else { &mut self.s.rename_mask };
                    m.push_str(v);
                }
            }
            if !parse && ui.small_button(tr("Folder \\")).on_hover_text(tr("Use \\ to put the file into a (new) folder")).clicked() {
                self.s.rename_mask.push('\\');
            }
        });
        egui::CollapsingHeader::new(tr("Insert a variable")).default_open(false).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                let mut vars: Vec<(&'static str, &'static str)> = fields::ALL.iter().filter_map(|f| f.variable().map(|v| (tr(f.label()), v))).collect();
                if parse {
                    vars.push((tr("Skip part (%d)"), "%d"));
                } else {
                    vars.extend(fields::RENAME_ONLY_VARS.iter().map(|(v, l)| (tr(l), *v)));
                }
                for (label, v) in vars {
                    if ui.small_button(format!("{label} {v}")).clicked() {
                        let m = if parse { &mut self.s.parse_mask } else { &mut self.s.rename_mask };
                        m.push_str(v);
                    }
                }
                if ui.small_button(tr("Folder \\")).on_hover_text(tr("Use \\ to put the file into a (new) folder")).clicked() {
                    let m = if parse { &mut self.s.parse_mask } else { &mut self.s.rename_mask };
                    m.push('\\');
                }
            });
        });
    }

    fn preview_summary(&self, ui: &mut Ui, rename: bool) {
        let Some(p) = &self.preview else { return };
        let (ok, same, warn, err) = p.counts();
        let pal = theme::pal(ui);
        let resp = egui::Frame::new()
            .fill(pal.surface_alt)
            .stroke(egui::Stroke::new(1.0, theme::mix(pal.border, pal.accent, 0.25)))
            .corner_radius(6.0)
            .inner_margin(egui::Margin { left: 13, right: 10, top: 7, bottom: 7 })
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    let n = ok + warn;
                    let head = if rename { trf("{} file(s) will be renamed", &[&n]) } else { trf("{} file(s) will get tags", &[&n]) };
                    ui.label(RichText::new(head).strong().color(pal.accent_fg));
                    if same > 0 {
                        ui.label(RichText::new(trf("· {} unchanged", &[&same])).color(pal.muted));
                    }
                    if warn > 0 {
                        ui.colored_label(pal.warn, trf("· {} with a note", &[&warn]));
                    }
                    if err > 0 {
                        ui.colored_label(pal.err, trf("· {} can't be done", &[&err]));
                    }
                });
                ui.label(RichText::new(tr("See the → columns in the list. Hover a cell for details.")).small().color(pal.muted));
            });
        let r = resp.response.rect;
        let bar = egui::Rect::from_min_max(egui::pos2(r.left() + 2.0, r.top() + 5.0), egui::pos2(r.left() + 5.0, r.bottom() - 5.0));
        ui.painter().rect_filled(bar, 1.5, theme::mix(pal.accent, pal.accent_glow, 0.45));
        ui.add_space(4.0);
    }

    fn rename_panel(&mut self, ui: &mut Ui) {
        theme::card(ui, |ui| {
            self.mask_box(ui, false);
            ui.add_space(4.0);
            let (mut c, mut m) = (self.s.rename_case, self.s.rename_case_mode);
            case_combo(ui, "rename_case", &mut c, &mut m);
            self.s.rename_case = c;
            self.s.rename_case_mode = m;
            ui.checkbox(&mut self.s.rename_spaces, tr("Replace spaces with underscores"));
        });
        ui.add_space(6.0);
        egui::ScrollArea::vertical().auto_shrink([false, false]).max_height((ui.available_height() - 125.0).max(60.0)).show(ui, |ui| {
            self.variable_buttons(ui, false);
            ui.add_space(4.0);
            ui.label(RichText::new(tr("Example: %1 - %3 (%2). Files without a tag can't be renamed. Use \\ to create folders, e.g. %1\\%3\\%6 - %2.")).small().color(theme::pal(ui).muted));
        });
        ui.add_space(4.0);
        self.preview_summary(ui, true);
        let (ok, _, warn, _) = self.preview.as_ref().map(|p| p.counts()).unwrap_or_default();
        ui.horizontal(|ui| {
            let enabled = ok + warn > 0;
            ui.add_enabled_ui(enabled, |ui| {
                if theme::add_primary(ui, trf("Rename {} File(s)", &[&(ok + warn)])).on_hover_text("Ctrl+Enter").clicked() {
                    self.cmd_rename();
                }
            });
            if ui.add_enabled(self.can_undo(), egui::Button::new(self.undo_label(false)).min_size(egui::vec2(0.0, 28.0))).on_hover_text(tr("Undo the last renaming or tag edit")).clicked() {
                self.queue_history(false);
            }
        });
    }

    fn parse_panel(&mut self, ui: &mut Ui) {
        theme::card(ui, |ui| {
            self.mask_box(ui, true);
            ui.add_space(4.0);
            ui.checkbox(&mut self.s.parse_underscores, tr("Replace underscores with spaces"));
            let (mut c, mut m) = (self.s.parse_case, self.s.parse_case_mode);
            case_combo(ui, "parse_case", &mut c, &mut m);
            self.s.parse_case = c;
            self.s.parse_case_mode = m;
        });
        ui.add_space(6.0);
        egui::ScrollArea::vertical().auto_shrink([false, false]).max_height((ui.available_height() - 125.0).max(60.0)).show(ui, |ui| {
            self.variable_buttons(ui, true);
            ui.add_space(4.0);
            ui.label(RichText::new(tr("If you want to skip some part of the file name, use %d.\nThe file extension is removed automatically.\nExample: %6 %1 - %2")).small().color(theme::pal(ui).muted));
        });
        ui.add_space(4.0);
        self.preview_summary(ui, false);
        let (ok, _, warn, _) = self.preview.as_ref().map(|p| p.counts()).unwrap_or_default();
        let enabled = ok + warn > 0;
        ui.add_enabled_ui(enabled, |ui| {
            if theme::add_primary(ui, trf("Write Tags to {} File(s)", &[&(ok + warn)])).on_hover_text("Ctrl+Enter").clicked() {
                self.cmd_parse_write();
            }
        });
    }

    // ---------- preview columns ----------

    pub(crate) fn preview_key(&self) -> String {
        let s = &self.s;
        let web = self.dlg.web.as_ref().map(|d| d.detail.as_ref().map(|a| format!("{}:{}",a.id,d.pair_rev)).unwrap_or_default()).unwrap_or_default();
        format!(
            "{:?}|{}|{}|{:?}|{}|{}|{}|{}|{:?}|{}|{}|{:?}|{}",
            s.mode, s.rename_mask, s.rename_case, s.rename_case_mode, s.rename_spaces, s.dont_rename_if_exists, s.parse_mask, s.parse_underscores,
            (s.parse_case, s.parse_case_mode), self.data_rev, crate::i18n::lang().code(), (s.long_name_warning, s.remove_disc_leading_zero, &s.word_replacements, &s.capitalize_symbols, &s.keep_case_words), web
        )
    }

    /// Recompute the preview columns when the mode, its settings, the selection or the data changed.
    pub fn update_preview(&mut self) {
        if self.s.mode == Mode::Tags || !self.s.show_inspector {
            self.preview = None;
            return;
        }
        let files: Vec<usize> = match (self.s.mode, &self.dlg.web) {
            (Mode::Album, Some(d)) => d.files.iter().copied().filter(|&i| i < self.tracks.len()).collect(),
            _ => self.selection_or_focus(),
        };
        let key = self.preview_key();
        if self.preview.as_ref().map(|p| p.key == key && p.files == files).unwrap_or(false) {
            return;
        }
        let mut p = match self.s.mode {
            Mode::Rename => self.rename_preview(&files),
            Mode::Parse => self.parse_preview(&files),
            Mode::Album => self.album_preview(&files),
            Mode::Tags => Preview::default(),
        };
        p.totals = p.count_cells();
        p.files = files;
        p.key = key;
        self.preview = Some(p);
    }

    fn rename_preview(&self, files: &[usize]) -> Preview {
        let case = if self.s.rename_case { Some(self.s.rename_case_mode) } else { None };
        let plan = self.rename_plan(files, &self.s.rename_mask, case, self.s.rename_spaces);
        let mut cells = HashMap::new();
        for step in &plan {
            let t = &self.tracks[step.file];
            let display = |p: &std::path::Path| p.strip_prefix(t.folder()).unwrap_or(p).to_string_lossy().into_owned();
            let cell = match &step.target {
                Err(e) => (step.requested.as_deref().map(display).unwrap_or_default(), Cell::Err, e.clone()),
                Ok(None) => (tr("(no tag data)").into(), Cell::Err, tr("The tag data this mask needs is missing, so this file can't be renamed.").into()),
                Ok(Some(p)) if p == &t.path => (display(p), Cell::Same, tr("The name stays the same.").into()),
                Ok(Some(p)) if Some(p) != step.requested.as_ref() => (display(p), Cell::Warn, tr("A file with this name already exists; a number will be added: Name (1).").into()),
                Ok(Some(p)) => (display(p), Cell::Ok, String::new()),
            };
            cells.insert(step.file, vec![cell]);
        }
        Preview { rename: Some(plan), headers: vec![tr("New name").to_string()], cells, ..Default::default() }
    }

    fn parse_preview(&self, files: &[usize]) -> Preview {
        let rows = self.parse_plan(files);
        let mut used: Vec<Field> = vec![];
        for (_, r) in &rows {
            for (f, _) in r.iter().flatten() {
                if !used.contains(f) {
                    used.push(*f);
                }
            }
        }
        let mut cells = HashMap::with_capacity(rows.len());
        for (i, r) in rows {
            let t = &self.tracks[i];
            let v: Vec<(String, Cell, String)> = match r {
                Some(vals) => {
                    let mut row: Vec<(String, Cell, String)> = used
                        .iter()
                        .map(|f| match vals.iter().find(|x| x.0 == *f) {
                            Some((_, v)) if v == t.get(*f) => (v.clone(), Cell::Same, String::new()),
                            Some((_, v)) => (v.clone(), Cell::Ok, String::new()),
                            None => (String::new(), Cell::Same, String::new()),
                        })
                        .collect();
                    // The row's state (first cell) is "changes" if any value changes.
                    if row.iter().any(|c| c.1 == Cell::Ok) {
                        if let Some(first) = row.first_mut() {
                            if first.1 == Cell::Same {
                                first.1 = Cell::Ok;
                            }
                        }
                    }
                    row
                }
                None => {
                    let mut row = vec![(tr("(the name doesn't match the mask)").to_string(), Cell::Err, String::new())];
                    row.resize(used.len().max(1), (String::new(), Cell::Err, String::new()));
                    row
                }
            };
            cells.insert(i, v);
        }
        let mut headers: Vec<String> = used.iter().map(|f| tr(f.label()).to_string()).collect();
        if headers.is_empty() {
            headers.push(tr("Tags from file name").to_string());
        }
        Preview { headers, cells, parse_fields:used, ..Default::default() }
    }

    fn album_preview(&self, files: &[usize]) -> Preview {
        let mut cells = HashMap::new();
        let detail = self.dlg.web.as_ref().and_then(|d| d.detail.as_ref());
        for (k, &i) in files.iter().enumerate() {
            let t = &self.tracks[i];
            let cell = match detail.map(|a| self.dlg.web.as_ref().unwrap().paired(i,k).and_then(|j|a.tracks.get(j))) {
                None => (tr("(load an album)").to_string(), Cell::Same, String::new()),
                Some(None) => (tr("(no album track for this file)").to_string(), Cell::Err, String::new()),
                Some(Some(at)) => {
                    let text = format!("{}. {} ({}:{:02})", at.number, at.title, at.seconds / 60, at.seconds % 60);
                    let diff = (at.seconds as i64 - t.seconds as i64).abs();
                    if at.seconds > 0 && diff > 5 {
                        (text, Cell::Warn, trf("The file is {} long; the album track is {} seconds different.", &[&t.play_time(), &diff]))
                    } else {
                        (text, Cell::Ok, String::new())
                    }
                }
            };
            cells.insert(i, vec![cell]);
        }
        Preview { headers: vec![tr("Album track").to_string()], cells, ..Default::default() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn sample_app() -> App {
        App::new(None, Some(std::env::temp_dir().join("tagrename_test_unused.png")))
    }

    #[test]
    fn rename_preview_flags_duplicates() {
        let mut app = sample_app();
        app.set_mode(Mode::Rename);
        app.highlighted = BTreeSet::from([0, 1]);
        app.s.rename_case = false;
        app.s.rename_spaces = false;
        app.s.rename_mask = "%1".into(); // both files would become "Aurora Field.mp3"
        app.update_preview();
        let p = app.preview.as_ref().unwrap();
        assert!(p.cells.values().all(|c| c[0].1 == Cell::Err));
        app.s.rename_mask = "%1 - %2".into();
        app.update_preview();
        let p = app.preview.as_ref().unwrap();
        assert_eq!(p.counts().3, 0, "no errors with distinct names");
    }

    #[test]
    fn parse_preview_marks_names_that_do_not_match() {
        let mut app = sample_app();
        app.set_mode(Mode::Parse);
        app.s.parse_mask = "%6 %1 - %2".into();
        app.s.parse_underscores = false;
        app.s.parse_case = false;
        app.highlighted = BTreeSet::from([0, 7]); // 7 = "untitled_track_08.mp3"
        app.update_preview();
        let p = app.preview.as_ref().unwrap();
        assert_eq!(p.cells[&7][0].1, Cell::Err);
        assert_ne!(p.cells[&0][0].1, Cell::Err);
        assert!(p.headers.len() >= 3);
    }
}
