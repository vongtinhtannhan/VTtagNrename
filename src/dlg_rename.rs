//! Rename preview, file-name-to-tag preview, Mask Editor, Rename Folder, Edit File Name,
//! Find and the mp3 tags synchronization wizard.

use crate::app::App;
use crate::dialogs::*;
use crate::fields::{self, Field};
use crate::text;
use crate::track::{self, Track};
use eframe::egui::{self, Context, RichText};
use std::collections::BTreeSet;
use std::path::PathBuf;
use crate::i18n::{tr, trf};

impl App {
    pub fn parse_plan(&self, files: &[usize]) -> Vec<(usize, Option<Vec<(Field, String)>>)> {
        let mask=text::ParseMask::new(&self.s.parse_mask);
        let rules = self.s.case_rules();
        files
            .iter()
            .map(|&i| {
                let r = mask.parse(&self.tracks[i], self.s.parse_underscores).map(|v| {
                    v.into_iter()
                        .map(|(f, val)| (f, if self.s.parse_case { text::apply_case(&val, self.s.parse_case_mode, &rules) } else { val }))
                        .collect()
                });
                (i, r)
            })
            .collect()
    }

    pub fn write_parsed(&mut self, rows: Vec<(usize, Option<Vec<(Field, String)>>)>) {
        let mut edits=vec![];
        let mut warnings=vec![];
        for (i,values) in rows{
            if let Some(values)=values{edits.push((i,values.into_iter().collect()));}
            else if let Some(t)=self.tracks.get(i){warnings.push(trf("Unmatched name: {}",&[&t.file_name()]));}
        }
        self.prepare_review(edits,Default::default(),warnings);
    }

    pub fn dlg_mask_editor(&mut self, ctx: &Context) {
        let Some(mut m) = self.dlg.mask_editor.take() else { return };
        let mut open = true;
        let mut win_open = true;
        let mut ok = false;
        let parse = m.target == MaskTarget::Parse;
        let example = self.focused().cloned().unwrap_or_else(|| {
            let mut t = Track::default();
            t.path = PathBuf::from("C:\\Music\\Artist - Album\\01 Artist - Title.mp3");
            for (f, v) in [(Field::Artist, "Artist"), (Field::Title, "Title"), (Field::Album, "Album"), (Field::Year, "2001"), (Field::Track, "1"), (Field::Genre, "Pop")] {
                t.set(f, v.into());
            }
            t.has_tag = true;
            t.bitrate = 192;
            t.seconds = 215;
            t
        });
        egui::Window::new(tr("Mask Editor")).open(&mut win_open).default_size([640.0, 440.0]).show(ctx, |ui| {
            ui.label(tr("File name mask:"));
            ui.add(egui::TextEdit::singleline(&mut m.mask).desired_width(f32::INFINITY).font(egui::TextStyle::Monospace));
            ui.label(tr("Result example:"));
            let res = if parse {
                match text::parse_file_name(&m.mask, &example, true) {
                    Some(v) => v.iter().map(|(f, s)| format!("{} = {}", tr(f.label()), s)).collect::<Vec<_>>().join("; "),
                    None => tr("(the example file name doesn't match this mask)").into(),
                }
            } else {
                let c2 = text::MaskContext { track: &example, file_number: 1, number_width: 2, remove_disc_leading_zero: false };
                format!("{}.{}", text::expand_mask(&m.mask, &c2, &text::rename_variables()), example.ext())
            };
            ui.label(RichText::new(res).monospace().color(crate::theme::pal(ui).accent_fg));
            ui.separator();
            ui.columns(2, |cols| {
                cols[0].label(RichText::new(tr("Variables")).strong());
                egui::ScrollArea::vertical().id_salt("mask_vars").max_height(230.0).show(&mut cols[0], |ui| {
                    ui.horizontal_wrapped(|ui| {
                        let mut vars: Vec<(String, &str)> = fields::ALL.iter().filter_map(|f| f.variable().map(|v| (format!("{} ({})", tr(f.label()), v), v))).collect();
                        if parse {
                            vars.push((tr("Skip part (%d)").into(), "%d"));
                        } else {
                            for (v, l) in fields::RENAME_ONLY_VARS {
                                vars.push((format!("{} ({})", tr(l), v), v));
                            }
                        }
                        for (label, v) in vars {
                            if ui.button(label).clicked() {
                                m.mask.push_str(v);
                            }
                        }
                        if ui.button(tr("Insert Folder into Mask ( \\ )")).clicked() {
                            m.mask.push('\\');
                        }
                    });
                });
                cols[1].label(RichText::new(tr("Saved masks")).strong());
                egui::ScrollArea::vertical().id_salt("mask_saved").max_height(190.0).show(&mut cols[1], |ui| {
                    for (k, sm) in self.s.saved_masks.iter().enumerate() {
                        let r = ui.selectable_label(m.selected_saved == Some(k), RichText::new(sm).monospace());
                        if r.clicked() {
                            m.selected_saved = Some(k);
                            m.mask = sm.clone();
                        }
                        if r.double_clicked() {
                            ok = true;
                        }
                    }
                });
                cols[1].horizontal(|ui| {
                    if ui.button(tr("Add Current Mask")).clicked() && !m.mask.is_empty() && !self.s.saved_masks.contains(&m.mask) {
                        self.s.saved_masks.push(m.mask.clone());
                    }
                    if ui.button(tr("Remove Mask")).clicked() {
                        if let Some(k) = m.selected_saved.take() {
                            if k < self.s.saved_masks.len() {
                                self.s.saved_masks.remove(k);
                            }
                        }
                    }
                    if ui.small_button("▲").clicked() {
                        if let Some(k) = m.selected_saved {
                            if k > 0 {
                                self.s.saved_masks.swap(k, k - 1);
                                m.selected_saved = Some(k - 1);
                            }
                        }
                    }
                    if ui.small_button("▼").clicked() {
                        if let Some(k) = m.selected_saved {
                            if k + 1 < self.s.saved_masks.len() {
                                self.s.saved_masks.swap(k, k + 1);
                                m.selected_saved = Some(k + 1);
                            }
                        }
                    }
                });
            });
            ui.separator();
            ui.horizontal(|ui| {
                if ui.add(egui::Button::new(tr("OK")).min_size(egui::vec2(80.0, 0.0))).clicked() {
                    ok = true;
                }
                if ui.button(tr("Cancel")).clicked() {
                    open = false;
                }
            });
        });
        if !win_open {
            open = false;
        }
        if ok {
            let v = m.mask.clone();
            match m.target {
                MaskTarget::Rename => self.s.rename_mask = v,
                MaskTarget::Parse => self.s.parse_mask = v,
                MaskTarget::Folder => self.s.folder_mask = v,
                MaskTarget::ActionFile | MaskTarget::ActionFolder => {
                    if let Some(a) = self.dlg.actions.as_mut() {
                        if let Some(act) = a.sel.and_then(|k| a.list.get_mut(k)) {
                            if m.target == MaskTarget::ActionFile {
                                act.file_mask = v.replace('\\', " ");
                            } else {
                                act.folder_mask = v.replace('\\', " ");
                            }
                        }
                    }
                }
            }
        } else if open {
            self.dlg.mask_editor = Some(m);
        }
    }

    pub fn dlg_rename_folder(&mut self, ctx: &Context) {
        let Some(mut d) = self.dlg.rename_folder.take() else { return };
        let Some(fi) = self.focus.or_else(|| self.selection().first().copied()) else {
            self.status = tr("Click a file in the folder you want to rename").into();
            return;
        };
        let mut open = true;
        let mut win_open = true;
        let mut go = false;
        let t = self.tracks[fi].clone();
        egui::Window::new(tr("Rename Folder")).open(&mut win_open).default_size([540.0, 280.0]).show(ctx, |ui| {
            ui.label(trf("Folder: {}", &[&t.folder().display()]));
            ui.label(tr("Folder name mask:"));
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.s.folder_mask).desired_width(340.0));
                egui::ComboBox::from_id_salt("folder_masks").width(20.0).selected_text("").show_ui(ui, |ui| {
                    for fm in self.s.folder_masks.clone() {
                        ui.selectable_value(&mut self.s.folder_mask, fm.clone(), fm);
                    }
                });
                if ui.button(tr("Mask Editor")).clicked() {
                    self.dlg.mask_editor = Some(MaskEditor { target: MaskTarget::Folder, mask: self.s.folder_mask.clone(), selected_saved: None });
                }
            });
            let case = if self.s.folder_case { Some(self.s.folder_case_mode) } else { None };
            let rules = self.s.case_rules();
            let st = self.style(case, &rules, self.s.folder_spaces);
            let c2 = text::MaskContext { track: &t, file_number: 1, number_width: 2, remove_disc_leading_zero: self.s.remove_disc_leading_zero };
            let prev = text::styled_name(&text::expand_mask(&self.s.folder_mask, &c2, &text::rename_variables()), &st);
            ui.horizontal(|ui| {
                ui.label(tr("Result preview:"));
                ui.label(RichText::new(prev).strong());
            });
            let (mut c, mut cm) = (self.s.folder_case, self.s.folder_case_mode);
            case_combo(ui, "folder_case", &mut c, &mut cm);
            self.s.folder_case = c;
            self.s.folder_case_mode = cm;
            ui.checkbox(&mut self.s.folder_spaces, tr("Replace spaces by underscores"));
            ui.checkbox(&mut d.all_selected, tr("Apply to all folders of the selected files"));
            ui.horizontal(|ui| {
                if ui.button(RichText::new(tr("Rename")).strong()).clicked() {
                    go = true;
                }
                if ui.button(tr("Cancel")).clicked() {
                    open = false;
                }
            });
        });
        if !win_open {
            open = false;
        }
        if go {
            let files = if d.all_selected { self.selection_or_focus() } else { vec![fi] };
            let fm = self.s.folder_mask.clone();
            if !self.s.folder_masks.contains(&fm) {
                self.s.folder_masks.insert(0, fm.clone());
            }
            let case = if self.s.folder_case { Some(self.s.folder_case_mode) } else { None };
            let errs = self.rename_folders(&files, &fm, case, self.s.folder_spaces);
            if !errs.is_empty() {
                self.dlg.message = Some(errs.join("\n"));
            } else {
                self.status = tr("Folder renamed").into();
            }
        } else if open {
            self.dlg.rename_folder = Some(d);
        }
    }

    pub fn dlg_edit_name(&mut self, ctx: &Context) {
        let Some((i, mut name)) = self.dlg.edit_name.take() else { return };
        let mut open = true;
        let mut win_open = true;
        let mut go = false;
        let ext = self.tracks.get(i).map(|t| t.ext()).unwrap_or_default();
        egui::Window::new(tr("Edit File Name")).open(&mut win_open).collapsible(false).default_width(520.0).show(ctx, |ui| {
            ui.label(trf("The extension .{} is added automatically.", &[&ext]));
            let r = ui.add(egui::TextEdit::singleline(&mut name).desired_width(480.0));
            if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                go = true;
            }
            ui.horizontal(|ui| {
                if ui.button(tr("OK")).clicked() {
                    go = true;
                }
                if ui.button(tr("Cancel")).clicked() {
                    open = false;
                }
            });
        });
        if !win_open {
            open = false;
        }
        if go {
            if let Err(e) = self.rename_one(i, &name) {
                self.dlg.message = Some(e);
            }
        } else if open {
            self.dlg.edit_name = Some((i, name));
        }
    }

    fn find_matches(&self, d: &FindDlg, t: &Track) -> bool {
        let what = if d.match_case { d.what.clone() } else { d.what.to_lowercase() };
        if what.is_empty() {
            return false;
        }
        let test = |s: &str| -> bool {
            let s = if d.match_case { s.to_string() } else { s.to_lowercase() };
            if d.whole_word {
                s.split(|c: char| !c.is_alphanumeric()).any(|w| w == what)
            } else {
                s.contains(&what)
            }
        };
        if d.in_file_name && test(&t.file_name()) {
            return true;
        }
        match d.field {
            Some(f) => test(t.get(f)),
            None => t.fields.values().any(|v| test(v)),
        }
    }

    pub fn dlg_find(&mut self, ctx: &Context) {
        let Some(mut d) = self.dlg.find.take() else { return };
        let mut open = true;
        let mut win_open = true;
        let mut act = 0;
        egui::Window::new(tr("Find")).open(&mut win_open).default_width(440.0).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(tr("Find what:"));
                let r = ui.add(egui::TextEdit::singleline(&mut d.what).desired_width(290.0));
                if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    act = 1;
                }
            });
            ui.label(tr("Do search in following tag fields:"));
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("find_field").selected_text(d.field.map(|f| tr(f.label())).unwrap_or(tr("All tag fields"))).show_ui(ui, |ui| {
                    ui.selectable_value(&mut d.field, None, tr("All tag fields"));
                    for &f in fields::ALL {
                        ui.selectable_value(&mut d.field, Some(f), tr(f.label()));
                    }
                });
                ui.checkbox(&mut d.in_file_name, tr("File name"));
            });
            ui.horizontal(|ui| {
                ui.checkbox(&mut d.whole_word, tr("Match whole word only"));
                ui.checkbox(&mut d.match_case, tr("Match case"));
            });
            ui.horizontal(|ui| {
                ui.label(tr("Direction:"));
                ui.radio_value(&mut d.down, false, tr("Up"));
                ui.radio_value(&mut d.down, true, tr("Down"));
            });
            ui.horizontal(|ui| {
                if ui.button(tr("Find Next")).clicked() {
                    act = 1;
                }
                if ui.button(tr("Find All")).clicked() {
                    act = 2;
                }
                if ui.button(tr("Count")).clicked() {
                    act = 3;
                }
                if ui.button(tr("Close")).clicked() {
                    open = false;
                }
            });
            if !d.result.is_empty() {
                ui.label(&d.result);
            }
        });
        if !win_open {
            open = false;
        }
        let files = self.display_files();
        match act {
            1 if !files.is_empty() => {
                let start = self.focus.and_then(|f| files.iter().position(|&x| x == f));
                let n = files.len();
                let mut found = None;
                for step in 1..=n {
                    let pos = match start {
                        Some(s) if d.down => (s + step) % n,
                        Some(s) => (s + n * 2 - step) % n,
                        None => step - 1,
                    };
                    if self.find_matches(&d, &self.tracks[files[pos]]) {
                        found = Some(files[pos]);
                        break;
                    }
                }
                match found {
                    Some(i) => {
                        self.focus = Some(i);
                        if !self.s.use_checkboxes {
                            self.highlighted = BTreeSet::from([i]);
                        }
                        self.scroll_to_focus = true;
                        d.result.clear();
                    }
                    None => d.result = tr("Nothing found.").into(),
                }
            }
            2 | 3 => {
                let hits: Vec<usize> = files.iter().copied().filter(|&i| self.find_matches(&d, &self.tracks[i])).collect();
                d.result = trf("{} file(s) found.", &[&hits.len()]);
                if act == 2 {
                    let set: BTreeSet<usize> = hits.into_iter().collect();
                    self.highlighted = set;
                }
            }
            _ => {}
        }
        if open {
            self.dlg.find = Some(d);
        }
    }

    pub fn dlg_sync(&mut self, ctx: &Context) {
        let Some(mut d) = self.dlg.sync.take() else { return };
        let mut open = true;
        let mut win_open = true;
        let mut go = false;
        egui::Window::new(tr("Mp3 Tags Synchronization Wizard")).open(&mut win_open).default_width(440.0).show(ctx, |ui| {
            ui.label(tr("This wizard updates tag information in all selected files.\nChoose wizard options and press \"Go\"..."));
            ui.separator();
            ui.label(RichText::new(tr("Wizard mode")).strong());
            ui.radio_value(&mut d.mode, 0, tr("Copy info from ID3v1 to ID3v2 tags"));
            ui.radio_value(&mut d.mode, 1, tr("Copy info from ID3v2 to ID3v1 tags"));
            ui.label(RichText::new(tr("If tag already exists")).strong());
            ui.radio_value(&mut d.exists, 0, tr("Don't write tag"));
            ui.radio_value(&mut d.exists, 1, tr("Overwrite only blank fields"));
            ui.radio_value(&mut d.exists, 2, tr("Overwrite all fields"));
            case_combo(ui, "sync_case", &mut d.case, &mut d.case_mode);
            ui.horizontal(|ui| {
                if ui.button(RichText::new(tr("Go")).strong()).clicked() {
                    go = true;
                }
                if ui.button(tr("Cancel")).clicked() {
                    open = false;
                }
            });
        });
        if !win_open {
            open = false;
        }
        if go {
            let files = self.selection_or_focus();
            let o = self.s.save_opts();
            let rules = self.s.case_rules();
            let mode = d.case_mode;
            let case_fn = move |s: &str| text::apply_case(s, mode, &rules);
            self.file_job=Some(Box::new(move|app|{
                app.progress_init(tr("Synchronize tags"),"",files.len());
                let mut n=0;
                for i in files {
                    if app.cancel_item(i,"sync"){continue;}
                    let t=&app.tracks[i];
                    let p=t.path.clone();
                    app.progress_file(t.file_name());
                    let v2=t.tag_types.iter().any(|t|t.starts_with("ID3v2"));
                    let (source,target)=if d.mode==0 {(t.has_id3v1,v2)}else{(v2,t.has_id3v1)};
                    if !source || (target && d.exists==0) {
                        app.note_event("sync",&p,"skipped","");
                        app.progress_result(None);
                        continue;
                    }
                    let c: Option<&dyn Fn(&str) -> String> = if d.case { Some(&case_fn) } else { None };
                    let result=app.guarded_edit(&p,"sync",|stage|{
                        if track::sync_id3(stage,d.mode,d.exists,c,&o)? {Ok(())} else {Err(tr("No matching tag").into())}
                    });
                    app.progress_result(Some(result.is_ok()));
                    if result.is_ok(){n+=1;}
                    app.refresh_track(i);
                }
                app.status=trf("Wizard updated {} file(s)",&[&n]);
                app.dlg.message=Some(trf("Done. {} mp3 file(s) updated.", &[&n]));
            }));
        } else if open {
            self.dlg.sync = Some(d);
        }
    }
}
