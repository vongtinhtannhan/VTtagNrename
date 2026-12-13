//! The pages of the Program Options window.

use crate::dialogs::{case_combo, OptionsDlg};
use crate::text;
use eframe::egui::{self, RichText, Ui};
use crate::i18n::{tr, tr_any};

fn color_edit(ui: &mut Ui, label: &str, c: &mut [u8; 3]) {
    ui.horizontal(|ui| {
        let mut col = egui::Color32::from_rgb(c[0], c[1], c[2]);
        if ui.color_edit_button_srgba(&mut col).changed() {
            *c = [col.r(), col.g(), col.b()];
        }
        ui.label(label);
    });
}

fn id3v1_combo(ui: &mut Ui, id: &str, v: &mut u8) {
    let names = [tr("Don't change ID3v1 tag"), tr("Update ID3v1 tag if it exists"), tr("Always write ID3v1 tag"), tr("Remove ID3v1 tag")];
    egui::ComboBox::from_id_salt(id).width(240.0).selected_text(names[(*v as usize).min(3)]).show_ui(ui, |ui| {
        for (k, n) in names.iter().enumerate() {
            ui.selectable_value(v, k as u8, *n);
        }
    });
}

fn list_editor(ui: &mut Ui, id: &str, list: &mut Vec<String>) {
    let mut remove = None;
    egui::ScrollArea::vertical().id_salt(id).max_height(140.0).show(ui, |ui| {
        for (k, w) in list.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(w).desired_width(260.0));
                if ui.small_button(tr("Delete Row")).clicked() {
                    remove = Some(k);
                }
            });
        }
    });
    if let Some(k) = remove {
        list.remove(k);
    }
}

pub fn options_page(ui: &mut Ui, d: &mut OptionsDlg) {
    let s = &mut d.draft;
    match d.page {
        0 => {
            ui.heading(tr("System options"));
            ui.checkbox(&mut s.dont_close_editor_on_error, tr("Don't close tag editor window on error"));
            ui.checkbox(&mut s.dont_change_timestamp, tr("Don't change file timestamp on saving tags"));
            ui.checkbox(&mut s.dont_rename_if_exists, tr("Don't rename file if file with this name already exists"));
            ui.label(RichText::new(tr("(otherwise a number is added: File (1).mp3)")).small());
            ui.add_space(6.0);
            ui.label(tr("Capitalize options (letters after these symbols become capitals):"));
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut s.capitalize_symbols).font(egui::TextStyle::Monospace).desired_width(300.0));
                if ui.button(tr("Restore Defaults")).clicked() {
                    s.capitalize_symbols = text::DEFAULT_CAPITALIZE_SYMBOLS.into();
                }
            });
            ui.horizontal(|ui| {
                ui.label(tr("Interface font size:"));
                ui.add(egui::Slider::new(&mut s.font_size, 10.0..=20.0));
            });
            ui.horizontal(|ui| {
                ui.label(tr("Theme:"));
                let cur = s.theme_name().to_string();
                for (code, label) in [("system", tr("🖥 Follow Windows")), ("light", tr("☀ Light")), ("dark", tr("🌙 Dark"))] {
                    if ui.selectable_label(cur == code, label).clicked() {
                        s.set_theme(code);
                    }
                }
            });
            ui.checkbox(&mut s.classic_shortcuts, tr("Classic shortcuts (Ctrl+S plays files, Ctrl+P plays the current file)"));
            ui.horizontal(|ui| {
                ui.label("Ngôn ngữ / Language:");
                for l in crate::i18n::Lang::ALL {
                    ui.radio_value(&mut s.language, l.code().to_string(), l.native_name());
                }
            });
            ui.heading(tr("Default start folder"));
            ui.radio_value(&mut s.start_specific_folder, false, tr("Folder from previous session"));
            ui.horizontal(|ui| {
                ui.radio_value(&mut s.start_specific_folder, true, tr("Specific folder:"));
                ui.add(egui::TextEdit::singleline(&mut s.start_folder).desired_width(260.0));
                if ui.button("...").clicked() {
                    if let Some(p) = rfd::FileDialog::new().pick_folder() {
                        s.start_folder = p.to_string_lossy().to_string();
                    }
                }
            });
        }
        1 => {
            ui.heading(tr("Files selection"));
            ui.checkbox(&mut s.autoselect_folder_files, tr("Autoselect files when its folder selected"));
            ui.checkbox(&mut s.use_checkboxes, tr("Use check boxes to select files"));
            ui.heading(tr("After open new folder"));
            ui.checkbox(&mut s.autoexpand_folders, tr("Autoexpand all folders (work only if \"Search subfolders\" enabled)"));
            ui.label(tr("Files selection:"));
            ui.radio_value(&mut s.after_open_selection, 0, tr("Select files in the root folder only"));
            ui.radio_value(&mut s.after_open_selection, 1, tr("Select all files"));
            ui.radio_value(&mut s.after_open_selection, 2, tr("Select none files"));
            ui.heading(tr("View"));
            ui.checkbox(&mut s.use_colors, tr("Use colors"));
            color_edit(ui, tr("Files"), &mut s.color_file);
            color_edit(ui, tr("Folders"), &mut s.color_folder);
            color_edit(ui, tr("Files without tag"), &mut s.color_no_tag);
            ui.checkbox(&mut s.watch_folder,tr("Watch current folder"));
            ui.checkbox(&mut s.show_lines, tr("Show lines"));
            ui.horizontal(|ui| {
                ui.checkbox(&mut s.color_low_bitrate, tr("Color files with low bitrate"));
                ui.label(tr("Low bitrate:"));
                ui.add(egui::DragValue::new(&mut s.low_bitrate).range(8..=360));
            });
            color_edit(ui, tr("Low bitrate files"), &mut s.color_low);
            ui.checkbox(&mut s.show_id3v1_indicator, tr("Show ID3v1 tag is not present indicator"));
            ui.checkbox(&mut s.hide_extension, tr("Hide files extension"));
            ui.checkbox(&mut s.auto_fit_columns,tr("Fit columns when opening a folder"));
            ui.checkbox(&mut s.full_row_select, tr("Full row select in files list"));
        }
        2 => {
            ui.label(tr("Check columns that you would like visible in program file list."));
            let mut all = crate::export::all_columns();
            all.extend(["Date modified".to_string(), "Date created".to_string()]);
            let mut new_cols: Vec<String> = s.columns.clone();
            egui::Grid::new("colgrid").num_columns(3).show(ui, |ui| {
                for (k, c) in all.iter().enumerate() {
                    let mut on = new_cols.contains(c);
                    if ui.checkbox(&mut on, tr_any(c.as_str())).changed() {
                        if on {
                            new_cols.push(c.clone());
                        } else {
                            new_cols.retain(|x| x != c);
                        }
                    }
                    if k % 3 == 2 {
                        ui.end_row();
                    }
                }
            });
            if !new_cols.contains(&"File name".to_string()) {
                new_cols.insert(0, "File name".into());
            }
            s.columns = new_cols;
            if ui.button(tr("Restore Defaults")).clicked() {
                s.columns = crate::settings::default_columns();
                s.column_widths.clear();
            }
        }
        3 => {
            ui.label(tr("Select players for your files here (leave blank to use the default player):"));
            ui.horizontal(|ui| {
                ui.label(tr("Music player:"));
                ui.add(egui::TextEdit::singleline(&mut s.music_player).desired_width(320.0));
                if ui.button("...").clicked() {
                    if let Some(p) = rfd::FileDialog::new().add_filter("Programs", &["exe"]).pick_file() {
                        s.music_player = p.to_string_lossy().to_string();
                    }
                }
            });
        }
        4 => {
            ui.heading(tr("Web import"));
            ui.label(tr("Album data comes from MusicBrainz; cover art from the Cover Art Archive."));
            egui::Grid::new("webgrid").show(ui, |ui| {
                ui.label(tr("Cover art file name:"));
                ui.text_edit_singleline(&mut s.cover_file_name);
                ui.end_row();

            });
            ui.label(RichText::new(tr("Variables: %1 - artist, %2 - album, %3 - year, %f - album folder name.")).small());
            ui.heading(tr("Miscellaneous"));
            ui.label(tr("Cover art search URL:"));
            ui.add(egui::TextEdit::singleline(&mut s.cover_search_url).desired_width(f32::INFINITY));
            ui.label(RichText::new(tr("Variables: %1 - artist, %2 - album, %3 - year, %4 - title.")).small());
            ui.checkbox(&mut s.web_track_xx_xx, tr("Save track information from Web sources in xx/xx format"));
            ui.checkbox(&mut s.web_copy_artist_to_album_artist, tr("Copy \"Artist\" data into \"Album Artist\" tag field while importing"));
            ui.checkbox(&mut s.reset_web_checks, tr("Always reset check boxes in album web import window"));
        }
        5 => {
            ui.heading(tr("Options"));
            ui.horizontal(|ui| {
                ui.label(tr("Default playlist name:"));
                ui.text_edit_singleline(&mut s.default_playlist_name);
            });
            ui.checkbox(&mut s.extinf, tr("Add EXTINF information into playlist"));
            ui.horizontal(|ui| {
                ui.label(tr("EXTINF mask:"));
                ui.add_enabled(s.extinf, egui::TextEdit::singleline(&mut s.extinf_mask));
            });
            ui.checkbox(&mut s.full_path_in_playlist, tr("Save full file path into playlist"));
            ui.checkbox(&mut s.utf8_playlists, tr("Save playlists in .m3u8 (UTF8 encoded format)"));
            ui.heading(tr("Quick save playlist"));
            egui::Grid::new("qgrid").show(ui, |ui| {
                ui.label(tr("Selected files playlist name:"));
                ui.text_edit_singleline(&mut s.quick_selected_name);
                ui.end_row();
                ui.label(tr("All files playlist name:"));
                ui.text_edit_singleline(&mut s.quick_all_name);
                ui.end_row();
                ui.label(tr("Playlists folder\n(leave blank to use files folder):"));
                ui.horizontal(|ui| {
                    ui.text_edit_singleline(&mut s.playlist_folder);
                    if ui.button("...").clicked() {
                        if let Some(p) = rfd::FileDialog::new().pick_folder() {
                            s.playlist_folder = p.to_string_lossy().to_string();
                        }
                    }
                });
                ui.end_row();
            });
            ui.label(RichText::new(tr("Possible file name variables: %1 - artist, %2 - album, %3 - year,\n%4 - genre, %f - file folder name, %aa - album artist, plus\nyou can use \"\\\" to create folders.")).small());
            ui.checkbox(&mut s.show_playlist_message, tr("Show save message"));
            case_combo(ui, "q_case", &mut s.quick_case, &mut s.quick_case_mode);
            ui.checkbox(&mut s.quick_spaces_to_underscores, tr("Replace spaces by underscores"));
        }
        6 => {
            ui.heading(tr("Words replacements"));
            ui.label(RichText::new(tr("Replaced automatically while renaming (not case-sensitive).")).small());
            let mut remove = None;
            egui::Grid::new("repl").striped(true).show(ui, |ui| {
                ui.strong(tr("Replace"));
                ui.strong(tr("With"));
                ui.end_row();
                for (k, (a, b)) in s.word_replacements.iter_mut().enumerate() {
                    ui.add(egui::TextEdit::singleline(a).desired_width(170.0));
                    ui.add(egui::TextEdit::singleline(b).desired_width(170.0));
                    if ui.small_button(tr("Delete Row")).clicked() {
                        remove = Some(k);
                    }
                    ui.end_row();
                }
                ui.add(egui::TextEdit::singleline(&mut d.new_repl.0).desired_width(170.0).hint_text(tr("word")));
                ui.add(egui::TextEdit::singleline(&mut d.new_repl.1).desired_width(170.0).hint_text(tr("replacement")));
                if ui.small_button(tr("Add...")).clicked() && !d.new_repl.0.is_empty() {
                    s.word_replacements.push(std::mem::take(&mut d.new_repl));
                }
                ui.end_row();
            });
            if let Some(k) = remove {
                s.word_replacements.remove(k);
            }
            if ui.button(tr("Clear All")).clicked() {
                s.word_replacements.clear();
            }
            ui.heading(tr("Always keep case of these words"));
            ui.label(RichText::new(tr("Works with the \"Capitalize\" case modes.")).small());
            list_editor(ui, "keep", &mut s.keep_case_words);
            ui.horizontal(|ui| {
                ui.text_edit_singleline(&mut d.new_keep);
                if ui.button(tr("Add...")).clicked() && !d.new_keep.is_empty() {
                    s.keep_case_words.push(std::mem::take(&mut d.new_keep));
                }
                if ui.button(tr("Clear All")).clicked() {
                    s.keep_case_words.clear();
                }
            });
        }
        7 => {
            ui.heading(tr("Tags options"));
            ui.checkbox(&mut s.always_copy_artist_to_album_artist, tr("Always copy \"Artist\" data into \"Album Artist\" tag field"));
            ui.checkbox(&mut s.copy_artist_to_album_artist_if_empty, tr("Copy \"Artist\" data into \"Album Artist\" tag field if it is clear"));
            ui.checkbox(&mut s.various_when_compilation, tr("Set \"Album Artist\" to \"Various Artists\" when \"Compilation\" checked"));
            ui.checkbox(&mut s.rewrite_big_padding, tr("Use custom preferred tag padding"));
            ui.horizontal(|ui| {
                ui.label(tr("Preferred padding (KiB)"));
                ui.add(egui::DragValue::new(&mut s.max_padding_kb).range(1..=2000));
            });
            ui.heading(tr("ID3v2 tags options"));
            ui.label(tr("Automatic Unicode encoding. Forced ASCII is unavailable because it can lose characters."));
            ui.label(RichText::new(tr("ID3v2 tags are always written as version 2.3.")).small());
            ui.heading(tr("Tags cover art resizing"));
            ui.checkbox(&mut s.resize_cover_on_add, tr("Resize big cover art when adding it to tags"));
            ui.horizontal(|ui| {
                ui.label(tr("Maximum dimension:"));
                ui.add(egui::DragValue::new(&mut s.cover_max_dim).range(10..=10000));
                ui.label(tr("Jpeg quality:"));
                ui.add(egui::DragValue::new(&mut s.cover_jpeg_quality).range(1..=100));
            });
            ui.checkbox(&mut s.cover_convert_jpeg, tr("Convert files cover art to jpeg"));
        }
        9 => crate::ui_safety::settings_ui(ui,s),
        _ => {
            ui.heading(tr("User interface"));
            ui.checkbox(&mut s.save_comment_encodedby_on_exit, tr("On exit, keep tag editor \"Comment\" and \"Encoded by\" fields"));
            ui.checkbox(&mut s.save_focused_field_on_next, tr("Save \"Tag Editor\" focused field on \"Save and Next\""));
            ui.checkbox(&mut s.dj_editor, tr("DJ style tag editor window (Label and Remixed by on the first tab)"));
            ui.checkbox(&mut s.swap_copyright_album_artist, tr("Exchange \"Copyright\" with \"Album Artist\" tag fields in tag editor"));
            ui.checkbox(&mut s.reset_multi_checks, tr("Always reset check boxes in multi files tag editor window"));
            ui.checkbox(&mut s.show_any_folder_image, tr("Show first existing image in \"Folder cover art\" if folder.jpg does not exists"));
            ui.checkbox(&mut s.long_name_warning, tr("Show warning message about files with names longer than 259 characters"));
            ui.heading(tr("Tags"));
            ui.checkbox(&mut s.mark_cover_front, tr("Mark cover art as \"Cover front\""));
            ui.checkbox(&mut s.trim_year_timestamp, tr("Trim Year frame if it contains a timestamp (yyyy-MM-ddTHH:mm:ss) instead of year"));
            ui.checkbox(&mut s.delete_id3v1_with_id3v2, tr("Delete ID3v1 tag when deleting ID3v2 tag"));
            ui.horizontal(|ui| {
                ui.label(tr("On saving ID3v2 tag:"));
                id3v1_combo(ui, "v1a", &mut s.id3v1_on_id3v2_save);
            });
            ui.checkbox(&mut s.skip_id3v1_comment, tr("Don't update comment field when auto updating ID3v1 tags"));
            ui.heading(tr("Misc"));
            ui.checkbox(&mut s.save_cover_path, tr("Save path when adding cover art in Tag Editor"));
            ui.checkbox(&mut s.remove_disc_leading_zero, tr("Always remove leading zero from disc # value when renaming files and folders"));
            ui.checkbox(&mut s.no_leading_zero_autofill, tr("Don't add leading zero when autofilling track #"));
        }
    }
}
