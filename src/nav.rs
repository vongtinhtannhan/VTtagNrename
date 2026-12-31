//! Moving around: folder history, the clickable path, keys in the file list, keeping the
//! place after a refresh, and Esc for the top dialog.

use crate::app::App;
use crate::dialogs::Confirm;
use crate::i18n::tr;
use eframe::egui::{self, vec2, Key, RichText, Ui};
use std::collections::{BTreeSet, HashSet};
use std::path::{Component, Path, PathBuf};

/// Filter choice that looks at the name and every tag field (except the lyrics).
pub const ANY_FIELD: &str = "Any field";

/// Folders (or playlists) opened before and after the current one.
#[derive(Default)]
pub struct Nav {
    pub back: Vec<PathBuf>,
    pub forward: Vec<PathBuf>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Step {
    Rows(i32),
    Pages(i32),
    First,
    Last,
}

/// What to put back once a refresh has read the same folder again.
pub struct Keep {
    selected: HashSet<PathBuf>,
    focus: Option<PathBuf>,
    folders: HashSet<PathBuf>,
    collapsed: HashSet<PathBuf>,
    offset: f32,
}

/// Each part of a path with the folder it opens. A drive or network share is one part.
pub fn crumbs(path: &Path) -> Vec<(String, PathBuf)> {
    let mut at = PathBuf::new();
    let mut out: Vec<(String, PathBuf)> = vec![];
    for c in path.components() {
        at.push(c.as_os_str());
        match c {
            Component::RootDir if !out.is_empty() => out[0].1 = at.clone(),
            _ => out.push((c.as_os_str().to_string_lossy().into_owned(), at.clone())),
        }
    }
    out
}

/// `path` moved along with a folder that was renamed from `old` to `new`.
pub fn rebase(path: &Path, old: &Path, new: &Path) -> Option<PathBuf> {
    let rest = path.strip_prefix(old).ok()?;
    Some(if rest.as_os_str().is_empty() { new.to_owned() } else { new.join(rest) })
}

impl App {
    /// The folder or playlist now shown.
    pub fn place(&self) -> PathBuf {
        self.playlist.clone().unwrap_or_else(|| self.folder.clone())
    }

    pub fn go_back(&mut self) {
        self.travel(true);
    }
    pub fn go_forward(&mut self) {
        self.travel(false);
    }
    fn travel(&mut self, back: bool) {
        loop {
            let list = if back { &mut self.nav.back } else { &mut self.nav.forward };
            let Some(to) = list.pop() else { return };
            let here = self.place();
            if !to.exists() || to == here {
                continue;
            }
            let moved = self.enter(to.clone());
            match (moved, back) {
                (true, true) => self.nav.forward.push(here),
                (true, false) => self.nav.back.push(here),
                (false, true) => self.nav.back.push(to),
                (false, false) => self.nav.forward.push(to),
            }
            return;
        }
    }

    pub fn parent_place(&self) -> Option<PathBuf> {
        self.place().parent().filter(|p| !p.as_os_str().is_empty()).map(Path::to_path_buf)
    }
    pub fn go_up(&mut self) {
        if let Some(p) = self.parent_place() {
            self.open_folder(p);
        }
    }

    /// The names as they are on the disk, so a typed path matches the folder tree.
    pub(crate) fn on_disk(&mut self, path: &Path) -> PathBuf {
        #[cfg(windows)]
        if let Some(Component::Prefix(p)) = path.components().next() {
            if matches!(p.kind(), std::path::Prefix::Disk(_)) && path.is_absolute() {
                let mut at = PathBuf::from(format!("{}\\", p.as_os_str().to_string_lossy().to_uppercase()));
                for c in path.components().skip(2) {
                    let want = c.as_os_str().to_string_lossy().to_lowercase();
                    let found = self.children_of(&at).into_iter().find(|d| d.file_name().is_some_and(|n| n.to_string_lossy().to_lowercase() == want));
                    at = found.unwrap_or_else(|| at.join(c));
                }
                return at;
            }
        }
        path.to_owned()
    }

    /// The path as buttons, one for each folder. A click on the free space lets the user type.
    pub fn address_bar(&mut self, ui: &mut Ui) {
        let ask = std::mem::take(&mut self.focus_address);
        self.editing_address |= ask;
        let size = vec2(ui.available_width().max(120.0), 28.0);
        let parts = crumbs(&self.folder);
        if self.editing_address || parts.is_empty() {
            let r = ui.add(egui::TextEdit::singleline(&mut self.address).desired_width(size.x).min_size(vec2(0.0, size.y)).hint_text(tr("Type or paste a folder path")));
            if ask {
                r.request_focus();
                select_all(ui.ctx(), r.id, self.address.chars().count());
            }
            if r.lost_focus() {
                if ui.input(|i| i.key_pressed(Key::Enter)) {
                    self.open_folder(PathBuf::from(self.address.trim().trim_matches('"')));
                }
                self.address = self.place().to_string_lossy().to_string();
                self.editing_address = false;
            }
            return;
        }
        let pal = crate::theme::pal(ui);
        let (rect, free) = ui.allocate_exact_size(size, egui::Sense::click());
        let line = if free.hovered() { pal.accent } else { pal.border };
        ui.painter().rect(rect, 6.0, pal.surface, egui::Stroke::new(1.0, line), egui::StrokeKind::Inside);
        let free = free.on_hover_cursor(egui::CursorIcon::Text).on_hover_text(tr("Click to type a path (Ctrl+L)"));

        // Keep the end of the path: it says where you are.
        let font = egui::TextStyle::Button.resolve(ui.style());
        let width = |s: &str| ui.painter().layout_no_wrap(s.to_string(), font.clone(), pal.muted).size().x + 26.0;
        let list = self.playlist.as_ref().and_then(|p| p.file_name()).map(|n| format!("♫ {}", n.to_string_lossy()));
        let mut room = rect.width() - 50.0 - list.as_deref().map_or(0.0, width);
        let mut first = parts.len() - 1;
        room -= width(&parts[first].0);
        while first > 0 && room >= width(&parts[first - 1].0) {
            first -= 1;
            room -= width(&parts[first].0);
        }
        let mut open = None;
        let mut bar = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(vec2(6.0, 2.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
        bar.spacing_mut().item_spacing.x = 2.0;
        bar.spacing_mut().button_padding = vec2(4.0, 2.0);
        if first > 0 {
            let more = egui::Button::new("…").frame_when_inactive(false);
            egui::containers::menu::MenuButton::from_button(more).ui(&mut bar, |ui| {
                for (name, path) in parts[..first].iter().rev() {
                    if ui.button(name).clicked() {
                        open = Some(path.clone());
                        ui.close();
                    }
                }
            });
        }
        for (k, (name, path)) in parts.iter().enumerate().skip(first) {
            if k > 0 {
                bar.label(RichText::new("›").color(pal.muted));
            }
            let here = k + 1 == parts.len() && list.is_none();
            let text = if here { RichText::new(name).strong().color(pal.accent_fg) } else { RichText::new(name) };
            let r = bar.add(egui::Button::new(text).frame_when_inactive(false).truncate()).on_hover_text(path.to_string_lossy());
            if r.clicked() {
                if here {
                    self.focus_address = true;
                } else {
                    open = Some(path.clone());
                }
            }
        }
        if let Some(name) = list {
            bar.label(RichText::new("›").color(pal.muted));
            bar.add(egui::Label::new(RichText::new(name).strong().color(pal.accent_fg)).truncate());
        }
        if free.clicked() {
            self.focus_address = true;
        }
        if let Some(p) = open {
            self.open_folder(p);
        }
    }

    // ---------- the file list ----------

    /// Move in the file list. With `extend` the rows from the anchor to the new one are selected.
    pub fn move_row(&mut self, step: Step, extend: bool) -> bool {
        // Files in a collapsed folder have no row.
        let rows: Vec<usize> = self.display_files().into_iter().filter(|&i| !self.in_collapsed_folder(i)).collect();
        let Some(last) = rows.len().checked_sub(1) else { return false };
        let at = |i: Option<usize>| i.and_then(|i| rows.iter().position(|&x| x == i));
        let here = at(self.focus);
        let by = |n: i32| match here {
            Some(p) => (p as i64 + i64::from(n)).clamp(0, last as i64) as usize,
            None if n < 0 => last,
            None => 0,
        };
        let to = match step {
            Step::Rows(n) => by(n),
            Step::Pages(n) => by(n * self.page_rows.max(1) as i32),
            Step::First => 0,
            Step::Last => last,
        };
        if extend {
            let from = at(self.anchor).or(here).unwrap_or(to);
            self.anchor = Some(rows[from]);
            let range = &rows[from.min(to)..=from.max(to)];
            if self.s.use_checkboxes {
                self.highlighted.extend(range);
            } else {
                self.highlighted = range.iter().copied().collect();
            }
        } else {
            self.anchor = Some(rows[to]);
            if !self.s.use_checkboxes {
                self.highlighted = BTreeSet::from([rows[to]]);
            }
        }
        self.focus = Some(rows[to]);
        self.scroll_to_focus = true;
        Some(to) != here
    }

    pub(crate) fn keep_view(&self) -> Keep {
        let path = |i: &usize| self.tracks.get(*i).map(|t| t.path.clone());
        Keep {
            selected: self.highlighted.iter().filter_map(path).collect(),
            focus: self.focus.as_ref().and_then(path),
            folders: self.tracks.iter().map(|t| t.folder()).collect(),
            collapsed: self.collapsed.clone(),
            offset: self.table_offset,
        }
    }
    pub(crate) fn restore_view(&mut self, k: Keep) {
        let rows = || self.tracks.iter().enumerate();
        self.highlighted = rows().filter(|(_, t)| k.selected.contains(&t.path)).map(|(i, _)| i).collect();
        self.focus = rows().find(|(_, t)| Some(&t.path) == k.focus.as_ref()).map(|(i, _)| i);
        self.anchor = self.focus;
        // Folders that were listed before stay open or closed; new ones follow the options.
        self.collapsed.retain(|f| !k.folders.contains(f));
        self.collapsed.extend(k.collapsed);
        self.restore_offset = Some(k.offset);
        self.rows_dirty = true;
    }

    // ---------- Esc ----------

    /// Close the top dialog. One that holds changes asks first. False when none is open.
    pub fn escape(&mut self) -> bool {
        let d = &self.dlg;
        let covered = d.message.is_some() || d.closing || d.confirm.is_some() || d.palette.is_some() || d.shortcuts || d.about;
        let changed = !covered
            && match self.top_editor() {
                Some(Editor::Genres) => d.genres.as_deref().is_some_and(|g| g != self.s.extra_genres.join("\n")),
                Some(Editor::Actions) => d.actions.as_ref().is_some_and(|x| !same(&x.list, &self.s.actions)),
                Some(Editor::Options) => d.options.as_ref().is_some_and(|x| !same(&x.draft, &self.s)),
                Some(Editor::Lrc) => d.lrc.as_ref().is_some_and(|x| x.dirty),
                None => false,
            };
        if changed {
            self.dlg.confirm = Some((tr("Discard the changes in this window?").into(), Confirm::DiscardDialog));
            return true;
        }
        self.close_top()
    }

    /// The answer to the question asked by `escape`.
    pub fn discard_dialog(&mut self) {
        self.close_top();
    }

    /// The window that takes text, when it is the top one.
    fn top_editor(&self) -> Option<Editor> {
        let d = &self.dlg;
        if d.genres.is_some() {
            Some(Editor::Genres)
        } else if d.resize.is_some() || d.copy_field.is_some() || d.paste.is_some() || d.mask_editor.is_some() {
            None
        } else if d.actions.is_some() {
            Some(Editor::Actions)
        } else if d.options.is_some() {
            Some(Editor::Options)
        } else if d.export.is_some() || d.sync.is_some() || d.find.is_some() || d.edit_name.is_some() || d.rename_folder.is_some() {
            None
        } else {
            d.lrc.is_some().then_some(Editor::Lrc)
        }
    }

    /// Topmost first: the reverse of the drawing order in `show_dialogs` and `draw`.
    fn close_top(&mut self) -> bool {
        let d = &mut self.dlg;
        if d.message.take().is_some() || std::mem::take(&mut d.closing) || d.confirm.take().is_some() || d.palette.take().is_some() {
            return true;
        }
        if std::mem::take(&mut d.about) || std::mem::take(&mut d.shortcuts) {
            return true;
        }
        if d.genres.take().is_some()
            || d.resize.take().is_some()
            || d.copy_field.take().is_some()
            || d.paste.take().is_some()
            || d.mask_editor.take().is_some()
            || d.actions.take().is_some()
            || d.options.take().is_some()
            || d.export.take().is_some()
            || d.sync.take().is_some()
            || d.find.take().is_some()
            || d.edit_name.take().is_some()
            || d.rename_folder.take().is_some()
            || d.lrc.take().is_some()
        {
            return true;
        }
        if self.analysis.take().is_some() {
            return true;
        }
        // These have a second page: go back to the first one.
        if let Some(b) = &mut self.safety.dialog {
            if !b.back() {
                self.safety.dialog = None;
            }
            return true;
        }
        // These two go back to the window they came from.
        if let Some(p) = self.action_plan.take() {
            self.dlg.actions = p.editor;
            return true;
        }
        if let Some(p) = self.review.take() {
            self.dlg.export = p.import;
            return true;
        }
        if self.library.as_mut().is_some_and(|l| l.back()) {
            return true;
        }
        self.library.take().is_some()
    }
}

fn select_all(ctx: &egui::Context, id: egui::Id, len: usize) {
    use egui::text::{CCursor, CCursorRange};
    let mut state = egui::TextEdit::load_state(ctx, id).unwrap_or_default();
    state.cursor.set_char_range(Some(CCursorRange::two(CCursor::new(0), CCursor::new(len))));
    state.store(ctx, id);
}

enum Editor {
    Genres,
    Actions,
    Options,
    Lrc,
}

/// Settings have no `==`; compare what would be saved.
fn same<T: serde::Serialize>(a: &T, b: &T) -> bool {
    serde_json::to_value(a).ok() == serde_json::to_value(b).ok()
}
