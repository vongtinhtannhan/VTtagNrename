//! Every command of the program in one list. The menus, the command palette (Ctrl+K)
//! and the "⋯ More" button are built from it, so a command has one label, one shortcut
//! and one place in the menus.

use crate::app::App;
use crate::dialogs::*;
use crate::fields::Field;
use crate::i18n::tr;
use crate::text::{self, TrackFormat};
use crate::ui_modes::Mode;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Menu {
    File,
    Edit,
    View,
    Tags,
    Cover,
    Rename,
    Playlist,
    Tools,
    Help,
}

impl Menu {
    pub const ALL: [Menu; 9] = [Menu::File, Menu::Edit, Menu::View, Menu::Tags, Menu::Cover, Menu::Rename, Menu::Playlist, Menu::Tools, Menu::Help];
    pub fn label(self) -> &'static str {
        match self {
            Menu::File => tr("File"),
            Menu::Edit => tr("Edit"),
            Menu::View => tr("View"),
            Menu::Tags => tr("Tags"),
            Menu::Cover => tr("Cover Art"),
            Menu::Rename => tr("Rename"),
            Menu::Playlist => tr("Playlist"),
            Menu::Tools => tr("Tools"),
            Menu::Help => tr("Help"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cmd {
    // File
    OpenFolder,
    Listen,
    Play,
    PlayFolder,
    CopyToFolder,
    MoveToFolder,
    Delete,
    Options,
    Exit,
    // Edit
    SelectAll,
    SelectNone,
    InvertSelection,
    Find,
    CopyTag,
    PasteTag,
    PasteTagAll,
    MoveUp,
    MoveDown,
    Undo,
    Redo,
    Backups,
    Journal,
    FitColumns,
    // View
    Back,
    Forward,
    ParentFolder,
    RefreshList,
    RefreshTree,
    ExpandFolders,
    CollapseFolders,
    SortByCreation,
    Columns,
    ToggleSidePanel,
    ToggleFolders,
    // Tags
    ModeTags,
    FormatTrack(TrackFormat),
    AutoFillTrack,
    AutoFillEpisode,
    CopyField,
    SwapFields(Field, Field),
    SwapAdvanced,
    TrimTrailing,
    TrimBoth,
    ArtistTool(u8),
    SyncWizard,
    RemoveTags,
    Genres,
    // Cover art
    AddFolderCover,
    ExtractFolderCover,
    DeleteFolderCovers,
    ResizeFileCovers,
    ResizeFolderCovers,
    // Rename
    ModeRename,
    ModeParse,
    RenameFolder,
    EditFileName,
    AnalyzeAudio,
    Lrc,
    LanguageRules,
    FindReplace,
    ManageActions,
    ExtToM4a,
    ExtToM4b,
    // Playlist
    OpenPlaylist,
    SavePlaylistSelected,
    QuickPlaylistSelected,
    SavePlaylistAll,
    QuickPlaylistAll,
    PlaylistOptions,
    // Tools
    ModeAlbum,
    AlbumByLengths,
    ExportImport,
    CheckLibrary,
    FindDuplicates,
    // Help
    Shortcuts,
    Palette,
    Guide,
    About,
}

pub struct CmdInfo {
    pub cmd: Cmd,
    pub menu: Menu,
    pub label: &'static str,
    pub shortcut: &'static str,
    /// Draw a separator in the menu before this item.
    pub sep: bool,
}

fn c(cmd: Cmd, menu: Menu, label: &'static str, shortcut: &'static str) -> CmdInfo {
    CmdInfo { cmd, menu, label, shortcut, sep: false }
}
fn s(cmd: Cmd, menu: Menu, label: &'static str, shortcut: &'static str) -> CmdInfo {
    CmdInfo { cmd, menu, label, shortcut, sep: true }
}

/// All commands in menu order. `classic` = the original program's shortcuts (Ctrl+S plays).
pub fn all(classic: bool) -> Vec<CmdInfo> {
    use Cmd::*;
    use Menu as M;
    let play_sel = if classic { "Ctrl+S" } else { "Ctrl+P" };
    vec![
        c(OpenFolder, M::File, tr("Open Folder..."), "Ctrl+O"),
        s(Listen, M::File, tr("Listen / Pause"), "Ctrl+Space"),
        c(Play, M::File, tr("Play Selected Files"), play_sel),
        c(PlayFolder, M::File, tr("Play Folder"), "Ctrl+Alt+P"),
        s(CopyToFolder, M::File, tr("Copy to Folder..."), ""),
        c(MoveToFolder, M::File, tr("Move to Folder..."), ""),
        c(Delete, M::File, tr("Delete"), "Del"),
        s(Backups, M::File, tr("Restore backups"), ""),
        c(Journal, M::File, tr("Operation log"), ""),
        s(Options, M::File, tr("Options..."), "Ctrl+Alt+O"),
        s(Exit, M::File, tr("Exit"), "Alt+F4"),
        c(Undo, M::Edit, tr("Undo"), "Ctrl+Z"),
        c(Redo, M::Edit, tr("Redo"), "Ctrl+Y"),
        c(FitColumns, M::View, tr("Fit columns now"), ""),
        s(SelectAll, M::Edit, tr("Select All"), "Ctrl+A"),
        c(SelectNone, M::Edit, tr("Select None"), "Ctrl+N"),
        c(InvertSelection, M::Edit, tr("Invert Selection"), "Ctrl+I"),
        s(Find, M::Edit, tr("Find..."), "Ctrl+F"),
        s(CopyTag, M::Edit, tr("Copy Tag"), "Ctrl+Shift+C"),
        c(PasteTag, M::Edit, tr("Paste Tag"), "Ctrl+Shift+V"),
        c(PasteTagAll, M::Edit, tr("Paste Tag to All Selected Files"), "Ctrl+Alt+V"),
        s(MoveUp, M::Edit, tr("Move File Up"), "Alt+Up"),
        c(MoveDown, M::Edit, tr("Move File Down"), "Alt+Down"),
        s(Back, M::View, tr("Back"), "Alt+Left"),
        c(Forward, M::View, tr("Forward"), "Alt+Right"),
        c(ParentFolder, M::View, tr("Parent folder"), "Backspace"),
        s(ToggleSidePanel, M::View, tr("Show/hide the side panel"), "F8"),
        c(ToggleFolders, M::View, tr("Show/hide folders tree"), "Ctrl+F8"),
        s(ExpandFolders, M::View, tr("Expand All Folders"), ""),
        c(CollapseFolders, M::View, tr("Collapse All Folders"), ""),
        s(SortByCreation, M::View, tr("Sort by File Creation Time"), ""),
        c(Columns, M::View, tr("File List Columns..."), ""),
        s(RefreshList, M::View, tr("Refresh File List"), "Ctrl+R"),
        c(RefreshTree, M::View, tr("Refresh Folders Tree"), "Ctrl+Alt+R"),
        c(ModeTags, M::Tags, tr("✎ Edit Tags"), "F5"),
        CmdInfo { sep: true, ..c(FormatTrack(TrackFormat::X), M::Tags, tr("Format Track # to x"), "") },
        c(FormatTrack(TrackFormat::ZeroX), M::Tags, tr("Format Track # to 0x"), ""),
        c(FormatTrack(TrackFormat::ZeroZeroX), M::Tags, tr("Format Track # to 00x"), ""),
        c(FormatTrack(TrackFormat::XxOfXx), M::Tags, tr("Format Track # to xx/xx"), ""),
        c(FormatTrack(TrackFormat::Xx), M::Tags, tr("Format Track # to xx"), ""),
        c(AutoFillTrack, M::Tags, tr("Auto Fill Track #"), "Ctrl+T"),
        c(AutoFillEpisode, M::Tags, tr("Auto Fill Episode #"), ""),
        s(CopyField, M::Tags, tr("Copy Text from One Tag Field to Another..."), ""),
        c(SwapFields(Field::Artist, Field::Title), M::Tags, tr("Swap: Artist <-> Title"), ""),
        c(SwapFields(Field::Artist, Field::Album), M::Tags, tr("Swap: Artist <-> Album"), ""),
        c(SwapFields(Field::Album, Field::Title), M::Tags, tr("Swap: Album <-> Title"), ""),
        c(SwapAdvanced, M::Tags, tr("Swap Tag Fields..."), ""),
        s(TrimTrailing, M::Tags, tr("Remove Trailing Spaces from All Tag Fields"), ""),
        c(TrimBoth, M::Tags, tr("Remove Leading and Trailing Spaces from All Tag Fields"), ""),
        s(ArtistTool(0), M::Tags, tr("Remove Leading \"The\" from Artist Field"), ""),
        c(ArtistTool(1), M::Tags, tr("Format Artist Field from \"Name Surname\" to \"Surname, Name\""), ""),
        c(ArtistTool(2), M::Tags, tr("Format Artist Field from \"Surname, Name\" to \"Name Surname\""), ""),
        c(ArtistTool(3), M::Tags, tr("Format \"The Artist\" to \"Artist, The\""), ""),
        c(ArtistTool(4), M::Tags, tr("Format \"Artist, The\" to \"The Artist\""), ""),
        s(SyncWizard, M::Tags, tr("Mp3 Tag's Synchronization Wizard"), "F11"),
        c(RemoveTags, M::Tags, tr("Remove Tags..."), ""),
        c(Genres, M::Tags, tr("Genre List Editor..."), ""),
        c(AddFolderCover, M::Cover, tr("Add Folder Cover Art to Files Tag"), ""),
        c(ExtractFolderCover, M::Cover, tr("Extract Folder Cover Art from Files Tag"), ""),
        c(DeleteFolderCovers, M::Cover, tr("Delete Folder Cover Art from All Selected Folders"), ""),
        s(ResizeFileCovers, M::Cover, tr("Resize Files Cover Art..."), ""),
        c(ResizeFolderCovers, M::Cover, tr("Resize Folders Cover Art..."), ""),
        c(ModeRename, M::Rename, tr("Ab Rename"), "F4"),
        c(ModeParse, M::Rename, tr("⇢ Tags from File Name"), "Shift+F4"),
        s(EditFileName, M::Rename, tr("Edit File Name"), "F2"),
        c(RenameFolder, M::Rename, tr("Rename Folder"), "F7"),
        s(LanguageRules,M::Rename,tr("Language rules..."),""),
        s(FindReplace,M::Rename,tr("Find and replace..."),""),
        s(ManageActions, M::Rename, tr("Manage Actions..."), ""),
        s(ExtToM4a, M::Rename, tr("Change Files Extension from .mp4 to .m4a"), ""),
        c(ExtToM4b, M::Rename, tr("Change Files Extension from .mp4/.m4a/.m4p to .m4b"), ""),
        c(OpenPlaylist, M::Playlist, tr("Open Playlist..."), ""),
        s(SavePlaylistSelected, M::Playlist, tr("Save Selected Files to Playlist..."), ""),
        c(QuickPlaylistSelected, M::Playlist, tr("Quick Save Playlist (Selected Files)"), "Ctrl+Alt+S"),
        c(SavePlaylistAll, M::Playlist, tr("Save All Files to Playlist..."), ""),
        c(QuickPlaylistAll, M::Playlist, tr("Quick Save Playlist (All Files)"), "Ctrl+Alt+Q"),
        s(PlaylistOptions, M::Playlist, tr("Playlist Configuration..."), ""),
        c(ModeAlbum, M::Tools, tr("🌐 Album Lookup"), "F10"),
        c(AlbumByLengths, M::Tools, tr("Load Album Titles by Track Lengths (freedb-style)"), "F9"),
        s(AnalyzeAudio,M::Tools,tr("Analyze BPM and ReplayGain..."),""),
        s(Lrc,M::Tools,tr("Timed lyrics · LRC"),""),
        s(CheckLibrary,M::Tools,tr("Check library"),""),
        c(FindDuplicates,M::Tools,tr("Find duplicates"),""),
        s(ExportImport, M::Tools, tr("Export/Import Tags"), "F12"),
        c(Palette, M::Help, tr("Command Palette..."), "Ctrl+K"),
        c(Shortcuts, M::Help, tr("Keyboard Shortcuts"), "F1"),
        c(Guide, M::Help, tr("📖 User Guide (HTML)"), ""),
        s(About, M::Help, tr("About..."), ""),
    ]
}

/// The key shown next to a command.
pub(crate) fn shortcut(cmd: Cmd, classic: bool) -> &'static str {
    all(classic).into_iter().find(|c| c.cmd == cmd).map(|c| c.shortcut).unwrap_or("")
}

impl App {
    /// Whether a command can run now (greyed out in menus and the palette otherwise).
    pub fn cmd_enabled(&self, cmd: Cmd) -> bool {
        use Cmd::*;
        let has_files = !self.tracks.is_empty();
        let has_sel = self.focus.is_some() || !self.highlighted.is_empty();
        match cmd {
            CheckLibrary | FindDuplicates=>self.loading.is_none() && (has_files || self.folder.is_dir()),
            Undo => self.can_undo(),
            Redo => self.can_redo(),
            PasteTag | PasteTagAll => self.tag_clip.is_some() && has_sel,
            Listen | Play | PlayFolder | CopyToFolder | MoveToFolder | Delete | CopyTag | MoveUp | MoveDown | FormatTrack(_) | AutoFillTrack | AutoFillEpisode
            | SwapFields(..) | TrimTrailing | TrimBoth | ArtistTool(_) | SyncWizard | RemoveTags | AddFolderCover | ExtractFolderCover | DeleteFolderCovers
            | ResizeFileCovers | ResizeFolderCovers | EditFileName | RenameFolder | ExtToM4a | ExtToM4b | SavePlaylistSelected | QuickPlaylistSelected
            | AlbumByLengths | FindReplace | LanguageRules | Lrc => has_sel,
            AnalyzeAudio=>has_sel && self.loading.is_none(),
            SelectAll | SelectNone | InvertSelection | Find | SavePlaylistAll | QuickPlaylistAll | ExportImport | ExpandFolders | CollapseFolders
            | SortByCreation => has_files,
            Back => !self.nav.back.is_empty(),
            Forward => !self.nav.forward.is_empty(),
            ParentFolder => self.parent_place().is_some(),
            RefreshList => !self.folder.as_os_str().is_empty(),
            _ => true,
        }
    }

    pub fn run_cmd(&mut self, cmd: Cmd, ctx: &eframe::egui::Context) {
        use Cmd::*;
        match cmd {
            OpenFolder => self.cmd_open_folder(),
            Listen => self.cmd_listen(),
            Play => self.cmd_play_selected(),
            PlayFolder => {
                if let Some(f) = self.focused().map(|t| t.folder()) {
                    let files = self.display_files().into_iter().filter(|&i| self.tracks[i].folder() == f).collect();
                    self.play(files);
                }
            }
            CopyToFolder => self.cmd_copy_move(false),
            MoveToFolder => self.cmd_copy_move(true),
            Delete => self.cmd_delete(),
            Options => self.open_options(0),
            Exit => ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Close),
            SelectAll => self.select_all(),
            SelectNone => self.select_none(),
            InvertSelection => self.invert_selection(),
            Find => self.cmd_find(),
            CopyTag => self.copy_tag(),
            PasteTag => self.cmd_paste(false),
            PasteTagAll => self.cmd_paste(true),
            MoveUp => self.move_file(true),
            MoveDown => self.move_file(false),
            Undo => self.queue_history(false),
            Redo => self.queue_history(true),
            Backups => self.open_safety(true),
            Journal => self.open_safety(false),
            FitColumns => self.fit_columns = true,
            Back => self.go_back(),
            Forward => self.go_forward(),
            ParentFolder => self.go_up(),
            OpenPlaylist => self.cmd_open_playlist(),
            RefreshList => self.reload(),
            RefreshTree => self.refresh_tree(),
            ExpandFolders => {
                self.collapsed.clear();
                self.rows_dirty = true;
            }
            CollapseFolders => {
                self.collapsed = self.tracks.iter().map(|t| t.folder()).collect();
                self.rows_dirty = true;
            }
            SortByCreation => {
                // A column key (English), not a label.
                self.sort_col = Some("Date created".into());
                self.sort_asc = true;
                self.manual_order = None;
                self.rows_dirty = true;
            }
            Columns => self.open_options(2),
            ToggleSidePanel => self.s.show_inspector = !self.s.show_inspector,
            ToggleFolders => self.s.show_folders = !self.s.show_folders,
            ModeTags => self.open_tag_editor(),
            FormatTrack(f) => self.format_tracks(f),
            AutoFillTrack => self.auto_fill(Field::Track),
            AutoFillEpisode => self.auto_fill(Field::EpisodeNr),
            CopyField => self.dlg.copy_field = Some((Field::Artist, Field::AlbumArtist, false)),
            SwapFields(a, b) => self.swap_fields(a, b),
            SwapAdvanced => self.dlg.copy_field = Some((Field::Artist, Field::Title, true)),
            TrimTrailing => self.trim_all(false),
            TrimBoth => self.trim_all(true),
            ArtistTool(k) => {
                let f: fn(&str) -> String = match k {
                    0 => text::remove_leading_the,
                    1 => text::name_surname_to_surname_name,
                    2 => text::surname_name_to_name_surname,
                    3 => text::the_to_suffix,
                    _ => text::suffix_to_the,
                };
                self.transform_field(Field::Artist, f);
            }
            SyncWizard => self.cmd_sync(),
            RemoveTags => {
                let n = self.selection_or_focus().len();
                if n > 0 {
                    self.dlg.confirm = Some((crate::i18n::trf("Remove all tags from {} file(s)? This can't be undone.", &[&n]), Confirm::RemoveTags));
                }
            }
            Genres => self.dlg.genres = Some(self.s.extra_genres.join("\n")),
            AddFolderCover => self.add_folder_cover_to_files(),
            ExtractFolderCover => self.extract_folder_cover(),
            DeleteFolderCovers => self.delete_folder_covers(),
            ResizeFileCovers | ResizeFolderCovers => {
                self.dlg.resize = Some(ResizeDlg {
                    folders: cmd == ResizeFolderCovers,
                    max: self.s.cover_max_dim,
                    quality: self.s.cover_jpeg_quality,
                    jpeg: self.s.cover_convert_jpeg,
                })
            }
            ModeRename => self.set_mode(Mode::Rename),
            ModeParse => self.set_mode(Mode::Parse),
            EditFileName => self.cmd_edit_name(),
            RenameFolder => self.dlg.rename_folder = Some(RenameFolderDlg { all_selected: false }),
            AnalyzeAudio=>self.analyze_audio(),
            Lrc => self.open_lrc(),
            LanguageRules => self.language_action(),
            FindReplace => self.find_replace(),
            ManageActions => self.cmd_actions(),
            ExtToM4a => self.change_extension(&["mp4"], "m4a"),
            ExtToM4b => self.change_extension(&["mp4", "m4a", "m4p"], "m4b"),
            SavePlaylistSelected => self.save_playlist_dialog(false),
            QuickPlaylistSelected => self.quick_playlist(false),
            SavePlaylistAll => self.save_playlist_dialog(true),
            QuickPlaylistAll => self.quick_playlist(true),
            PlaylistOptions => self.open_options(5),
            ModeAlbum => self.cmd_web(false, false),
            AlbumByLengths => self.cmd_web(true, false),
            ExportImport => self.open_export(),
            CheckLibrary | FindDuplicates=>self.open_library(cmd==FindDuplicates),
            Shortcuts => self.dlg.shortcuts = true,
            Palette => self.open_palette(),
            Guide => self.open_html_guide(),
            About => self.dlg.about = true,
        }
    }
}

/// Lower-case and drop Vietnamese (and other Latin) accents, so "doi ten" finds "Đổi tên".
pub fn fold(s: &str) -> String {
    const GROUPS: [(&str, char); 7] = [
        ("àáảãạăằắẳẵặâầấẩẫậ", 'a'),
        ("èéẻẽẹêềếểễệë", 'e'),
        ("ìíỉĩịï", 'i'),
        ("òóỏõọôồốổỗộơờớởỡợö", 'o'),
        ("ùúủũụưừứửữựü", 'u'),
        ("ỳýỷỹỵÿ", 'y'),
        ("đ", 'd'),
    ];
    s.to_lowercase()
        .chars()
        // accents written as separate characters (names from macOS)
        .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
        .map(|ch| if ch.is_ascii() { ch } else { GROUPS.iter().find(|(set, _)| set.contains(ch)).map(|(_, b)| *b).unwrap_or(ch) })
        .collect()
}

/// Does every word of the query appear in the text (accent- and case-insensitive)?
pub fn matches(query: &str, text: &str) -> bool {
    let t = fold(text);
    fold(query).split_whitespace().all(|w| t.contains(w))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accent_free_search() {
        assert!(matches("doi ten", "Đổi tên tệp"));
        assert!(matches("SUA the", "Sửa thẻ nhiều tệp"));
        assert!(!matches("xoa", "Đổi tên"));
        assert!(matches("", "anything"));
    }

    #[test]
    fn every_command_once() {
        let list = all(false);
        for (k, a) in list.iter().enumerate() {
            assert!(!list[k + 1..].iter().any(|b| b.cmd == a.cmd), "{:?} listed twice", a.cmd);
        }
    }
}

/// State of the command palette window.
pub struct Palette {
    pub query: String,
    pub sel: usize,
    pub opened: bool,
}

impl App {
    pub fn open_palette(&mut self) {
        self.dlg.palette = Some(Palette { query: String::new(), sel: 0, opened: false });
    }

    /// Ctrl+K: type a few letters of any command (accents optional) and press Enter.
    pub fn dlg_palette(&mut self, ctx: &eframe::egui::Context) {
        use eframe::egui::{self, Key, RichText};
        let Some(mut p) = self.dlg.palette.take() else { return };
        let list: Vec<CmdInfo> = all(self.s.classic_shortcuts)
            .into_iter()
            .filter(|i| matches(&p.query, &format!("{} {} {}", i.label, i.menu.label(), i.shortcut)))
            .collect();
        let (down, up, enter, esc) = ctx.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::NONE, Key::ArrowDown),
                i.consume_key(egui::Modifiers::NONE, Key::ArrowUp),
                i.consume_key(egui::Modifiers::NONE, Key::Enter),
                i.consume_key(egui::Modifiers::NONE, Key::Escape),
            )
        });
        if down && p.sel + 1 < list.len() {
            p.sel += 1;
        }
        if up && p.sel > 0 {
            p.sel -= 1;
        }
        p.sel = p.sel.min(list.len().saturating_sub(1));
        let mut run: Option<Cmd> = None;
        let mut close = esc;
        egui::Window::new(tr("Command Palette"))
            .title_bar(false)
            .anchor(egui::Align2::CENTER_TOP, [0.0, 70.0])
            .resizable(false)
            .min_width(540.0)
            .max_width(540.0)
            .show(ctx, |ui| {
                let pal = crate::theme::pal(ui);
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("🔎").size(16.0).color(pal.accent_fg));
                    let before = p.query.clone();
                    let r = ui.add(egui::TextEdit::singleline(&mut p.query).desired_width(f32::INFINITY).min_size(egui::vec2(0.0, 28.0)).hint_text(tr("Type a command, e.g. \"doi ten\" or \"cover\"…")));
                    if !p.opened {
                        r.request_focus();
                        p.opened = true;
                    }
                    if p.query != before {
                        p.sel = 0;
                    }
                });
                ui.add_space(2.0);
                ui.separator();
                if list.is_empty() {
                    ui.add_space(6.0);
                    ui.label(RichText::new(tr("No matching command.")).color(pal.muted));
                    ui.add_space(6.0);
                }
                egui::ScrollArea::vertical().max_height(380.0).auto_shrink([false, true]).show(ui, |ui| {
                    for (k, i) in list.iter().enumerate() {
                        let enabled = self.cmd_enabled(i.cmd);
                        let text = format!("{}  ·  {}", i.label, i.menu.label());
                        let b = egui::Button::selectable(k == p.sel, text).shortcut_text(i.shortcut).min_size(egui::vec2(ui.available_width(), 26.0));
                        let r = ui.add_enabled(enabled, b);
                        if k == p.sel && (down || up) {
                            r.scroll_to_me(None);
                        }
                        if r.clicked() {
                            run = Some(i.cmd);
                        }
                    }
                });
                ui.separator();
                ui.label(RichText::new(tr("↑ ↓ to choose · Enter to run · Esc to close")).small().color(pal.muted));
            });
        if enter {
            if let Some(i) = list.get(p.sel) {
                if self.cmd_enabled(i.cmd) {
                    run = Some(i.cmd);
                }
            }
        }
        if let Some(c) = run {
            close = true;
            self.run_cmd(c, ctx);
        }
        if !close {
            self.dlg.palette = Some(p);
        }
    }

    /// One command as a menu button (label, shortcut, greyed out when it can't run).
    /// Returns the command when clicked.
    pub fn cmd_menu_item(&self, ui: &mut eframe::egui::Ui, info: &CmdInfo) -> Option<Cmd> {
        let label=match info.cmd {Cmd::Undo=>self.undo_label(false),Cmd::Redo=>self.undo_label(true),_=>info.label.to_owned()};
        let b = eframe::egui::Button::new(label).shortcut_text(info.shortcut);
        if ui.add_enabled(self.cmd_enabled(info.cmd), b).clicked() {
            ui.close();
            return Some(info.cmd);
        }
        None
    }
}
