//! The file list table with folder rows, colours, check boxes, sorting and its context menu.

use crate::i18n::{tr, tr_any, trf};
use crate::app::{App, Row};
use crate::dialogs::*;
use crate::fields::Field;
use eframe::egui::{self, Color32, Modifiers, RichText, Ui};
use std::collections::BTreeSet;
use std::path::PathBuf;

fn c32(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

fn paint_bg(ui: &mut Ui, table_clip: egui::Rect, bg: Option<Color32>) {
    if let Some(c) = bg {
        let gap = ui.spacing().item_spacing.x + 2.0;
        let r = ui.max_rect().expand2(egui::vec2(gap, 2.0));
        ui.painter().with_clip_rect(table_clip).rect_filled(r, 0.0, c);
    }
}

fn paint_row_line(ui: &mut Ui, table_clip: egui::Rect, col: Color32) {
    let gap = ui.spacing().item_spacing.x + 2.0;
    let r = ui.max_rect().expand2(egui::vec2(gap, 2.0));
    ui.painter().with_clip_rect(table_clip).line_segment([egui::pos2(r.left(), r.bottom()), egui::pos2(r.right(), r.bottom())], egui::Stroke::new(1.0, col));
}

fn paint_col_line(ui: &mut Ui, table_clip: egui::Rect, show_lines: bool, col: Color32) {
    if show_lines {
        let r = ui.max_rect();
        ui.painter().with_clip_rect(table_clip).line_segment([egui::pos2(r.right(), r.top() - 1.5), egui::pos2(r.right(), r.bottom() + 1.5)], egui::Stroke::new(1.0, col));
    }
}

fn paint_selected_strip(ui: &mut Ui, table_clip: egui::Rect, accent: Color32) {
    let r = ui.max_rect();
    let strip = egui::Rect::from_min_max(egui::pos2(r.left() - 4.0, r.top() + 2.0), egui::pos2(r.left() - 1.0, r.bottom() - 2.0));
    ui.painter().with_clip_rect(table_clip).rect_filled(strip, 1.5, accent);
}

fn default_column_width(col: &str) -> f32 {
    match col {
        "File name" => 280.0,
        "Title" | "Album" | "Artist" | "Path" | "Folder" => 170.0,
        "Comment" | "Album Artist" | "Composer" => 130.0,
        "Year" | "Track #" | "Disc #" | "BPM" | "Bitrate" => 62.0,
        _ => 95.0,
    }
}

/// A file time in the computer's time zone.
pub fn fmt_time(t: Option<std::time::SystemTime>) -> String {
    let Some(t) = t else { return String::new() };
    let Ok(d) = t.duration_since(std::time::UNIX_EPOCH) else { return String::new() };
    chrono::DateTime::from_timestamp(d.as_secs() as i64, 0)
        .map(|utc| utc.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M").to_string())
        .unwrap_or_default()
}

/// Right-click menu of a file row: label, key, action.
pub(crate) fn context_items(classic: bool) -> Vec<(&'static str, &'static str, &'static str)> {
    use crate::commands::{shortcut, Cmd};
    let key = |cmd| shortcut(cmd, classic);
    vec![
        (tr("Edit File Tag"), key(Cmd::ModeTags), "edit"),
        (tr("Edit Tag in Selected Files"), "Ctrl+F5", "editall"),
        (tr("Edit File Name"), key(Cmd::EditFileName), "name"),
        (tr("Listen / Pause"), key(Cmd::Listen), "listen"),
        (tr("Play File"), if classic { "Ctrl+P" } else { "" }, "play"),
        (tr("Play Selected Files"), key(Cmd::Play), "playsel"),
        (tr("Copy Tag"), key(Cmd::CopyTag), "copy"),
        (tr("Paste Tag"), key(Cmd::PasteTag), "paste"),
        (tr("Paste Tag to All Selected Files"), key(Cmd::PasteTagAll), "pasteall"),
        (tr("Load Folder Album Titles by Track Lengths"), "Ctrl+F9", "webfolder_len"),
        (tr("Load Folder Album Titles from the Web"), "Ctrl+F10", "webfolder"),
        (tr("Rename Folder"), key(Cmd::RenameFolder), "renfolder"),
        (tr("Open Containing Folder"), "", "explorer"),
        (tr("Delete"), key(Cmd::Delete), "delete"),
    ]
}

impl App {
    fn column_text(&self, i: usize, col: &str) -> String {
        let t = &self.tracks[i];
        match col {
            "File name" => {
                let n = if self.s.hide_extension { t.stem() } else { t.file_name() };
                if (self.playlist.is_some() || self.s.search_subfolders && self.s.flat_list) && t.folder() != self.folder {
                    let dir = t.folder();
                    // Files of a playlist can be anywhere.
                    let rel = dir.strip_prefix(&self.folder).unwrap_or(&dir);
                    format!("{}\\{}", rel.display(), n)
                } else {
                    n
                }
            }
            "Date modified" => fmt_time(t.modified),
            "Date created" => fmt_time(t.created),
            "Part of a compilation" => if t.get(Field::Compilation) == "1" { "✔".into() } else { String::new() },
            "Rating" => "★".repeat(t.get(Field::Rating).parse::<usize>().unwrap_or(0).min(5)),
            "Lyrics" => if t.get(Field::Lyrics).is_empty() { String::new() } else { "📄".into() },
            "Codec"|"Bitrate mode"|"Bit depth"|"Sample rate"|"Channels"|"Bitrate"=>{
                let v=crate::export::column_value(t,col);if v.is_empty(){"—".into()}else{v}
            }
            _ => crate::export::column_value(t, col),
        }
    }

    fn click_row(&mut self, i: usize, mods: Modifiers) {
        if mods.shift {
            let files = self.display_files();
            let a = self.anchor.or(self.focus).and_then(|a| files.iter().position(|&x| x == a)).unwrap_or(0);
            let b = files.iter().position(|&x| x == i).unwrap_or(0);
            let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
            if !mods.command {
                self.highlighted.clear();
            }
            for &x in &files[lo..=hi] {
                self.highlighted.insert(x);
            }
        } else if mods.command || self.s.use_checkboxes {
            // In check-box mode a plain click toggles the row, so a stray click never
            // throws away the files that were ticked.
            if !self.highlighted.remove(&i) {
                self.highlighted.insert(i);
            }
            self.anchor = Some(i);
        } else {
            self.highlighted = BTreeSet::from([i]);
            self.anchor = Some(i);
        }
        self.focus = Some(i);
    }

    /// Shown instead of the table when nothing is listed: how to start, and recent folders.
    fn welcome(&mut self, ui: &mut Ui) {
        let mut open: Option<PathBuf> = None;
        let p = crate::theme::pal(ui);
        ui.vertical_centered(|ui| {
            ui.add_space((ui.available_height() * 0.10).max(16.0));
            if self.folder.as_os_str().is_empty() {
                ui.heading(tr("Welcome to VT Tag & Rename"));
                ui.add_space(2.0);
                ui.label(RichText::new(tr("Open a folder of music to edit tags and rename files.")).color(p.muted));
            } else {
                ui.heading(tr("No music files here"));
                ui.add_space(2.0);
                ui.label(RichText::new(self.folder.to_string_lossy()).monospace().color(p.muted));
                if !self.s.search_subfolders {
                    ui.add_space(6.0);
                    if ui.button(tr("🔎 Look in subfolders too")).clicked() {
                        self.set_subfolders(true);
                    }
                }
            }
            ui.add_space(12.0);
            if crate::theme::add_primary_sized(ui, tr("📂 Open Folder..."), egui::vec2(220.0, 38.0)).on_hover_text("Ctrl+O").clicked() {
                self.cmd_open_folder();
            }
            ui.add_space(4.0);
            ui.label(RichText::new(tr("…or drag a folder (or a music file) onto this window.")).small().color(p.muted));
            let recent: Vec<String> = self.s.history.iter().filter(|h| std::path::Path::new(h.as_str()).is_dir() && !crate::app::paths_equal(std::path::Path::new(h.as_str()), &self.folder)).take(8).cloned().collect();
            if !recent.is_empty() || !self.s.favorites.is_empty() {
                ui.add_space(18.0);
                egui::Frame::new()
                    .fill(p.surface)
                    .stroke(egui::Stroke::new(1.0, p.border))
                    .corner_radius(10.0)
                    .inner_margin(egui::Margin::same(14))
                    .show(ui, |ui| {
                        ui.set_max_width(480.0);
                        if !recent.is_empty() {
                            ui.label(RichText::new(tr("Recent folders")).strong().color(p.accent_fg));
                            ui.add_space(4.0);
                            for h in &recent {
                                if ui.link(h).clicked() {
                                    open = Some(PathBuf::from(h));
                                }
                            }
                        }
                        if !self.s.favorites.is_empty() {
                            if !recent.is_empty() {
                                ui.add_space(8.0);
                                ui.separator();
                                ui.add_space(4.0);
                            }
                            ui.label(RichText::new(tr("Favorites")).strong().color(p.accent_fg));
                            ui.add_space(4.0);
                            for f in self.s.favorites.clone() {
                                if ui.link(format!("★ {f}")).clicked() {
                                    open = Some(PathBuf::from(f));
                                }
                            }
                        }
                    });
            }
        });
        if let Some(p) = open {
            self.open_folder(p);
        }
    }

    /// A thin bar over the table: how many files the commands will act on, and quick selection.
    fn selection_bar(&mut self, ui: &mut Ui) {
        let shown = self.shown_count();
        let n = self.selected_count();
        let p = crate::theme::pal(ui);
        ui.horizontal(|ui| {
            let text = if n == 0 { trf("No files selected ({} shown)", &[&shown]) } else { trf("{} of {} files selected", &[&n, &shown]) };
            if n == 0 {
                crate::theme::badge(ui, text, p.surface_alt, p.muted);
            } else {
                crate::theme::badge(ui, text, p.accent_soft, p.accent_fg);
            }
            ui.separator();
            if ui.add(crate::theme::ghost_button(ui, tr("Select All"))).on_hover_text("Ctrl+A").clicked() {
                self.select_all();
            }
            if ui.add_enabled(n > 0, crate::theme::ghost_button(ui, tr("Select None"))).on_hover_text("Ctrl+N").clicked() {
                self.select_none();
            }
            if ui.add(crate::theme::ghost_button(ui, tr("Invert Selection"))).on_hover_text("Ctrl+I").clicked() {
                self.invert_selection();
            }
            if shown < self.tracks.len() {
                ui.separator();
                ui.label(RichText::new(trf("{} hidden by the filter", &[&(self.tracks.len() - shown)])).small().color(p.warn));
                if ui.add(crate::theme::ghost_button(ui, tr("Show All"))).clicked() {
                    self.show_all();
                }
            }
        });
        ui.add_space(4.0);
    }

    /// Move a column in `self.s.columns` to insertion slot `insert_at` (0..=len).
    /// Returns `true` if the column order changed.
    pub fn move_column(&mut self, name: &str, insert_at: usize) -> bool {
        let Some(from) = self.s.columns.iter().position(|c| c == name) else { return false };
        let to = insert_at.min(self.s.columns.len());
        if to == from || to == from + 1 {
            return false;
        }
        let col = self.s.columns.remove(from);
        let dest = if from < to { to - 1 } else { to };
        self.s.columns.insert(dest, col);
        true
    }

    pub fn file_list(&mut self, ui: &mut Ui) {
        if self.tracks.is_empty() && self.loading.is_none() {
            self.welcome(ui);
            return;
        }
        // A folder may have been opened earlier in this frame (folder tree, history, …):
        // the rows built at the start of the frame would point at files that are gone.
        if self.rows_dirty {
            self.rebuild_rows();
        }
        if self.loading.is_none() && (self.fit_columns || (self.fit_pending && self.s.auto_fit_columns)) {
            self.fit_columns=false;
            self.fit_pending=false;
            let font=egui::TextStyle::Body.resolve(ui.style());
            for col in self.s.columns.clone(){
                let measure=|s:String|ui.painter().layout_no_wrap(s,font.clone(),ui.visuals().text_color()).size().x;
                let mut width=measure(tr_any(&col).to_string())+42.0;
                for &i in self.display_cache.iter().take(80){
                    let txt=self.column_text(i,&col);
                    width=width.max(measure(txt.chars().take(128).collect())+if col=="File name"{48.0}else{24.0});
                }
                self.s.column_widths.insert(col,width.clamp(48.0,480.0));
            }
            self.table_rev+=1;
            self.widths_dirty=self.screenshot.is_none();
        }
        self.mode_bar(ui);
        self.selection_bar(ui);
        // Preview columns of the current mode go right after the first column. They are
        // named "\u{1}<n>" so they can't clash with a real column name.
        let preview = self.preview.take();
        let mut cols = self.s.columns.clone();
        if let Some(p) = &preview {
            let at = 1.min(cols.len());
            for (k, _) in p.headers.iter().enumerate().rev() {
                cols.insert(at, format!("\u{1}{k}"));
            }
        }
        let preview_idx = |c: &str| c.strip_prefix('\u{1}').and_then(|n| n.parse::<usize>().ok());
        let use_checks = self.s.use_checkboxes;
        let rows = &self.rows;
        let mut clicked: Option<(usize, Modifiers)> = None;
        let mut menu_row: Option<usize> = None;
        let mut double: Option<usize> = None;
        let mut toggle_folder: Option<PathBuf> = None;
        let mut select_folder: Option<PathBuf> = None;
        let mut sort_click: Option<String> = None;
        let mut check_toggle: Option<usize> = None;
        let mut ctx_action: Option<&'static str> = None;
        let mut drag_start: Option<String> = None;
        let mut drop_slot: Option<(usize, f32)> = None;
        let mut header_y: Option<(f32, f32)> = None;
        let mut table_bottom = 0.0f32;
        let mut resized_cols: Vec<(String, f32)> = Vec::new();
        let pointer_pos = ui.ctx().pointer_interact_pos();
        let dragging_now = self.dragging_col.clone();
        let scroll_row = if self.scroll_to_focus { self.focus.and_then(|f| rows.iter().position(|r| *r == Row::File(f))) } else { None };
        self.scroll_to_focus = false;
        let restore = if self.loading.is_none() { self.restore_offset.take() } else { None };
        let mut view: Option<(f32, f32)> = None;
        let mods = ui.input(|i| i.modifiers);
        let dark = ui.visuals().dark_mode;
        let s = &self.s;
        let pal = crate::theme::pal(ui);
        let panel = pal.surface;
        let line_col = crate::theme::mix(panel, pal.border, 0.55);
        let row_hairline = crate::theme::mix(panel, pal.border, 0.35);
        let header_line = crate::theme::mix(pal.border, pal.accent_glow, 0.35);
        let sel_strip = crate::theme::mix(pal.accent, pal.accent_glow, 0.45);
        // Crisp subtle tint in both themes so preview & status text always stay readable.
        let tint = |c: [u8; 3]| crate::theme::mix(panel, c32(c), if dark { 0.10 } else { 0.11 });

        crate::theme::surface_frame(ui, |ui| {
        egui::ScrollArea::horizontal().auto_shrink([false, false]).show(ui, |ui| {
        let table_clip = ui.clip_rect();
        table_bottom = table_clip.bottom();
        let mut tb = egui_extras::TableBuilder::new(ui)
            .id_salt(("file_table", &cols, self.table_rev))
            .striped(!s.use_colors)
            .resizable(true)
            .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
            .sense(egui::Sense::click());
        if let Some(r) = scroll_row {
            // Only as far as needed, so moving with the keys doesn't make the list jump.
            tb = tb.scroll_to_row(r, None);
        } else if let Some(y) = restore {
            tb = tb.vertical_scroll_offset(y);
        }
        if use_checks {
            tb = tb.column(egui_extras::Column::exact(24.0));
        }
        for (k, c) in cols.iter().enumerate() {
            let min_w = if k + 1 == cols.len() { 90.0 } else { 30.0 };
            let w = if preview_idx(c).is_some() {
                240.0
            } else {
                s.column_widths.get(c.as_str()).copied().filter(|&x| x.is_finite() && x >= min_w).unwrap_or_else(|| default_column_width(c))
            };
            tb = tb.column(egui_extras::Column::initial(w).at_least(min_w).clip(true));
        }
        let out = tb.header(30.0, |mut h| {
            if use_checks {
                h.col(|ui| {
                    paint_bg(ui, table_clip, Some(pal.surface_alt));
                    paint_row_line(ui, table_clip, header_line);
                    ui.label("");
                });
            }
            for c in &cols {
                h.col(|ui| {
                    let is_dragged = dragging_now.as_deref() == Some(c.as_str());
                    paint_bg(ui, table_clip, Some(if is_dragged { pal.accent_soft } else { pal.surface_alt }));
                    paint_row_line(ui, table_clip, header_line);
                    if let Some(pk) = preview_idx(c) {
                        let name = preview.as_ref().and_then(|p| p.headers.get(pk)).cloned().unwrap_or_default();
                        let color = crate::ui_modes::cell_color(crate::ui_modes::Cell::Ok, ui.visuals().dark_mode).unwrap_or(Color32::GRAY);
                        ui.label(RichText::new(format!("→ {name}")).strong().color(color)).on_hover_text(tr("Preview: what the current mode will write. Nothing changes until you press its button."));
                        return;
                    }
                    let sorted = self.sort_col.as_ref() == Some(c);
                    let arrow = if sorted { if self.sort_asc { " ▲" } else { " ▼" } } else { "" };
                    let text = RichText::new(format!("{}{arrow}", tr_any(c))).strong().color(if sorted || is_dragged { pal.accent_fg } else { pal.muted });
                    ui.add(egui::Label::new(text).truncate().selectable(false));

                    let cell_rect = ui.max_rect();
                    let expected_w = s.column_widths.get(c.as_str()).copied().unwrap_or_else(|| default_column_width(c));
                    if (cell_rect.width() - expected_w).abs() > 0.5 {
                        resized_cols.push((c.clone(), cell_rect.width()));
                    }
                    header_y = Some((cell_rect.top(), cell_rect.bottom()));
                    let hdr_rect = cell_rect.shrink2(egui::vec2(3.0, 0.0));
                    let resp = ui.interact(hdr_rect, ui.scope_id().with(("col_hdr", c.as_str())), egui::Sense::click_and_drag());
                    if dragging_now.is_none() {
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                        }
                        if resp.clicked() {
                            sort_click = Some(c.clone());
                        }
                        if resp.drag_started() {
                            drag_start = Some(c.clone());
                        }
                        resp.on_hover_text(tr("Click to sort · Drag to reorder"));
                    } else if let (Some(pos), Some(real_idx)) = (pointer_pos, s.columns.iter().position(|x| x == c)) {
                        let band = cell_rect.expand2(egui::vec2(ui.spacing().item_spacing.x * 0.5 + 1.0, 0.0));
                        if pos.x >= band.left() && pos.x <= band.right() && pos.y >= table_clip.top() - 24.0 && pos.y <= table_clip.bottom() + 24.0 {
                            if pos.x < band.center().x {
                                drop_slot = Some((real_idx, band.left().max(table_clip.left() + 2.0)));
                            } else {
                                drop_slot = Some((real_idx + 1, band.right().min(table_clip.right() - 2.0)));
                            }
                        }
                    }
                });
            }
        })
        .body(|body| {
            body.rows(27.0, rows.len(), |mut row| {
                let r = &rows[row.index()];
                match r {
                    Row::Folder(f, n) => {
                        let collapsed = self.collapsed.contains(f);
                        let label = f.strip_prefix(&self.folder).map(|p| p.to_string_lossy().to_string()).unwrap_or_else(|_| f.to_string_lossy().to_string());
                        let label = if label.is_empty() { ".".to_string() } else { label };
                        // Folder rows always stand out a little, so the grouping is easy to see.
                        let bg = Some(if s.use_colors { tint(s.color_folder) } else { crate::theme::mix(panel, pal.accent_soft, 0.55) });
                        if use_checks {
                            row.col(|ui| {
                                paint_bg(ui, table_clip, bg);
                                paint_row_line(ui, table_clip, row_hairline);
                            });
                        }
                        for k in 0..cols.len() {
                            row.col(|ui| {
                                paint_bg(ui, table_clip, bg);
                                paint_row_line(ui, table_clip, row_hairline);
                                if k == 0 {
                                    let t = RichText::new(format!("{} 📁 {}  ({})", if collapsed { "▸" } else { "▾" }, label, trf("{} files", &[n])))
                                        .strong()
                                        .color(pal.accent_fg);
                                    ui.add(egui::Label::new(t).selectable(false));
                                }
                            });
                        }
                        let resp = row.response();
                        if resp.double_clicked() {
                            toggle_folder = Some(f.clone());
                        } else if resp.clicked() {
                            if s.autoselect_folder_files {
                                select_folder = Some(f.clone());
                            } else {
                                toggle_folder = Some(f.clone());
                            }
                        }
                    }
                    Row::File(i) => {
                        let i = *i;
                        let Some(t) = self.tracks.get(i) else { return };
                        let hl = self.highlighted.contains(&i);
                        let whole=s.full_row_select;
                        row.set_selected(hl && whole);
                        let mut hit=false;
                        let low = s.color_low_bitrate && t.bitrate > 0 && t.bitrate < s.low_bitrate;
                        let bg = if !s.use_colors || hl {
                            None
                        } else if !t.has_tag {
                            Some(tint(s.color_no_tag))
                        } else if low {
                            Some(tint(s.color_low))
                        } else {
                            Some(tint(s.color_file))
                        };
                        if use_checks {
                            row.col(|ui| {
                                paint_bg(ui, table_clip, bg);
                                paint_row_line(ui, table_clip, row_hairline);
                                if hl {
                                    paint_selected_strip(ui, table_clip, sel_strip);
                                }
                                let mut c = self.highlighted.contains(&i);
                                if ui.checkbox(&mut c, "").changed() {
                                    check_toggle = Some(i);
                                }
                            });
                        }
                        for (k, c) in cols.iter().enumerate() {
                            row.col(|ui| {
                                paint_bg(ui, table_clip, bg);
                                paint_row_line(ui, table_clip, row_hairline);
                                if k==0 && !whole {
                                    hit=ui.rect_contains_pointer(ui.max_rect());
                                    if hl {paint_bg(ui,table_clip,Some(pal.accent_soft));}
                                }
                                paint_col_line(ui, table_clip, s.show_lines, line_col);
                                if k == 0 && hl && !use_checks {
                                    paint_selected_strip(ui, table_clip, sel_strip);
                                }
                                if let Some(pk) = preview_idx(c) {
                                    if let Some((text, state, note)) = preview.as_ref().and_then(|p| p.cells.get(&i)).and_then(|v| v.get(pk)) {
                                        let mut rt = RichText::new(text);
                                        rt = match crate::ui_modes::cell_color(*state, dark) {
                                            Some(col) => rt.color(col),
                                            None => rt.weak(),
                                        };
                                        let lr = ui.add(egui::Label::new(rt).truncate().selectable(false));
                                        if !note.is_empty() {
                                            lr.on_hover_text(note);
                                        } else if let Some(f)=preview.as_ref().and_then(|p|p.parse_fields.get(pk)).filter(|_|*state!=crate::ui_modes::Cell::Err) {
                                            lr.on_hover_ui(|ui|{
                                                let old=t.get(*f);
                                                if old==text {ui.label(tr("Same as the current tag."));}
                                                else {ui.label(trf("Now: {}", &[&old]));}
                                            });
                                        }
                                    }
                                    return;
                                }
                                let mut txt = self.column_text(i, c);
                                let icon_col = c == "File name";
                                if icon_col && s.show_id3v1_indicator && !t.has_id3v1 && matches!(t.ext().to_lowercase().as_str(), "mp3" | "ape") {
                                    ui.label(RichText::new("●").color(pal.err).small());
                                }
                                if icon_col && t.error.is_some() {
                                    txt = format!("⚠ {txt}");
                                }
                                // Status icons: readable in light and dark mode, with or without row colours.
                                if icon_col && t.error.is_none() {
                                    if !t.has_tag {
                                        ui.label(RichText::new("⊘").strong().color(pal.warn)).on_hover_text(tr("This file has no tag"));
                                    } else if t.bitrate > 0 && t.bitrate < s.low_bitrate {
                                        ui.label(RichText::new("↓").strong().color(pal.accent_fg))
                                            .on_hover_text(trf("Low bitrate ({} kbps, below {} kbps)", &[&t.bitrate, &s.low_bitrate]));
                                    }
                                }
                                let numeric = matches!(c.as_str(), "Track #" | "Disc #" | "Year" | "BPM" | "Bitrate" | "Length");
                                let lr = if numeric && !icon_col {
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        ui.add(egui::Label::new(RichText::new(txt)).truncate().selectable(false))
                                    }).inner
                                } else {
                                    ui.add(egui::Label::new(RichText::new(txt)).truncate().selectable(false))
                                };
                                if icon_col {
                                    if let Some(e) = &t.error {
                                        lr.on_hover_text(trf("This file can't be read: {}", &[&e]));
                                    }
                                }
                            });
                        }
                        let resp = row.response();
                        if (whole || hit) && resp.double_clicked() {
                            double = Some(i);
                        } else if (whole || hit) && resp.clicked() {
                            clicked = Some((i, mods));
                        }
                        if resp.secondary_clicked() {
                            // Inside a selection keep it, but the menu works on this row.
                            if self.highlighted.contains(&i) {
                                menu_row = Some(i);
                            } else {
                                clicked = Some((i, Modifiers::NONE));
                            }
                        }
                        resp.context_menu(|ui| {
                            for (label, sc, act) in context_items(self.s.classic_shortcuts) {
                                if ui.add(egui::Button::new(label).shortcut_text(sc)).clicked() {
                                    ctx_action = Some(act);
                                    ui.close();
                                }
                            }
                        });
                    }
                }
            });
        });
        view = Some((out.state.clamped_offset().y, out.inner_rect.height()));
        });
        });
        if let Some((offset, height)) = view.filter(|_| self.loading.is_none()) {
            self.table_offset = offset;
            self.page_rows = ((height / (27.0 + ui.spacing().item_spacing.y)) as usize).saturating_sub(1).max(1);
        }

        self.preview = preview;
        if !resized_cols.is_empty() && self.screenshot.is_none() {
            for (col, w) in resized_cols {
                self.s.column_widths.insert(col, w.max(30.0));
            }
            self.widths_dirty = true;
        }
        if self.widths_dirty && ui.input(|i| i.pointer.any_released()) {
            self.widths_dirty = false;
            let _ = self.s.save();
        }
        if let Some(d) = drag_start {
            self.dragging_col = Some(d);
        }
        if let Some(dname) = self.dragging_col.clone() {
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.dragging_col = None;
            } else {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                if let (Some((_, x_bar)), Some((top, bot))) = (drop_slot, header_y) {
                    let ind = crate::theme::mix(pal.accent, pal.accent_glow, 0.55);
                    let fg = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("col_drop_line")));
                    fg.line_segment([egui::pos2(x_bar, top + 2.0), egui::pos2(x_bar, bot - 2.0)], egui::Stroke::new(3.0, ind));
                    if table_bottom > bot {
                        fg.line_segment([egui::pos2(x_bar, bot), egui::pos2(x_bar, table_bottom - 4.0)], egui::Stroke::new(1.5, ind.gamma_multiply(0.45)));
                    }
                }
                if let Some(pos) = pointer_pos {
                    egui::Area::new(egui::Id::unique("col_drag_ghost"))
                        .order(egui::Order::Tooltip)
                        .interactable(false)
                        .fixed_pos(pos + egui::vec2(12.0, 14.0))
                        .show(ui.ctx(), |ui| {
                            egui::Frame::new()
                                .fill(pal.surface)
                                .stroke(egui::Stroke::new(1.5, crate::theme::mix(pal.accent, pal.accent_glow, 0.4)))
                                .corner_radius(6.0)
                                .inner_margin(egui::Margin::symmetric(10, 5))
                                .show(ui, |ui| {
                                    ui.label(RichText::new(format!("⇄ {}", tr_any(&dname))).strong().color(pal.accent_fg));
                                });
                        });
                }
                if ui.input(|i| i.pointer.any_released()) {
                    if let Some((slot, _)) = drop_slot {
                        if self.move_column(&dname, slot) && self.screenshot.is_none() {
                            let _ = self.s.save();
                        }
                    }
                    self.dragging_col = None;
                }
            }
        }
        if let Some(c) = sort_click {
            if self.sort_col.as_ref() == Some(&c) {
                self.sort_asc = !self.sort_asc;
            } else {
                self.sort_col = Some(c);
                self.sort_asc = true;
            }
            self.manual_order = None;
            self.s.random_sort = false;
            self.rows_dirty = true;
        }
        // A click on the check box itself is handled by `check_toggle` only.
        if let Some((i, m)) = clicked.filter(|_| check_toggle.is_none()) {
            self.click_row(i, m);
        }
        if menu_row.is_some() {
            self.focus = menu_row;
        }
        if let Some(i) = double {
            if self.s.use_checkboxes {
                self.highlighted.insert(i);
            } else {
                self.click_row(i, Modifiers::NONE);
            }
            self.focus = Some(i);
            self.open_tag_editor();
        }
        if let Some(i) = check_toggle {
            if !self.highlighted.remove(&i) {
                self.highlighted.insert(i);
            }
            self.focus = Some(i);
            self.anchor = Some(i);
        }
        if let Some(f) = toggle_folder {
            if !self.collapsed.remove(&f) {
                self.collapsed.insert(f);
            }
            self.rows_dirty = true;
        }
        if let Some(f) = select_folder {
            let files: BTreeSet<usize> = self.display_files().into_iter().filter(|&i| self.tracks[i].folder() == f).collect();
            if self.s.use_checkboxes {
                let all_in = files.iter().all(|i| self.highlighted.contains(i));
                for i in files {
                    if all_in {
                        self.highlighted.remove(&i);
                    } else {
                        self.highlighted.insert(i);
                    }
                }
            } else {
                self.highlighted = files;
            }
            if let Some(first) = self.display_files().into_iter().find(|&i| self.tracks[i].folder() == f) {
                self.focus = Some(first);
            }
        }
        if let Some(a) = ctx_action {
            match a {
                "edit" => self.open_tag_editor(),
                "editall" => self.open_all_fields(),
                "name" => self.cmd_edit_name(),
                "listen" => self.cmd_listen(),
                "play" => self.cmd_play_focus(),
                "playsel" => self.cmd_play_selected(),
                "copy" => self.copy_tag(),
                "paste" => self.cmd_paste(false),
                "pasteall" => self.cmd_paste(true),
                "webfolder_len" => self.cmd_web(true, true),
                "webfolder" => self.cmd_web(false, true),
                "renfolder" => self.dlg.rename_folder = Some(RenameFolderDlg { all_selected: false }),
                "explorer" => {
                    if let Some(t) = self.focused() {
                        let _ = open::that_detached(t.folder());
                    }
                }
                "delete" => self.cmd_delete(),
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Opening another folder from the folder tree happens in the middle of a frame,
    /// after the rows were built: the table must not use the old rows.
    #[test]
    fn open_folder_mid_frame_does_not_panic() {
        let dir = std::env::temp_dir().join("tagrename_test_browse");
        let _ = std::fs::create_dir_all(dir.join("sub"));
        let _ = std::fs::write(dir.join("a.mp3"), b"not really mp3");
        let mut app = App::new(None, Some(std::env::temp_dir().join("tagrename_test_unused.png")));
        app.rebuild_rows();
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(Default::default(), |ui| {
            // as if the folder tree was clicked earlier in this frame
            app.open_folder(dir.clone());
            app.file_list(ui);
        });
        out.textures_delta.clear();
    }

    #[test]
    fn reorder_columns_moves_and_persists() {
        let mut app = App::new(None, Some(std::env::temp_dir().join("tagrename_test_cols.png")));
        app.s.columns = vec!["File name".into(), "Artist".into(), "Title".into(), "Album".into(), "Year".into()];

        // Move "Year" (idx 4) before "Artist" (slot 1)
        assert!(app.move_column("Year", 1));
        assert_eq!(app.s.columns, vec!["File name", "Year", "Artist", "Title", "Album"]);

        // Move "Artist" (idx 2) to the end (slot 5)
        assert!(app.move_column("Artist", 5));
        assert_eq!(app.s.columns, vec!["File name", "Year", "Title", "Album", "Artist"]);

        // No-op when dropping right before/after itself or unknown name
        assert!(!app.move_column("Title", 2));
        assert!(!app.move_column("Title", 3));
        assert!(!app.move_column("Missing", 0));

        // Persists across save/load round-trip
        let tmp = tempfile::tempdir().unwrap();
        let cfg = tmp.path().join("settings.json");
        app.s.save_to(&cfg).unwrap();
        let loaded: crate::settings::Settings = serde_json::from_str(&std::fs::read_to_string(&cfg).unwrap()).unwrap();
        assert_eq!(loaded.columns, app.s.columns);
    }

    #[test]
    fn column_widths_persist_across_sessions() {
        let mut app = App::new(None, Some(std::env::temp_dir().join("tagrename_test_col_widths.png")));
        app.s.columns = vec!["File name".into(), "Year".into(), "Artist".into()];
        app.s.column_widths.insert("File name".into(), 360.0);
        app.s.column_widths.insert("Artist".into(), 225.5);

        let tmp = tempfile::tempdir().unwrap();
        let cfg = tmp.path().join("settings.json");
        app.s.save_to(&cfg).unwrap();

        let loaded: crate::settings::Settings = serde_json::from_str(&std::fs::read_to_string(&cfg).unwrap()).unwrap();
        assert_eq!(loaded.columns, vec!["File name", "Year", "Artist"]);
        assert_eq!(loaded.column_widths.get("File name"), Some(&360.0));
        assert_eq!(loaded.column_widths.get("Artist"), Some(&225.5));
        assert_eq!(default_column_width("Year"), 62.0);
    }
}
