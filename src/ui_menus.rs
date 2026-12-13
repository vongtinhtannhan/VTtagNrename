//! Main menu, toolbars (main, mode, track #, address, filters, rename actions) and status bar.

use crate::app::App;
use crate::dialogs::*;
use eframe::egui::{self, Context, Key, RichText, Ui};
use std::path::PathBuf;
use crate::i18n::{tr, tr_any, trf};

impl App {
    /// The menu bar, built from `commands::all()` plus a few checkboxes and lists
    /// (history, favourites, rename actions, view toggles).
    pub fn menus(&mut self, ui: &mut Ui, ctx: &Context) {
        use crate::commands::{all, Cmd, Menu};
        let list = all(self.s.classic_shortcuts);
        let mut run: Option<Cmd> = None;
        for menu in Menu::ALL {
            ui.menu_button(menu.label(), |ui| {
                if menu == Menu::View {
                    self.view_toggles(ui);
                    ui.separator();
                }
                let mut first = true;
                for info in list.iter().filter(|i| i.menu == menu) {
                    if info.sep && !first {
                        ui.separator();
                    }
                    first = false;
                    if let Some(c) = self.cmd_menu_item(ui, info) {
                        run = Some(c);
                    }
                    match info.cmd {
                        Cmd::OpenFolder => {
                            ui.menu_button(tr("History"), |ui| self.history_menu(ui));
                            ui.menu_button(tr("Favorites"), |ui| self.favorites_menu(ui));
                        }
                        Cmd::ManageActions => {
                            for (k, a) in self.s.actions.clone().iter().enumerate() {
                                if ui.add_enabled(self.focus.is_some() || !self.highlighted.is_empty(), egui::Button::new(format!("▸ {}", a.name))).clicked() {
                                    self.run_action(k);
                                    ui.close();
                                }
                            }
                        }
                        _ => {}
                    }
                }
            });
        }
        if let Some(c) = run {
            self.run_cmd(c, ctx);
        }
    }

    pub fn theme_menu(&mut self, ui: &mut Ui) {
        for (code, label) in [("system", tr("🖥 Follow Windows")), ("light", tr("☀ Light")), ("dark", tr("🌙 Dark"))] {
            if ui.selectable_label(self.s.theme_name() == code, label).clicked() {
                self.s.set_theme(code);
                ui.close();
            }
        }
    }

    pub fn language_menu(&mut self, ui: &mut Ui) {
        for l in crate::i18n::Lang::ALL {
            if ui.selectable_label(crate::i18n::lang() == l, l.native_name()).clicked() {
                crate::i18n::set_lang(l);
                self.s.language = l.code().into();
                ui.close();
            }
        }
    }

    /// On/off settings at the top of the View menu.
    fn view_toggles(&mut self, ui: &mut Ui) {
        ui.add(egui::Checkbox::new(&mut self.s.show_inspector, tr("Side Panel (Inspector / mode tools)"))).on_hover_text("F8");
        ui.add(egui::Checkbox::new(&mut self.s.show_folders, tr("Folders"))).on_hover_text("Ctrl+F8");
        ui.menu_button(tr("Toolbars"), |ui| {
            ui.checkbox(&mut self.s.show_filters, tr("Filters"));
            ui.checkbox(&mut self.s.show_actions_bar, tr("Rename Actions"));
        });
        ui.separator();
        if ui.checkbox(&mut self.s.search_subfolders, tr("Search Subfolders")).changed() {
            self.reload();
        }
        if ui.checkbox(&mut self.s.flat_list, tr("Flat File List")).changed() {
            self.rows_dirty = true;
        }
        if ui.checkbox(&mut self.s.use_checkboxes, tr("Use Check Boxes to Select Files")).changed() {
            self.rows_dirty = true;
        }
        ui.menu_button(tr("Mode"), |ui| self.mode_buttons(ui));
        ui.separator();
        if ui.checkbox(&mut self.s.random_sort, tr("Random Sort Order")).changed() {
            if self.s.random_sort {
                self.shuffle();
            } else {
                self.manual_order = None;
                self.rows_dirty = true;
            }
        }
        ui.menu_button(tr("Second Sort Column"), |ui| {
            if ui.selectable_label(self.s.second_sort_column.is_none(), tr("(none)")).clicked() {
                self.s.second_sort_column = None;
                self.rows_dirty = true;
            }
            for c in self.s.columns.clone() {
                if ui.selectable_label(self.s.second_sort_column.as_ref() == Some(&c), tr_any(&c)).clicked() {
                    self.s.second_sort_column = Some(c);
                    self.rows_dirty = true;
                }
            }
        });
        ui.separator();
        ui.menu_button(tr("Theme"), |ui| self.theme_menu(ui));
        ui.menu_button("🌐 Ngôn ngữ / Language", |ui| self.language_menu(ui));
    }

    pub fn history_menu(&mut self, ui: &mut Ui) {
        if self.s.history.is_empty() {
            ui.label(tr("(empty)"));
        }
        for h in self.s.history.clone() {
            if ui.button(&h).clicked() {
                self.open_folder(PathBuf::from(h));
                ui.close();
            }
        }
    }

    pub fn favorites_menu(&mut self, ui: &mut Ui) {
        if ui.button(tr("Add Current Folder to Favorites")).clicked() {
            let f = self.folder.to_string_lossy().to_string();
            if !f.is_empty() && !self.s.favorites.contains(&f) {
                self.s.favorites.push(f);
            }
            ui.close();
        }
        if ui.button(tr("Remove Current Folder from Favorites")).clicked() {
            let f = self.folder.to_string_lossy().to_string();
            self.s.favorites.retain(|x| *x != f);
            ui.close();
        }
        ui.separator();
        for f in self.s.favorites.clone() {
            if ui.button(&f).clicked() {
                self.open_folder(PathBuf::from(f));
                ui.close();
            }
        }
    }

    pub fn mode_buttons(&mut self, ui: &mut Ui) {
        for (k, name) in [tr("All"), "ID3v2", "Wma", "Ogg/Flac", "Mp4/M4a", "APEv2"].iter().enumerate() {
            if ui.selectable_label(self.s.mode_filter == k as u8, *name).on_hover_text(tr("Show only files that use this kind of tag")).clicked() {
                self.s.mode_filter = k as u8;
                self.rows_dirty = true;
            }
        }
    }

    /// Tag-type filter as a drop-down (replaces six toggle buttons on the toolbar).
    pub fn mode_combo(&mut self, ui: &mut Ui) {
        let names = [tr("All"), "ID3v2", "Wma", "Ogg/Flac", "Mp4/M4a", "APEv2"];
        let cur = names[(self.s.mode_filter as usize).min(names.len() - 1)];
        egui::ComboBox::from_id_salt("mode_combo")
            .width(90.0)
            .selected_text(cur)
            .show_ui(ui, |ui| self.mode_buttons(ui))
            .response
            .on_hover_text(tr("Show only files that use this kind of tag"));
    }

    /// Less used toolbar commands, from the shared command list, so the toolbar stays on one row.
    fn more_menu(&mut self, ui: &mut Ui, ctx: &Context) {
        use crate::commands::{all, Cmd};
        use crate::text::TrackFormat;
        let list = all(self.s.classic_shortcuts);
        let groups: [&[Cmd]; 5] = [
            &[Cmd::Palette, Cmd::Find],
            &[Cmd::Play, Cmd::QuickPlaylistSelected, Cmd::MoveUp, Cmd::MoveDown],
            &[Cmd::CopyTag, Cmd::PasteTagAll, Cmd::AutoFillTrack, Cmd::FormatTrack(TrackFormat::ZeroX), Cmd::FormatTrack(TrackFormat::XxOfXx)],
            &[Cmd::AlbumByLengths, Cmd::SyncWizard, Cmd::ExportImport, Cmd::CheckLibrary, Cmd::FindDuplicates],
            &[Cmd::Undo, Cmd::Redo, Cmd::Delete],
        ];
        let mut run = None;
        for (g, cmds) in groups.iter().enumerate() {
            if g > 0 {
                ui.separator();
            }
            for c in cmds.iter() {
                if let Some(info) = list.iter().find(|i| i.cmd == *c) {
                    if let Some(c) = self.cmd_menu_item(ui, info) {
                        run = Some(c);
                    }
                }
            }
        }
        if let Some(c) = run {
            self.run_cmd(c, ctx);
        }
    }

    pub fn toolbars(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let wide = ui.available_width() >= 900.0;
            let b = |ui: &mut Ui, icon: &str, label: &str, tip: &str| {
                let text = if wide && !label.is_empty() { format!("{icon} {label}") } else { icon.to_string() };
                ui.add(egui::Button::new(RichText::new(text)).min_size(egui::vec2(28.0, 28.0))).on_hover_text(tip).clicked()
            };
            if b(ui, "📂", tr("Open"), tr("Open folder (Ctrl+O)")) {
                self.cmd_open_folder();
            }
            if b(ui, "⟳", "", tr("Refresh file list (Ctrl+R)")) {
                self.reload();
            }
            if b(ui, "↑", "", tr("Parent folder")) {
                if let Some(p) = self.folder.parent().map(|p| p.to_path_buf()) {
                    self.open_folder(p);
                }
            }
            ui.separator();
            if b(ui, "▶", tr("Play"), tr("Play file (Ctrl+P)")) {
                self.cmd_play_focus();
            }
            if b(ui, "📁", tr("Rename Folder"), tr("Rename current folder (F7)")) {
                self.dlg.rename_folder = Some(RenameFolderDlg { all_selected: false });
            }
            ui.menu_button(if wide { tr("⋯ More") } else { "⋯" }, |ui| self.more_menu(ui, &ctx)).response.on_hover_text(tr("More commands"));
            ui.separator();

            // Right-aligned utilities; the address box fills whatever space remains in the middle.
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if b(ui, "⚙", "", tr("Options (Ctrl+Alt+O)")) {
                    self.open_options(0);
                }
                let dark_now = ui.visuals().dark_mode;
                if b(ui, if dark_now { "☀" } else { "🌙" }, "", if dark_now { tr("Switch to the light theme") } else { tr("Switch to the dark theme") }) {
                    self.s.set_theme(if dark_now { "light" } else { "dark" });
                }
                ui.separator();
                self.mode_combo(ui);
                ui.label(RichText::new(tr("Mode:")).color(crate::theme::pal(ui).muted));
                ui.separator();
                if ui.add(egui::Button::new(tr("Open")).min_size(egui::vec2(0.0, 28.0))).clicked() {
                    self.open_folder(PathBuf::from(self.address.trim()));
                }
                let addr_w = ui.available_width().max(120.0);
                let r = ui.add(egui::TextEdit::singleline(&mut self.address).desired_width(addr_w).min_size(egui::vec2(0.0, 28.0)));
                if std::mem::take(&mut self.focus_address) {
                    r.request_focus();
                }
                if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    self.open_folder(PathBuf::from(self.address.trim()));
                }
            });
        });
        if self.s.show_filters || self.s.show_actions_bar {
            ui.add_space(3.0);
            let old_spacing = ui.spacing().item_spacing.x;
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.horizontal_wrapped(|ui| {
                let p = crate::theme::pal(ui);
                if self.s.show_filters {
                    self.filters_bar(ui);
                    if self.s.show_actions_bar {
                        ui.separator();
                    }
                }
                if self.s.show_actions_bar {
                    ui.label(RichText::new(tr("Actions:")).color(p.muted));
                    for (k, a) in self.s.actions.clone().iter().enumerate() {
                        let tip = trf("File: {}  Folder: {}", &[&if a.use_file_mask { a.file_mask.as_str() } else { "-" }, &if a.use_folder_mask { a.folder_mask.as_str() } else { "-" }]);
                        if ui.add(egui::Button::new(&a.name).min_size(egui::vec2(0.0, 24.0))).on_hover_text(tip).clicked() {
                            self.run_action(k);
                        }
                    }
                    if ui.add(crate::theme::ghost_button(ui, tr("Manage Actions"))).clicked() {
                        self.cmd_actions();
                    }
                }
            });
            ui.spacing_mut().item_spacing.x = old_spacing;
        }
        ui.add_space(4.0);
    }

    fn filters_bar(&mut self, ui: &mut Ui) {
        let p = crate::theme::pal(ui);
        ui.label(RichText::new(tr("Filter by")).color(p.muted));
        let mut cols = vec!["File name".to_string()];
        cols.extend(crate::fields::ALL.iter().map(|f| f.label().to_string()));
        egui::ComboBox::from_id_salt("filter_by").width(90.0).selected_text(tr_any(&self.filter_field)).show_ui(ui, |ui| {
            egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                for c in cols {
                    let label = tr_any(&c).to_string();
                    ui.selectable_value(&mut self.filter_field, c, label);
                }
            });
        });
        let r = ui.add(egui::TextEdit::singleline(&mut self.filter_text).desired_width(105.0).hint_text(tr("b*  *text*  *text")));
        if ui.add(egui::Button::new(tr("Filter!")).min_size(egui::vec2(0.0, 24.0))).clicked() || (r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))) {
            self.apply_filter();
        }
        if ui.add(crate::theme::ghost_button(ui, tr("Hide Selected Files"))).clicked() {
            for i in self.selection() {
                self.hidden.insert(i);
            }
            self.rows_dirty = true;
        }
        if ui.add(crate::theme::ghost_button(ui, tr("Show All"))).clicked() {
            self.show_all();
        }
    }

    pub fn status_bar(&mut self, ui: &mut Ui) {
        let p = crate::theme::pal(ui);
        ui.horizontal_centered(|ui| {
            if self.loading.is_some() {
                ui.spinner();
                ui.label(trf("Reading tags: {} / {}", &[&self.load_done, &self.load_found]));
                if self.load_found > 0 {
                    ui.add(egui::ProgressBar::new(self.load_done as f32 / self.load_found as f32).desired_width(160.0));
                }
            } else {
                ui.label(RichText::new(&self.status).small().color(p.muted));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let shown = self.shown_count();
                ui.label(RichText::new(trf("{} files | {} selected", &[&shown, &self.selected_count()])).small().color(p.muted));
                if let Some(t) = self.focused() {
                    ui.separator();
                    ui.label(RichText::new(trf("{} | {} kbps | {}", &[&t.file_type, &t.bitrate, &t.play_time()])).small().color(p.muted));
                }
            });
        });
    }
}
