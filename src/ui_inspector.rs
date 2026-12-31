//! The Inspector: the right-hand panel that shows and edits the tags of the selected
//! file(s). It replaces the old Tag Editor window (F5), the "Edit Tag in Selected Files"
//! window (Ctrl+F5), the "Multi File Tag Editor" tab and the cover art panel.
//!
//! - One file: every field, cover art, "save and go to the previous/next file".
//! - Several files: fields that differ are marked ≠ and left empty; only the fields
//!   the user changes (shown in bold, with ↺ to undo) are written to all the files.
//! - Edits stay bound to the files they were made for: if the selection changes while
//!   there are unsaved edits, a bar offers to save or drop them.

use crate::app::App;
use crate::dialogs::*;
use crate::fields::{self, Field};
use crate::i18n::{tr, trf};
use crate::track;
use eframe::egui::{self, Context, RichText, Ui};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

#[derive(Default)]
pub struct Inspector {
    /// Files the values below belong to.
    pub files: Vec<usize>,
    versions:std::collections::HashMap<usize,Option<crate::review::Version>>,
    /// Value shared by all `files` (None = the files differ).
    pub common: BTreeMap<Field, Option<String>>,
    /// Values shown in the editors.
    pub values: BTreeMap<Field, String>,
    /// Fields the user changed (only these are saved).
    pub dirty: BTreeSet<Field>,
    pub tab: u8,
    /// Name being typed for a new custom field, and what is wrong with it.
    new_name: String,
    new_error: &'static str,
    /// Put the keyboard focus in the first field on the next frame (F5 / Enter).
    pub focus_first: bool,
    pub built: bool,
    /// What the panel was built from, to notice a new selection cheaply.
    key: (Vec<usize>, Option<usize>, u64, u8, usize),
}

impl Inspector {
    pub(crate) fn accept_write(&mut self,i:usize,v:Option<crate::review::Version>){
        if let Some(old)=self.versions.get_mut(&i){*old=v;}
    }

    /// Forget the files (their indices are no longer valid). Keeps the open tab.
    pub fn clear(&mut self) {
        let tab = self.tab;
        *self = Inspector { tab, ..Default::default() };
    }
}


/// One row laid out from the right, so a text box can take exactly what the buttons leave.
fn right_first(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    let size = egui::vec2(ui.available_width(), ui.spacing().interact_size.y);
    ui.allocate_ui_with_layout(size, egui::Layout::right_to_left(egui::Align::Center), add);
}

impl App {
    fn inspector_key(&self) -> (Vec<usize>, Option<usize>, u64, u8, usize) {
        (self.highlighted.iter().copied().collect(), self.focus, self.data_rev, self.s.mode_filter, self.tracks.len())
    }

    /// Rebuild the panel for the current selection unless there are unsaved edits.
    pub(crate) fn inspector_sync(&mut self) {
        let key = self.inspector_key();
        if self.insp.built && self.insp.key == key {
            return;
        }
        if self.insp.built && !self.insp.dirty.is_empty() {
            return; // keep the edits for their files; the panel shows a warning bar
        }
        let files: Vec<usize> = self.selection_or_focus().into_iter().filter(|&i| i < self.tracks.len()).collect();
        self.inspector_build(files, key);
    }

    fn inspector_build(&mut self, files: Vec<usize>, key: (Vec<usize>, Option<usize>, u64, u8, usize)) {
        let mut common = BTreeMap::new();
        let mut values = BTreeMap::new();
        let custom: BTreeSet<Field> = files.iter().flat_map(|&i| self.tracks[i].fields.keys().copied()).filter(|f| f.is_custom()).collect();
        for f in fields::ALL.iter().copied().chain(custom) {
            let mut it = files.iter().map(|&i| self.tracks[i].get(f));
            let v = match it.next() {
                None => Some(String::new()),
                Some(first) => it.all(|x| x == first).then(|| first.to_string()),
            };
            values.insert(f, v.clone().unwrap_or_default());
            common.insert(f, v);
        }
        let mut dirty = BTreeSet::new();
        // "Keep Comment and Encoded by" option: offer the last used values for an empty file.
        if files.len() == 1 && self.s.save_comment_encodedby_on_exit {
            for (f, saved) in [(Field::Comment, &self.s.saved_comment), (Field::EncodedBy, &self.s.saved_encoded_by)] {
                if values.get(&f).map(|v| v.is_empty()).unwrap_or(true) && !saved.is_empty() {
                    values.insert(f, saved.clone());
                    dirty.insert(f);
                }
            }
        }
        let tab = self.insp.tab;
        let focus_first = self.insp.focus_first;
        let versions=files.iter().map(|&i|(i,self.tracks[i].version.clone())).collect();
        self.insp = Inspector { files, versions, common, values, dirty, tab, focus_first, built: true, key, ..Default::default() };
    }

    /// Show the Inspector and put the cursor in its first field (F5, Enter, double-click).
    pub fn open_tag_editor(&mut self) {
        if self.selection_or_focus().is_empty() {
            self.status = tr("Click a file first").into();
            return;
        }
        self.s.show_inspector = true;
        self.s.mode = crate::ui_modes::Mode::Tags;
        if self.insp.tab >= 5 {
            self.insp.tab = 0;
        }
        self.insp.focus_first = true;
    }

    /// Ctrl+F5 / Ctrl+F4: the same panel works for one or many files.
    pub fn open_all_fields(&mut self) {
        self.open_tag_editor();
    }

    pub fn inspector_has_edits(&self) -> bool {
        self.insp.built && !self.insp.dirty.is_empty()
    }

    /// Write the changed fields to the files they were made for.
    pub fn inspector_save(&mut self) {
        self.inspector_save_with_move(None);
    }

    fn inspector_save_with_move(&mut self, move_dir: Option<i32>) {
        if !self.inspector_has_edits() {
            if let Some(dir) = move_dir {
                self.inspector_move(dir);
            }
            return;
        }
        let files: Vec<usize> = self.insp.files.iter().copied().filter(|&i| i < self.tracks.len()).collect();
        if files.iter().any(|&i|{
            let t=&self.tracks[i];
            t.version.is_none() || self.insp.versions.get(&i).is_some_and(|v|v!=&t.version)
                || (files.len()==1 && crate::review::version(&t.path)!=t.version)
        }) {
            self.dlg.message=Some(tr("File changed since review. Compare again.").into());
            return;
        }
        let changes: BTreeMap<Field, String> = self.insp.dirty.iter().map(|f| (*f, self.insp.values.get(f).cloned().unwrap_or_default())).collect();
        if self.s.save_comment_encodedby_on_exit {
            if let Some(c) = changes.get(&Field::Comment) {
                self.s.saved_comment = c.clone();
            }
            if let Some(e) = changes.get(&Field::EncodedBy) {
                self.s.saved_encoded_by = e.clone();
            }
        }
        if files.len() == 1 {
            let idx = files[0];
            let name = self.tracks[idx].path.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            self.progress_init(tr("Saving tag…"), &name, 1);
            self.file_job = Some(Box::new(move |app| {
                app.progress_file(name.clone());
                match app.save_changes(idx, changes) {
                    Ok(()) => {
                        app.progress_result(Some(true));
                        app.insp.dirty.clear();
                        app.insp.built = false;
                        let msg = trf("Saved tag · {}", &[&name]);
                        app.status = msg.clone();
                        app.notify(&msg, false);
                        if let Some(dir) = move_dir {
                            app.inspector_move(dir);
                        }
                    }
                    Err(e) => {
                        app.progress_result(Some(false));
                        app.dlg.message = Some(trf("Could not save: {}", &[&e]));
                    }
                }
            }));
            return;
        }
        self.multi_save(&files, &changes);
        if let Some(prepare)=self.file_job.take(){
            self.file_job=Some(Box::new(move|app|{
                prepare(app);
                if let Some(plan)=&mut app.review{plan.inspector=true;plan.move_dir=move_dir;}
            }));
        }
    }

    fn inspector_move(&mut self, dir: i32) {
        if self.move_focus(dir) && self.s.use_checkboxes {
            if let Some(f) = self.focus {
                self.highlighted = BTreeSet::from([f]);
            }
        }
        self.insp.focus_first = true;
    }

    pub fn inspector_discard(&mut self) {
        self.insp.dirty.clear();
        self.insp.built = false;
    }

    /// Save, then move to the previous/next file in the list (old "Save and Next").
    pub(crate) fn inspector_save_and_move(&mut self, dir: i32) {
        self.inspector_save_with_move(Some(dir));
    }

    pub fn inspector_panel(&mut self, ui: &mut Ui, ctx: &Context) {
        self.inspector_sync();
        // Never let the content push the panel wider (editors size themselves from this).
        ui.set_max_width(ui.available_width());
        let pal = crate::theme::pal(ui);
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            crate::theme::panel_title(ui, tr("Inspector"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(egui::Button::new(RichText::new("✕").color(pal.muted)).frame(false).small()).on_hover_text(tr("Hide this panel (F5 or View → Inspector shows it again)")).clicked() {
                    self.s.show_inspector = false;
                }
            });
        });
        ui.add_space(2.0);
        ui.separator();
        ui.add_space(4.0);
        let n = self.insp.files.len();
        if n == 0 {
            ui.add_space(20.0);
            ui.vertical_centered(|ui| ui.label(RichText::new(tr("Select one or more files to see and edit their tags.")).color(pal.muted)));
            if !self.folder.as_os_str().is_empty() {
                ui.add_space(12.0);
                let folder = self.folder.clone();
                self.folder_cover_ui(ui, ctx, &folder);
            }
            return;
        }
        let first = self.insp.files[0];
        let t = self.tracks[first].clone();
        self.inspector_header_card(ui, ctx, &t, n);

        // Edits made for files that are no longer selected.
        if self.inspector_has_edits() && self.insp.key != self.inspector_key() {
            egui::Frame::new()
                .fill(pal.warn_soft)
                .stroke(egui::Stroke::new(1.0, pal.warn))
                .corner_radius(6.0)
                .inner_margin(8.0)
                .show(ui, |ui| {
                    ui.label(trf("The selection changed. Unsaved changes still belong to the previous {} file(s).", &[&n]));
                    ui.horizontal(|ui| {
                        if ui.button(tr("Save them")).clicked() {
                            self.inspector_save();
                        }
                        if ui.button(tr("Discard")).clicked() {
                            self.inspector_discard();
                        }
                    });
                });
            ui.add_space(4.0);
            if !self.insp.built {
                return;
            }
        }

        crate::theme::segmented_frame(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                for (k, name) in tab_names().iter().enumerate() {
                    let active = self.insp.tab == k as u8;
                    if crate::theme::add_pill(ui, active, *name).clicked() {
                        self.insp.tab = k as u8;
                    }
                }
            });
        });
        ui.add_space(6.0);

        let footer_h = 74.0;
        egui::ScrollArea::vertical().auto_shrink([false, false]).max_height((ui.available_height() - footer_h).max(80.0)).show(ui, |ui| {
            ui.set_max_width(ui.available_width());
            if self.insp.tab < 5 {
                self.inspector_fields(ui, &t);
            } else if self.insp.tab == 5 {
                self.inspector_art(ui, ctx, &t);
            } else {
                self.inspector_custom(ui);
            }
        });
        ui.add_space(4.0);
        ui.separator();
        ui.add_space(4.0);
        self.inspector_footer(ui, ctx, &t);
    }

    /// Compact horizontal header card: 64×64 cover thumbnail on the left, file/selection
    /// summary on the right. Click the cover to open the Art tab.
    fn inspector_header_card(&mut self, ui: &mut Ui, ctx: &Context, t: &track::Track, n: usize) {
        self.load_file_cover(ctx, Some(t));
        let mixed = self.insp.files.iter().any(|&i| {
            let c = &self.tracks[i].cover;
            (c.count, c.bytes) != (t.cover.count, t.cover.bytes)
        });
        let p = crate::theme::pal(ui);
        crate::theme::card(ui, |ui| {
            ui.horizontal(|ui| {
                let thumb = egui::vec2(64.0, 64.0);
                let resp = match &self.file_cover.texture {
                    Some(tex) => ui.add(egui::Image::new(tex).max_size(thumb).maintain_aspect_ratio(true).corner_radius(6.0).sense(egui::Sense::click())),
                    None => {
                        let (rect, r) = ui.allocate_exact_size(thumb, egui::Sense::click());
                        let fill = crate::theme::mix(p.surface_alt, p.accent_soft, 0.35);
                        let stroke_c = crate::theme::mix(p.border, p.accent_glow, 0.35);
                        ui.painter().rect_filled(rect, 8.0, fill);
                        ui.painter().rect_stroke(rect, 8.0, egui::Stroke::new(1.0, stroke_c), egui::StrokeKind::Inside);
                        crate::theme::paint_gloss(ui, rect, 8, false);
                        ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "♪", egui::FontId::proportional(26.0), p.accent_fg);
                        r
                    }
                };
                let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tr("Click to edit the cover art"));
                if resp.clicked() {
                    self.insp.tab = 5;
                }
                ui.vertical(|ui| {
                    if n == 1 {
                        let playing = self.player.now().is_some_and(|x| x.path == t.path && !x.paused);
                        if ui.small_button(if playing { "⏸" } else { "▶" }).on_hover_text(tr("Listen / pause (Ctrl+Space)")).clicked() {
                            self.listen(&t.path);
                        }
                        ui.add(egui::Label::new(RichText::new(t.file_name()).strong()).truncate()).on_hover_text(t.path.to_string_lossy());
                        ui.label(RichText::new(format!("{} · {} · {} kbps · {}", t.file_type, t.play_time(), t.bitrate, crate::export::size_text(t.size))).small().color(p.muted));
                        if !self.file_cover.info.is_empty() {
                            ui.label(RichText::new(&self.file_cover.info).small().color(p.muted));
                        }
                    } else {
                        ui.label(RichText::new(trf("{} files selected", &[&n])).strong());
                        ui.label(RichText::new(tr("Fields marked ≠ differ between the files. Only the fields you change are written.")).small().color(p.muted));
                        if mixed {
                            ui.label(RichText::new(format!("≠ {}", tr("The selected files have different pictures"))).small().color(p.warn));
                        }
                    }
                });
            });
        });
        ui.add_space(4.0);
    }

    fn inspector_fields(&mut self, ui: &mut Ui, t: &track::Track) {
        let genres = self.s.all_genres();
        let s = self.s.clone();
        let flds = tab_fields(self.insp.tab, &s);
        if self.insp.tab == 4 {
            ui.horizontal(|ui| {
                if ui.small_button(tr("Load from Text File")).clicked() {
                    if let Some(p) = rfd::FileDialog::new().add_filter("Text", &["txt", "lrc"]).set_directory(t.folder()).pick_file() {
                        if let Ok(txt) = std::fs::read_to_string(p) {
                            self.insp.values.insert(Field::Lyrics, txt);
                            self.insp.dirty.insert(Field::Lyrics);
                        }
                    }
                }
                if ui.small_button(tr("Save to Text File")).clicked() {
                    if let Some(p) = rfd::FileDialog::new().set_directory(t.folder()).set_file_name(format!("{}.txt", t.stem())).save_file() {
                        let _ = std::fs::write(p, self.insp.values.get(&Field::Lyrics).cloned().unwrap_or_default());
                    }
                }
            });
        }
        let pal = crate::theme::pal(ui);
        let body_font = egui::TextStyle::Body.resolve(ui.style());
        let mut max_label_w = 0.0f32;
        for &f in &flds {
            if !f.is_flag() {
                let gal = ui.painter().layout_no_wrap(tr(f.label()).to_string(), body_font.clone(), pal.muted);
                let dirty = self.insp.dirty.contains(&f);
                let mixed = !dirty && self.insp.common.get(&f).map(|c| c.is_none()).unwrap_or(false);
                let extra = if mixed { 18.0 } else { 0.0 };
                max_label_w = max_label_w.max(gal.size().x * 1.05 + extra);
            }
        }
        let has_dirty = !self.insp.dirty.is_empty();
        let undo_w = if has_dirty { 24.0 } else { 0.0 };
        let cols = if has_dirty { 3 } else { 2 };
        let gap = if has_dirty { 18.0 } else { 12.0 };
        let w = (ui.available_width() - max_label_w - undo_w - gap).max(100.0);
        let mut focus_first = std::mem::take(&mut self.insp.focus_first);
        egui::Grid::new("insp_grid").num_columns(cols).spacing([6.0, 6.0]).show(ui, |ui| {
            for f in flds {
                let dirty = self.insp.dirty.contains(&f);
                let mixed = !dirty && self.insp.common.get(&f).map(|c| c.is_none()).unwrap_or(false);
                ui.horizontal(|ui| {
                    if !f.is_flag() {
                        let mut l = RichText::new(tr(f.label()));
                        l = if dirty {
                            l.strong().color(pal.accent_fg)
                        } else {
                            l.color(pal.muted)
                        };
                        ui.label(l);
                    }
                    if mixed {
                        ui.label(RichText::new("≠").strong().color(pal.warn)).on_hover_text(tr("The selected files have different values"));
                    }
                });
                let before = self.insp.values.get(&f).cloned().unwrap_or_default();
                let mut v = before.clone();
                let plain_text = !f.is_flag() && f != Field::Rating && f != Field::Genre && !f.multiline();
                let r = if mixed && plain_text {
                    ui.add(egui::TextEdit::singleline(&mut v).desired_width(w).hint_text(tr("(multiple values)")))
                } else if f.multiline() {
                    let rows = if f == Field::Lyrics { 16 } else if f == Field::Comment { 3 } else { 4 };
                    let mut ed = egui::TextEdit::multiline(&mut v).desired_width(w).desired_rows(rows);
                    if mixed {
                        ed = ed.hint_text(tr("(multiple values)"));
                    }
                    ui.add(ed)
                } else {
                    field_editor(ui, f, &mut v, &genres, w)
                };
                if focus_first && plain_text {
                    r.request_focus();
                    focus_first = false;
                }
                if f.mp4_only() && t.file_type != "MP4" {
                    r.on_hover_text(tr("Kept only in MP4 / M4A files"));
                }
                if v != before {
                    self.insp.values.insert(f, v);
                    self.insp.dirty.insert(f);
                }
                if has_dirty {
                    if dirty {
                        if ui.small_button("↺").on_hover_text(tr("Undo the change to this field")).clicked() {
                            let orig = self.insp.common.get(&f).cloned().flatten().unwrap_or_default();
                            self.insp.values.insert(f, orig);
                            self.insp.dirty.remove(&f);
                        }
                    } else {
                        ui.add_space(18.0);
                    }
                }
                ui.end_row();
            }
        });
    }

    /// Fields with a name of their own: change, clear, or add one.
    fn inspector_custom(&mut self, ui: &mut Ui) {
        let pal = crate::theme::pal(ui);
        let list: Vec<Field> = self.insp.values.keys().copied().filter(|f| f.is_custom()).collect();
        if list.is_empty() {
            ui.label(RichText::new(tr("No custom fields in this selection.")).color(pal.muted));
        }
        for f in list {
            let dirty = self.insp.dirty.contains(&f);
            let mixed = !dirty && self.insp.common.get(&f).is_some_and(|c| c.is_none());
            let mut v = self.insp.values.get(&f).cloned().unwrap_or_default();
            let mut changed = false;
            ui.horizontal(|ui| {
                let name = RichText::new(f.label());
                ui.add(egui::Label::new(if dirty { name.strong().color(pal.accent_fg) } else { name.color(pal.muted) }).truncate());
                if mixed {
                    ui.label(RichText::new("≠").strong().color(pal.warn)).on_hover_text(tr("The selected files have different values"));
                }
            });
            right_first(ui, |ui| {
                if dirty {
                    if ui.small_button("↺").on_hover_text(tr("Undo the change to this field")).clicked() {
                        let orig = self.insp.common.get(&f).cloned().flatten().unwrap_or_default();
                        self.insp.values.insert(f, orig);
                        self.insp.dirty.remove(&f);
                    }
                } else if ui.small_button("✕").on_hover_text(tr("Remove this field")).clicked() {
                    v.clear();
                    changed = true;
                }
                let hint = if mixed { tr("(multiple values)") } else if dirty && v.is_empty() { tr("(will be removed)") } else { "" };
                changed |= ui.add(egui::TextEdit::singleline(&mut v).desired_width(ui.available_width()).hint_text(hint)).changed();
            });
            if changed {
                self.insp.values.insert(f, v);
                self.insp.dirty.insert(f);
            }
            ui.add_space(4.0);
        }
        ui.separator();
        ui.label(tr("Add a field"));
        right_first(ui, |ui| {
            let add = ui.button(tr("Add")).clicked();
            let r = ui.add(egui::TextEdit::singleline(&mut self.insp.new_name).desired_width(ui.available_width()).hint_text(tr("Name, for example BARCODE")));
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if r.changed() {
                self.insp.new_error = "";
            }
            if add || enter {
                match crate::custom::new_field(&self.insp.new_name) {
                    Ok(f) => {
                        self.insp.common.entry(f).or_insert(Some(String::new()));
                        self.insp.values.entry(f).or_default();
                        self.insp.new_name.clear();
                    }
                    Err(e) => self.insp.new_error = e,
                }
            }
        });
        if !self.insp.new_error.is_empty() {
            ui.colored_label(pal.err, self.insp.new_error);
        }
        ui.label(RichText::new(tr("Kept as TXXX (MP3), a comment key (FLAC, Ogg), a free atom (M4A), an APE key or a WMA attribute.")).small().color(pal.muted));
    }

    fn inspector_art(&mut self, ui: &mut Ui, ctx: &Context, t: &track::Track) {
        let n = self.insp.files.len();
        if n == 1 {
            self.file_cover_ui(ui, ctx, Some(t), false);
        } else {
            ui.strong(tr("File cover art"));
            ui.label(RichText::new(tr("Changes here are saved at once in all the selected files.")).small().weak());
            ui.horizontal_wrapped(|ui| {
                if ui.button(trf("Set Picture for {} Files...", &[&n])).clicked() {
                    if let Some(p) = rfd::FileDialog::new().add_filter("Images", &["jpg", "jpeg", "png", "gif", "bmp"]).set_directory(t.folder()).pick_file() {
                        self.set_cover_for_files(&p);
                    }
                }
                if ui.button(trf("Remove Cover Art from {} Files", &[&n])).clicked() {
                    self.dlg.confirm = Some((trf("Remove the cover art from {} file(s)?", &[&n]), Confirm::RemoveCovers));
                }
            });
        }
        ui.separator();
        self.folder_cover_ui(ui, ctx, &t.folder());
        ui.label(RichText::new(tr("Tip: drop an image on the window to use it as cover art.")).small().weak());
    }

    /// Put one image into the tags of all the Inspector's files (replacing their pictures).
    pub fn set_cover_for_files(&mut self, img: &std::path::Path) {
        let Ok(mut data) = std::fs::read(img) else { return };
        if image::guess_format(&data).is_err() {
            return;
        }
        if self.s.resize_cover_on_add {
            if let Some(r) = track::resize_image(&data, self.s.cover_max_dim, self.s.cover_jpeg_quality, self.s.cover_convert_jpeg) {
                data = r;
            }
        }
        let o = self.s.save_opts();
        let files: Vec<usize> = self.insp.files.iter().copied().filter(|&i| i < self.tracks.len()).collect();
        if files.is_empty() {
            return;
        }
        self.progress_init(&trf("Setting cover art for {} file(s)…", &[&files.len()]), "", files.len());
        self.file_job = Some(Box::new(move |app| {
            let mut ok = 0usize;
            let mut errs = vec![];
            for &i in &files {
                if app.cancel_item(i,"cover") {continue;}
                let p = app.tracks[i].path.clone();
                let name = p.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                app.progress_file(name);
                match app.guarded_edit(&p, "cover", |stage| crate::track::set_covers(stage, std::slice::from_ref(&data), &o)) {
                    Ok(()) => {
                        ok += 1;
                        app.progress_result(Some(true));
                    }
                    Err(e) => {
                        errs.push(format!("{}: {e}", p.display()));
                        app.progress_result(Some(false));
                    }
                }
                app.refresh_track(i);
            }
            let msg = trf("Cover art set in {} file(s)", &[&ok]);
            app.status = msg.clone();
            app.notify(&msg, !errs.is_empty());
            if !errs.is_empty() {
                app.dlg.message = Some(errs.join("\n"));
            }
        }));
    }

    fn inspector_footer(&mut self, ui: &mut Ui, ctx: &Context, t: &track::Track) {
        let n = self.insp.files.len();
        let nd = self.insp.dirty.len();
        let pal = crate::theme::pal(ui);
        ui.horizontal(|ui| {
            ui.add_enabled_ui(nd > 0, |ui| {
                let label = if n == 1 { tr("💾 Save").to_string() } else { trf("💾 Save {} Files", &[&n]) };
                let save=crate::theme::add_primary(ui, label).on_hover_text("Ctrl+Enter");
                if self.s.backup_enabled {
                    save.clone().on_hover_ui(|ui|{
                        let bytes:u64=self.insp.files.iter().filter_map(|&i|self.tracks.get(i)).map(|t|t.size).sum();
                        ui.label(trf("Estimated backup size: {} MiB",&[&format!("{:.2}",bytes as f64/1048576.)]));
                    });
                }
                if save.clicked() {
                    self.inspector_save();
                }
            });
            if ui.add_enabled(nd > 0, egui::Button::new(tr("Discard")).min_size(egui::vec2(0.0, 28.0))).clicked() {
                self.inspector_discard();
            }
            if n == 1 {
                if ui.add(egui::Button::new("◀").min_size(egui::vec2(26.0, 28.0))).on_hover_text(tr("Save and go to the previous file")).clicked() {
                    self.inspector_save_and_move(-1);
                }
                if ui.add(egui::Button::new("▶").min_size(egui::vec2(26.0, 28.0))).on_hover_text(tr("Save and go to the next file")).clicked() {
                    self.inspector_save_and_move(1);
                }
            }
            ui.menu_button("⋯", |ui| {
                if n == 1 && ui.button(tr("Copy from ID3v1 Tag")).clicked() {
                    if let Some(v1) = track::read_id3v1(&t.path) {
                        for (k, v) in v1 {
                            if self.insp.values.get(&k) != Some(&v) {
                                self.insp.values.insert(k, v);
                                self.insp.dirty.insert(k);
                            }
                        }
                    }
                    ui.close();
                }
                if ui.button(tr("Search Cover Art")).on_hover_text(tr("Opens a web image search for this album")).clicked() {
                    let g = |f: Field| self.insp.values.get(&f).cloned().unwrap_or_default();
                    let url = crate::web::cover_search_url(&self.s.cover_search_url, &g(Field::Artist), &g(Field::Album), &g(Field::Year), &g(Field::Title));
                    ctx.open_url(egui::OpenUrl::new_tab(url));
                    ui.close();
                }
                let (mut c, mut m) = (self.s.multi_case, self.s.multi_case_mode);
                if n > 1 {
                    ui.separator();
                    case_combo(ui, "insp_case", &mut c, &mut m);
                    self.s.multi_case = c;
                    self.s.multi_case_mode = m;
                }
                ui.separator();
                if ui.button(trf("Remove Tags from {} File(s)...", &[&n])).clicked() {
                    self.dlg.confirm = Some((trf("Remove all tags from {} file(s)? This can't be undone.", &[&n]), Confirm::RemoveTags));
                    ui.close();
                }
            })
            .response
            .on_hover_text(tr("More commands"));
        });
        ui.add_space(2.0);
        if nd == 0 {
            ui.label(RichText::new(tr("No changes")).small().color(pal.muted));
        } else {
            let mut text=trf("{} field(s) changed", &[&nd]);
            if self.s.backup_enabled {
                let bytes:u64=self.insp.files.iter().filter_map(|&i|self.tracks.get(i)).map(|t|t.size).sum();
                text.push_str(&format!(" · {} {:.1} MiB",tr("Backup"),bytes as f64/1048576.));
            }
            ui.add(egui::Label::new(RichText::new(text).small().strong().color(pal.accent_fg)).truncate());
        }
    }

    /// Images dropped on the window go to the Inspector's files when the Art tab is open.
    pub fn inspector_take_drop(&mut self, dropped: &[PathBuf]) -> bool {
        if !self.s.show_inspector || self.insp.tab != 5 || self.insp.files.is_empty() {
            return false;
        }
        let Some(img) = dropped.iter().find(|p| {
            p.extension().and_then(|e| e.to_str()).map(|e| ["jpg", "jpeg", "png", "gif", "bmp"].contains(&e.to_lowercase().as_str())).unwrap_or(false)
        }) else {
            return false;
        };
        self.set_cover_for_files(img);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The sample library (screenshot mode, nothing is written to disk).
    fn sample_app() -> App {
        let shot = std::env::temp_dir().join("tagrename_test_unused.png");
        App::new(None, Some(shot))
    }

    #[test]
    fn common_and_mixed_values() {
        let mut app = sample_app();
        app.highlighted = BTreeSet::from([0, 1]);
        app.inspector_sync();
        assert_eq!(app.insp.files, vec![0, 1]);
        assert_eq!(app.insp.common[&Field::Artist], Some("Aurora Field".to_string()));
        assert_eq!(app.insp.common[&Field::Title], None, "titles differ");

        app.highlighted = BTreeSet::from([0, 4]);
        app.inspector_sync();
        assert_eq!(app.insp.common[&Field::Album], None);
        assert_eq!(app.insp.values[&Field::Album], "", "a mixed field starts empty");
    }

    #[test]
    fn refreshed_file_does_not_inherit_draft(){
        use crate::regression::{fixture,app_for};
        let dir=tempfile::tempdir().unwrap();
        let path=fixture(dir.path(),"Original","mp3");
        let mut app=app_for(std::slice::from_ref(&path));
        app.highlighted=BTreeSet::from([0]);
        app.inspector_sync();
        app.insp.values.insert(Field::Title,"Draft".into());
        app.insp.dirty.insert(Field::Title);
        std::fs::rename(&path,dir.path().join("first.mp3")).unwrap();
        fixture(dir.path(),"Original","mp3");
        app.refresh_track(0);
        app.inspector_save();
        assert!(app.file_job.is_none());
        assert!(app.inspector_has_edits());
        assert_eq!(track::read_track(&path).get(Field::Title),"Original");
    }
    #[test]
    fn edits_stay_with_their_files() {
        let mut app = sample_app();
        app.highlighted = BTreeSet::from([0, 1]);
        app.inspector_sync();
        app.insp.values.insert(Field::Genre, "Chill".into());
        app.insp.dirty.insert(Field::Genre);
        // The user clicks another file: the unsaved edit must not move to it.
        app.highlighted = BTreeSet::from([5]);
        app.inspector_sync();
        assert_eq!(app.insp.files, vec![0, 1]);
        assert!(app.inspector_has_edits());
        app.inspector_discard();
        app.inspector_sync();
        assert_eq!(app.insp.files, vec![5]);
    }
}
