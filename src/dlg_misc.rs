//! Export/Import, Program Options, Manage Actions, Paste Tag, Copy/Swap fields,
//! cover resizing, genre list and help windows.

use crate::app::App;

fn import_key(s: &str) -> String {
    if cfg!(windows) { s.replace('/', "\\").to_lowercase() } else { s.to_owned() }
}
use crate::dialogs::*;
use crate::fields::{self, Field};
use crate::settings::RenameAction;
use crate::track::Track;
use eframe::egui::{self, Context, RichText};
use std::collections::BTreeMap;
use std::path::PathBuf;
use crate::i18n::{tr, tr_any, trf};

impl App {
    pub fn open_export(&mut self) {
        let chosen: Vec<String> = if self.s.export_fields.is_empty() { crate::export::default_export_columns() } else { self.s.export_fields.clone() };
        let columns: Vec<(String, bool)> = crate::export::all_columns()
            .into_iter()
            .map(|c| {
                let on = chosen.contains(&c);
                (c, on)
            })
            .collect();
        let fmt = (self.s.export_format as usize).min(crate::export::FORMATS.len() - 1);
        let path = if self.s.export_path.is_empty() {
            self.folder.join(format!("music.{}", crate::export::FORMAT_EXT[fmt])).to_string_lossy().to_string()
        } else {
            self.s.export_path.clone()
        };
        self.dlg.export = Some(ExportDlg {
            tab: 0,
            format: fmt,
            path,
            columns,
            import_path: String::new(),
            import_selected_only: false,
            close_when_done: true,
            result: String::new(),
        });
    }

    pub fn dlg_export(&mut self, ctx: &Context) {
        let Some(mut d) = self.dlg.export.take() else { return };
        let mut open = true;
        let mut win_open = true;
        let mut go = false;
        let nsel = self.selection().len();
        egui::Window::new(tr("Export/Import tags")).open(&mut win_open).default_size([580.0, 540.0]).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut d.tab, 0, tr("Export"));
                ui.selectable_value(&mut d.tab, 1, tr("Import Excel or CSV"));
            });
            ui.separator();
            if d.tab == 0 {
                ui.horizontal(|ui| {
                    ui.label(tr("Export format:"));
                    let before = d.format;
                    egui::ComboBox::from_id_salt("exp_fmt").selected_text(tr(crate::export::FORMATS[d.format])).show_ui(ui, |ui| {
                        for (k, f) in crate::export::FORMATS.iter().enumerate() {
                            ui.selectable_value(&mut d.format, k, tr(f));
                        }
                    });
                    if before != d.format {
                        d.path = PathBuf::from(&d.path).with_extension(crate::export::FORMAT_EXT[d.format]).to_string_lossy().to_string();
                    }
                });
                ui.label(tr("Export file name:"));
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut d.path).desired_width(460.0));
                    if ui.button("...").clicked() {
                        let ext = crate::export::FORMAT_EXT[d.format];
                        if let Some(p) = rfd::FileDialog::new().add_filter(ext, &[ext]).set_file_name(format!("music.{ext}")).save_file() {
                            d.path = p.to_string_lossy().to_string();
                        }
                    }
                });
                ui.label(trf("Export data ({} selected files; all shown files when none are selected):", &[&nsel]));
                ui.horizontal(|ui| {
                    if ui.button(tr("Select All")).clicked() {
                        d.columns.iter_mut().for_each(|c| c.1 = true);
                    }
                    if ui.button(tr("Select None")).clicked() {
                        d.columns.iter_mut().for_each(|c| c.1 = false);
                    }
                });
                egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                    egui::Grid::new("exp_cols").num_columns(3).show(ui, |ui| {
                        for (k, (name, on)) in d.columns.iter_mut().enumerate() {
                            ui.checkbox(on, tr_any(name.as_str()));
                            if k % 3 == 2 {
                                ui.end_row();
                            }
                        }
                    });
                });
            } else {
                ui.label(tr("Import file name:"));
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut d.import_path).desired_width(460.0));
                    if ui.button("...").clicked() {
                        if let Some(p) = rfd::FileDialog::new().add_filter("Excel / CSV", &["xlsx", "xls", "ods","csv"]).pick_file() {
                            d.import_path = p.to_string_lossy().to_string();
                        }
                    }
                });
                ui.label(tr("Import Options:"));
                ui.radio_value(&mut d.import_selected_only, false, tr("Match all files in the current list"));
                ui.radio_value(&mut d.import_selected_only, true, tr("Import tags to selected files in files list only"));
                ui.label(RichText::new(tr("The sheet needs a \"Path\" (or \"File name\") column; other columns are matched to tag fields by name.")).small());
            }
            ui.separator();
            ui.checkbox(&mut d.close_when_done, tr("Close this window when done"));
            ui.horizontal(|ui| {
                if ui.button(RichText::new(tr("Go")).strong()).clicked() {
                    go = true;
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
        if go {
            self.file_job = Some(Box::new(move |app| {
                let failed = if d.tab == 0 { app.run_export(&mut d) } else { app.run_import(&mut d) };
                app.status = d.result.clone();
                if let Some(plan)=&mut app.review {plan.import=Some(d);}else if failed || !d.close_when_done { app.dlg.export = Some(d); }
            }));
            return;
        }
        if open {
            self.dlg.export = Some(d);
        }
    }

    fn run_export(&mut self, d: &mut ExportDlg) -> bool {
        let cols: Vec<String> = d.columns.iter().filter(|c| c.1).map(|c| c.0.clone()).collect();
        let mut files = self.selection();
        if files.is_empty() {
            files = self.display_files();
        }
        let tr: Vec<&Track> = files.iter().map(|&i| &self.tracks[i]).collect();
        match crate::export::export(&tr, &cols, d.format, &PathBuf::from(&d.path)) {
            Ok(()) => {
                d.result = trf("{} file(s) exported to {}", &[&tr.len(), &d.path]);
                self.s.export_fields = cols;
                self.s.export_format = d.format as u8;
                self.s.export_path = d.path.clone();
                false
            }
            Err(e) => {
                d.result = trf("Export failed: {}", &[&e]);
                true
            }
        }
    }

    pub(crate) fn run_import(&mut self, d: &mut ExportDlg) -> bool {
        match crate::export::import_xlsx(&PathBuf::from(&d.import_path)) {
            Ok(rows) => {
                let scope = if d.import_selected_only { self.selection() } else { (0..self.tracks.len()).collect() };
                let mut paths = BTreeMap::<String, Vec<usize>>::new();
                let mut names = BTreeMap::<String, Vec<usize>>::new();
                for i in scope {
                    let t = &self.tracks[i];
                    paths.entry(import_key(&t.path.to_string_lossy())).or_default().push(i);
                    names.entry(import_key(&t.file_name())).or_default().push(i);
                }
                let mut errors = vec![];
                let mut edits=vec![];
                for r in rows{
                    let (index,key)=if r.path.is_empty(){(&names,&r.file_name)}else{(&paths,&r.path)};
                    match index.get(&import_key(key)).map(Vec::as_slice){
                        Some(&[i])=>edits.push((i,r.values)),
                        None=>errors.push(trf("No matching file: {}",&[key])),
                        Some(_)=>errors.push(trf("Ambiguous file name: {}",&[key])),
                    }
                }
                if edits.is_empty(){d.result=if errors.is_empty(){tr("No changes").into()}else{errors.join("\n")};return true;}
                d.result=tr("Review changes").into();
                self.prepare_review(edits,Default::default(),errors);
                false
            }
            Err(e) => {
                d.result = trf("Import failed: {}", &[&e]);
                true
            }
        }
    }

    pub fn open_options(&mut self, page: u8) {
        self.dlg.options = Some(OptionsDlg { page, draft: self.s.clone(), new_repl: Default::default(), new_keep: String::new() });
    }

    pub fn dlg_options(&mut self, ctx: &Context) {
        let Some(mut d) = self.dlg.options.take() else { return };
        let mut open = true;
        let mut win_open = true;
        let mut ok = false;
        let pages: [&str; 10] = [tr("General"), tr("File List"), tr("File List Columns"), tr("Players"), tr("Web Import"), tr("Playlists"), tr("File Rename Strings"), tr("Tags"), tr("Advanced"), tr("Backups")];
        egui::Window::new(tr("Program Options"))
            .open(&mut win_open)
            .default_size([780.0, 580.0])
            .min_size([620.0, 360.0])
            .show(ctx, |ui| {
                let footer_height = 42.0;
                let content_height = (ui.available_height() - footer_height - 8.0).max(120.0);
                ui.allocate_ui_with_layout(
                    egui::vec2(ui.available_width(), content_height),
                    egui::Layout::left_to_right(egui::Align::Min),
                    |ui| {
                        ui.vertical(|ui| {
                            ui.set_width(150.0);
                            egui::ScrollArea::vertical()
                                .max_height(content_height)
                                .show(ui, |ui| {
                                    for (k, p) in pages.iter().enumerate() {
                                        ui.selectable_value(&mut d.page, k as u8, *p);
                                    }
                                });
                        });
                        ui.separator();
                        egui::ScrollArea::vertical()
                            .id_salt("options_page_content")
                            .max_height(content_height)
                              .show(ui, |ui| {
                                  ui.set_width(ui.available_width());
                                  ui.vertical(|ui| crate::options_ui::options_page(ui, &mut d));
                              });
                    },
                );
                ui.separator();
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(egui::Button::new(tr("Save")).min_size(egui::vec2(100.0, 30.0))).clicked() {
                        ok = true;
                    }
                    if ui.add(egui::Button::new(tr("Cancel")).min_size(egui::vec2(90.0, 30.0))).clicked() {
                        open = false;
                    }
                });
            });
        if !win_open {
            open = false;
        }
        if ok {
            // The list can't be read again while tag edits wait; keep it and the switch together.
            let blocked = d.draft.search_subfolders != self.s.search_subfolders && self.inspector_has_edits();
            if blocked {
                d.draft.search_subfolders = self.s.search_subfolders;
            }
            let reload = d.draft.search_subfolders != self.s.search_subfolders;
            if d.draft.columns != self.s.columns || d.draft.column_widths != self.s.column_widths {
                self.table_rev += 1;
            }
            if !self.s.auto_fit_columns && d.draft.auto_fit_columns || self.s.columns!=d.draft.columns {self.fit_pending=true;}
            self.reset_usage();
            self.s = d.draft;
            crate::i18n::set_lang(crate::i18n::Lang::from_code(&self.s.language));
            if blocked { self.dlg.message = Some(tr("Save or discard pending edits first.").into()); }
            if let Err(e) = self.s.save() { self.dlg.message = Some(e.to_string()); }
            self.rows_dirty = true;
            self.folder_cover.key.clear();
            if reload && !self.folder.as_os_str().is_empty() {
                self.reload();
            }
        } else if open {
            self.dlg.options = Some(d);
        }
    }

    pub fn dlg_actions(&mut self, ctx: &Context) {
        let Some(mut d) = self.dlg.actions.take() else { return };
        let mut open = true;
        let mut win_open = true;
        let mut ok = false;
        let mut editor: Option<MaskTarget> = None;
        let mut preview=None;
        egui::Window::new(tr("Manage Actions")).open(&mut win_open).default_size([1000.0, 550.0]).show(ctx, |ui| {
            ui.columns(2, |c| {
                c[0].label(RichText::new(tr("Actions (select action from list)")).strong());
                for (k, a) in d.list.iter().enumerate() {
                    if c[0].selectable_label(d.sel == Some(k), &a.name).clicked() {
                        d.sel = Some(k);
                    }
                }
                c[0].horizontal(|ui| {
                    if ui.button(tr("Add Action")).clicked() {
                        d.list.push(RenameAction {
                            name: trf("Action {}", &[&(d.list.len() + 1)]),
                            file_mask: "%6 - %2".into(),
                            use_file_mask: true, steps: vec![],
                            folder_mask: "%1 - %3".into(),
                            use_folder_mask: false,
                            spaces_to_underscores: false,
                        });
                        d.sel = Some(d.list.len() - 1);
                    }
                    if ui.button(tr("Remove Action")).clicked() {
                        if let Some(k) = d.sel.take() {
                            if k < d.list.len() {
                                d.list.remove(k);
                            }
                        }
                    }
                });
                c[0].horizontal(|ui|if let Err(e)=crate::automation::exchange(ui,&mut d){self.dlg.message=Some(e)});
                c[1].label(RichText::new(tr("Action properties")).strong());
                if let Some(a) = d.sel.and_then(|k| d.list.get_mut(k)) {
                    let ui = &mut c[1];
                    ui.label(tr("Action name:"));
                    ui.text_edit_singleline(&mut a.name);
                    crate::automation::edit_steps(ui,a);
                    if crate::theme::add_primary(ui, tr("Action preview")).clicked(){preview=Some(a.clone())}
                    ui.checkbox(&mut a.use_file_mask, tr("File name mask:"));
                    ui.horizontal(|ui| {
                        ui.add_enabled(a.use_file_mask, egui::TextEdit::singleline(&mut a.file_mask).desired_width(200.0));
                        if ui.button(tr("Mask Editor")).clicked() {
                            editor = Some(MaskTarget::ActionFile);
                        }
                    });
                    ui.checkbox(&mut a.use_folder_mask, tr("Folder name mask:"));
                    ui.horizontal(|ui| {
                        ui.add_enabled(a.use_folder_mask, egui::TextEdit::singleline(&mut a.folder_mask).desired_width(200.0));
                        if ui.button(tr("Mask Editor")).clicked() {
                            editor = Some(MaskTarget::ActionFolder);
                        }
                    });
                    ui.checkbox(&mut a.spaces_to_underscores, tr("Replace spaces with underscores"));
                    ui.label(RichText::new(tr("Actions can't create sub-folders (\\).")).small());
                }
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
        if let Some(t) = editor {
            if let Some(a) = d.sel.and_then(|k| d.list.get(k)) {
                let mask = if t == MaskTarget::ActionFile { a.file_mask.clone() } else { a.folder_mask.clone() };
                self.dlg.mask_editor = Some(MaskEditor { target: t, mask, selected_saved: None });
            }
        }
        if let Some(a)=preview{self.preview_action(a,self.selection_or_focus(),true);if let Some(plan)=self.action_plan.as_mut(){plan.editor=Some(d);return}}
        if ok {
            if let Err(e)=crate::automation::validate(&d.list){self.dlg.message=Some(e);self.dlg.actions=Some(d);return}
            self.s.actions = d.list;
            if let Err(e) = self.s.save() { self.dlg.message = Some(e.to_string()); }
        } else if open {
            self.dlg.actions = Some(d);
        }
    }

    pub fn dlg_paste(&mut self, ctx: &Context) {
        let Some(mut d) = self.dlg.paste.take() else { return };
        let mut open = true;
        let mut win_open = true;
        let mut go = false;
        let opts = [Field::Title, Field::Track, Field::Bpm, Field::Artist, Field::Lyrics];
        egui::Window::new(tr("Paste Tag")).open(&mut win_open).default_width(360.0).show(ctx, |ui| {
            for f in opts {
                let mut c = d.skip.contains(&f);
                if ui.checkbox(&mut c, trf("Don't paste \"{}\" field", &[&tr(f.label())])).changed() {
                    if c {
                        d.skip.insert(f);
                    } else {
                        d.skip.remove(&f);
                    }
                }
            }
            ui.horizontal(|ui| {
                if ui.button(tr("Select All")).clicked() {
                    d.skip = opts.into_iter().collect();
                }
                if ui.button(tr("Select None")).clicked() {
                    d.skip.clear();
                }
            });
            ui.horizontal(|ui| {
                if ui.button(RichText::new(tr("Paste")).strong()).clicked() {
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
            self.paste_tag(d.to_selected, &d.skip);
        } else if open {
            self.dlg.paste = Some(d);
        }
    }

    pub fn dlg_copy_field(&mut self, ctx: &Context) {
        let Some((mut from, mut to, swap)) = self.dlg.copy_field.take() else { return };
        let mut open = true;
        let mut win_open = true;
        let mut go = false;
        let title = if swap { tr("Swap Tag Fields") } else { tr("Copy Text from One Tag Field to Another") };
        egui::Window::new(title).open(&mut win_open).default_width(420.0).show(ctx, |ui| {
            egui::Grid::new("cf").show(ui, |ui| {
                ui.label(if swap { tr("Field:") } else { tr("From:") });
                field_combo(ui, "cf_from", &mut from);
                ui.end_row();
                ui.label(if swap { tr("With:") } else { tr("To:") });
                field_combo(ui, "cf_to", &mut to);
                ui.end_row();
            });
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
        if go && from != to {
            if swap {
                self.swap_fields(from, to);
            } else {
                self.copy_field(from, to);
            }
        } else if open {
            self.dlg.copy_field = Some((from, to, swap));
        }
    }

    pub fn dlg_resize(&mut self, ctx: &Context) {
        let Some(mut d) = self.dlg.resize.take() else { return };
        let mut open = true;
        let mut win_open = true;
        let mut go = false;
        egui::Window::new(if d.folders { tr("Resize Folders Cover Art") } else { tr("Resize Files Cover Art") }).open(&mut win_open).default_width(320.0).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(tr("Maximum dimension:"));
                ui.add(egui::DragValue::new(&mut d.max).range(10..=10000));
            });
            ui.horizontal(|ui| {
                ui.label(tr("Jpeg quality:"));
                ui.add(egui::DragValue::new(&mut d.quality).range(1..=100));
            });
            ui.checkbox(&mut d.jpeg, tr("Convert files cover art to jpeg"));
            ui.horizontal(|ui| {
                if ui.button(tr("Resize")).clicked() {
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
            if d.folders {
                self.resize_folder_covers(d.max, d.quality, d.jpeg);
            } else {
                self.resize_file_covers(d.max, d.quality, d.jpeg);
            }
        } else if open {
            self.dlg.resize = Some(d);
        }
    }

    pub fn dlg_genres(&mut self, ctx: &Context) {
        let Some(mut g) = self.dlg.genres.take() else { return };
        let mut open = true;
        let mut win_open = true;
        let mut ok = false;
        egui::Window::new(tr("Genre List Editor")).open(&mut win_open).default_size([380.0, 420.0]).show(ctx, |ui| {
            ui.label(tr("Your own genres, one per line (added to the standard list):"));
            egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                ui.add(egui::TextEdit::multiline(&mut g).desired_rows(14).desired_width(f32::INFINITY));
            });
            ui.label(RichText::new(trf("{} standard genres are always available.", &[&fields::STANDARD_GENRES.len()])).small());
            ui.horizontal(|ui| {
                if ui.button(tr("OK")).clicked() {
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
            self.s.extra_genres = g.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect();
        } else if open {
            self.dlg.genres = Some(g);
        }
    }

    pub fn dlg_help(&mut self, ctx: &Context) {
        if self.dlg.shortcuts {
            let mut open = true;
            let mut win_open = true;
            egui::Window::new(tr("Keyboard Shortcuts")).open(&mut win_open).default_size([520.0, 520.0]).show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    egui::Grid::new("keys").striped(true).show(ui, |ui| {
                        for (k, v) in shortcuts(self.s.classic_shortcuts) {
                            ui.label(RichText::new(k).monospace().strong());
                            ui.label(v);
                            ui.end_row();
                        }
                    });
                });
            });
            if !win_open {
                open = false;
            }
            self.dlg.shortcuts = open;
        }
        if self.dlg.about {
            let mut open = true;
            let mut win_open = true;
            let mut open_guide = false;
            egui::Window::new(tr("About")).open(&mut win_open).collapsible(false).resizable(false).default_width(430.0).show(ctx, |ui| {
                let pal = crate::theme::pal(ui);
                ui.heading(RichText::new(tr("VT Tag & Rename")).color(pal.accent_fg));
                ui.label(tr("A music tag editor and file organizer."));
                ui.add_space(4.0);
                ui.label(RichText::new(tr("Supported: MP3 (ID3v1/ID3v2), FLAC, Ogg Vorbis, Opus, Speex, MP4/M4A/M4B, AAC,")).small().color(pal.muted));
                ui.label(RichText::new(tr("APE, MusePack, WavPack, WAV, AIFF. Online album data: MusicBrainz.")).small().color(pal.muted));
                ui.add_space(4.0);
                ui.label(trf("Version {}", &[&env!("CARGO_PKG_VERSION")]));
                ui.add_space(6.0);
                crate::theme::card(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(tr("Author: Vong Tình Tán Nhân.")).strong());
                    ui.hyperlink_to("VPP Đặng Ngoan (http://vppdangngoan.shop)", "http://vppdangngoan.shop");
                });
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if crate::theme::add_primary(ui, tr("📖 User Guide (HTML)")).clicked() {
                        open_guide = true;
                    }
                    if ui.add(egui::Button::new(tr("Close")).min_size(egui::vec2(0.0, 28.0))).clicked() {
                        open = false;
                    }
                });
            });
            if open_guide {
                self.open_html_guide();
            }
            if !win_open {
                open = false;
            }
            self.dlg.about = open;
        }
    }

    pub fn open_html_guide(&mut self) {
        const GUIDE_HTML: &str = include_str!("../docs/huong_dan.html");
        let target = std::env::temp_dir().join("VT_TagRename_HuongDan.html");
        if let Err(e) = std::fs::write(&target, GUIDE_HTML) {
            self.dlg.message = Some(e.to_string());
            return;
        }
        if let Err(e) = open::that_detached(&target) {
            self.dlg.message = Some(e.to_string());
        }
    }
}
