//! Tests for the navigation (D…) and feature (T…) parts of docs/ky-thuat/ra-soat-2026-12-31.md.
use crate::{
    app::*,
    fields::Field,
    nav,
    regression::{app_for, fixture},
    track::Track,
};
use eframe::egui::{self, Event, Key, Modifiers};
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

const NONE: Modifiers = Modifiers::NONE;
const SHIFT: Modifiers = Modifiers::SHIFT;
const ALT: Modifiers = Modifiers::ALT;

fn bare(n: usize) -> App {
    let mut a = app_for(&[]);
    a.folder = Path::new("C:\\m").into();
    a.tracks = (0..n)
        .map(|i| Track { path: a.folder.join(format!("f{i}.mp3")), has_tag: true, readable: true, ..Default::default() })
        .collect();
    a.rows_dirty = true;
    a.rebuild_rows();
    a
}
fn key(a: &mut App, key: Key, modifiers: Modifiers) {
    let input = egui::RawInput {
        events: vec![Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }],
        ..Default::default()
    };
    egui::Context::default().run_ui(input, |ui| a.handle_keys(ui.ctx())).textures_delta.clear();
}
fn load(a: &mut App) {
    for _ in 0..500 {
        a.poll_loading();
        if a.loading.is_none() {
            a.rebuild_rows();
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("reading the folder took too long");
}
fn sel(a: &App) -> Vec<usize> {
    a.highlighted.iter().copied().collect()
}

#[test]
fn d01_back_and_forward() {
    let d = tempfile::tempdir().unwrap();
    let [x, y, z] = ["x", "y", "z"].map(|n| d.path().join(n));
    let mut a = app_for(&[]);
    a.folder = PathBuf::new();
    for p in [&x, &y, &z] {
        fs::create_dir(p).unwrap();
        a.open_folder(p.clone());
        load(&mut a);
    }
    key(&mut a, Key::ArrowLeft, ALT);
    assert_eq!(a.folder, y);
    // Unsaved edits block the move and must not lose the place in the history.
    load(&mut a);
    a.insp.built = true;
    a.insp.dirty.insert(Field::Title);
    key(&mut a, Key::ArrowLeft, ALT);
    assert_eq!(a.folder, y);
    a.dlg.message = None;
    a.insp.clear();
    key(&mut a, Key::ArrowLeft, ALT);
    assert_eq!(a.folder, x);
    key(&mut a, Key::ArrowLeft, ALT);
    assert_eq!(a.folder, x, "nothing before the first folder");
    // A folder that is gone is skipped.
    fs::remove_dir(&y).unwrap();
    key(&mut a, Key::ArrowRight, ALT);
    assert_eq!(a.folder, z);
    key(&mut a, Key::ArrowLeft, ALT);
    assert_eq!(a.folder, x);
    // Opening something new drops the forward list.
    a.open_folder(d.path().into());
    assert!(a.nav.forward.is_empty());
}

#[test]
#[cfg(windows)]
fn d02_path_is_split_into_clickable_parts() {
    let parts = |p: &str| nav::crumbs(Path::new(p)).into_iter().map(|(n, p)| (n, p.display().to_string())).collect::<Vec<_>>();
    let s = |a: &str, b: &str| (a.to_string(), b.to_string());
    assert_eq!(parts("D:\\Nhạc\\Sky"), vec![s("D:", "D:\\"), s("Nhạc", "D:\\Nhạc"), s("Sky", "D:\\Nhạc\\Sky")]);
    assert_eq!(parts("\\\\nas\\music\\A"), vec![s("\\\\nas\\music", "\\\\nas\\music\\"), s("A", "\\\\nas\\music\\A")]);
    assert!(parts("").is_empty());
}

#[test]
fn d03_backspace_opens_the_parent() {
    let d = tempfile::tempdir().unwrap();
    let sub = d.path().join("sub");
    fs::create_dir(&sub).unwrap();
    let mut a = app_for(&[]);
    a.open_folder(sub);
    load(&mut a);
    key(&mut a, Key::Backspace, NONE);
    assert_eq!(a.folder, d.path());
}

#[test]
fn d04_list_keys_move_and_extend() {
    let mut a = bare(30);
    a.page_rows = 10;
    key(&mut a, Key::Home, NONE);
    assert_eq!((a.focus, sel(&a)), (Some(0), vec![0]));
    key(&mut a, Key::PageDown, NONE);
    assert_eq!(a.focus, Some(10));
    key(&mut a, Key::ArrowDown, SHIFT);
    key(&mut a, Key::ArrowDown, SHIFT);
    assert_eq!((a.focus, sel(&a)), (Some(12), vec![10, 11, 12]));
    // Back over the start: the range turns around the same row.
    key(&mut a, Key::PageUp, SHIFT);
    assert_eq!((a.focus, sel(&a)), (Some(2), (2..=10).collect()));
    key(&mut a, Key::End, SHIFT);
    assert_eq!(sel(&a), (10..30).collect::<Vec<_>>());
    key(&mut a, Key::End, NONE);
    assert_eq!(sel(&a), vec![29]);
    key(&mut a, Key::PageDown, NONE);
    assert_eq!(a.focus, Some(29), "stays on the last row");
    // With check boxes moving never changes the ticks; Shift adds the range.
    a.s.use_checkboxes = true;
    key(&mut a, Key::Home, NONE);
    assert_eq!((a.focus, sel(&a)), (Some(0), vec![29]));
    key(&mut a, Key::ArrowDown, SHIFT);
    assert_eq!(sel(&a), vec![0, 1, 29]);
}

#[test]
fn d04_shift_selection_skips_collapsed_folders() {
    let mut a = bare(3);
    a.s.search_subfolders = true;
    a.s.flat_list = false;
    for (i, dir) in ["a", "b", "c"].iter().enumerate() {
        a.tracks[i].path = Path::new("C:\\m").join(dir).join("x.mp3");
    }
    a.collapsed.insert("C:\\m\\b".into());
    a.rebuild_rows();
    key(&mut a, Key::Home, NONE);
    key(&mut a, Key::ArrowDown, SHIFT);
    assert_eq!((a.focus, sel(&a)), (Some(2), vec![0, 2]));
}

#[test]
fn d05_filter_ignores_accents_and_looks_everywhere() {
    let mut a = bare(3);
    a.tracks[0].set(Field::Artist, "Sơn Tùng M-TP".into());
    a.tracks[0].set(Field::Album, "Sky Tour".into());
    // The same letters written with separate accents (macOS file names).
    a.tracks[1].set(Field::Title, "So\u{31b}n Tu\u{300}ng".into());
    a.tracks[2].path = Path::new("C:\\m\\Đường về.mp3").into();
    let mut shown = |field: &str, text: &str| {
        a.filter_field = field.into();
        a.filter_text = text.into();
        a.apply_filter();
        a.display_files()
    };
    assert_eq!(shown(nav::ANY_FIELD, "son tung"), vec![0, 1]);
    assert_eq!(shown(nav::ANY_FIELD, "tung SKY"), vec![0], "words may be in different fields");
    assert_eq!(shown(nav::ANY_FIELD, "duong"), vec![2]);
    assert_eq!(shown(nav::ANY_FIELD, "sơn*tp"), vec![0], "wildcards match a whole value");
    assert_eq!(shown("Title", "son"), vec![1]);
    assert_eq!(shown("Title", "s?n*"), vec![1]);
    assert_eq!(shown(nav::ANY_FIELD, ""), vec![0, 1, 2]);
    assert_eq!(app_for(&[]).filter_field, nav::ANY_FIELD);
}

#[test]
fn d06_opening_a_folder_shows_it_in_the_tree() {
    let d = tempfile::tempdir().unwrap();
    let sub = d.path().join("Nhạc");
    fs::create_dir(&sub).unwrap();
    let mut a = app_for(&[]);
    a.scroll_tree = false;
    // Typed with other capitals: the tree must still find it.
    a.open_folder(d.path().join(if cfg!(windows) { "nHẠC" } else { "Nhạc" }));
    assert_eq!(a.folder.file_name().unwrap(), "Nhạc");
    assert!(a.scroll_tree && a.tree_open.contains(d.path()));
}

#[test]
fn d07_refresh_keeps_selection_focus_and_folding() {
    let d = tempfile::tempdir().unwrap();
    for (dir, name) in [("a", "1"), ("a", "2"), ("b", "3")] {
        fixture(&d.path().join(dir), name, "mp3");
    }
    let mut a = app_for(&[]);
    a.s.search_subfolders = true;
    a.s.flat_list = false;
    a.s.autoexpand_folders = true;
    a.open_folder(d.path().into());
    load(&mut a);
    a.highlighted = BTreeSet::from([0, 2]);
    a.focus = Some(2);
    a.anchor = Some(2);
    a.table_offset = 40.0;
    a.collapsed.insert(d.path().join("a"));
    fixture(&d.path().join("a"), "0", "mp3");
    a.reload();
    load(&mut a);
    let names = |a: &App| a.highlighted.iter().map(|&i| a.tracks[i].stem()).collect::<Vec<_>>();
    assert_eq!((names(&a), a.focus), (vec!["1".into(), "3".into()], Some(3)));
    assert!(a.collapsed.contains(&d.path().join("a")) && a.restore_offset == Some(40.0));
    // Another folder starts clean.
    a.open_folder(d.path().join("b"));
    load(&mut a);
    assert!(a.highlighted.is_empty() && a.focus.is_none());
}

#[test]
fn d08_escape_closes_the_top_dialog_and_asks_about_changes() {
    let mut a = bare(1);
    a.focus = Some(0);
    let esc = |a: &mut App| key(a, Key::Escape, NONE);
    a.open_options(0);
    a.dlg.message = Some("on top".into());
    esc(&mut a);
    assert!(a.dlg.message.is_none() && a.dlg.options.is_some(), "one window at a time");
    esc(&mut a);
    assert!(a.dlg.options.is_none());
    // Changed settings: ask, and "no" keeps them.
    a.open_options(0);
    a.dlg.options.as_mut().unwrap().draft.low_bitrate += 1;
    esc(&mut a);
    assert!(a.dlg.confirm.is_some() && a.dlg.options.is_some());
    esc(&mut a);
    assert!(a.dlg.confirm.is_none() && a.dlg.options.is_some());
    a.discard_dialog();
    assert!(a.dlg.options.is_none());
    // The same for the other windows that hold typed text.
    a.cmd_actions();
    a.dlg.actions.as_mut().unwrap().list.clear();
    a.dlg.genres = Some("Bolero".into());
    a.open_lrc();
    a.dlg.lrc.as_mut().unwrap().dirty = true;
    for _ in 0..3 {
        esc(&mut a);
        assert!(a.dlg.confirm.take().is_some());
        a.discard_dialog();
    }
    assert!(!a.any_dialog());
    // Windows that do not block the list, and the question on exit.
    a.dlg.shortcuts = true;
    a.cmd_find();
    a.dlg.closing = true;
    for left in [2, 1, 0] {
        esc(&mut a);
        assert_eq!(a.dlg.closing as u8 + a.dlg.find.is_some() as u8 + a.dlg.shortcuts as u8, left);
    }
}

#[test]
fn t01_folder_rename_can_be_undone_and_redone() {
    let d = tempfile::tempdir().unwrap();
    let (old, new) = (d.path().join("Cũ"), d.path().join("Mới"));
    let p = fixture(&old, "x", "mp3");
    let mut a = app_for(std::slice::from_ref(&p));
    a.folder = old.clone();
    a.tracks[0].set(Field::Album, "Mới".into());
    a.rename_one(0, "y").unwrap();
    assert!(a.rename_folders(&[0], "%3", None, false).is_empty());
    assert_eq!((a.folder.clone(), a.tracks[0].path.clone()), (new.clone(), new.join("y.mp3")));
    a.undo_last();
    assert_eq!((a.folder.clone(), a.tracks[0].path.clone()), (old.clone(), old.join("y.mp3")));
    assert!(old.is_dir() && !new.exists(), "{:?}", a.dlg.message);
    a.undo_last();
    assert!(old.join("x.mp3").exists(), "{:?}", a.dlg.message);
    a.redo_last();
    a.redo_last();
    assert!(new.join("y.mp3").exists() && !old.exists(), "{:?}", a.dlg.message);
    assert_eq!((a.folder.clone(), a.tracks[0].path.clone()), (new.clone(), new.join("y.mp3")));
    // The old name was taken meanwhile: nothing is overwritten and undo can be tried again.
    fs::create_dir(&old).unwrap();
    a.undo_last();
    assert!(a.dlg.message.take().is_some() && new.join("y.mp3").exists() && a.can_undo());
    fs::remove_dir(&old).unwrap();
    a.undo_last();
    assert!(old.join("y.mp3").exists());
}

#[test]
fn t01_nested_folders_and_back_to_the_first_name() {
    let d = tempfile::tempdir().unwrap();
    let at = |s: &str| d.path().join(s.replace('/', std::path::MAIN_SEPARATOR_STR));
    let paths = [fixture(&at("p"), "a", "mp3"), fixture(&at("p/q"), "b", "mp3")];
    let mut a = app_for(&paths);
    a.folder = d.path().into();
    a.tracks[0].set(Field::Album, "P2".into());
    a.tracks[1].set(Field::Album, "Q2".into());
    assert!(a.rename_folders(&[0, 1], "%3", None, false).is_empty());
    assert!(at("P2/Q2/b.mp3").exists());
    a.undo_last();
    assert!(at("p/q/b.mp3").exists() && !at("P2").exists(), "one command is one step: {:?}", a.dlg.message);
    a.redo_last();
    assert!(at("P2/Q2/b.mp3").exists(), "{:?}", a.dlg.message);
    // A → B → A, then undo both.
    for name in ["P3", "P2"] {
        a.tracks[0].set(Field::Album, name.into());
        assert!(a.rename_folders(&[0], "%3", None, false).is_empty());
    }
    a.undo_last();
    assert!(at("P3/a.mp3").exists(), "{:?}", a.dlg.message);
    a.undo_last();
    assert!(at("P2/a.mp3").exists(), "{:?}", a.dlg.message);
    a.undo_last();
    assert!(at("p/q/b.mp3").exists(), "{:?}", a.dlg.message);
}

fn titled(dir: &Path, names: &[(&str, &str)]) -> App {
    let paths: Vec<_> = names
        .iter()
        .map(|(n, _)| {
            let p = dir.join(format!("{n}.mp3"));
            fs::write(&p, n).unwrap();
            p
        })
        .collect();
    let mut a = app_for(&paths);
    a.folder = dir.into();
    for (t, (_, title)) in a.tracks.iter_mut().zip(names) {
        t.has_tag = true;
        t.set(Field::Title, title.to_string());
    }
    a
}
fn text(dir: &Path, name: &str) -> String {
    fs::read_to_string(dir.join(format!("{name}.mp3"))).unwrap_or_default()
}

#[test]
fn t02_files_can_trade_names() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    // a swap, a ring of three and a chain in one command
    let names = [("a", "b"), ("b", "a"), ("1", "2"), ("2", "3"), ("3", "1"), ("x", "y"), ("y", "z")];
    let mut a = titled(p, &names);
    let all: Vec<_> = (0..names.len()).collect();
    let plan = a.rename_plan(&all, "%2", None, false);
    a.do_rename(plan);
    assert!(a.dlg.message.is_none(), "{:?}", a.dlg.message);
    for (i, (old, new)) in names.iter().enumerate() {
        assert_eq!(text(p, new), *old);
        assert_eq!(a.tracks[i].path, p.join(format!("{new}.mp3")));
    }
    assert!(a.undo_label(false).ends_with("(7)"), "{}", a.undo_label(false));
    a.undo_last();
    for (i, (old, _)) in names.iter().enumerate() {
        assert_eq!((text(p, old), a.tracks[i].path.clone()), (old.to_string(), p.join(format!("{old}.mp3"))));
    }
    a.redo_last();
    assert!(names.iter().all(|(old, new)| text(p, new) == *old), "{:?}", a.dlg.message);
    assert_eq!(fs::read_dir(p).unwrap().count(), names.len(), "no temporary names left");
}

#[test]
fn t02_a_name_that_stays_taken_is_still_protected() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    // `b` can't move (its new name has a character Windows refuses), so `a` can't take its place.
    let mut a = titled(p, &[("a", "b"), ("b", "c")]);
    a.s.dont_rename_if_exists = true;
    fs::write(p.join("c.mp3"), "c").unwrap();
    let plan = a.rename_plan(&[0, 1], "%2", None, false);
    assert!(plan.iter().all(|s| s.target.is_err()), "{plan:?}");
    a.s.dont_rename_if_exists = false;
    let plan = a.rename_plan(&[0, 1], "%2", None, false);
    let names: Vec<_> = plan.iter().map(|s| s.target.clone().unwrap().unwrap()).collect();
    assert_eq!(names, vec![p.join("b.mp3"), p.join("c (1).mp3")]);
    // A file outside the selection never gives up its name.
    let plan = a.rename_plan(&[0], "%2", None, false);
    assert_eq!(plan[0].target, Ok(Some(p.join("b (1).mp3"))));
}

#[test]
fn t02_ring_with_a_file_that_vanished_loses_nothing() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    let mut a = titled(p, &[("a", "b"), ("b", "c"), ("c", "a")]);
    let plan = a.rename_plan(&[0, 1, 2], "%2", None, false);
    fs::remove_file(p.join("b.mp3")).unwrap();
    fs::create_dir(p.join("b.mp3")).unwrap();
    fs::write(p.join("b.mp3").join("in use"), "").unwrap();
    a.do_rename(plan);
    let left: BTreeSet<_> = a.tracks.iter().filter(|t| t.path.is_file()).map(|t| fs::read_to_string(&t.path).unwrap()).collect();
    assert_eq!(left, BTreeSet::from(["a".to_string(), "c".to_string()]));
    assert!(!fs::read_dir(p).unwrap().any(|e| e.unwrap().file_name().to_string_lossy().starts_with(".tagrename-")));
}

#[test]
fn t02_actions_can_trade_names_too() {
    let d = tempfile::tempdir().unwrap();
    let paths = [fixture(d.path(), "a", "mp3"), fixture(d.path(), "b", "mp3")];
    let mut a = app_for(&paths);
    a.folder = d.path().into();
    for (i, t) in ["b", "a"].iter().enumerate() {
        a.save_changes(i, [(Field::Title, t.to_string())].into()).unwrap();
    }
    a.s.rename_case = false;
    let action = crate::settings::RenameAction {
        name: "x".into(),
        file_mask: "%2".into(),
        folder_mask: String::new(),
        use_file_mask: true,
        use_folder_mask: false,
        spaces_to_underscores: false,
        steps: vec![],
    };
    a.preview_action(action, vec![0, 1], false);
    let plan = a.action_plan.take().unwrap_or_else(|| panic!("{:?}", a.dlg.message));
    a.apply_action(plan).unwrap();
    assert_eq!(a.tracks.iter().map(|t| t.stem()).collect::<Vec<_>>(), ["b", "a"]);
}

#[test]
fn t03_playlist_opens_as_a_list() {
    let d = tempfile::tempdir().unwrap();
    let b = fixture(&d.path().join("Đĩa 2"), "b", "mp3");
    let c = fixture(d.path(), "#c", "flac");
    fixture(d.path(), "not listed", "mp3");
    let list = d.path().join("nghe.m3u8");
    let text = format!("\u{feff}#EXTM3U\r\n#EXTINF:1,B\r\nĐĩa 2\\b.mp3\r\n\r\n.\\#c.flac\r\n{}\r\nmất.mp3\r\nhttp://radio/x.mp3\r\n", b.display());
    fs::write(&list, text.replace('\\', std::path::MAIN_SEPARATOR_STR)).unwrap();
    let mut a = app_for(&[]);
    a.s.search_subfolders = true;
    a.s.flat_list = false;
    a.open_folder(d.path().into());
    load(&mut a);
    a.open_folder(list.clone());
    load(&mut a);
    let shown = |a: &App| a.display_files().iter().map(|&i| a.tracks[i].path.clone()).collect::<Vec<_>>();
    assert_eq!(shown(&a), vec![b.clone(), c.clone()], "list order, once each");
    assert_eq!(a.playlist.as_deref(), Some(&*list));
    assert!(a.toast.as_ref().is_some_and(|t| t.is_err), "says that a file is missing");
    a.reload();
    load(&mut a);
    assert_eq!(a.tracks.len(), 2);
    key(&mut a, Key::ArrowLeft, ALT);
    load(&mut a);
    assert!(a.playlist.is_none() && a.tracks.len() == 3);
    key(&mut a, Key::ArrowRight, ALT);
    load(&mut a);
    assert_eq!(a.tracks.len(), 2);
    // Old lists in the Windows code page.
    let old = d.path().join("old.m3u");
    fs::write(&old, b"caf\xe9.mp3\n").unwrap();
    assert_eq!(crate::playlist::read(&old).unwrap(), vec![d.path().join("café.mp3")]);
}

// ---------- T4: custom fields ----------

fn open(p: &Path) -> App {
    let mut a = app_for(&[p.to_path_buf()]);
    a.folder = p.parent().unwrap().into();
    a.rebuild_rows();
    a
}
fn save(a: &mut App, f: Field, v: &str) {
    a.frame_no += 1;
    a.save_changes(0, [(f, v.to_string())].into()).unwrap();
}
fn png() -> Vec<u8> {
    let mut out = std::io::Cursor::new(vec![]);
    image::DynamicImage::new_rgb8(3, 2).write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

#[test]
fn t04_custom_fields_in_every_format() {
    let d = tempfile::tempdir().unwrap();
    let f = Field::custom("MY_FIELD");
    for ext in ["mp3", "flac", "m4a", "ogg", "wv", "wma"] {
        let p = fixture(d.path(), "x", ext);
        crate::track::set_covers(&p, &[png()], &Default::default()).unwrap();
        assert_eq!(crate::track::read_track(&p).cover.count, 1, "{ext}");
        let mut a = open(&p);
        save(&mut a, f, "Giá trị ố");
        assert_eq!((a.tracks[0].get(f), a.tracks[0].cover.count), ("Giá trị ố", 1), "{ext}");
        // Other edits keep it, and it keeps everything else.
        save(&mut a, Field::Title, "New");
        save(&mut a, f, "2");
        let t = crate::track::read_track(&p);
        assert_eq!((t.get(f), t.get(Field::Title), t.cover.count), ("2", "New", 1), "{ext}");
        a.undo_last();
        a.undo_last();
        a.undo_last();
        let t = crate::track::read_track(&p);
        assert_eq!((t.get(f), t.get(Field::Title), t.cover.count), ("", "Original", 1), "{ext} {:?}", a.dlg.message);
        // Removing tags takes it along.
        save(&mut a, f, "3");
        crate::track::remove_tags(&p, &Default::default(), true).unwrap();
        assert!(crate::track::read_track(&p).fields.is_empty(), "{ext}");
    }
}

#[test]
fn t04_a_field_written_by_another_program_keeps_its_name() {
    use lofty::{config::WriteOptions, id3::v2::Id3v2Tag, tag::TagExt};
    let d = tempfile::tempdir().unwrap();
    let p = fixture(d.path(), "x", "mp3");
    let mut tag = Id3v2Tag::new();
    tag.insert_user_text("Mã Vạch".into(), "old".into());
    tag.insert_user_text("REPLAYGAIN_TRACK_GAIN".into(), "-1 dB".into());
    tag.save_to_path(&p, WriteOptions::default()).unwrap();
    let t = crate::track::read_track(&p);
    let f = Field::custom("MÃ VẠCH");
    assert_eq!(t.fields.keys().filter(|f| f.is_custom()).collect::<Vec<_>>(), vec![&f], "fields the app already shows are not repeated");
    save(&mut open(&p), f, "new");
    let file = lofty::mpeg::MpegFile::read_from(&mut fs::File::open(&p).unwrap(), Default::default()).unwrap();
    let v2 = file.id3v2().unwrap();
    assert_eq!(v2.get_user_text("Mã Vạch"), Some("new"));
    assert_eq!(v2.into_iter().filter(|f| f.id().as_str() == "TXXX").count(), 2);
    use lofty::file::AudioFile;
}

#[test]
fn t04_names_are_checked_and_saved_as_text() {
    use crate::custom::new_field;
    for bad in ["", "  ", "Title", "tên=x", "TRACKNUMBER", "artist", "ReplayGain Track Gain", "a\nb"] {
        assert!(new_field(bad).is_err(), "{bad:?}");
    }
    let f = new_field(" Barcode ").unwrap();
    assert_eq!((f, f.label().to_lowercase()), (Field::custom("BARCODE"), "barcode".into()));
    let map = std::collections::BTreeMap::from([(Field::Title, 1), (f, 2)]);
    let json = serde_json::to_string(&map).unwrap();
    assert!(json.starts_with("{\"Title\":1,\"custom:"), "{json}");
    assert_eq!(serde_json::from_str::<std::collections::BTreeMap<Field, i32>>(&json).unwrap(), map);
}

#[test]
fn t04_inspector_shows_and_filters_custom_fields() {
    let mut a = bare(3);
    let f = Field::custom("Barcode");
    a.tracks[0].set(f, "893 Việt".into());
    a.tracks[1].set(f, "x".into());
    a.highlighted = BTreeSet::from([0, 1]);
    a.inspector_sync();
    assert_eq!(a.insp.common.get(&f), Some(&None), "the files differ");
    a.filter_text = "viet".into();
    a.apply_filter();
    assert_eq!(a.display_files(), vec![0]);
    assert_eq!(crate::export::column_value(&a.tracks[0], &f.key_name()), "893 Việt");
}

// ---------- T5: WMA ----------

#[test]
fn t05_wma_is_read() {
    let d = tempfile::tempdir().unwrap();
    let t = crate::track::read_track(&fixture(d.path(), "x", "wma"));
    assert_eq!((t.get(Field::Title), t.get(Field::Artist)), ("Original", "Artist"), "{:?}", t.error);
    assert!(t.readable && t.has_tag && t.fields.len() == 2, "{:?}", t.fields);
    assert_eq!((t.sample_rate, t.channels, t.bitrate), (44100, 1, 64));
    assert_eq!((t.file_type.as_str(), t.codec.as_str()), ("WMA", "WMA"));
}

/// The part of the file with the sound.
fn sound(p: &Path) -> Vec<u8> {
    let b = fs::read(p).unwrap();
    let header = u64::from_le_bytes(b[16..24].try_into().unwrap()) as usize;
    // the size written inside the header must be right too
    let id = [0xa1, 0xdc, 0xab, 0x8c, 0x47, 0xa9, 0xcf, 0x11];
    let at = b.windows(8).position(|w| w == id).unwrap();
    assert_eq!(u64::from_le_bytes(b[at + 40..at + 48].try_into().unwrap()) as usize, b.len());
    b[header..].to_vec()
}

#[test]
fn t05_wma_every_field_is_written_and_the_sound_stays() {
    let d = tempfile::tempdir().unwrap();
    let p = fixture(d.path(), "x", "wma");
    let before = sound(&p);
    let mut a = open(&p);
    let all: std::collections::BTreeMap<Field, String> = crate::fields::ALL
        .iter()
        .filter(|f| !f.mp4_only())
        .map(|&f| {
            let v = match f {
                Field::Rating => "4".into(),
                f if f.is_flag() => "1".into(),
                Field::Year => "2020".into(),
                Field::Track => "3/12".into(),
                Field::Lyrics => "Lời bài hát 🎵\n".repeat(5000),
                f => format!("Giá trị {}", f.label()),
            };
            (f, v)
        })
        .collect();
    a.save_changes(0, all.clone()).unwrap();
    let t = crate::track::read_track(&p);
    for (f, v) in &all {
        assert!(t.get(*f) == v, "{f:?}");
    }
    assert_eq!(t.fields.len(), all.len());
    assert_eq!(sound(&p), before);
    a.undo_last();
    let t = crate::track::read_track(&p);
    assert_eq!((t.fields.len(), t.get(Field::Title)), (2, "Original"), "{:?}", a.dlg.message);
    assert_eq!(sound(&p), before);
}

#[test]
fn t05_wma_covers() {
    let d = tempfile::tempdir().unwrap();
    let p = fixture(d.path(), "x", "wma");
    let before = sound(&p);
    // The second one is too big for the ordinary place (64 KB).
    let mut big = png();
    big.resize(200_000, 7);
    crate::track::set_covers(&p, &[png(), big.clone()], &Default::default()).unwrap();
    assert_eq!(crate::track::read_cover(&p), Some((png(), "png".into())));
    let all = crate::track::read_all_covers(&p);
    assert!(all.len() == 2 && all[1].0 == big);
    let t = crate::track::read_track(&p);
    assert_eq!((t.cover.count, t.cover.width, t.get(Field::Title)), (2, 3, "Original"));
    save(&mut open(&p), Field::Title, "New");
    assert_eq!(crate::track::read_all_covers(&p).len(), 2);
    crate::track::set_covers(&p, &[], &Default::default()).unwrap();
    assert!(crate::track::read_cover(&p).is_none());
    assert_eq!(sound(&p), before);
}

#[test]
fn t05_damaged_wma_is_an_error_not_a_crash() {
    let d = tempfile::tempdir().unwrap();
    let good = fs::read(fixture(d.path(), "x", "wma")).unwrap();
    let p = d.path().join("bad.wma");
    for n in (0..628).step_by(7) {
        fs::write(&p, &good[..n]).unwrap();
        let t = crate::track::read_track(&p);
        assert!(!t.readable && t.error.is_some(), "{n}");
        assert!(crate::track::set_covers(&p, &[], &Default::default()).is_err());
        assert_eq!(fs::read(&p).unwrap(), &good[..n], "left alone");
    }
    for at in 16..628 {
        for v in [0, 0xff] {
            let mut b = good.clone();
            b[at] = v;
            fs::write(&p, &b).unwrap();
            crate::track::read_track(&p);
        }
    }
}

#[test]
fn t04_editing_an_ape_tag_keeps_its_picture_and_unknown_items() {
    use lofty::{ape::{ApeItem, ApeTag}, config::WriteOptions, tag::{ItemValue, TagExt}};
    let d = tempfile::tempdir().unwrap();
    let p = fixture(d.path(), "x", "wv");
    let mut tag = ApeTag::new();
    let mut picture = b"cover.png\0".to_vec();
    picture.extend(png());
    for (k, v) in [("Title", ItemValue::Text("Old".into())), ("Odd", ItemValue::Binary(vec![1, 2])), ("Cover Art (Front)", ItemValue::Binary(picture))] {
        tag.insert(ApeItem::new(k.into(), v).unwrap());
    }
    tag.save_to_path(&p, WriteOptions::default()).unwrap();
    assert_eq!(crate::track::read_track(&p).cover.width, 3);
    save(&mut open(&p), Field::Title, "New");
    assert_eq!(crate::track::read_cover(&p).map(|c| c.0), Some(png()));
    let odd = |p: &Path| {
        use lofty::file::AudioFile;
        let f = lofty::wavpack::WavPackFile::read_from(&mut fs::File::open(p).unwrap(), Default::default()).unwrap();
        f.ape().unwrap().get("Odd").map(|i| i.value().clone())
    };
    assert_eq!(odd(&p), Some(ItemValue::Binary(vec![1, 2])));
    crate::track::set_covers(&p, &[], &Default::default()).unwrap();
    assert!(crate::track::read_cover(&p).is_none() && odd(&p).is_some());
}

/// Another program must understand what the app writes.
#[test]
#[ignore = "needs ffprobe"]
fn t05_ffprobe_reads_a_wma_written_here() {
    let d = tempfile::tempdir().unwrap();
    let p = fixture(d.path(), "x", "wma");
    let mut a = open(&p);
    save(&mut a, Field::Title, "Đường về 🎵");
    save(&mut a, Field::Album, "Sky");
    save(&mut a, Field::custom("MY_FIELD"), "riêng");
    save(&mut a, Field::Lyrics, &"Lời\n".repeat(30_000));
    let mut big = std::io::Cursor::new(vec![]);
    let noise = image::RgbImage::from_fn(300, 300, |x, y| image::Rgb([(x * y) as u8, (x * 7 + y * 13) as u8, (x ^ y) as u8]));
    noise.write_to(&mut big, image::ImageFormat::Png).unwrap();
    assert!(big.get_ref().len() > 65_536);
    crate::track::set_covers(&p, &[big.into_inner()], &Default::default()).unwrap();
    let out = std::process::Command::new("ffprobe").args(["-v", "error", "-show_format", "-show_streams"]).arg(&p).output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(out.stderr.is_empty(), "{}", String::from_utf8_lossy(&out.stderr));
    for part in ["Đường về 🎵", "Sky", "MY_FIELD=riêng", "codec_name=wmav2", "codec_name=png", "width=300"] {
        assert!(text.contains(part), "{part}: {}", &text[..text.len().min(3000)]);
    }
    let sound = std::process::Command::new("ffmpeg").args(["-v", "error", "-i"]).arg(&p).args(["-map", "0:a", "-f", "null", "-"]).output().unwrap();
    assert!(sound.status.success() && sound.stderr.is_empty(), "{}", String::from_utf8_lossy(&sound.stderr));
}

// ---------- T6: listening ----------

/// A player whose sound goes nowhere, at the speed of a real device.
fn silent_player() -> crate::player::Player {
    crate::player::Player::with_output(|| {
        let (rate, channels) = (rodio::SampleRate::new(44_100).unwrap(), rodio::ChannelCount::new(2).unwrap());
        let (mixer, mut out) = rodio::mixer::mixer(channels, rate);
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        struct Stop(std::sync::Arc<std::sync::atomic::AtomicBool>);
        impl Drop for Stop {
            fn drop(&mut self) {
                self.0.store(true, std::sync::atomic::Ordering::Relaxed);
            }
        }
        let seen = stop.clone();
        std::thread::spawn(move || {
            while !seen.load(std::sync::atomic::Ordering::Relaxed) {
                out.by_ref().take(882).for_each(drop);
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        });
        Ok((Box::new(Stop(stop)), mixer))
    })
}
fn until(what: &str, mut ok: impl FnMut() -> bool) {
    for _ in 0..1000 {
        if ok() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("never happened: {what}");
}
/// A WAV file with this many seconds of silence.
fn wav(p: &Path, seconds: u32) {
    let n = seconds * 8000;
    let mut b = b"RIFF".to_vec();
    b.extend((36 + n).to_le_bytes());
    b.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    b.extend(8000u32.to_le_bytes());
    b.extend(8000u32.to_le_bytes());
    b.extend(b"\x01\0\x08\0data");
    b.extend(n.to_le_bytes());
    b.resize(b.len() + n as usize, 128);
    fs::write(p, b).unwrap();
}

#[test]
fn t06_common_formats_are_decoded_inside_the_app() {
    let d = tempfile::tempdir().unwrap();
    for ext in ["mp3", "flac", "m4a", "ogg"] {
        let p = fixture(d.path(), "x", ext);
        let source = crate::player::decode(&p).unwrap_or_else(|e| panic!("{ext}: {e}"));
        assert!(source.count() > 1000, "{ext}");
    }
    fs::write(d.path().join("bad.mp3"), "not music").unwrap();
    assert!(crate::player::decode(&d.path().join("bad.mp3")).is_err());
}

#[test]
fn t06_play_pause_seek_and_stop() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("long.wav");
    wav(&p, 60);
    let mut a = open(&p);
    a.player = silent_player();
    a.listen(&p);
    until("playing", || a.player.now().is_some_and(|n| n.pos.as_millis() > 30));
    let n = a.player.now().unwrap();
    assert_eq!((n.path, n.len.as_secs(), n.paused, n.can_seek), (p.clone(), 60, false, true));
    // Asking for the same file again pauses it.
    a.listen(&p);
    until("paused", || a.player.now().is_some_and(|n| n.paused));
    a.player.seek(std::time::Duration::from_secs(30));
    until("moved", || a.player.now().is_some_and(|n| n.pos.as_secs() == 30));
    // The file is free to be renamed and edited while it plays.
    a.listen(&p);
    until("playing again", || a.player.now().is_some_and(|n| !n.paused));
    a.rename_one(0, "new").unwrap();
    save(&mut a, Field::Title, "New");
    let q = d.path().join("new.wav");
    assert_eq!(a.player.now().unwrap().path, q);
    a.player.stop();
    assert!(a.player.now().is_none());
    std::thread::sleep(std::time::Duration::from_millis(50));
    assert!(a.player.now().is_none() && a.player.take_error().is_none());
}

#[test]
fn t06_the_end_and_errors_are_reported() {
    let d = tempfile::tempdir().unwrap();
    let p = fixture(d.path(), "x", "mp3");
    let bad = d.path().join("bad.mp3");
    fs::write(&bad, "not music").unwrap();
    let mut player = silent_player();
    player.play(&p);
    assert!(player.now().is_some());
    until("the end", || player.now().is_none());
    assert!(player.take_error().is_none());
    player.play(&bad);
    until("an error", || player.now().is_none());
    assert!(player.take_error().is_some());
    // No sound device
    let mut player = crate::player::Player::with_output(|| Err("no device".into()));
    player.play(&p);
    until("an error", || player.now().is_none());
    assert_eq!(player.take_error().as_deref(), Some("no device"));
}

#[test]
#[ignore = "needs ffmpeg"]
fn t06_other_formats_go_through_ffmpeg() {
    let d = tempfile::tempdir().unwrap();
    for ext in ["wma", "wv"] {
        let p = fixture(d.path(), "x", ext);
        assert!(crate::player::decode(&p).unwrap_or_else(|e| panic!("{ext}: {e}")).count() > 5_000, "{ext}");
    }
}

/// Plays silence.
#[test]
#[ignore = "needs a sound device"]
fn t06_real_sound_device() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("quiet.wav");
    wav(&p, 1);
    let mut player = crate::player::Player::default();
    player.play(&p);
    until("moving", || player.now().is_some_and(|n| n.pos.as_millis() > 300));
    until("the end", || player.now().is_none());
    assert_eq!(player.take_error(), None);
}

// ---------- drawing ----------

fn frame(ctx: &egui::Context, a: &mut App, events: Vec<Event>) {
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 800.0))),
        events,
        ..Default::default()
    };
    ctx.run_ui(input, |ui| a.draw(ui)).textures_delta.clear();
}
fn tap(key: Key, modifiers: Modifiers) -> Vec<Event> {
    vec![Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }]
}

#[test]
fn d02_typing_a_path_in_the_window() {
    let d = tempfile::tempdir().unwrap();
    let sub = d.path().join("sub");
    fs::create_dir(&sub).unwrap();
    let ctx = egui::Context::default();
    let mut a = app_for(&[]);
    a.open_folder(d.path().into());
    load(&mut a);
    frame(&ctx, &mut a, vec![]);
    frame(&ctx, &mut a, tap(Key::L, Modifiers::CTRL));
    frame(&ctx, &mut a, vec![]);
    assert!(a.editing_address);
    a.address = "nonsense".into();
    frame(&ctx, &mut a, tap(Key::Escape, NONE));
    frame(&ctx, &mut a, vec![]);
    assert!(!a.editing_address && a.folder == d.path() && a.address == d.path().to_string_lossy());
    a.focus_address = true;
    frame(&ctx, &mut a, vec![]);
    frame(&ctx, &mut a, vec![]);
    a.address = sub.to_string_lossy().into();
    frame(&ctx, &mut a, tap(Key::Enter, NONE));
    frame(&ctx, &mut a, vec![]);
    assert_eq!(a.folder, sub);
    assert!(!a.editing_address);
}

#[test]
fn d07_the_list_scrolls_back_and_follows_the_keys() {
    let ctx = egui::Context::default();
    let mut a = bare(300);
    frame(&ctx, &mut a, vec![]);
    a.restore_offset = Some(2000.0);
    frame(&ctx, &mut a, vec![]);
    frame(&ctx, &mut a, vec![]);
    assert_eq!(a.table_offset, 2000.0);
    assert!((10..40).contains(&a.page_rows), "{}", a.page_rows);
    frame(&ctx, &mut a, tap(Key::End, NONE));
    for _ in 0..60 {
        frame(&ctx, &mut a, vec![]);
    }
    assert!(a.table_offset > 7000.0, "{}", a.table_offset);
}

#[test]
fn everything_new_can_be_drawn() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("long.wav");
    wav(&p, 60);
    let ctx = egui::Context::default();
    let mut a = open(&p);
    a.playlist = Some(d.path().join("a.m3u8"));
    a.player = silent_player();
    a.tracks[0].set(Field::custom("BARCODE"), "1".into());
    a.focus = Some(0);
    a.highlighted = BTreeSet::from([0]);
    a.s.show_inspector = true;
    a.insp.tab = 6;
    a.filter_text = "long".into();
    a.apply_filter();
    frame(&ctx, &mut a, tap(Key::Space, Modifiers::CTRL));
    until("playing", || a.player.now().is_some_and(|n| n.pos.as_millis() > 0));
    for w in [500.0, 900.0, 1400.0] {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, 500.0))), ..Default::default() };
        ctx.run_ui(input, |ui| a.draw(ui)).textures_delta.clear();
    }
    assert!(a.insp.values.contains_key(&Field::custom("BARCODE")));
}

#[test]
fn d06_the_open_folder_is_visible_in_a_long_tree() {
    // The tree hides names that start with a dot.
    let d = tempfile::Builder::new().prefix("tree").tempdir().unwrap();
    for i in 0..200 {
        fs::create_dir(d.path().join(format!("dir {i:03}"))).unwrap();
    }
    let ctx = egui::Context::default();
    let mut a = app_for(&[]);
    a.s.show_folders = true;
    a.open_folder(d.path().join("dir 150"));
    let mut seen = false;
    for i in 0..60 {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 800.0))),
            time: Some(i as f64 / 60.0),
            ..Default::default()
        };
        // Like the real window: the theme (taller rows) only applies once the first frame has begun.
        let mut out = ctx.run_ui(input, |ui| {
            if i == 0 {
                crate::theme::apply(ui.ctx(), 14.0);
            }
            a.draw(ui)
        });
        out.textures_delta.clear();
        seen = out.shapes.iter().any(|s| match &s.shape {
            egui::Shape::Text(t) => t.galley.text() == "📁 dir 150" && s.clip_rect.contains(t.pos),
            _ => false,
        });
    }
    assert!(seen);
}
