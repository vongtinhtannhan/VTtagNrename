use crate::{
    app::App,
    fields::Field,
    track::{self, Track},
    web::{AlbumDetail, TrackInfo},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

pub(crate) fn fixture(folder: &Path, name: &str, ext: &str) -> PathBuf {
    fs::create_dir_all(folder).unwrap();
    let p = folder.join(format!("{name}.{ext}"));
    let src = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(format!("silence.{ext}"));
    fs::copy(src, &p).unwrap();
    p
}

fn approve(app: &mut App) {
    let plan = app.review.take().expect("expected review before writing");
    app.apply_plan(plan);
}

pub(crate) fn app_for(paths: &[PathBuf]) -> App {
    let mut app = App::new(None, Some(PathBuf::from("unused.png")));
    app.s = Default::default();
    app.tracks = paths.iter().map(|p| track::read_track(p)).collect();
    app.focus = None;
    app.highlighted.clear();
    app.rows_dirty = true;
    app.rebuild_rows();
    app
}

#[test]
fn undo_conflict_and_directory_ownership() {
    let temp = tempfile::tempdir().unwrap();
    let a = fixture(temp.path(), "Bài hát", "mp3");
    let mut app = app_for(std::slice::from_ref(&a));
    let existing = temp.path().join("existing");
    fs::create_dir(&existing).unwrap();
    for parent in [existing.clone(), temp.path().join("new").join("nested")] {
        let b = parent.join("B.mp3");
        let plan = vec![crate::app::RenameStep {
            file: 0,
            requested: Some(b.clone()),
            target: Ok(Some(b.clone())),
        }];
        app.do_rename(plan);
        fs::write(&a, b"another file").unwrap();
        app.undo_last();
        assert_eq!(fs::read(&a).unwrap(), b"another file");
        assert_eq!(
            fs::read(&b).unwrap(),
            include_bytes!("../tests/fixtures/silence.mp3")
        );
        assert_eq!(app.history.past.len(), 1);
        fs::remove_file(&a).unwrap();
        app.undo_last();
        assert!(a.exists() && app.history.past.is_empty() && existing.is_dir());
    }
    assert!(!temp.path().join("new").exists());
    let lower = temp.path().join("bài hát.mp3");
    app.rename_one(0, "bài hát").unwrap();
    assert_eq!(app.tracks[0].path, lower);
    app.undo_last();
    assert_eq!(app.tracks[0].path, a);
}

#[test]
fn atomic_edits_preserve_original_on_failure_and_commit_on_success() {
    let tmp = tempfile::tempdir().unwrap();
    for ext in ["mp3", "m4a", "flac"] {
        let p = fixture(tmp.path(), "Nhạc", ext);
        let before = fs::read(&p).unwrap();
        let date = fs::metadata(&p).unwrap().modified().unwrap();
        let ch = BTreeMap::from([(Field::Title, "Bài mới".into())]);
        let opts = track::SaveOpts {
            dont_change_time: true,
            id3v1_policy: 2,
            ..Default::default()
        };
        let err = crate::file_ops::edit_copy(&p, true, |stage| {
            track::write_fields_then(stage, &ch, &opts, |_, _| {
                assert_eq!(track::read_track(stage).get(Field::Title), "Bài mới");
                Err("injected failure".into())
            })
        });
        assert_eq!(err.unwrap_err(), "injected failure");
        assert_eq!(fs::read(&p).unwrap(), before);
        assert_eq!(fs::metadata(&p).unwrap().modified().unwrap(), date);
        let mut app = app_for(std::slice::from_ref(&p));
        app.s.dont_change_timestamp = true;
        app.save_changes(0, ch).unwrap();
        assert_eq!(app.tracks[0].get(Field::Title), "Bài mới");
        assert_eq!(fs::metadata(&p).unwrap().modified().unwrap(), date);
        if let Some(ffmpeg) = std::env::var_os("TAGRENAME_TEST_FFMPEG") {
            let audio_hash = |path: &Path| {
                let output = std::process::Command::new(&ffmpeg)
                    .args(["-v", "error", "-i"])
                    .arg(path)
                    .args(["-map", "0:a:0", "-f", "hash", "-"])
                    .output()
                    .unwrap();
                assert!(output.status.success());
                output.stdout
            };
            let original = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures")
                .join(format!("silence.{ext}"));
            assert_eq!(audio_hash(&original), audio_hash(&p));
        }
        app.undo_last();
        assert_eq!(track::read_track(&p).get(Field::Title), "Original");
    }
}

#[test]
fn spreadsheet_import_resolves_only_unique_files_in_scope() {
    let tmp = tempfile::tempdir().unwrap();
    let a = fixture(&tmp.path().join("A"), "01", "mp3");
    let b = fixture(&tmp.path().join("B"), "01", "mp3");
    let mut app = app_for(&[a.clone(), b.clone()]);
    let sheet = tmp.path().join("edit.xlsx");
    let mut row = app.tracks[0].clone();
    row.set(Field::Title, "Imported".into());
    crate::export::export(&[&row], &["File name".into(), "Title".into()], 0, &sheet).unwrap();
    app.open_export();
    let mut d = app.dlg.export.take().unwrap();
    d.import_path = sheet.to_string_lossy().into();
    assert!(app.run_import(&mut d));
    assert!(d.result.contains("01.mp3"));
    assert!(app.tracks.iter().all(|t| t.get(Field::Title) == "Original"));
    app.highlighted = BTreeSet::from([1]);
    d.import_selected_only = true;
    assert!(!app.run_import(&mut d));
    assert_eq!(track::read_track(&b).get(Field::Title), "Original");
    approve(&mut app);
    assert_eq!(track::read_track(&a).get(Field::Title), "Original");
    assert_eq!(track::read_track(&b).get(Field::Title), "Imported");
}

#[test]
fn folder_album_scope_survives_sort_and_failed_files_skip_post_action() {
    let tmp = tempfile::tempdir().unwrap();
    let paths: Vec<_> = (0..10)
        .map(|i| fixture(tmp.path(), &format!("{i:02}"), "mp3"))
        .collect();
    let mut app = app_for(&paths);
    app.focus = Some(4);
    app.highlighted = BTreeSet::from([4]);
    app.cmd_web(false, true);
    app.sync_album_files();
    assert_eq!(app.dlg.web.as_ref().unwrap().files.len(), 10);
    app.sort_col = Some("File name".into());
    app.sort_asc = false;
    app.rows_dirty = true;
    app.sync_album_files();
    let mut d = app.dlg.web.take().unwrap();
    assert_eq!(d.files, (0..10).rev().collect::<Vec<_>>());
    d.cover = Some(vec![42]);
    d.write_cover = true;
    d.clear_release();
    assert!(d.cover.is_none() && !d.write_cover);
    d.detail = Some(AlbumDetail {
        tracks: vec![
            TrackInfo {
                title: "One".into(),
                ..Default::default()
            };
            2
        ],
        ..Default::default()
    });
    d.write = BTreeSet::from([Field::Title]);
    let mut perms = fs::metadata(&paths[8]).unwrap().permissions();
    perms.set_readonly(true);
    fs::set_permissions(&paths[8], perms).unwrap();
    app.s.actions = vec![crate::settings::RenameAction {
        name: "test".into(),
        use_file_mask: true, steps: vec![],
        file_mask: "%2".into(),
        use_folder_mask: false,
        folder_mask: String::new(),
        spaces_to_underscores: false,
    }];
    d.action_after = Some(0);
    app.write_web_album(&d);
    app.dlg.web = Some(d);
    approve(&mut app);
    assert!(app.dlg.message.as_ref().unwrap().contains("08.mp3"));
    assert!(tmp.path().join("One.mp3").exists());
    assert!(paths[..9].iter().all(|p| p.exists()));
    assert_eq!(app.highlighted, BTreeSet::from([4]));
    assert!(app.tracks[..9]
        .iter()
        .all(|t| t.get(Field::Title) == "Original"));
    let mut perms = fs::metadata(&paths[8]).unwrap().permissions();
    perms.set_readonly(false);
    fs::set_permissions(&paths[8], perms).unwrap();
}

#[test]
fn filter_applies_to_new_rows_and_manual_hides_survive_filter_changes() {
    let mut app = app_for(&[]);
    app.filter_field = "Title".into();
    app.filter_text = "Keep".into();
    app.apply_filter();
    for title in ["Keep", "Hidden", "Keep too"] {
        let mut t = Track::default();
        t.set(Field::Title, title.into());
        app.tracks.push(t);
    }
    app.hidden.insert(2);
    app.rebuild_rows();
    assert_eq!(app.display_files(), vec![0]);
    app.filter_text.clear();
    app.apply_filter();
    assert_eq!(app.display_files(), vec![0, 1]);
    app.show_all();
    assert_eq!(app.display_files(), vec![0, 1, 2]);
}

#[test]
fn published_rename_preview_rejects_late_conflicts() {
    let dir = tempfile::tempdir().unwrap();
    let p = fixture(dir.path(), "source", "mp3");
    let mut app = app_for(std::slice::from_ref(&p));
    app.highlighted.insert(0);
    app.set_mode(crate::ui_modes::Mode::Rename);
    app.s.rename_mask = "%2".into();
    app.s.dont_rename_if_exists = false;
    app.update_preview();
    let dest = app.preview.as_ref().unwrap().rename.as_ref().unwrap()[0]
        .target
        .clone()
        .unwrap()
        .unwrap();
    fs::write(&dest, b"do not overwrite").unwrap();
    app.cmd_rename();
    assert_eq!(fs::read(dest).unwrap(), b"do not overwrite");
    assert!(p.exists() && app.history.past.is_empty());
}

#[test]
fn swap_targets_obey_policy_and_shortcut_opens_rename_mode() {
    use eframe::egui;
    let dir = tempfile::tempdir().unwrap();
    let paths = [
        fixture(dir.path(), "A", "mp3"),
        fixture(dir.path(), "B", "mp3"),
    ];
    let mut app = app_for(&paths);
    let mut input = egui::RawInput::default();
    input.events.push(egui::Event::Key {
        key: egui::Key::F4,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Default::default(),
    });
    egui::Context::default()
        .run_ui(input, |ui| app.handle_keys(ui.ctx()))
        .textures_delta
        .clear();
    assert_eq!(app.s.mode, crate::ui_modes::Mode::Rename);
    app.tracks[0].set(Field::Title, "B".into());
    app.tracks[1].set(Field::Title, "A".into());
    app.s.dont_rename_if_exists = true;
    // Trading names replaces nothing, so it is allowed; a name that stays taken isn't.
    assert!(app
        .rename_plan(&[0, 1], "%2", None, false)
        .iter()
        .all(|s| s.target.is_ok()));
    assert!(app.rename_plan(&[0], "%2", None, false)[0].target.is_err());
    app.s.dont_rename_if_exists = false;
    let plan = app.rename_plan(&[0, 1], "%2", None, false);
    let expected: Vec<_> = plan
        .iter()
        .map(|s| s.target.clone().unwrap().unwrap())
        .collect();
    app.do_rename(plan);
    assert_eq!(
        app.tracks
            .iter()
            .map(|t| t.path.clone())
            .collect::<Vec<_>>(),
        expected
    );
    assert!(expected.iter().all(|p| p.exists()));
    app.undo_last();
    assert!(paths.iter().all(|p| p.exists()));
}

#[test]
fn refresh_and_saved_tags_reapply_active_filter() {
    let tmp = tempfile::tempdir().unwrap();
    let p = fixture(tmp.path(), "Tệp", "mp3");
    let mut app = app_for(std::slice::from_ref(&p));
    app.filter_field = "Title".into();
    app.filter_text = "Original".into();
    app.apply_filter();
    app.open_folder(tmp.path().into());
    while app.loading.is_some() {
        app.poll_loading();
        std::thread::yield_now();
    }
    assert_eq!(app.display_files(), vec![0]);
    app.save_changes(0, BTreeMap::from([(Field::Title, "Changed".into())]))
        .unwrap();
    assert!(app.display_files().is_empty());
    assert!(app.selection_or_focus().is_empty());
}

#[test]
fn cover_export_uses_image_bytes_and_text_export_preserves_escaping() {
    let dir = tempfile::tempdir().unwrap();
    for (fmt, ext) in [
        (image::ImageFormat::Png, "png"),
        (image::ImageFormat::Jpeg, "jpg"),
    ] {
        let mut bytes = std::io::Cursor::new(Vec::new());
        image::DynamicImage::new_rgb8(2, 2)
            .write_to(&mut bytes, fmt)
            .unwrap();
        track::write_folder_picture(dir.path(), "folder", bytes.get_ref()).unwrap();
        assert_eq!(
            fs::read(dir.path().join(format!("folder.{ext}"))).unwrap(),
            bytes.into_inner()
        );
    }
    let mut t = Track::default();
    t.set(Field::Title, "A,\"B\" & <C>".into());
    for (format, expected) in [
        (1, "\"A,\"\"B\"\" & <C>\""),
        (2, "A,&quot;B&quot; &amp; &lt;C&gt;"),
        (3, "A,&quot;B&quot; &amp; &lt;C&gt;"),
        (4, "\"A,\"\"B\"\" & <C>\""),
    ] {
        let p = dir.path().join("export");
        crate::export::export(&[&t], &["Title".into()], format, &p).unwrap();
        assert!(fs::read_to_string(&p).unwrap().contains(expected));
    }
}

#[test]
fn batch_worker_undo_retries_only_failed_file() {
    let dir = tempfile::tempdir().unwrap();
    let paths = [
        fixture(dir.path(), "A", "mp3"),
        fixture(dir.path(), "B", "flac"),
    ];
    let mut app = app_for(&paths);
    app.bulk_edit(&[0, 1], |_, _| {
        BTreeMap::from([(Field::Title, "changed".into())])
    });
    let progress = std::sync::Arc::new(std::sync::Mutex::new(crate::app::FileProgress::default()));
    app.file_progress = Some(progress.clone());
    let job = app.file_job.take().unwrap();
    let mut app = std::thread::spawn(move || {
        job(&mut app);
        approve(&mut app);
        app
    })
    .join()
    .unwrap();
    {
        let snapshot = progress.lock().unwrap();
        assert_eq!(
            (
                snapshot.total,
                snapshot.saved,
                snapshot.failed,
                snapshot.skipped
            ),
            (2, 2, 0, 0)
        );
        assert!(snapshot.current.is_empty());
    }
    assert_eq!(app.history.past.len(), 1);
    let temp = dir.path().join("moved.flac");
    fs::rename(&paths[1], &temp).unwrap();
    app.undo_last();
    assert_eq!(app.history.past[0].items.len(), 1);
    assert_eq!(track::read_track(&paths[0]).get(Field::Title), "Original");
    fs::rename(temp, &paths[1]).unwrap();
    app.undo_last();
    assert!(app.history.past.is_empty());
    assert_eq!(track::read_track(&paths[1]).get(Field::Title), "Original");
}

#[test]
fn settings_roundtrip_padding_and_failed_destination() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let mut s = crate::settings::Settings::default();
    for kb in [64, 300, 2000] {
        s.max_padding_kb = kb;
        s.save_to(&path).unwrap();
        let loaded: crate::settings::Settings =
            serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(loaded.save_opts().padding_kb, kb);
    }
    let before = fs::read(&path).unwrap();
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        let _locked = fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&path)
            .unwrap();
        assert!(s.save_to(&path).is_err());
    }
    assert!(s.save_to(&path.join("invalid")).is_err());
    assert_eq!(fs::read(&path).unwrap(), before);
}

#[test]
fn mixed_library_playlist_and_unreadable_track() {
    let tmp = tempfile::tempdir().unwrap();
    let paths: Vec<_> = ["mp3", "m4a", "flac"]
        .iter()
        .map(|ext| fixture(tmp.path(), "Bài hát", ext))
        .collect();
    let app = app_for(&paths);
    let refs: Vec<_> = app.tracks.iter().collect();
    let out = tmp.path().join("list.m3u8");
    crate::playlist::write(&refs, &out, &app.playlist_opts()).unwrap();
    let playlist = fs::read_to_string(out).unwrap();
    for p in paths {
        assert!(playlist.contains(p.file_name().unwrap().to_str().unwrap()));
    }
    let p = tmp.path().join("hỏng.mp3");
    fs::write(&p, b"corrupt").unwrap();
    assert!(track::read_track(&p).error.is_some());
    assert!(track::save_fields(&p, &BTreeMap::new(), &Default::default()).is_err());
    assert_eq!(fs::read(p).unwrap(), b"corrupt");
}

/// Compare peak working sets by launching this case alone in two fresh processes.
#[test]
#[ignore]
fn long_lyrics_export_memory() {
    let tmp = tempfile::tempdir().unwrap();
    let mut track = Track::default();
    track.set(Field::Lyrics, "Lời bài hát ".repeat(4096));
    let path = tmp.path().join("lyrics.csv");
    if std::env::var_os("TAGRENAME_BASELINE_CSV").is_some() {
        // Previous CSV writer retained the complete output. Fixture has no CSV delimiters.
        let mut out = String::from("\u{feff}Lyrics\r\n");
        for _ in 0..1000 {
            out.push_str(track.get(Field::Lyrics));
            out.push_str("\r\n");
        }
        fs::write(&path, out).unwrap();
    } else {
        crate::export::export(&vec![&track; 1000], &["Lyrics".into()], 1, &path).unwrap();
    }
    assert_eq!(
        fs::metadata(path).unwrap().len(),
        "\u{feff}Lyrics\r\n".len() as u64 + 1000 * (track.get(Field::Lyrics).len() as u64 + 2)
    );
}

/// Manual release benchmark. All writes target disposable synthetic music.
#[test]
#[ignore]
fn library_performance() {
    use eframe::egui;
    use std::time::{Duration, Instant};
    fn percentile(mut us: Vec<u128>, pct: usize) -> f64 {
        us.sort_unstable();
        us[(us.len() * pct).div_ceil(100) - 1] as f64 / 1000.0
    }
    let tmp = tempfile::tempdir().unwrap();
    let mut app = app_for(&[]);
    let mut paths = vec![];
    for size in [1000, 10000] {
        for i in paths.len()..size {
            let p = tmp.path().join(format!("Nhạc-{i:05}.mp3"));
            fs::write(&p, include_bytes!("../tests/fixtures/silence.mp3")).unwrap();
            paths.push(p);
        }
        let mut first = vec![];
        let mut end = vec![];
        for run in 0..5 {
            let start = Instant::now();
            app.open_folder(tmp.path().to_owned());
            let mut initial = true;
            while app.loading.is_some() {
                app.poll_loading();
                if initial && !app.tracks.is_empty() {
                    first.push(start.elapsed().as_micros());
                    initial = false;
                }
                std::thread::sleep(Duration::from_millis(1));
            }
            assert_eq!(app.tracks.len(), size);
            end.push(start.elapsed().as_micros());
            if run == 0 {
                println!(
                    "OPEN_FIRST size={size} first_ms={} total_ms={}",
                    first[0] / 1000,
                    end[0] / 1000
                );
            }
        }
        println!(
            "OPEN size={size} first_ms={} total_ms={}",
            percentile(first, 50),
            percentile(end, 50)
        );
        let mut stopped = vec![];
        for _ in 0..5 {
            let mut workers = vec![];
            for _ in 0..3 {
                app.open_folder(tmp.path().to_owned());
                workers.push(app.load_cancel.clone());
            }
            let start = Instant::now();
            app.cancel_loading();
            while workers
                .iter()
                .enumerate()
                .any(|(i, w)| std::sync::Arc::strong_count(w) > if i == 2 { 2 } else { 1 })
            {
                assert!(start.elapsed() < Duration::from_secs(10));
                std::thread::yield_now();
            }
            stopped.push(start.elapsed().as_micros());
        }
        println!(
            "STOP size={size} worker_exit_ms={}",
            percentile(stopped, 50)
        );
        app.tracks = paths.iter().map(|p| track::read_track(p)).collect();
        app.rebuild_rows();
        let ctx = egui::Context::default();
        app.s.show_folders = false;
        app.s.show_inspector = false;
        let mut frames = vec![];
        let mut select = vec![];
        let mut preview = vec![];
        for run in 0..5 {
            let start = Instant::now();
            app.select_all();
            select.push(start.elapsed().as_micros());
            app.set_mode(crate::ui_modes::Mode::Parse);
            app.s.parse_mask = if run % 2 == 0 { "%2" } else { "%1-%2" }.into();
            let start = Instant::now();
            app.update_preview();
            preview.push(start.elapsed().as_micros());
            for j in 0..20 {
                app.focus = Some((j * 317 + run * 31) % size);
                app.scroll_to_focus = true;
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1280., 720.),
                    )),
                    ..Default::default()
                };
                let start = Instant::now();
                ctx.run_ui(input, |ui| app.draw(ui)).textures_delta.clear();
                frames.push(start.elapsed().as_micros());
            }
        }
        println!(
            "UI size={size} frame_p95_ms={} select_ms={} preview_ms={}",
            percentile(frames, 95),
            percentile(select, 50),
            percentile(preview, 50)
        );
        if size == 1000 {
            for n in [100, 1000] {
                let ids: Vec<_> = (0..n).collect();
                let mut queue = vec![];
                let mut total = vec![];
                for run in 0..5 {
                    let start = Instant::now();
                    app.bulk_edit(&ids, |_, _| {
                        BTreeMap::from([(Field::Title, format!("run-{n}-{run}"))])
                    });
                    queue.push(start.elapsed().as_micros());
                    let job = app.file_job.take().unwrap();
                    app = std::thread::spawn(move || {
                        job(&mut app);
                        approve(&mut app);
                        app
                    })
                    .join()
                    .unwrap();
                    assert!(app.dlg.message.is_none());
                    total.push(start.elapsed().as_micros());
                }
                println!(
                    "WRITE size={n} queue_max_ms={} total_ms={} ok={n}",
                    percentile(queue, 100),
                    percentile(total, 50)
                );
            }
            let mut t = Track::default();
            t.set(Field::Lyrics, "Lời bài hát ".repeat(4096));
            let tracks = vec![&t; 1000];
            let p = tmp.path().join("lyrics.csv");
            let mut elapsed = vec![];
            for _ in 0..5 {
                let start = Instant::now();
                crate::export::export(&tracks, &["Lyrics".into()], 1, &p).unwrap();
                elapsed.push(start.elapsed().as_micros());
            }
            println!(
                "CSV bytes={} median_ms={}",
                fs::metadata(p).unwrap().len(),
                percentile(elapsed, 50)
            );
        }
    }
}
#[test]
#[ignore = "requires MusicBrainz and Cover Art Archive"]
fn live_musicbrainz_album_write() {
    let tmp = tempfile::tempdir().unwrap();
    let path = fixture(tmp.path(), "Bản sao", "mp3");
    let mut app = app_for(std::slice::from_ref(&path));
    app.open_web(false, vec![0], false);
    let mut dialog = app.dlg.web.take().unwrap();
    let results = crate::web::search("Radiohead", "OK Computer", "").expect("MusicBrainz search");
    let release = results
        .iter()
        .find(|r| r.title == "OK Computer" && r.artist == "Radiohead" && r.track_count == 12)
        .expect("Radiohead release with 12 tracks");
    std::thread::sleep(std::time::Duration::from_millis(1100));
    let album = crate::web::load_album(&release.id).expect("MusicBrainz release details");
    assert_eq!(album.tracks[0].title, "Airbag");
    let pictures=crate::provider::pictures(&album.id).expect("Cover Art Archive");
    let front=pictures.iter().find(|p|p.kind.contains("Front")).unwrap_or(&pictures[0]);
    let cover=crate::provider::picture(&album.id,&front.id).expect("Cover Art Archive image");
    let decoded = image::load_from_memory(&cover).expect("decode downloaded cover");
    println!(
        "release={} title={} cover={}x{} bytes={}",
        album.id,
        album.title,
        decoded.width(),
        decoded.height(),
        cover.len()
    );
    dialog.detail = Some(album);
    dialog.cover = Some(cover.clone());
    dialog.write_cover = true;
    app.write_web_album(&dialog);
    approve(&mut app);
    assert!(app.dlg.message.is_none(), "{:?}", app.dlg.message);
    let saved = track::read_track(&path);
    assert_eq!(saved.get(Field::Artist), "Radiohead");
    assert_eq!(saved.get(Field::Album), "OK Computer");
    assert_eq!(saved.get(Field::Title), "Airbag");
    assert_eq!(track::read_cover(&path).unwrap().0, cover);
    assert!(fs::read_dir(tmp.path())
        .unwrap()
        .filter_map(Result::ok)
        .any(|entry| entry.path() != path
            && fs::read(entry.path()).ok().as_deref() == Some(cover.as_slice())));
}

#[test]
fn move_updates_groups_and_undo_even_when_old_name_is_reused() {
    for recursive in [true, false] {
        let tmp = tempfile::tempdir().unwrap();
        let a = fixture(tmp.path(), "song", "mp3");
        let dest = tmp.path().join("sub");
        fs::create_dir(&dest).unwrap();
        let mut app = app_for(std::slice::from_ref(&a));
        app.folder = tmp.path().to_owned();
        app.s.search_subfolders = recursive;
        app.s.flat_list = false;
        app.save_changes(0, BTreeMap::from([(Field::Title, "Edited".into())]))
            .unwrap();
        app.highlighted.insert(0);
        app.rebuild_rows();
        let rev = app.data_rev;
        app.copy_move_files(&dest, true);
        assert!(app.rows_dirty);
        app.rebuild_rows();
        assert!(app.data_rev > rev);
        if recursive {
            assert!(matches!(&app.rows[0], crate::app::Row::Folder(p, 1) if p == &dest));
        } else {
            assert!(app.tracks.is_empty());
        }
        fixture(tmp.path(), "song", "mp3");
        track::save_fields(
            &a,
            &BTreeMap::from([(Field::Title, "Different".into())]),
            &app.s.save_opts(),
        )
        .unwrap();
        let replacement = fs::read(&a).unwrap();
        app.undo_last();
        assert_eq!(fs::read(&a).unwrap(), replacement);
        assert_eq!(
            track::read_track(&dest.join("song.mp3")).get(Field::Title),
            "Original"
        );
        assert!(!app.can_undo());
    }
}

#[test]
fn both_undo_types_reject_replacements_and_allow_retry() {
    let tmp = tempfile::tempdir().unwrap();
    let original = fixture(tmp.path(), "song", "mp3");
    let mut app = app_for(std::slice::from_ref(&original));
    app.save_changes(0, BTreeMap::from([(Field::Title, "Edited".into())]))
        .unwrap();
    app.rename_one(0, "new").unwrap();
    for name in ["new", "song"] {
        let path = tmp.path().join(format!("{name}.mp3"));
        let parked = tmp.path().join("parked.mp3");
        fs::rename(&path, &parked).unwrap();
        fixture(tmp.path(), name, "mp3");
        let replacement = fs::read(&path).unwrap();
        app.dlg.message = None;
        app.undo_last();
        assert!(app.dlg.message.is_some() && app.can_undo());
        assert_eq!(fs::read(&path).unwrap(), replacement);
        fs::remove_file(&path).unwrap();
        fs::rename(parked, &path).unwrap();
        app.undo_last();
    }
    assert!(!app.can_undo());
    assert_eq!(track::read_track(&original).get(Field::Title), "Original");
}

#[test]
fn undo_follows_folder_extension_and_repeated_atomic_saves() {
    let tmp = tempfile::tempdir().unwrap();
    let old = tmp.path().join("a");
    let new = tmp.path().join("b");
    let path = fixture(&old, "song", "m4a");
    let mut app = app_for(&[path]);
    app.highlighted.insert(0);
    for title in ["First", "Second"] {
        app.frame_no += 1;
        app.save_changes(0, BTreeMap::from([(Field::Title, title.into())]))
            .unwrap();
    }
    app.rename_one(0, "renamed").unwrap();
    fs::rename(&old, &new).unwrap();
    app.follow_folder(&old, &new);
    app.change_extension(&["m4a"], "m4b");
    assert!(new.join("renamed.m4b").exists());
    app.undo_last();
    assert!(new.join("renamed.m4a").exists());
    app.undo_last();
    let path = new.join("song.m4a");
    assert!(path.exists());
    for expected in ["First", "Original"] {
        app.undo_last();
        assert_eq!(track::read_track(&path).get(Field::Title), expected);
    }
    assert!(!app.can_undo());
}

#[test]
fn transfer_never_replaces_existing_destination() {
    let tmp = tempfile::tempdir().unwrap();
    let src = fixture(tmp.path(), "song", "mp3");
    let dst = tmp.path().join("other.mp3");
    fs::write(&dst, b"keep").unwrap();
    assert!(crate::file_ops::copy_new(&src, &dst).is_err());
    assert!(crate::file_ops::move_new(&src, &dst).is_err());
    assert_eq!(fs::read(&dst).unwrap(), b"keep");
    assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 2);
    fs::remove_file(&dst).unwrap();
    crate::file_ops::copy_new(&src, &dst).unwrap();
    assert_eq!(fs::read(src).unwrap(), fs::read(dst).unwrap());
}

#[test]
fn move_between_temp_and_workspace_preserves_undo() {
    let tmp = tempfile::tempdir().unwrap();
    let dest = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).unwrap();
    let src = fixture(tmp.path(), "song", "mp3");
    let mut app = app_for(std::slice::from_ref(&src));
    app.highlighted.insert(0);
    app.save_changes(0, BTreeMap::from([(Field::Title, "Edited".into())]))
        .unwrap();
    app.rename_one(0, "changed").unwrap();
    app.copy_move_files(dest.path(), true);
    let moved = dest.path().join("changed.mp3");
    assert!(moved.exists() && !tmp.path().join("changed.mp3").exists());
    app.undo_last();
    assert!(src.exists() && !moved.exists());
    app.undo_last();
    assert_eq!(track::read_track(&src).get(Field::Title), "Original");
    assert!(!app.can_undo());
}

pub(crate) fn with_safety(path: &Path, storage: &Path) -> App {
    let mut a = app_for(&[path.to_path_buf()]);
    a.screenshot = None;
    a.s.backup_dir = storage.display().to_string();
    a
}

#[test]
fn history_roundtrip_branch_and_external_change() {
    let dir = tempfile::tempdir().unwrap();
    let p = fixture(dir.path(), "old", "mp3");
    let mut app = app_for(std::slice::from_ref(&p));
    let tags = |t: &str| BTreeMap::from([(Field::Title, t.to_owned())]);
    app.save_changes(0, tags("First")).unwrap();
    app.rename_one(0, "next").unwrap();
    app.frame_no += 1;
    app.save_changes(0, BTreeMap::from([(Field::Album, "New album".into())]))
        .unwrap();
    for _ in 0..3 {
        app.undo_last();
    }
    assert_eq!(track::read_track(&p).get(Field::Title), "Original");
    assert!(!app.can_undo());
    for _ in 0..3 {
        app.redo_last();
    }
    let next = dir.path().join("next.mp3");
    let after = track::read_track(&next);
    assert_eq!(after.get(Field::Title), "First");
    assert_eq!(after.get(Field::Album), "New album");
    assert!(!app.can_redo());
    app.undo_last();
    assert!(app.can_redo());
    app.frame_no += 1;
    app.save_changes(0, tags("Branch")).unwrap();
    assert!(!app.can_redo());
    let id = crate::file_ops::file_id(&next).unwrap();
    track::write_fields(&next, &tags("Outside"), &app.s.save_opts()).unwrap();
    assert_eq!(id, crate::file_ops::file_id(&next).unwrap());
    app.undo_last();
    assert!(app.dlg.message.is_some() && !app.can_redo());
    assert_eq!(track::read_track(&next).get(Field::Title), "Outside");
}

#[test]
fn backup_after_restart_and_corruption() {
    use crate::{safety::*, ui_safety::Review};
    let dir = tempfile::tempdir().unwrap();
    let p = fixture(dir.path(), "Nhạc", "mp3");
    let image = include_bytes!("../assets/app-icon.png").to_vec();
    track::save_fields(
        &p,
        &BTreeMap::from([(Field::Title, "Đường Về".into())]),
        &Default::default(),
    )
    .unwrap();
    let mut app = with_safety(&p, dir.path());
    track::set_covers(&p, std::slice::from_ref(&image), &app.s.save_opts()).unwrap();
    let before = fs::read(&p).unwrap();
    let changes = BTreeMap::from([
        (Field::Title, "Edited".into()),
        (Field::Album, "Keep".into()),
    ]);
    // Simulate an external cover edit. A stale write must leave the file intact.
    assert!(app.save_changes(0, changes.clone()).is_err());
    assert_eq!(fs::read(&p).unwrap(), before);
    app.refresh_track(0);
    app.save_changes(0, changes).unwrap();
    let backups = root(&app.s, true);
    let r = records(&backups).unwrap().pop().unwrap();
    assert_eq!(fs::read(r.data(&backups)).unwrap(), before);
    let opts = app.s.save_opts();
    app.guarded_edit(&p, "cover", |stage| track::set_covers(stage, &[], &opts))
        .unwrap();
    drop(app);
    let mut app = with_safety(&p, dir.path());
    let mut review = Review::load(&backups, r.clone(), p.clone()).unwrap();
    review.fields.insert(Field::Title);
    review.covers = true;
    app.apply_review(review).unwrap();
    let actual = track::read_track(&p);
    assert_eq!(actual.get(Field::Title), "Đường Về");
    if let Some(ffmpeg) = std::env::var_os("TAGRENAME_TEST_FFMPEG") {
        let hash = |file: &Path| {
            let out = std::process::Command::new(&ffmpeg)
                .args(["-v", "error", "-i"])
                .arg(file)
                .args(["-map", "0:a:0", "-f", "hash", "-"])
                .output()
                .unwrap();
            assert!(out.status.success());
            out.stdout
        };
        let original = fixture(dir.path(), "before", "mp3");
        assert_eq!(hash(&p), hash(&original));
    }
    assert_eq!(actual.get(Field::Album), "Keep");
    assert_eq!(track::read_cover(&p).unwrap().0, image);
    let mut full = Review::load(&backups, r.clone(), p.clone()).unwrap();
    full.entire = true;
    app.apply_review(full).unwrap();
    assert_eq!(fs::read(&p).unwrap(), before);
    fs::write(r.data(&backups), b"broken").unwrap();
    assert!(Review::load(&backups, r, p.clone()).is_err());
    assert_eq!(fs::read(&p).unwrap(), before);
    assert_eq!(records(&root(&app.s, false)).unwrap().len(), 4);
}

#[test]
fn failed_backup_blocks_write_and_allows_checked_retry() {
    use crate::safety::*;
    let dir = tempfile::tempdir().unwrap();
    let p = fixture(dir.path(), "song", "flac");
    let before = fs::read(&p).unwrap();
    let mut app = with_safety(&p, dir.path());
    let changes = BTreeMap::from([(Field::Title, "Fixed".into())]);
    app.s.backup_mb = 0;
    assert!(app.save_changes(0, changes).is_err());
    assert_eq!(fs::read(&p).unwrap(), before);
    let log = records(&root(&app.s, false)).unwrap();
    assert_eq!(log[0].state, "error");
    app.s.backup_mb = 16;
    app.retry_tags(&log[0].key).unwrap();
    assert_eq!(track::read_track(&p).get(Field::Title), "Fixed");
    assert!(app.retry_tags(&log[0].key).is_err());
    assert_eq!(records(&root(&app.s, true)).unwrap().len(), 1);
}

#[test]
fn id3_unicode_output_and_legacy_options() {
    let old: crate::settings::Settings =
        serde_json::from_str(r#"{"id3_ascii":true,"review_file_name":"legacy"}"#).unwrap();
    assert!(old.backup_enabled && old.id3_ascii);
    let dir = tempfile::tempdir().unwrap();
    let json = dir.path().join("s.json");
    old.save_to(&json).unwrap();
    let again: crate::settings::Settings =
        serde_json::from_slice(&fs::read(json).unwrap()).unwrap();
    assert_eq!(again.review_file_name, "legacy");
    let p = fixture(dir.path(), "song", "mp3");
    let title = "Đường về 東京";
    track::save_fields(
        &p,
        &BTreeMap::from([(Field::Title, title.into())]),
        &again.save_opts(),
    )
    .unwrap();
    assert_eq!(track::read_track(&p).get(Field::Title), title);
    let bytes = fs::read(&p).unwrap();
    assert_eq!(&bytes[..4], b"ID3\x03");
    let at = bytes.windows(4).position(|w| w == b"TIT2").unwrap();
    assert_eq!(bytes[at + 10], 1, "UTF-16 in ID3v2.3");
}

#[test]
fn many_renames_and_redo_chain() {
    let dir = tempfile::tempdir().unwrap();
    let p = fixture(dir.path(), "A", "mp3");
    let mut app = app_for(std::slice::from_ref(&p));
    for name in ["B", "C", "D"] {
        app.rename_one(0, name).unwrap();
    }
    for name in ["C", "B", "A"] {
        app.undo_last();
        assert!(dir.path().join(format!("{name}.mp3")).is_file());
    }
    for name in ["B", "C", "D"] {
        app.redo_last();
        assert!(dir.path().join(format!("{name}.mp3")).is_file());
    }
    assert!(!app.can_redo());
}

#[test]
fn partial_redo_keeps_failures_and_retry_scope() {
    let tmp = tempfile::tempdir().unwrap();
    let paths = [
        fixture(tmp.path(), "A", "mp3"),
        fixture(tmp.path(), "B", "mp3"),
    ];
    let mut app = app_for(&paths);
    for i in 0..2 {
        app.save_changes(i, BTreeMap::from([(Field::Title, "batch".into())]))
            .unwrap();
    }
    app.undo_last();
    let parked = tmp.path().join("parked.mp3");
    fs::rename(&paths[1], &parked).unwrap();
    app.redo_last();
    assert_eq!(app.history.future[0].items.len(), 1);
    assert_eq!(app.history.past[0].items.len(), 1);
    fs::rename(&parked, &paths[1]).unwrap();
    app.redo_last();
    assert!(!app.can_redo());
    assert_eq!(app.history.past.len(), 1);
    for p in &paths {
        assert_eq!(track::read_track(p).get(Field::Title), "batch");
    }
    app.undo_last();
    for p in &paths {
        assert_eq!(track::read_track(p).get(Field::Title), "Original");
    }
}

#[test]
fn journal_batch_totals_cancel_and_storage_failure() {
    use crate::safety::*;
    let tmp = tempfile::tempdir().unwrap();
    let paths: Vec<_> = (0..10)
        .map(|i| fixture(tmp.path(), &format!("{i}"), "mp3"))
        .collect();
    let mut app = app_for(&paths);
    app.screenshot = None;
    app.s.backup_dir = tmp.path().display().to_string();
    let plan = paths
        .iter()
        .enumerate()
        .map(|(i, _)| {
            let target = tmp.path().join(format!("after{i}.mp3"));
            crate::app::RenameStep {
                file: i,
                requested: Some(target.clone()),
                target: match i {
                    7 | 8 => Err("test".into()),
                    9 => Ok(None),
                    _ => Ok(Some(target)),
                },
            }
        })
        .collect();
    app.do_rename(plan);
    let log = root(&app.s, false);
    let r = records(&log).unwrap();
    let count = |s: &str| r.iter().filter(|x| x.state == s).count();
    assert_eq!(
        (r.len(), count("ok"), count("error"), count("skipped")),
        (10, 7, 2, 1)
    );
    assert!(r.iter().all(|x| x.batch == r[0].batch));
    app.file_progress = Some(Default::default());
    app.file_progress
        .as_ref()
        .unwrap()
        .lock()
        .unwrap()
        .cancel
        .store(true, std::sync::atomic::Ordering::Relaxed);
    app.undo_last();
    assert_eq!(app.history.past[0].items.len(), 7);
    assert_eq!(
        records(&log)
            .unwrap()
            .iter()
            .filter(|x| x.state == "cancelled")
            .count(),
        7
    );
    app.file_progress = None;
    let blocked = root(&app.s, true);
    fs::write(&blocked, b"blocked").unwrap();
    let current = app.tracks[0].path.clone();
    let before = fs::read(&current).unwrap();
    assert!(app
        .save_changes(0, BTreeMap::from([(Field::Title, "unsafe".into())]))
        .is_err());
    assert_eq!(fs::read(&current).unwrap(), before);
}

#[test]
fn fit_columns_once_keeps_manual_width() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app_for(&[fixture(dir.path(), "song", "mp3")]);
    app.s.auto_fit_columns = true;
    app.s.columns = vec!["File name".into(), "Title".into()];
    let ctx = eframe::egui::Context::default();
    ctx.run_ui(Default::default(), |ui| app.file_list(ui))
        .textures_delta
        .clear();
    assert!(app.s.column_widths["Title"] > 0.);
    app.s.column_widths.insert("Title".into(), 210.);
    ctx.run_ui(Default::default(), |ui| app.file_list(ui))
        .textures_delta
        .clear();
    assert_eq!(app.s.column_widths["Title"], 210.);
}

#[test]
fn stale_review_is_refused_and_no_backup_mode_still_logs() {
    use crate::{safety::*, ui_safety::Review};
    let dir = tempfile::tempdir().unwrap();
    let p = fixture(dir.path(), "song", "m4a");
    let mut app = with_safety(&p, dir.path());
    app.save_changes(0, BTreeMap::from([(Field::Title, "First".into())]))
        .unwrap();
    let backups = root(&app.s, true);
    let r = records(&backups).unwrap().pop().unwrap();
    let mut review = Review::load(&backups, r, p.clone()).unwrap();
    review.fields.insert(Field::Title);
    app.s.backup_enabled = false;
    app.save_changes(0, BTreeMap::from([(Field::Title, "Second".into())]))
        .unwrap();
    let before = fs::read(&p).unwrap();
    assert!(app.apply_review(review).is_err());
    assert_eq!(fs::read(&p).unwrap(), before);
    assert_eq!(records(&backups).unwrap().len(), 1);
    assert_eq!(records(&root(&app.s, false)).unwrap().len(), 3);
}

#[test]
fn history_limits_and_failed_new_write_preserves_redo() {
    let dir = tempfile::tempdir().unwrap();
    let p = fixture(dir.path(), "song", "mp3");
    let mut app = with_safety(&p, dir.path());
    for n in 0..33 {
        app.rename_one(0, &format!("t{n}")).unwrap();
    }
    assert_eq!(app.history.past.len(), 30);
    app.undo_last();
    app.s.backup_mb = 0;
    assert!(app
        .save_changes(0, BTreeMap::from([(Field::Title, "blocked".into())]))
        .is_err());
    assert!(app.can_redo());
    app.redo_last();
    assert!(dir.path().join("t32.mp3").exists());
}

#[cfg(windows)]
#[test]
fn locked_file_does_not_block_other_undo_items() {
    use std::os::windows::fs::OpenOptionsExt;
    let dir = tempfile::tempdir().unwrap();
    let a = fixture(dir.path(), "A", "mp3");
    let b = fixture(dir.path(), "B", "mp3");
    let mut app = app_for(&[a.clone(), b.clone()]);
    for i in 0..2 {
        app.save_changes(i, BTreeMap::from([(Field::Title, "changed".into())]))
            .unwrap();
    }
    let lock = fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&b)
        .unwrap();
    app.undo_last();
    assert_eq!(app.history.past[0].items.len(), 1);
    assert_eq!(track::read_track(&a).get(Field::Title), "Original");
    drop(lock);
    assert_eq!(track::read_track(&b).get(Field::Title), "changed");
    app.undo_last();
    assert_eq!(track::read_track(&b).get(Field::Title), "Original");
    assert_eq!(app.history.future[0].items.len(), 2);
}

#[test]
fn interrupted_backup_keeps_original_and_never_resumes_automatically() {
    use crate::safety::*;
    let dir = tempfile::tempdir().unwrap();
    let p = fixture(dir.path(), "song", "mp3");
    let mut app = with_safety(&p, dir.path());
    let before = fs::read(&p).unwrap();
    let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        app.guarded_edit(&p, "tags", |stage| {
            fs::write(stage, b"incomplete").unwrap();
            panic!("injected interruption before commit")
        })
    }));
    assert!(ran.is_err());
    drop(app);
    let app = with_safety(&p, dir.path());
    assert!(app.file_job.is_none());
    assert_eq!(records(&root(&app.s, false)).unwrap()[0].state, "running");
    assert_eq!(records(&root(&app.s, true)).unwrap().len(), 1);
    assert_eq!(fs::read(&p).unwrap(), before);
}

#[test]
fn approved_batch_does_not_reapply_omitted_save_rules() {
    let tmp = tempfile::tempdir().unwrap();
    let paths = [
        fixture(tmp.path(), "one", "mp3"),
        fixture(tmp.path(), "two", "flac"),
    ];
    let original = paths
        .iter()
        .map(|p| fs::read(p).unwrap())
        .collect::<Vec<_>>();
    let mut app = app_for(&paths);
    app.s.always_copy_artist_to_album_artist = true;
    let old = app.tracks[0].clone();
    let changes = BTreeMap::from([
        (Field::Artist, "Tên nghệ sĩ".into()),
        (Field::Album, "Rejected".into()),
        (Field::Title, String::new()),
    ]);
    app.bulk_edit(&[0, 1], |_, _| changes.clone());
    app.file_job.take().unwrap()(&mut app);
    let mut plan = app.review.take().unwrap();
    for (idx, p) in paths.iter().enumerate() {
        assert_eq!(fs::read(p).unwrap(), original[idx]);
    }
    assert_eq!(plan.rows[0].values[&Field::AlbumArtist], "Tên nghệ sĩ");
    plan.rows[0]
        .omitted
        .extend([Field::Album, Field::AlbumArtist]);
    plan.rows[1].on = false;
    app.apply_plan(plan);
    let saved = track::read_track(&paths[0]);
    assert_eq!(saved.get(Field::Title), "");
    assert_eq!(saved.get(Field::Artist), "Tên nghệ sĩ");
    for f in [Field::Album, Field::AlbumArtist] {
        assert_eq!(saved.get(f), old.get(f));
    }
    assert_eq!(fs::read(&paths[1]).unwrap(), original[1]);
    app.undo_last();
    assert_eq!(track::read_track(&paths[0]).get(Field::Title), "Original");
}

#[test]
fn invalidated_plan_cannot_write() {
    let tmp = tempfile::tempdir().unwrap();
    let paths = [
        fixture(tmp.path(), "song", "mp3"),
        fixture(tmp.path(), "other", "mp3"),
    ];
    for variant in 0..5 {
        let mut app = app_for(&paths);
        app.prepare_review(
            vec![(0, BTreeMap::from([(Field::Title, "Rejected".into())]))],
            Default::default(),
            vec![],
        );
        let plan = app.review.take().unwrap();
        match variant {
            0 => {
                app.highlighted.insert(1);
            }
            1 => app.s.trim_year_timestamp = !app.s.trim_year_timestamp,
            2 => app.rebuild_rows(),
            3 => {
                fs::rename(&paths[0], tmp.path().join("parked.mp3")).unwrap();
                fixture(tmp.path(), "song", "mp3");
            }
            _ => app.tracks.swap(0, 1),
        }
        let before = fs::read(&paths[0]).unwrap();
        app.apply_plan(plan);
        assert!(app.dlg.message.is_some(), "{variant}");
        assert_eq!(fs::read(&paths[0]).unwrap(), before);
        assert_eq!(track::read_track(&paths[1]).get(Field::Title), "Original");
    }
}

#[test]
fn csv_import_handles_bom_quotes_and_cancel() {
    let tmp = tempfile::tempdir().unwrap();
    let p = fixture(tmp.path(), "Bài, hát", "mp3");
    let mut app = app_for(std::slice::from_ref(&p));
    let mut t = app.tracks[0].clone();
    let value = "Tựa, \"nhạc\"";
    t.set(Field::Title, value.into());
    let csv = tmp.path().join("tags.csv");
    crate::export::export(&[&t], &["File name".into(), "Title".into()], 1, &csv).unwrap();
    let before = fs::read(&p).unwrap();
    app.open_export();
    let mut d = app.dlg.export.take().unwrap();
    d.import_path = csv.display().to_string();
    assert!(!app.run_import(&mut d));
    assert_eq!(
        app.review.as_ref().unwrap().rows[0].values[&Field::Title],
        value
    );
    app.close_index_dialogs();
    assert!(app.review.is_none());
    assert_eq!(fs::read(&p).unwrap(), before);
    assert!(!app.run_import(&mut d));
    approve(&mut app);
    assert_eq!(track::read_track(&p).get(Field::Title), value);
}

#[test]
fn album_omitted_image_skips_embedded_and_folder_writes() {
    let tmp = tempfile::tempdir().unwrap();
    let p = fixture(tmp.path(), "test", "mp3");
    let mut app = app_for(std::slice::from_ref(&p));
    let bytes = include_bytes!("../assets/app-icon.png").to_vec();
    let album = crate::review::Album {
        original: Some(bytes.clone()),
        embedded: Some(bytes),
        ..Default::default()
    };
    app.prepare_review(
        vec![(0, BTreeMap::from([(Field::Title, "Text only".into())]))],
        album,
        vec![],
    );
    app.review.as_mut().unwrap().rows[0].cover = false;
    approve(&mut app);
    assert_eq!(track::read_track(&p).get(Field::Title), "Text only");
    assert!(track::read_cover(&p).is_none());
    assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 1);
}

#[test]
fn approved_art_and_title_preserve_reviewed_values() {
    let tmp = tempfile::tempdir().unwrap();
    let p = fixture(tmp.path(), "test", "mp3");
    let mut app = app_for(std::slice::from_ref(&p));
    app.s.cover_file_name = "folder".into();
    let bytes = include_bytes!("../assets/app-icon.png").to_vec();
    let album = crate::review::Album {
        original: Some(bytes.clone()),
        embedded: Some(bytes.clone()),
        ..Default::default()
    };
    app.prepare_review(
        vec![(0, BTreeMap::from([(Field::Title, "Title + art".into())]))],
        album,
        vec![],
    );
    assert!(track::read_cover(&p).is_none());
    approve(&mut app);
    assert_eq!(track::read_track(&p).get(Field::Title), "Title + art");
    assert_eq!(track::read_cover(&p).unwrap().0, bytes);
    assert!(tmp.path().join("folder.png").exists());
}

#[test]
fn invalid_rating_is_not_silently_written() {
    let tmp = tempfile::tempdir().unwrap();
    let p = fixture(tmp.path(), "test", "mp3");
    let mut app = app_for(std::slice::from_ref(&p));
    let before = fs::read(&p).unwrap();
    app.prepare_review(
        vec![(
            0,
            BTreeMap::from([(Field::Title, "new".into()), (Field::Rating, "9".into())]),
        )],
        Default::default(),
        vec![],
    );
    approve(&mut app);
    assert_eq!(fs::read(&p).unwrap(), before);
    assert!(app.dlg.message.is_some());
}
