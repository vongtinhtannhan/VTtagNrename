//! Program options, saved as JSON in the user's settings folder.

use crate::text::CaseMode;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct RenameAction {
    #[serde(default)] pub steps: Vec<crate::automation::Step>,
    pub name: String,
    pub file_mask: String,
    pub use_file_mask: bool,
    pub folder_mask: String,
    pub use_folder_mask: bool,
    pub spaces_to_underscores: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub backup_enabled: bool,
    pub backup_dir: String,
    pub backup_days: u32,
    pub backup_mb: u32,
    // General
    pub dont_change_timestamp: bool,
    pub dont_rename_if_exists: bool,
    pub capitalize_symbols: String,
    pub font_size: f32,
    pub start_specific_folder: bool,
    pub start_folder: String,
    pub last_folder: String,
    // File list
    pub autoselect_folder_files: bool,
    pub use_checkboxes: bool,
    pub autoexpand_folders: bool,
    /// 0 = root files only, 1 = all files, 2 = none (selection after opening a folder)
    pub after_open_selection: u8,
    pub use_colors: bool,
    pub show_lines: bool,
    pub color_low_bitrate: bool,
    pub low_bitrate: u32,
    pub color_file: [u8; 3],
    pub color_folder: [u8; 3],
    pub color_no_tag: [u8; 3],
    pub color_low: [u8; 3],
    pub show_id3v1_indicator: bool,
    pub hide_extension: bool,
    pub columns: Vec<String>,
    pub column_widths: BTreeMap<String, f32>,
    pub watch_folder: bool,
    pub search_subfolders: bool,
    pub flat_list: bool,
    pub random_sort: bool,
    pub auto_fit_columns: bool,
    pub second_sort_column: Option<String>,
    // Players
    pub music_player: String,
    // Web import
    pub cover_file_name: String,
    pub review_file_name: String,
    pub cover_search_url: String,
    pub web_track_xx_xx: bool,
    pub web_copy_artist_to_album_artist: bool,
    pub web_action_after: Option<usize>,
    // Playlists
    pub default_playlist_name: String,
    pub extinf: bool,
    pub extinf_mask: String,
    pub full_path_in_playlist: bool,
    pub quick_selected_name: String,
    pub quick_all_name: String,
    pub playlist_folder: String,
    pub show_playlist_message: bool,
    pub utf8_playlists: bool,
    pub quick_case: bool,
    pub quick_case_mode: CaseMode,
    pub quick_spaces_to_underscores: bool,
    // File rename strings
    pub word_replacements: Vec<(String, String)>,
    pub keep_case_words: Vec<String>,
    // Tags
    pub copy_artist_to_album_artist_if_empty: bool,
    pub various_when_compilation: bool,
    pub max_padding_kb: u32,
    pub rewrite_big_padding: bool,
    pub always_copy_artist_to_album_artist: bool,
    pub id3_always_unicode: bool,
    pub id3_ascii: bool,
    pub resize_cover_on_add: bool,
    pub cover_max_dim: u32,
    pub cover_jpeg_quality: u8,
    pub cover_convert_jpeg: bool,
    // Advanced
    pub save_comment_encodedby_on_exit: bool,
    pub saved_comment: String,
    pub saved_encoded_by: String,
    pub dj_editor: bool,
    pub swap_copyright_album_artist: bool,
    pub full_row_select: bool,
    pub reset_web_checks: bool,
    pub show_any_folder_image: bool,
    pub long_name_warning: bool,
    pub mark_cover_front: bool,
    pub trim_year_timestamp: bool,
    pub delete_id3v1_with_id3v2: bool,
    /// 0 leave ID3v1, 1 update if present, 2 always write, 3 remove
    pub id3v1_on_id3v2_save: u8,
    pub id3v1_on_ape_save: u8,
    pub skip_id3v1_comment: bool,
    pub remove_disc_leading_zero: bool,
    pub no_leading_zero_autofill: bool,
    // Masks and history
    pub rename_mask: String,
    pub rename_masks: Vec<String>,
    pub rename_case: bool,
    pub rename_case_mode: CaseMode,
    pub rename_spaces: bool,
    pub parse_mask: String,
    pub parse_masks: Vec<String>,
    pub parse_case: bool,
    pub parse_case_mode: CaseMode,
    pub parse_underscores: bool,
    pub multi_case: bool,
    pub multi_case_mode: CaseMode,
    pub folder_mask: String,
    pub folder_masks: Vec<String>,
    pub folder_case: bool,
    pub folder_case_mode: CaseMode,
    pub folder_spaces: bool,
    pub saved_masks: Vec<String>,
    pub actions: Vec<RenameAction>,
    pub favorites: Vec<String>,
    pub history: Vec<String>,
    pub extra_genres: Vec<String>,
    pub show_folders: bool,
    pub show_options_bar: bool,
    pub show_folder_cover: bool,
    pub show_file_cover: bool,
    /// The right-hand Inspector panel (tags and cover art of the selection).
    pub show_inspector: bool,
    /// Current work mode (what the right-hand panel does).
    pub mode: crate::ui_modes::Mode,
    pub show_filters: bool,
    pub show_actions_bar: bool,
    pub page: u8,
    pub mode_filter: u8,
    pub export_format: u8,
    pub export_fields: Vec<String>,
    pub export_path: String,
    pub dark: bool,
    /// Interface language code: "vi" (default) or "en".
    pub language: String,
    /// Keyboard shortcuts of the original program (Ctrl+S plays files instead of saving).
    pub classic_shortcuts: bool,
    /// "system" | "light" | "dark". Empty in older settings files: taken from `dark`.
    pub theme: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            backup_enabled: true,
            backup_dir: String::new(),
            backup_days: 30,
            backup_mb: 4096,
            dont_change_timestamp: false,
            dont_rename_if_exists: false,
            capitalize_symbols: crate::text::DEFAULT_CAPITALIZE_SYMBOLS.into(),
            font_size: 13.0,
            start_specific_folder: false,
            start_folder: String::new(),
            last_folder: String::new(),
            autoselect_folder_files: true,
            use_checkboxes: false,
            autoexpand_folders: false,
            after_open_selection: 0,
            // Rows are plain by default; the list shows status icons (no tag, low bitrate) instead.
            use_colors: false,
            show_lines: false,
            color_low_bitrate: false,
            low_bitrate: 96,
            color_file: [0xC4, 0xFF, 0xD7],
            color_folder: [0xCC, 0xD8, 0xFF],
            color_no_tag: [0xFF, 0xCD, 0xE7],
            color_low: [0x7A, 0x93, 0xFC],
            show_id3v1_indicator: false,
            hide_extension: false,
            columns: default_columns(),
            column_widths: BTreeMap::new(),
            watch_folder: false, search_subfolders: false,
            flat_list: true,
            random_sort: false,
            auto_fit_columns: false,
            second_sort_column: None,
            music_player: String::new(),
            cover_file_name: "folder".into(),
            review_file_name: "%1 - %2 review".into(),
            cover_search_url: "http://www.google.com/images?hl=&q=%1+%2+cover&tbs=isz:lt,islt:qsvga".into(),
            web_track_xx_xx: true,
            web_copy_artist_to_album_artist: true,
            web_action_after: None,
            default_playlist_name: "list".into(),
            extinf: true,
            extinf_mask: "%1 - %2".into(),
            full_path_in_playlist: false,
            quick_selected_name: "%1 - %2".into(),
            quick_all_name: "%1 - %2".into(),
            playlist_folder: String::new(),
            show_playlist_message: true,
            // UTF-8 so Vietnamese (and any non-Latin-1) names are not turned into '?'.
            utf8_playlists: true,
            quick_case: false,
            quick_case_mode: CaseMode::CapitalizeEachWord,
            quick_spaces_to_underscores: false,
            word_replacements: vec![],
            keep_case_words: [".mp3", ".asf", ".wma", ".ogg", ".flac", ".m4a", ".m4b", ".mp4", ".ape"].iter().map(|s| s.to_string()).collect(),
            copy_artist_to_album_artist_if_empty: false,
            various_when_compilation: false,
            max_padding_kb: 300,
            rewrite_big_padding: true,
            always_copy_artist_to_album_artist: false,
            id3_always_unicode: true,
            id3_ascii: false,
            resize_cover_on_add: false,
            cover_max_dim: 500,
            cover_jpeg_quality: 70,
            cover_convert_jpeg: false,
            save_comment_encodedby_on_exit: false,
            saved_comment: String::new(),
            saved_encoded_by: String::new(),
            dj_editor: false,
            swap_copyright_album_artist: false,
            full_row_select: true,
            reset_web_checks: false,
            show_any_folder_image: false,
            long_name_warning: true,
            mark_cover_front: true,
            trim_year_timestamp: true,
            delete_id3v1_with_id3v2: true,
            id3v1_on_id3v2_save: 1,
            id3v1_on_ape_save: 1,
            skip_id3v1_comment: false,
            remove_disc_leading_zero: false,
            no_leading_zero_autofill: false,
            rename_mask: "%1 - %2".into(),
            rename_masks: vec!["%1 - %2".into(), "%6 - %2".into(), "%6. %1 - %2".into(), "%1 - %3 - %6 - %2".into()],
            rename_case: false,
            rename_case_mode: CaseMode::CapitalizeEachWord,
            rename_spaces: false,
            parse_mask: "%1-%2".into(),
            parse_masks: vec!["%1-%2".into(), "%1 - %2".into(), "%6 %1 - %2".into(), "%6 - %2".into(), "%1 - %3\\%6 - %2".into()],
            parse_case: false,
            parse_case_mode: CaseMode::CapitalizeEachWord,
            parse_underscores: true,
            multi_case: false,
            multi_case_mode: CaseMode::CapitalizeEachWord,
            folder_mask: "%1 - %3".into(),
            folder_masks: vec!["%1 - %3".into(), "%1 - %3 (%4)".into(), "%4 - %3".into()],
            folder_case: false,
            folder_case_mode: CaseMode::CapitalizeEachWord,
            folder_spaces: false,
            saved_masks: vec!["%1 - %2".into(), "%6 - %1 - %2".into(), "%1\\%3\\%6 - %2".into()],
            actions: vec![RenameAction {
                name: "Example Action".into(),
                file_mask: "%6 %2".into(),
                use_file_mask: true, steps: vec![],
                folder_mask: "%1 - %3".into(),
                use_folder_mask: true,
                spaces_to_underscores: false,
            }],
            favorites: vec![],
            history: vec![],
            extra_genres: vec![],
            show_folders: true,
            show_options_bar: true,
            show_folder_cover: true,
            show_file_cover: true,
            show_inspector: true,
            mode: Default::default(),
            show_filters: true,
            show_actions_bar: true,
            page: 0,
            mode_filter: 0,
            export_format: 0,
            export_fields: vec![],
            export_path: String::new(),
            dark: false,
            language: "vi".into(),
            classic_shortcuts: false,
            theme: String::new(),
        }
    }
}

pub fn default_columns() -> Vec<String> {
    ["File name", "Artist", "Title", "Album", "Year", "Track #", "Genre", "Comment", "Bitrate", "Play time", "Size"]
        .iter()
        .map(|s| s.to_string())
        .collect()
}

fn portable_path(dir: &std::path::Path) -> Option<PathBuf> {
    (dir.join("portable.txt").is_file() || dir.join("settings.json").is_file())
        .then(|| dir.join("settings.json"))
}

pub(crate) fn path() -> PathBuf {
    if let Some(p) = std::env::current_exe().ok().and_then(|exe| exe.parent().and_then(portable_path)) {
        return p;
    }
    let base = dirs::config_dir().unwrap_or_else(std::env::temp_dir);
    base.join("TagRenameRebuild").join("settings.json")
}

impl Settings {
    /// The saved settings. When the file is damaged, the readable values are kept and the
    /// second value tells where the old file was copied (or why it could not be kept).
    pub fn load() -> (Settings, Option<Result<PathBuf, String>>) {
        Settings::load_from(&path())
    }
    pub(crate) fn load_from(path: &std::path::Path) -> (Settings, Option<Result<PathBuf, String>>) {
        let data = match std::fs::read(path) {
            Ok(d) => d,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Default::default(),
            Err(e) => return (Settings::default(), Some(Err(e.to_string()))),
        };
        let data = data.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&data);
        if let Ok(s) = serde_json::from_slice(data) {
            return (s, None);
        }
        let bad = path.with_file_name("settings.bad.json");
        let kept = std::fs::copy(path, &bad).map(|_| bad).map_err(|e| e.to_string());
        (Settings::salvage(data).unwrap_or_default(), Some(kept))
    }
    /// Take over every value that can be read on its own.
    fn salvage(data: &[u8]) -> Option<Settings> {
        let saved: serde_json::Map<String, serde_json::Value> = serde_json::from_slice(data).ok()?;
        let mut all = serde_json::to_value(Settings::default()).ok()?;
        for (k, v) in saved {
            let Some(old) = all.get_mut(&k).map(|slot| std::mem::replace(slot, v)) else { continue };
            if serde_json::from_value::<Settings>(all.clone()).is_err() {
                all[&k] = old;
            }
        }
        serde_json::from_value(all).ok()
    }
    pub fn save(&self) -> std::io::Result<()> {
        self.save_to(&path())
    }

    pub(crate) fn save_to(&self, path: &std::path::Path) -> std::io::Result<()> {
        let parent = path.parent().ok_or(std::io::ErrorKind::InvalidInput)?;
        std::fs::create_dir_all(parent)?;
        let temp = tempfile::NamedTempFile::new_in(parent)?;
        serde_json::to_writer_pretty(temp.as_file(), self)?;
        temp.as_file().sync_all()?;
        temp.persist(path)?;
        Ok(())
    }
    pub fn case_rules(&self) -> crate::text::CaseRules {
        crate::text::CaseRules { symbols: self.capitalize_symbols.clone(), keep_case: self.keep_case_words.clone() }
    }
    pub fn save_opts(&self) -> crate::track::SaveOpts {
        crate::track::SaveOpts {
            padding_kb: if self.rewrite_big_padding { self.max_padding_kb.clamp(1, 2000) } else { 64 },
            dont_change_time: self.dont_change_timestamp,
            id3v1_policy: self.id3v1_on_id3v2_save,
            skip_id3v1_comment: self.skip_id3v1_comment,
            artist_to_album_artist_if_empty: self.copy_artist_to_album_artist_if_empty,
            always_artist_to_album_artist: self.always_copy_artist_to_album_artist,
            various_when_compilation: self.various_when_compilation,
            trim_year_timestamp: self.trim_year_timestamp,
            mark_cover_front: self.mark_cover_front,
        }
    }
    /// The theme to use: "system", "light" or "dark".
    pub fn theme_name(&self) -> &str {
        match self.theme.as_str() {
            "light" | "dark" | "system" => &self.theme,
            _ if self.dark => "dark",
            _ => "system",
        }
    }

    pub fn set_theme(&mut self, t: &str) {
        self.theme = t.to_string();
        self.dark = t == "dark";
    }

    pub fn push_history(&mut self, folder: &str) {
        self.history.retain(|h| h != folder);
        self.history.insert(0, folder.to_string());
        self.history.truncate(20);
    }
    pub fn all_genres(&self) -> Vec<String> {
        let mut g: Vec<String> = crate::fields::STANDARD_GENRES.iter().map(|s| s.to_string()).collect();
        g.extend(self.extra_genres.iter().cloned());
        g.sort_by_key(|s| s.to_lowercase());
        g.dedup();
        g
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portable_path_uses_exe_dir_when_marker_exists() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(portable_path(dir.path()), None);

        let marker = dir.path().join("portable.txt");
        std::fs::write(&marker, b"portable").unwrap();
        assert_eq!(portable_path(dir.path()), Some(dir.path().join("settings.json")));
        std::fs::remove_file(&marker).unwrap();

        let local_cfg = dir.path().join("settings.json");
        std::fs::write(&local_cfg, b"{}").unwrap();
        assert_eq!(portable_path(dir.path()), Some(local_cfg));
    }
}
