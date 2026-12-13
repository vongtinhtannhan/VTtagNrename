//! Message boxes, confirmations, and saving the same values into many files.
//! (Tag editing itself lives in the Inspector panel, `ui_inspector.rs`.)

use crate::app::App;
use crate::dialogs::*;
use crate::fields::Field;
use crate::i18n::{tr, trf};
use crate::text;
use crate::track;
use eframe::egui::{self, Context};
use std::collections::BTreeMap;

impl App {
    pub fn show_dialogs(&mut self, ctx: &Context) {
        self.dlg_mask_editor(ctx);
        self.dlg_rename_folder(ctx);
        self.dlg_edit_name(ctx);
        self.dlg_find(ctx);
        self.dlg_sync(ctx);
        self.dlg_export(ctx);
        self.dlg_options(ctx);
        self.dlg_actions(ctx);
        self.dlg_paste(ctx);
        self.dlg_copy_field(ctx);
        self.dlg_resize(ctx);
        self.dlg_genres(ctx);
        self.dlg_help(ctx);
        self.dlg_palette(ctx);
        self.dlg_confirm(ctx);
        self.dlg_message(ctx);
    }

    fn dlg_message(&mut self, ctx: &Context) {
        let Some(msg) = self.dlg.message.clone() else { return };
        let mut close = false;
        egui::Window::new(tr("Tag & Rename")).collapsible(false).resizable(true).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                ui.label(&msg);
            });
            ui.add_space(6.0);
            if ui.add(egui::Button::new(tr("OK")).min_size(egui::vec2(80.0, 0.0))).clicked() {
                close = true;
            }
        });
        if close {
            self.dlg.message = None;
        }
    }

    fn dlg_confirm(&mut self, ctx: &Context) {
        let Some((msg, what)) = self.dlg.confirm.clone() else { return };
        let mut answer = None;
        egui::Window::new(tr("Please confirm")).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            ui.label(&msg);
            ui.horizontal(|ui| {
                // Every confirmation here deletes or overwrites something: red button.
                if ui.add(crate::theme::danger(ui, tr("  Yes  "))).clicked() {
                    answer = Some(true);
                }
                if ui.button(tr("  No  ")).clicked() {
                    answer = Some(false);
                }
            });
        });
        let Some(a) = answer else { return };
        self.dlg.confirm = None;
        if !a {
            return;
        }
        match what {
            Confirm::Transfer(dest,mv) => self.file_job=Some(Box::new(move|app|app.copy_move_files(&dest,mv))),
            Confirm::DeleteFiles => self.file_job=Some(Box::new(|app|app.delete_files())),
            Confirm::RemoveTags => {
                let files = self.selection_or_focus();
                if files.is_empty() {
                    return;
                }
                let o = self.s.save_opts();
                let del_v1 = self.s.delete_id3v1_with_id3v2;
                self.progress_init(&trf("Removing tags from {} file(s)…", &[&files.len()]), "", files.len());
                self.file_job = Some(Box::new(move |app| {
                    let mut n = 0usize;
                    let mut failed = false;
                    for i in files.iter().copied() {
                        if app.cancel_item(i,"remove") {continue;}
                        let p = app.tracks[i].path.clone();
                        let name = p.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                        app.progress_file(name);
                        if track::remove_tags(&p, &o, del_v1).is_ok() {
                            n += 1;
                            app.progress_result(Some(true));
                        } else {
                            failed = true;
                            app.progress_result(Some(false));
                        }
                        app.refresh_track(i);
                    }
                    let msg = trf("Tags removed from {} file(s)", &[&n]);
                    app.status = msg.clone();
                    app.notify(&msg, failed);
                }));
            }
            Confirm::RemoveCovers => {
                let files = self.selection_or_focus();
                if files.is_empty() {
                    return;
                }
                let o = self.s.save_opts();
                self.progress_init(&trf("Removing cover art from {} file(s)…", &[&files.len()]), "", files.len());
                self.file_job = Some(Box::new(move |app| {
                    let mut n = 0usize;
                    let mut failed = false;
                    for i in files.iter().copied() {
                        if app.cancel_item(i,"remove") {continue;}
                        let p = app.tracks[i].path.clone();
                        let name = p.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                        app.progress_file(name);
                        if app.guarded_edit(&p, "cover", |stage| crate::track::set_covers(stage, &[], &o)).is_ok() {
                            n += 1;
                            app.progress_result(Some(true));
                        } else {
                            failed = true;
                            app.progress_result(Some(false));
                        }
                        app.refresh_track(i);
                    }
                    let msg = trf("Cover art removed from {} file(s)", &[&n]);
                    app.status = msg.clone();
                    app.notify(&msg, failed);
                }));
            }
        }
    }

    /// Save the same checked values into many files (the multi file tag editor).
    pub fn multi_save(&mut self, files: &[usize], changes: &BTreeMap<Field, String>) {
        let case = if self.s.multi_case { Some(self.s.multi_case_mode) } else { None };
        let rules = self.s.case_rules();
        let ch: BTreeMap<Field, String> = changes
            .iter()
            .map(|(k, v)| {
                let v = match case {
                    Some(c) if !k.is_flag() && *k != Field::Rating => text::apply_case(v, c, &rules),
                    _ => v.clone(),
                };
                (*k, v)
            })
            .collect();
        self.bulk_edit(files, |_, _| ch.clone());
    }
}
