//! Dialog state and shared widgets. The windows themselves live in dlg_*.rs files.

use crate::fields::{self, Field, Tab};
use crate::settings::{RenameAction, Settings};
use crate::text::CaseMode;
use crate::web;
use eframe::egui::{self, Context, RichText, Ui};
use std::collections::BTreeSet;
use std::sync::mpsc::Receiver;
use crate::i18n::tr;

#[derive(Default)]
pub struct Dialogs {
    pub lrc:Option<crate::lrc::Editor>,
    pub message: Option<String>,
    pub confirm: Option<(String, Confirm)>,
    pub mask_editor: Option<MaskEditor>,
    pub rename_folder: Option<RenameFolderDlg>,
    pub edit_name: Option<(usize, String)>,
    pub find: Option<FindDlg>,
    pub sync: Option<SyncDlg>,
    pub export: Option<ExportDlg>,
    pub options: Option<OptionsDlg>,
    pub actions: Option<ActionsDlg>,
    pub paste: Option<PasteDlg>,
    pub copy_field: Option<(Field, Field, bool)>,
    pub resize: Option<ResizeDlg>,
    pub genres: Option<String>,
    pub web: Option<WebDlg>,
    pub palette: Option<crate::commands::Palette>,
    pub shortcuts: bool,
    pub about: bool,
    /// Asking what to do with unsaved tag edits before the window closes.
    pub closing: bool,
}

#[derive(Clone, PartialEq)]
pub enum Confirm {
    Transfer(std::path::PathBuf,bool),
    DeleteFiles,
    RemoveTags,
    RemoveCovers,
    /// Close the window under the question without saving what was typed there.
    DiscardDialog,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum MaskTarget {
    Rename,
    Parse,
    Folder,
    ActionFile,
    ActionFolder,
}

pub struct MaskEditor {
    pub target: MaskTarget,
    pub mask: String,
    pub selected_saved: Option<usize>,
}

pub struct RenameFolderDlg {
    pub all_selected: bool,
}

pub struct FindDlg {
    pub what: String,
    pub field: Option<Field>,
    pub in_file_name: bool,
    pub match_case: bool,
    pub whole_word: bool,
    pub down: bool,
    pub result: String,
}

pub struct SyncDlg {
    pub mode: u8,
    pub exists: u8,
    pub case: bool,
    pub case_mode: CaseMode,
}

pub struct ExportDlg {
    pub tab: u8,
    pub format: usize,
    pub path: String,
    pub columns: Vec<(String, bool)>,
    pub import_path: String,
    pub import_selected_only: bool,
    pub close_when_done: bool,
    pub result: String,
}

pub struct OptionsDlg {
    pub page: u8,
    pub draft: Settings,
    pub new_repl: (String, String),
    pub new_keep: String,
}

pub struct ActionsDlg {
    pub list: Vec<RenameAction>,
    pub sel: Option<usize>,
}

pub struct PasteDlg {
    pub to_selected: bool,
    pub skip: BTreeSet<Field>,
}

pub struct ResizeDlg {
    pub folders: bool,
    pub max: u32,
    pub quality: u8,
    pub jpeg: bool,
}

pub enum WebMsg {
    Pictures(Result<Vec<crate::provider::Picture>,String>),
    Results(Result<Vec<web::AlbumCandidate>, String>),
    Detail(Result<web::AlbumDetail, String>),
    Cover(String, Result<Vec<u8>, String>),
}

pub struct WebDlg {
    pub consent:bool,
    pub cancel:crate::provider::Cancel,
    pub pair_rev:u64,
    pub pairs:std::collections::HashMap<usize,Option<usize>>,
    pub pictures:Vec<crate::provider::Picture>,
    pub picture:usize,
    pub save_folder:bool,
    pub pending_lengths:bool,
    pub folder_scope: Option<std::path::PathBuf>,
    pub artist: String,
    pub album: String,
    pub year: String,
    pub files: Vec<usize>,
    pub results: Vec<web::AlbumCandidate>,
    pub sel: Option<usize>,
    pub detail: Option<web::AlbumDetail>,
    pub job: Option<Receiver<WebMsg>>,
    pub busy: String,
    pub error: String,
    pub write: BTreeSet<Field>,
    pub write_cover: bool,
    pub cover: Option<Vec<u8>>,
    pub cover_tex: Option<egui::TextureHandle>,
    pub action_after: Option<usize>,
}

pub const WEB_FIELDS: &[Field] = &[
    Field::Title,
    Field::Artist,
    Field::Album,
    Field::Year,
    Field::Track,
    Field::Disc,
    Field::Genre,
    Field::AlbumArtist,
    Field::Label,
    Field::CatalogNr,
    Field::Compilation,
];

pub fn image_from_bytes(data: &[u8]) -> Option<egui::ColorImage> {
    let mut reader=image::ImageReader::new(std::io::Cursor::new(data)).with_guessed_format().ok()?;
    let mut limits=image::Limits::default();
    limits.max_image_width=Some(16384);
    limits.max_image_height=Some(16384);
    limits.max_alloc=Some(128*1024*1024);
    reader.limits(limits);
    let img=reader.decode().ok()?;
    let img = if img.width() > 600 || img.height() > 600 { img.thumbnail(600, 600) } else { img };
    let rgba = img.to_rgba8();
    Some(egui::ColorImage::from_rgba_unmultiplied([rgba.width() as usize, rgba.height() as usize], rgba.as_raw()))
}

pub fn texture_from_bytes(ctx: &Context, name: &str, data: &[u8]) -> Option<egui::TextureHandle> {
    let ci = image_from_bytes(data)?;
    Some(ctx.load_texture(name, ci, egui::TextureOptions::LINEAR))
}

pub fn case_combo(ui: &mut Ui, id: &str, enabled: &mut bool, mode: &mut CaseMode) {
    ui.horizontal(|ui| {
        ui.checkbox(enabled, tr("Case:"));
        ui.add_enabled_ui(*enabled, |ui| {
            egui::ComboBox::from_id_salt(id).width(170.0).selected_text(tr(mode.label())).show_ui(ui, |ui| {
                for m in CaseMode::ALL {
                    ui.selectable_value(mode, m, tr(m.label()));
                }
            });
        });
    });
}

pub fn field_combo(ui: &mut Ui, id: &str, f: &mut Field) {
    egui::ComboBox::from_id_salt(id).width(180.0).selected_text(tr(f.label())).show_ui(ui, |ui| {
        egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
            for &x in fields::ALL {
                ui.selectable_value(f, x, tr(x.label()));
            }
        });
    });
}

/// Filter genres for realtime autocomplete: prefix matches first, then substring matches,
/// supporting Vietnamese accent-free queries via `commands::fold`.
pub fn filter_genres<'a>(query: &str, genres: &'a [String]) -> Vec<&'a String> {
    let q = query.trim();
    if q.is_empty() {
        return genres.iter().collect();
    }
    let qf = crate::commands::fold(q);
    let mut prefix = Vec::new();
    let mut other = Vec::new();
    for g in genres {
        if crate::commands::matches(q, g) {
            if crate::commands::fold(g).starts_with(&qf) {
                prefix.push(g);
            } else {
                other.push(g);
            }
        }
    }
    prefix.extend(other);
    prefix
}

pub fn genre_box(ui: &mut Ui, id: &str, value: &mut String, genres: &[String], width: f32) -> egui::Response {
    let popup_id = ui.make_persistent_id(id).with("suggest");
    let sel_id = popup_id.with("sel");
    let mut open = ui.ctx().data_mut(|d| d.get_temp::<bool>(popup_id).unwrap_or(false));
    let mut sel_idx = ui.ctx().data_mut(|d| d.get_temp::<usize>(sel_id).unwrap_or(0));

    let mut r = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let mut r = ui.add(egui::TextEdit::singleline(value).desired_width((width - 42.0).max(60.0)));
        egui::ComboBox::from_id_salt(id).width(18.0).selected_text("").show_ui(ui, |ui| {
            egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                for g in genres {
                    if ui.selectable_label(value == g, g).clicked() {
                        *value = g.clone();
                        r.mark_changed();
                        open = false;
                    }
                }
            });
        });
        r
    })
    .inner;

    if r.changed() {
        open = true;
        sel_idx = 0;
    } else if r.has_focus() && ui.input(|i| i.key_pressed(egui::Key::ArrowDown)) && !open {
        open = true;
        sel_idx = 0;
    }

    if open {
        let suggestions = filter_genres(value, genres);
        let exact_only = suggestions.len() == 1 && suggestions[0].eq_ignore_ascii_case(value.trim());
        if suggestions.is_empty() || exact_only {
            open = false;
        } else {
            sel_idx = sel_idx.min(suggestions.len() - 1);
            if r.has_focus() || r.lost_focus() {
                if ui.input(|i| i.key_pressed(egui::Key::ArrowDown)) {
                    sel_idx = (sel_idx + 1) % suggestions.len();
                } else if ui.input(|i| i.key_pressed(egui::Key::ArrowUp)) {
                    sel_idx = if sel_idx == 0 { suggestions.len() - 1 } else { sel_idx - 1 };
                } else if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    open = false;
                } else if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    *value = suggestions[sel_idx].clone();
                    r.mark_changed();
                    open = false;
                }
            }
        }

        if open {
            let mut picked: Option<String> = None;
            let area_resp = egui::Area::new(popup_id)
                .order(egui::Order::Foreground)
                .fixed_pos(r.rect.left_bottom() + egui::vec2(0.0, 2.0))
                .show(ui.ctx(), |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                        ui.set_width(r.rect.width().max(180.0));
                        egui::ScrollArea::vertical().id_salt(popup_id).max_height(200.0).show(ui, |ui| {
                            for (idx, g) in suggestions.iter().enumerate() {
                                let item = ui.selectable_label(idx == sel_idx, g.as_str());
                                if item.hovered() {
                                    sel_idx = idx;
                                }
                                if item.clicked() {
                                    picked = Some((*g).clone());
                                }
                            }
                        });
                    });
                });
            if let Some(p) = picked {
                *value = p;
                r.mark_changed();
                open = false;
                r.request_focus();
            } else if !r.has_focus() && ui.input(|i| i.pointer.any_pressed()) {
                let pos = ui.input(|i| i.pointer.interact_pos());
                let inside = pos.is_some_and(|p| r.rect.contains(p) || area_resp.response.rect.contains(p));
                if !inside {
                    open = false;
                }
            } else if !r.has_focus() && !area_resp.response.hovered() && ui.input(|i| i.pointer.any_released()) {
                open = false;
            }
        }
    }

    ui.ctx().data_mut(|d| {
        d.insert_temp(popup_id, open);
        d.insert_temp(sel_id, sel_idx);
    });
    r
}

pub fn field_editor(ui: &mut Ui, f: Field, value: &mut String, genres: &[String], width: f32) -> egui::Response {
    if f.is_flag() {
        let mut b = value == "1";
        let r = ui.checkbox(&mut b, tr(f.label()));
        if r.changed() {
            *value = if b { "1".into() } else { String::new() };
        }
        return r;
    }
    if f == Field::Rating {
        let mut r = value.parse::<u8>().unwrap_or(0);
        let before = r;
        let resp = ui.horizontal(|ui| {
            for n in 1..=5u8 {
                let star = if n <= r { "★" } else { "☆" };
                if ui.add(egui::Button::new(RichText::new(star).size(16.0)).frame(false)).clicked() {
                    r = if r == n { 0 } else { n };
                }
            }
        });
        *value = if r == 0 { String::new() } else { r.to_string() };
        let mut resp = resp.response;
        if before != r {
            resp.mark_changed();
        }
        return resp;
    }
    if f == Field::Genre {
        let id = format!("genre_{:?}", ui.scope_id());
        return genre_box(ui, &id, value, genres, width);
    }
    if f.multiline() {
        return ui.add(egui::TextEdit::multiline(value).desired_width(width).desired_rows(if f == Field::Lyrics { 18 } else { 4 }));
    }
    ui.add(egui::TextEdit::singleline(value).desired_width(width))
}

pub fn tab_names() -> [&'static str; 7] {
    [tr("General"), tr("Additional"), tr("More Additional"), tr("Sorting"), tr("Lyrics"), tr("Art"), tr("Custom fields")]
}

pub fn tab_fields(tab: u8, s: &Settings) -> Vec<Field> {
    let t = match tab {
        0 => Tab::General,
        1 => Tab::Additional,
        2 => Tab::More,
        3 => Tab::Sorting,
        _ => Tab::Lyrics,
    };
    let mut v: Vec<Field> = fields::ALL.iter().copied().filter(|f| f.tab() == t).collect();
    if t == Tab::General {
        // DJ style editor: Label and Remixed by take the place of URL and Encoded by.
        if s.dj_editor {
            for x in v.iter_mut() {
                if *x == Field::Url {
                    *x = Field::Label;
                } else if *x == Field::EncodedBy {
                    *x = Field::RemixedBy;
                }
            }
        }
        if s.swap_copyright_album_artist {
            for x in v.iter_mut() {
                if *x == Field::Copyright {
                    *x = Field::AlbumArtist;
                }
            }
        }
    }
    v
}

/// Keyboard shortcuts for the help window (texts are translated).
pub fn shortcuts(classic: bool) -> Vec<(&'static str, &'static str)> {
    let mut v = vec![
        ("Ctrl+K", tr("Command palette: find any command by name")),
        ("Ctrl+Enter", tr("Apply the current mode (save tags, rename, write)")),
        ("Ctrl+1 … Ctrl+4", tr("Modes: Edit Tags, Rename, Tags from File Name, Album Lookup")),
        ("F5 / Enter", tr("Edit the tags of the selection in the Inspector")),
        ("F4", tr("Switch to rename files mode")),
        ("Shift+F4", tr("Switch to get tags from file name mode")),
        ("F9", tr("Load album titles by track lengths (freedb-style)")),
        ("F10", tr("Load album titles from the Web")),
        ("F2 / F6", tr("Edit file name")),
        ("F7", tr("Rename current folder")),
        ("F8", tr("Show/hide the side panel")),
        ("Ctrl+F8", tr("Show/hide folders tree")),
        ("F11", tr("Tags synchronization wizard")),
        ("F12", tr("Export/Import wizard")),
        ("Ctrl+Y", tr("Redo")),
        ("Ctrl+Z", tr("Undo the last renaming or tag edit")),
        ("Ctrl+A / gray +", tr("Select all files")),
        ("Ctrl+N / gray -", tr("Select no files")),
        ("Ctrl+I", tr("Invert selection")),
        ("Ctrl+O", tr("Open folder")),
        ("Ctrl+L", tr("Go to the address bar")),
        ("Ctrl+R", tr("Refresh file list")),
        ("Ctrl+Alt+R", tr("Refresh folders tree")),
        ("Ctrl+F", tr("Find")),
        ("Ctrl+T", tr("Auto fill track #")),
        ("Del", tr("Delete file(s)")),
        ("Ctrl+Shift+C", tr("Copy tag")),
        ("Ctrl+Shift+V", tr("Paste tag to current file")),
        ("Ctrl+Alt+V", tr("Paste tag to selected files")),
        ("Ctrl+Alt+S", tr("Quick save selected files into playlist")),
        ("Ctrl+Alt+Q", tr("Quick save all files into playlist")),
        ("Ctrl+Alt+P", tr("Play the folder of the current file")),
        ("Ctrl+Alt+O", tr("Program options")),
        ("Alt+0, 2..6", tr("Tag type: All, ID3v2, Wma, Ogg/Flac, Mp4/M4a, APEv2")),
        ("Alt+Up / Alt+Down", tr("Move file up / down")),
        ("Space", tr("Check current file (check boxes mode)")),
        ("Insert", tr("Check file and go to the next one")),
        ("↑ ↓ PgUp PgDn Home End", tr("Move in the file list")),
        ("Shift+↑ ↓ PgUp PgDn Home End", tr("Select a range of files")),
        ("Alt+← / Alt+→", tr("Back / forward to the folders you opened")),
        ("Backspace", tr("Parent folder")),
        ("Ctrl+Space", tr("Listen / pause inside the app")),
        ("Esc", tr("Close the top window, or clear the filter")),
    ];
    if classic {
        v.insert(2, ("Ctrl+P", tr("Play current file")));
        v.insert(3, ("Ctrl+S", tr("Play selected files")));
    } else {
        v.insert(2, ("Ctrl+S", tr("Save / apply (same as Ctrl+Enter)")));
        v.insert(3, ("Ctrl+P", tr("Play selected files")));
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn genre_autocomplete_matches_vietnamese() {
        let genres = Settings::default().all_genres();
        for g in ["Rock Việt", "Nhạc Trịnh", "Trữ Tình", "V-POP"] {
            assert!(genres.iter().any(|x| x == g), "missing genre {g}");
        }
        assert_eq!(filter_genres("nhac trinh", &genres).first().map(|s| s.as_str()), Some("Nhạc Trịnh"));
        assert_eq!(filter_genres("tru tinh", &genres).first().map(|s| s.as_str()), Some("Trữ Tình"));
        assert_eq!(filter_genres("rock viet", &genres).first().map(|s| s.as_str()), Some("Rock Việt"));
        assert_eq!(filter_genres("v-pop", &genres).first().map(|s| s.as_str()), Some("V-POP"));
    }
}
