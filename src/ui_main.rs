//! Commands shared by menus, toolbars and keys; keyboard shortcuts; the window layout.

use crate::app::App;
use crate::dialogs::*;
use crate::fields::Field;
use eframe::egui::{self, Context, Key, Modifiers, Ui};
use std::collections::BTreeSet;
use std::path::PathBuf;
use crate::i18n::{tr, trf};

/// Draw a side panel's contents without letting them widen it: a panel takes the width of what is
/// in it, so a row a few points too wide would push the edge further on every frame.
fn keep_width(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    let rect = ui.available_rect_before_wrap();
    let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    add(&mut inner);
    ui.allocate_rect(rect, egui::Sense::hover());
}

impl App {
    pub fn any_dialog(&self) -> bool {
        let d = &self.dlg;
        self.analysis.is_some() || d.lrc.is_some() || self.action_plan.is_some() || self.review.is_some() || self.library.is_some() || self.safety.dialog.is_some() || d.message.is_some()
            || d.closing
            || d.palette.is_some()
            || d.confirm.is_some()
            || d.mask_editor.is_some()
            || d.rename_folder.is_some()
            || d.edit_name.is_some()
            || d.find.is_some()
            || d.sync.is_some()
            || d.export.is_some()
            || d.options.is_some()
            || d.actions.is_some()
            || d.paste.is_some()
            || d.copy_field.is_some()
            || d.resize.is_some()
            || d.genres.is_some()
    }

    /// Dialogs that should stop clicks on the main window while open (Find, Help and About
    /// stay non-blocking so the list can still be used next to them).
    pub fn blocking_dialog(&self) -> bool {
        let d = &self.dlg;
        self.analysis.is_some() || d.lrc.is_some() || self.action_plan.is_some() || self.review.is_some() || self.library.is_some() || self.safety.dialog.is_some() || self.any_dialog() && (d.find.is_none() || {
            // Find is open: block only if another dialog is open too.
            let mut n = 0;
            for open in [d.message.is_some(), d.closing, d.palette.is_some(), d.confirm.is_some(),
                d.mask_editor.is_some(), d.rename_folder.is_some(), d.edit_name.is_some(), d.sync.is_some(),
                d.export.is_some(), d.options.is_some(), d.actions.is_some(), d.paste.is_some(), d.copy_field.is_some(), d.resize.is_some(),
                d.genres.is_some()] {
                n += open as u32;
            }
            n > 0
        })
    }

    pub fn cmd_open_folder(&mut self) {
        let mut d = rfd::FileDialog::new();
        if self.folder.is_dir() {
            d = d.set_directory(&self.folder);
        }
        if let Some(p) = d.pick_folder() {
            self.open_folder(p);
        }
    }

    pub fn cmd_open_playlist(&mut self) {
        let mut d = rfd::FileDialog::new().add_filter("M3U", &["m3u", "m3u8"]);
        if self.folder.is_dir() {
            d = d.set_directory(&self.folder);
        }
        if let Some(p) = d.pick_file() {
            self.open_folder(p);
        }
    }

    pub fn cmd_rename(&mut self) {
        let files = self.selection_or_focus();
        if files.is_empty() {
            self.dlg.message = Some(tr("Select the files to rename first.").into());
            return;
        }
        let mask = self.s.rename_mask.clone();
        if !self.s.rename_masks.contains(&mask) {
            self.s.rename_masks.insert(0, mask.clone());
            self.s.rename_masks.truncate(30);
        }
        let case = if self.s.rename_case { Some(self.s.rename_case_mode) } else { None };
        let key = self.preview_key();
        let plan = self.preview.as_ref().filter(|p| p.key == key && p.files == files).and_then(|p| p.rename.clone())
            .unwrap_or_else(|| self.rename_plan(&files, &mask, case, self.s.rename_spaces));
        let n = plan.len();
        self.progress_init(&trf("Renaming {} file(s)…", &[&n]), "", n);
        self.file_job = Some(Box::new(move |app| app.do_rename(plan)));
    }

    pub fn cmd_parse_write(&mut self) {
        let files = self.selection_or_focus();
        if files.is_empty() {
            self.dlg.message = Some(tr("Select the files first.").into());
            return;
        }
        let mask = self.s.parse_mask.clone();
        if !self.s.parse_masks.contains(&mask) {
            self.s.parse_masks.insert(0, mask);
            self.s.parse_masks.truncate(30);
        }
        let rows = self.parse_plan(&files);
        self.file_job = Some(Box::new(move |app| app.write_parsed(rows)));
    }

    pub fn cmd_edit_name(&mut self) {
        if let Some(i) = self.focus {
            self.dlg.edit_name = Some((i, self.tracks[i].stem()));
        }
    }

    pub fn cmd_paste(&mut self, to_selected: bool) {
        if self.tag_clip.is_none() {
            self.status = tr("Copy a tag first").into();
            return;
        }
        self.dlg.paste = Some(PasteDlg { to_selected, skip: BTreeSet::new() });
    }

    pub fn cmd_web(&mut self, by_lengths: bool, folder_of_focus: bool) {
        let files = if folder_of_focus {
            match self.focused().map(|t| t.folder()) {
                Some(f) => self.display_files().into_iter().filter(|&i| self.tracks[i].folder() == f).collect(),
                None => vec![],
            }
        } else {
            self.selection()
        };
        self.s.mode = crate::ui_modes::Mode::Album;
        self.s.show_inspector = true;
        self.open_web(by_lengths, files, folder_of_focus);
    }

    pub fn cmd_copy_move(&mut self, mv: bool) {
        if self.selection_or_focus().is_empty() {
            return;
        }
        if let Some(d) = rfd::FileDialog::new().set_directory(&self.folder).pick_folder() {
            let verb=if mv {tr("Move")} else {tr("Copy")};
            self.dlg.confirm=Some((trf("{} {} file(s) to {}? Ctrl+Z cannot undo this.", &[&verb,&self.selection_or_focus().len(),&d.display()]), Confirm::Transfer(d,mv)));
        }
    }

    pub fn cmd_find(&mut self) {
        self.dlg.find = Some(FindDlg { what: String::new(), field: None, in_file_name: true, match_case: false, whole_word: false, down: true, result: String::new() });
    }

    pub fn cmd_sync(&mut self) {
        self.dlg.sync = Some(SyncDlg { mode: 1, exists: 1, case: false, case_mode: self.s.rename_case_mode });
    }

    pub fn cmd_delete(&mut self) {
        let n = self.selection_or_focus().len();
        if n > 0 {
            self.dlg.confirm = Some((trf("Move {} file(s) to the Recycle Bin? Ctrl+Z cannot undo this.", &[&n]), Confirm::DeleteFiles));
        }
    }

    pub fn cmd_actions(&mut self) {
        self.dlg.actions = Some(ActionsDlg { list: self.s.actions.clone(), sel: if self.s.actions.is_empty() { None } else { Some(0) } });
    }

    pub fn cmd_play_focus(&mut self) {
        let f: Vec<usize> = self.focus.into_iter().collect();
        self.play(f);
    }

    pub fn cmd_play_selected(&mut self) {
        let s = self.selection_or_focus();
        self.play(s);
    }

    pub fn handle_keys(&mut self, ctx: &Context) {
        let typing = ctx.egui_wants_keyboard_input();
        let dialog = self.any_dialog();
        let k = |m: Modifiers, key: Key| ctx.input_mut(|i| i.consume_key(m, key));
        let ctrl = Modifiers::CTRL;
        let shift = Modifiers::SHIFT;
        let alt = Modifiers::ALT;
        let ctrl_alt = Modifiers::CTRL | Modifiers::ALT;
        let ctrl_shift = Modifiers::CTRL | Modifiers::SHIFT;
        let none = Modifiers::NONE;
        if k(none, Key::F1) {
            self.dlg.shortcuts = true;
        }
        // An open menu or drop-down list takes Esc first.
        if (dialog || self.dlg.shortcuts || self.dlg.about) && !egui::Popup::is_any_open(ctx) && k(none, Key::Escape) {
            self.escape();
            return;
        }
        if dialog {
            return;
        }
        let side = |b| ctx.input(|i| i.pointer.button_pressed(b));
        if side(egui::PointerButton::Extra1) || k(none, Key::BrowserBack) {
            self.go_back();
        }
        if side(egui::PointerButton::Extra2) {
            self.go_forward();
        }
        if k(ctrl, Key::F4) {
            self.open_all_fields();
        }
        if k(shift, Key::F4) {
            self.set_mode(crate::ui_modes::Mode::Parse);
        }
        if k(none, Key::F4) {
            self.set_mode(crate::ui_modes::Mode::Rename);
        }
        for (key, m) in [(Key::Num1, crate::ui_modes::Mode::Tags), (Key::Num2, crate::ui_modes::Mode::Rename), (Key::Num3, crate::ui_modes::Mode::Parse), (Key::Num4, crate::ui_modes::Mode::Album)] {
            if k(ctrl, key) {
                self.set_mode(m);
            }
        }
        if k(ctrl, Key::F5) {
            self.open_all_fields();
        }
        if k(none, Key::F5) {
            self.open_tag_editor();
        }
        if k(none, Key::F2) || k(none, Key::F6) {
            self.cmd_edit_name();
        }
        if k(none, Key::F7) {
            self.dlg.rename_folder = Some(RenameFolderDlg { all_selected: false });
        }
        if k(ctrl, Key::F8) {
            self.s.show_folders = !self.s.show_folders;
        }
        if k(none, Key::F8) {
            self.s.show_inspector = !self.s.show_inspector;
        }
        if k(ctrl, Key::F9) {
            self.cmd_web(true, true);
        }
        if k(none, Key::F9) {
            self.cmd_web(true, false);
        }
        if k(ctrl, Key::F10) {
            self.cmd_web(false, true);
        }
        if k(none, Key::F10) {
            self.cmd_web(false, false);
        }
        if k(none, Key::F11) {
            self.cmd_sync();
        }
        if k(none, Key::F12) {
            self.open_export();
        }
        // Ctrl+Enter (and Ctrl+S with the new shortcuts) applies the current mode,
        // also while typing in one of its fields.
        if k(ctrl, Key::Enter) || (!self.s.classic_shortcuts && k(ctrl, Key::S)) {
            self.apply_current_mode();
        }
        if k(ctrl, Key::K) {
            self.open_palette();
        }
        if k(ctrl, Key::L) {
            self.focus_address = true;
        }
        if typing {
            return;
        }
        if k(ctrl_alt, Key::R) {
            self.refresh_tree();
        }
        if k(ctrl_alt, Key::V) {
            self.cmd_paste(true);
        }
        if k(ctrl_alt, Key::S) {
            self.quick_playlist(false);
        }
        if k(ctrl_alt, Key::Q) {
            self.quick_playlist(true);
        }
        if k(ctrl_alt, Key::O) {
            self.open_options(0);
        }
        if k(ctrl_alt, Key::P) {
            if let Some(f) = self.focused().map(|t| t.folder()) {
                let files = self.display_files().into_iter().filter(|&i| self.tracks[i].folder() == f).collect();
                self.play(files);
            }
        }
        if k(ctrl_shift, Key::C) {
            self.copy_tag();
        }
        if k(ctrl_shift, Key::V) {
            self.cmd_paste(false);
        }
        if k(ctrl, Key::A) || k(none, Key::Plus) {
            self.select_all();
        }
        if k(ctrl, Key::N) || k(none, Key::Minus) {
            self.select_none();
        }
        if k(ctrl, Key::I) {
            self.invert_selection();
        }
        if k(ctrl, Key::O) {
            self.cmd_open_folder();
        }
        if k(ctrl, Key::R) {
            self.reload();
        }
        if k(ctrl, Key::F) {
            self.cmd_find();
        }
        if self.s.classic_shortcuts {
            if k(ctrl, Key::P) {
                self.cmd_play_focus();
            }
            if k(ctrl, Key::S) {
                self.cmd_play_selected();
            }
        } else if k(ctrl, Key::P) {
            self.cmd_play_selected();
        }
        if k(ctrl, Key::T) {
            self.auto_fill(Field::Track);
        }
        if k(ctrl, Key::Z) {
            self.queue_history(false);
        }
        if k(ctrl, Key::Y) {
            self.queue_history(true);
        }
        if k(alt, Key::ArrowLeft) {
            self.go_back();
        }
        if k(alt, Key::ArrowRight) {
            self.go_forward();
        }
        if k(ctrl, Key::Space) {
            self.cmd_listen();
        }
        if k(none, Key::Backspace) {
            self.go_up();
        }
        if k(alt, Key::ArrowUp) {
            self.move_file(true);
        }
        if k(alt, Key::ArrowDown) {
            self.move_file(false);
        }
        for (key, m) in [(Key::Num0, 0u8), (Key::Num2, 1), (Key::Num3, 2), (Key::Num4, 3), (Key::Num5, 4), (Key::Num6, 5)] {
            if k(alt, key) {
                self.s.mode_filter = m;
                self.rows_dirty = true;
            }
        }
        if k(none, Key::Delete) {
            self.cmd_delete();
        }
        if k(none, Key::Enter) {
            self.open_tag_editor();
        }
        use crate::nav::Step;
        for (key, step) in [
            (Key::ArrowUp, Step::Rows(-1)),
            (Key::ArrowDown, Step::Rows(1)),
            (Key::PageUp, Step::Pages(-1)),
            (Key::PageDown, Step::Pages(1)),
            (Key::Home, Step::First),
            (Key::End, Step::Last),
        ] {
            // Shift first: a key without modifiers also matches with Shift held.
            if k(shift, key) {
                self.move_row(step, true);
            } else if k(none, key) {
                self.move_row(step, false);
            }
        }
        if self.s.use_checkboxes {
            if k(none, Key::Space) {
                if let Some(f) = self.focus {
                    if !self.highlighted.remove(&f) {
                        self.highlighted.insert(f);
                    }
                }
            }
            if k(none, Key::Insert) {
                if let Some(f) = self.focus {
                    self.highlighted.insert(f);
                    self.move_focus(1);
                }
            }
        }
    }

    pub fn draw(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        self.poll_loading(); self.poll_watch(&ctx); self.poll_player(&ctx);
        if self.loading.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(60));
        }
        self.handle_keys(&ctx);
        if self.file_job.is_some() { return; }
        self.handle_drops(&ctx);
        if self.rows_dirty {
            self.rebuild_rows();
        }
        self.sync_album_files();
        if let Some(wait)=self.preview_due.and_then(|d|d.checked_duration_since(std::time::Instant::now())){
            ctx.request_repaint_after(wait);
        }else{
            self.preview_due=None;
            self.update_preview();
        }
        // While a blocking dialog is open the main window is dimmed and can't be clicked,
        // so the file list can't change under the dialog.
        let block = self.blocking_dialog();
        egui::Panel::top("menu").show(ui, |ui| {
            if block {
                ui.disable();
            }
            egui::MenuBar::new().ui(ui, |ui| self.menus(ui, &ctx));
        });
        egui::Panel::bottom("status").exact_size(24.0).show(ui, |ui| self.status_bar(ui));
        if let Some(now) = self.player.now() {
            egui::Panel::bottom("player").exact_size(38.0).show(ui, |ui| self.player_bar(ui, &now));
        }
        // Side panel sits right below the menu bar so the inspector/mode tools get full height,
        // while the toolbars span the remaining width above the folder tree and file list.
        if self.s.show_inspector {
            // Narrower by default on small windows so the table keeps its columns.
            // One remembered width per mode; the album lookup needs more room.
            let narrow = ctx.content_rect().width() < 1200.0;
            let (id, w) = match self.s.mode {
                crate::ui_modes::Mode::Tags => ("side_tags_v2", 350.0),
                crate::ui_modes::Mode::Rename => ("side_rename", 340.0),
                crate::ui_modes::Mode::Parse => ("side_parse", 340.0),
                crate::ui_modes::Mode::Album => ("side_album", 440.0),
            };
            let w = if narrow { w * 0.8 } else { w };
            egui::Panel::right(id).resizable(true).default_size(w).min_size(240.0).max_size(700.0).show(ui, |ui| {
                if block {
                    ui.disable();
                }
                keep_width(ui, |ui| self.side_panel(ui, &ctx))
            });
        }
        egui::Panel::top("toolbars").show(ui, |ui| {
            if block {
                ui.disable();
            }
            self.toolbars(ui)
        });
        if self.s.show_folders {
            egui::Panel::left("folders").resizable(true).default_size(260.0).min_size(140.0).show(ui, |ui| {
                if block {
                    ui.disable();
                }
                keep_width(ui, |ui| self.folders_panel(ui))
            });
        }
        let loading = self.loading.is_some();
        egui::CentralPanel::default().show(ui, |ui| {
            // The list area (between the side panels), for centring the loading card.
            // Panels learn their size by being drawn once. Draw again before showing anything when
            // the list ends up somewhere else, so the window never visibly jumps.
            if self.central_rect.replace(ui.max_rect()) != Some(ui.max_rect()) {
                ui.ctx().request_discard("panels moved");
            }
            if block || loading {
                ui.disable();
            }
            self.file_list(ui)
        });
        // Grids learn their column widths by being drawn once, as panels do.
        let shown = (self.s.mode, self.insp.tab, self.insp.files.clone());
        if self.laid_out.as_ref() != Some(&shown) {
            self.laid_out = Some(shown);
            self.settle = 2;
        }
        if self.settle > 0 {
            self.settle -= 1;
            ctx.request_discard("other contents in the side panel");
        }
        self.loading_overlay(&ctx);
        self.toast_overlay(&ctx);
        if self.action_plan.is_some(){self.action_window(&ctx);}else if self.review.is_some(){self.review_window(&ctx);}else{self.library_window(&ctx);}
        self.safety_window(&ctx);
        if self.dlg.message.is_none(){self.dlg.message=self.safety.warning.take();}
        self.analysis_window(&ctx);
        self.lrc_window(&ctx);
        self.show_dialogs(&ctx);
    }

    fn handle_drops(&mut self, ctx: &Context) {
        // Dropped images belong to the tag editor's Art tab; any other dialog keeps the list as it is.
        if self.blocking_dialog() {
            return;
        }
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()).collect());
        if self.inspector_take_drop(&dropped) {
            return;
        }
        if let Some(p) = dropped.first() {
            if p.is_dir() || crate::playlist::is_playlist(p) {
                self.open_folder(p.clone());
            } else if let Some(parent) = p.parent() {
                self.open_folder(parent.to_path_buf());
            }
        }
    }
}
