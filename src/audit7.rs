//! Regression tests for the review of 2026-12-31 (docs/ky-thuat/ra-soat-2026-12-31.md).
//! Test names start with the number of the bug in that document.
use crate::{
    app::*,
    fields::Field,
    regression::{app_for, fixture},
    track::{self, Track},
};
use eframe::egui::{self, pos2, Event, Key, Modifiers, PointerButton};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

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
fn one(fields: &[(Field, &str)]) -> App {
    let mut a = bare(1);
    for (f, v) in fields {
        a.tracks[0].set(*f, v.to_string());
    }
    a
}
fn image(format: image::ImageFormat) -> Vec<u8> {
    let mut out = vec![];
    image::DynamicImage::new_rgb8(8, 8).write_to(&mut std::io::Cursor::new(&mut out), format).unwrap();
    out
}
fn press(a: &mut App, key: Key) {
    let mut input = egui::RawInput::default();
    input.events.push(Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE });
    egui::Context::default().run_ui(input, |ui| a.handle_keys(ui.ctx())).textures_delta.clear();
}
fn edited(a: &mut App, title: &str) {
    a.focus = Some(0);
    a.highlighted = BTreeSet::from([0]);
    a.insp.built = true;
    a.insp.files = vec![0];
    a.insp.values.insert(Field::Title, title.into());
    a.insp.dirty.insert(Field::Title);
}

#[test]
#[cfg(windows)]
fn l01_drive_mask_moves_into_that_folder() {
    let source = tempfile::tempdir().unwrap();
    // The project may be on another drive than the temp folder: moving must work there too.
    for dest in [tempfile::tempdir().unwrap(), tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).unwrap()] {
        let p = fixture(source.path(), "x", "mp3");
        let mut a = app_for(std::slice::from_ref(&p));
        a.tracks[0].has_tag = true;
        a.tracks[0].set(Field::Artist, "Ca sĩ".into());
        a.tracks[0].set(Field::Title, "Bài".into());
        let mask = format!("{}\\Sorted\\%1\\%2", dest.path().display());
        let plan = a.rename_plan(&[0], &mask, None, false);
        let want = dest.path().join("Sorted").join("Ca sĩ").join("Bài.mp3");
        assert_eq!(plan[0].target, Ok(Some(want.clone())));
        a.do_rename(plan);
        assert!(want.exists() && !p.exists(), "{:?}", a.dlg.message);
        a.undo_last();
        assert!(p.exists() && !want.exists(), "{:?}", a.dlg.message);
    }
}

#[test]
#[cfg(windows)]
fn l01_unc_mask_keeps_the_server_and_empty_values_stay_relative() {
    let a = one(&[(Field::Title, "B")]);
    let target = |m: &str| a.rename_plan(&[0], m, None, false)[0].target.clone();
    assert_eq!(target("\\\\nas\\music\\%2"), Ok(Some(PathBuf::from("\\\\nas\\music\\B.mp3"))));
    // Both leading fields are empty: this is not a network path.
    assert_eq!(target("%1\\%3\\%2"), Ok(Some(PathBuf::from("C:\\m\\B.mp3"))));
}

#[test]
fn l02_cover_on_id3v1_only_file_keeps_the_fields() {
    let d = tempfile::tempdir().unwrap();
    let p = fixture(d.path(), "x", "mp3");
    let mut o = app_for(&[]).s.save_opts();
    o.id3v1_policy = 2;
    track::save_fields(&p, &BTreeMap::from([(Field::Title, "Ten bai".into()), (Field::Artist, "Ca si".into())]), &o).unwrap();
    lofty::tag::TagType::Id3v2.remove_from_path(&p, lofty::config::WriteOptions::default()).unwrap();
    track::set_covers(&p, &[image(image::ImageFormat::Png)], &o).unwrap();
    let t = track::read_track(&p);
    assert_eq!((t.get(Field::Title), t.get(Field::Artist), t.cover.count), ("Ten bai", "Ca si", 1));
}

#[test]
fn l03_existing_folder_image_goes_to_the_bin_first() {
    let d = tempfile::tempdir().unwrap();
    let (img, bin) = (d.path().join("folder.jpg"), d.path().join("bin.jpg"));
    let to_bin = |p: &Path| fs::rename(p, &bin).map_err(|e| e.to_string());
    crate::file_ops::replace_file(&img, b"mine", to_bin).unwrap();
    assert!(!bin.exists(), "nothing to keep yet");
    crate::file_ops::replace_file(&img, b"mine", to_bin).unwrap();
    assert!(!bin.exists(), "same picture: nothing to do");
    crate::file_ops::replace_file(&img, b"new", to_bin).unwrap();
    assert_eq!((fs::read(&bin).unwrap(), fs::read(&img).unwrap()), (b"mine".to_vec(), b"new".to_vec()));
    assert!(crate::file_ops::replace_file(&img, b"third", |_| Err("no bin".into())).is_err());
    assert_eq!(fs::read(&img).unwrap(), b"new", "kept when it can't be put away");
}

#[test]
fn l04_closing_with_unsaved_edits_asks_first() {
    let d = tempfile::tempdir().unwrap();
    let p = fixture(d.path(), "x", "mp3");
    let mut a = app_for(std::slice::from_ref(&p));
    assert!(a.allow_close());
    // Discard
    edited(&mut a, "Bỏ");
    assert!(!a.allow_close() && a.dlg.closing && a.any_dialog());
    a.close_choice(false);
    assert!(a.close_ready() && a.allow_close());
    // Save
    edited(&mut a, "Mới");
    assert!(!a.allow_close());
    a.close_choice(true);
    assert!(!a.close_ready(), "waits for the save");
    a.file_job.take().unwrap()(&mut a);
    assert!(a.close_ready() && a.allow_close());
    assert_eq!(track::read_track(&p).get(Field::Title), "Mới");
    // A failed save keeps the window and the edits.
    edited(&mut a, "Khác");
    fs::write(&p, b"changed elsewhere").unwrap();
    assert!(!a.allow_close());
    a.close_choice(true);
    assert!(a.dlg.message.take().is_some());
    assert!(!a.close_ready() && a.inspector_has_edits() && !a.close_pending);
}

#[test]
fn l05_one_bad_setting_keeps_the_others_and_the_old_file() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("settings.json");
    assert!(crate::settings::Settings::load_from(&p).1.is_none(), "first start");
    let text = r#"{"favorites":["D:\\Nhac"],"mode":"Unknown","low_bitrate":96}"#;
    fs::write(&p, text).unwrap();
    let (s, problem) = crate::settings::Settings::load_from(&p);
    assert_eq!((s.favorites, s.low_bitrate), (vec!["D:\\Nhac".to_string()], 96));
    let kept = problem.unwrap().unwrap();
    assert_eq!(fs::read_to_string(kept).unwrap(), text);
    fs::write(&p, "{not json").unwrap();
    let (s, problem) = crate::settings::Settings::load_from(&p);
    assert!(s.favorites.is_empty() && fs::read_to_string(problem.unwrap().unwrap()).unwrap() == "{not json");
}

#[test]
fn l06_right_click_inside_the_selection_targets_that_row() {
    let mut a = bare(6);
    let ctx = egui::Context::default();
    let frame = |a: &mut App, events: Vec<Event>| {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(pos2(0., 0.), egui::vec2(1000., 600.))),
            events,
            ..Default::default()
        };
        ctx.run_ui(input, |ui| a.file_list(ui)).textures_delta.clear();
    };
    for _ in 0..4 {
        frame(&mut a, vec![]);
    }
    let p = pos2(60., 200.);
    let button = |button, pressed| vec![Event::PointerButton { pos: p, button, pressed, modifiers: Modifiers::NONE }];
    frame(&mut a, vec![Event::PointerMoved(p)]);
    for b in [PointerButton::Primary, PointerButton::Secondary] {
        if b == PointerButton::Secondary {
            assert!(a.focus.is_some_and(|f| f != 0), "the click must hit a row below the first");
        }
        let clicked = a.focus;
        if b == PointerButton::Secondary {
            a.highlighted = (0..6).collect();
            a.focus = Some(0);
        }
        frame(&mut a, button(b, true));
        frame(&mut a, button(b, false));
        frame(&mut a, vec![]);
        if b == PointerButton::Secondary {
            assert_eq!(a.focus, clicked);
            assert_eq!(a.highlighted.len(), 6, "the selection stays");
        }
    }
}

#[test]
fn l07_next_file_without_edits() {
    let mut a = bare(3);
    a.focus = Some(0);
    a.highlighted = BTreeSet::from([0]);
    a.insp.built = true;
    a.insp.files = vec![0];
    a.inspector_save_and_move(1);
    assert_eq!((a.focus, a.highlighted.clone()), (Some(1), BTreeSet::from([1])));
    a.inspector_save_and_move(-1);
    assert_eq!(a.focus, Some(0));
}

#[test]
#[cfg(windows)]
fn l08_preview_reports_characters_windows_refuses() {
    let mut a = one(&[(Field::Artist, "A"), (Field::Title, "B")]);
    let target = |a: &App, m: &str| a.rename_plan(&[0], m, None, false)[0].target.clone();
    for m in ["%1: %2", "%1?%2", "%1*", "\"%1\"", "a\\%1|x\\%2", "C:%1"] {
        assert!(target(&a, m).is_err(), "{m}");
    }
    a.s.word_replacements = vec![("B".into(), "y:z".into())];
    assert!(target(&a, "%1 - %2").is_err());
    assert!(target(&a, "%1").is_ok());
}

#[test]
fn l09_year_bpm_and_cover_size_sort_by_value() {
    let mut a = bare(3);
    let order = |a: &mut App, col: &str| {
        a.sort_col = Some(col.into());
        a.rows_dirty = true;
        a.display_files()
    };
    for (i, (y, b, c)) in [("2021-05-01", "128.5", 100), ("1999", "90", 9), ("2021-03-01", "128", 20)].into_iter().enumerate() {
        a.tracks[i].set(Field::Year, y.into());
        a.tracks[i].set(Field::Bpm, b.into());
        a.tracks[i].cover.count = 1;
        a.tracks[i].cover.bytes = c * 1024;
    }
    assert_eq!(order(&mut a, "Year"), [1, 2, 0]);
    assert_eq!(order(&mut a, "BPM"), [1, 2, 0]);
    assert_eq!(order(&mut a, "Cover size"), [1, 2, 0]);
}

#[test]
fn l10_times_are_local() {
    let t = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000);
    let want = chrono::DateTime::<chrono::Local>::from(t).format("%Y-%m-%d %H:%M").to_string();
    assert_eq!(crate::ui_list::fmt_time(Some(t)), want);
    assert_eq!(crate::ui_list::fmt_time(None), "");
}

#[test]
fn l11_subfolder_switch_waits_for_unsaved_edits() {
    let d = tempfile::tempdir().unwrap();
    let p = fixture(d.path(), "x", "mp3");
    let mut a = app_for(&[p]);
    a.folder = d.path().into();
    edited(&mut a, "chưa lưu");
    a.set_subfolders(true);
    assert!(!a.s.search_subfolders && a.loading.is_none() && a.dlg.message.is_some());
    a.inspector_discard();
    a.set_subfolders(true);
    assert!(a.s.search_subfolders && a.loading.is_some());
    a.cancel_loading();
}

#[test]
fn l12_dead_reader_ends_loading_and_a_bad_file_is_only_an_error_row() {
    let mut a = bare(1);
    let (tx, rx) = std::sync::mpsc::channel();
    a.loading = Some(rx);
    a.poll_loading();
    assert!(a.loading.is_some(), "still working");
    drop(tx);
    a.poll_loading();
    assert!(a.loading.is_none() && a.toast.as_ref().is_some_and(|t| t.is_err));
    let t = track::read_or_error(Path::new("bad.mp3"), |_| panic!("broken file (expected in this test)"));
    assert!(t.path == Path::new("bad.mp3") && !t.readable && t.error.is_some());
}

#[test]
fn l13_extension_change_can_be_undone_and_reports_conflicts() {
    let d = tempfile::tempdir().unwrap();
    let m4a = fixture(d.path(), "x", "m4a");
    let mp4 = m4a.with_extension("mp4");
    fs::rename(&m4a, &mp4).unwrap();
    let mut a = app_for(&[mp4.clone()]);
    a.focus = Some(0);
    a.change_extension(&["mp4"], "m4a");
    a.frame_no += 1;
    a.change_extension(&["m4a"], "m4b");
    assert_eq!(a.tracks[0].ext(), "m4b");
    a.undo_last();
    assert!(m4a.exists() && a.tracks[0].path == m4a);
    a.undo_last();
    assert!(mp4.exists() && a.tracks[0].path == mp4, "{:?}", a.dlg.message);
    fs::write(&m4a, b"other").unwrap();
    a.change_extension(&["mp4"], "m4a");
    assert!(mp4.exists() && a.dlg.message.is_some());
}

#[test]
fn l14_playlist_titles_and_hash_names() {
    let mut t = Track { path: "C:\\m\\#1 Hit.mp3".into(), ..Default::default() };
    if cfg!(not(windows)) {
        t.path = "/m/#1 Hit.mp3".into();
    }
    t.set(Field::Artist, "AC/DC".into());
    t.set(Field::Title, "Who?\nMe".into());
    let list = t.path.with_file_name("l.m3u8");
    let o = crate::playlist::PlaylistOpts { extinf: true, extinf_mask: "%1 - %2".into(), full_path: false, utf8: true };
    let text = crate::playlist::build(&[&t], &list, &o);
    let sep = std::path::MAIN_SEPARATOR;
    assert_eq!(text, format!("#EXTM3U\r\n#EXTINF:0,AC/DC - Who? Me\r\n.{sep}#1 Hit.mp3\r\n"));
}

#[test]
fn l15_context_menu_shows_the_real_keys() {
    let key = |classic, act| crate::ui_list::context_items(classic).into_iter().find(|x| x.2 == act).unwrap().1;
    assert_eq!((key(false, "play"), key(false, "playsel")), ("", "Ctrl+P"));
    assert_eq!((key(true, "play"), key(true, "playsel")), ("Ctrl+P", "Ctrl+S"));
}

#[test]
fn l16_arrows_skip_collapsed_folders() {
    let mut a = bare(4);
    a.s.search_subfolders = true;
    a.s.flat_list = false;
    for (i, f) in [(1, "a"), (2, "a"), (3, "b")] {
        a.tracks[i].path = a.folder.join(f).join(format!("{i}.mp3"));
    }
    a.collapsed.insert(a.folder.join("a"));
    a.rows_dirty = true;
    a.focus = Some(0);
    assert!(a.move_focus(1));
    assert_eq!(a.focus, Some(3));
    assert!(a.move_focus(-1));
    assert_eq!(a.focus, Some(0));
    // Without a current file, Down starts at the first visible one.
    a.collapsed.insert(a.folder.clone());
    a.rows_dirty = true;
    a.focus = None;
    press(&mut a, Key::ArrowDown);
    assert_eq!(a.focus, Some(3));
}

#[test]
fn l17_shift_click_starts_from_the_row_reached_by_keyboard() {
    let mut a = bare(5);
    a.focus = Some(0);
    a.anchor = Some(0);
    press(&mut a, Key::ArrowDown);
    press(&mut a, Key::ArrowDown);
    assert_eq!((a.focus, a.anchor), (Some(2), Some(2)));
    a.remove_tracks(&BTreeSet::from([0]));
    assert_eq!(a.anchor, Some(1), "follows its file");
}

#[test]
fn l18_drives_are_not_probed_every_frame() {
    let mut a = bare(0);
    let fake = vec![PathBuf::from("Q:\\")];
    a.drives_cache = Some((std::time::Instant::now(), fake.clone()));
    assert_eq!(a.drive_list(), fake);
    a.refresh_tree();
    assert_eq!(a.drive_list(), drives());
    assert!(a.drives_cache.is_some());
}

#[test]
fn l19_quick_mask_replaces_each_variable_once() {
    let mut t = Track { path: "a.mp3".into(), ..Default::default() };
    t.set(Field::Artist, "Top %2".into());
    t.set(Field::Album, "Alb".into());
    t.set(Field::AlbumArtist, "Nhóm".into());
    assert_eq!(expand_quick_mask("%1 - %2 (%AA) 100%", &t), "Top %2 - Alb (Nhóm) 100%");
}

#[test]
fn l20_empty_fields_are_skipped() {
    let a = one(&[(Field::Album, "Alb")]);
    let target = |m: &str| a.rename_plan(&[0], m, None, false)[0].target.clone();
    assert_eq!(target("%1 - %2"), Ok(None));
    for m in ["%1 - %3", "%7 - %2", "fixed"] {
        assert!(matches!(target(m), Ok(Some(_))), "{m}");
    }
    let d = tempfile::tempdir().unwrap();
    let p = fixture(&d.path().join("alb"), "x", "mp3");
    let mut a = app_for(std::slice::from_ref(&p));
    a.tracks[0].has_tag = true;
    a.tracks[0].fields.clear();
    assert_eq!(a.rename_folders(&[0], "%1 - %3", None, false).len(), 1);
    assert!(p.exists());
}

#[test]
fn l22_failed_new_subfolder_is_reported() {
    let d = tempfile::tempdir().unwrap();
    let mut a = bare(0);
    a.folder = d.path().join("gone");
    a.create_subfolder();
    assert!(a.dlg.message.take().is_some());
    a.folder = d.path().into();
    a.create_subfolder();
    assert!(a.dlg.message.is_none() && fs::read_dir(d.path()).unwrap().count() == 1);
}

#[test]
fn l25_removed_tags_are_backed_up_first() {
    let (d, store) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let p = fixture(d.path(), "x", "mp3");
    let o = app_for(&[]).s.save_opts();
    track::save_fields(&p, &BTreeMap::from([(Field::Title, "Quý".into())]), &o).unwrap();
    let before = fs::read(&p).unwrap();
    let mut a = crate::regression::with_safety(&p, store.path());
    a.remove_all_tags(&[0]);
    assert_eq!(a.tracks[0].get(Field::Title), "");
    let dir = crate::safety::root(&a.s, true);
    let records = crate::safety::records(&dir).unwrap();
    let r = records.iter().find(|r| r.action == "remove").expect("no backup of the removed tags");
    assert_eq!(fs::read(r.data(&dir)).unwrap(), before);
}
