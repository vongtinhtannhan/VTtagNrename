use crate::{
    fields::Field,
    regression::{app_for, fixture},
    track::{self, Track},
    web::{AlbumDetail, TrackInfo},
};
use std::{collections::BTreeMap, fs};
#[test]
fn reload_draft() {
    let dir = tempfile::tempdir().unwrap();
    let path = fixture(dir.path(), "Old", "mp3");
    let mut app = app_for(&[path]);
    app.folder = dir.path().into();
    app.insp.built = true;
    app.insp.files = vec![0];
    app.insp.values.insert(Field::Title, "Chưa lưu".into());
    app.insp.dirty.insert(Field::Title);
    assert!(app.inspector_has_edits());
    app.reload();
    app.cancel_loading();
    assert!(app.inspector_has_edits());
    let other = tempfile::tempdir().unwrap();
    app.open_folder(other.path().to_owned());
    assert_eq!(app.folder, dir.path());
    assert_eq!(app.insp.values[&Field::Title], "Chưa lưu");
}
#[test]
fn replaced_before_review() {
    let dir = tempfile::tempdir().unwrap();
    let path = fixture(dir.path(), "Old", "mp3");
    let mut app = app_for(std::slice::from_ref(&path));
    fs::rename(&path, dir.path().join("first.mp3")).unwrap();
    fixture(dir.path(), "Old", "mp3");
    track::save_fields(
        &path,
        &BTreeMap::from([(Field::Artist, "Other artist".into())]),
        &app.s.save_opts(),
    )
    .unwrap();
    let new = track::read_track(&path);
    assert_ne!(
        new.version.as_ref().unwrap().0,
        app.tracks[0].version.as_ref().unwrap().0
    );
    assert_eq!(app.tracks[0].get(Field::Title), new.get(Field::Title));
    app.prepare_review(
        vec![(
            0,
            BTreeMap::from([(Field::Title, "Edit for first file".into())]),
        )],
        Default::default(),
        vec![],
    );
    if let Some(plan) = app.review.take() {
        app.apply_plan(plan)
    }
    let after = track::read_track(&path);
    assert_eq!(after.get(Field::Title), new.get(Field::Title));
}
#[test]
fn ambiguous_pair() {
    let mut tracks = vec![Track::default(); 2];
    tracks[0].seconds = 101;
    tracks[1].seconds = 100;
    let mut a = AlbumDetail::default();
    a.tracks.push(TrackInfo {
        disc: 1,
        number: 1,
        seconds: 100,
        ..Default::default()
    });
    let forward = crate::provider::pair(&[0, 1], &tracks, &a);
    let reverse = crate::provider::pair(&[1, 0], &tracks, &a);
    assert_eq!(forward, reverse);
    assert_eq!(forward[&1], Some(0));
    tracks[0].seconds = 100;
    assert!(crate::provider::pair(&[0, 1], &tracks, &a)
        .values()
        .all(Option::is_none));
}
#[test]
fn unicode_parse() {
    let mut t = Track::default();
    t.path = "kA.mp3".into();
    assert_eq!(
        crate::text::parse_file_name("K%2", &t, false).unwrap(),
        vec![(Field::Title, "A".into())]
    );
}
#[test]
fn unicode_case() {
    assert_eq!(crate::text::keep_case_words("İẞ", &["ABC".into()]), "İẞ");
}
#[test]
fn unicode_replace() {
    assert_eq!(crate::text::replace_ci("İẞ", "i", "I"), "İẞ");
}
#[test]
fn replaced_inspector() {
    let dir = tempfile::tempdir().unwrap();
    let path = fixture(dir.path(), "Old", "mp3");
    let mut app = app_for(std::slice::from_ref(&path));
    app.insp.built = true;
    app.insp.files = vec![0];
    app.insp.values.insert(Field::Title, "Draft".into());
    app.insp.dirty.insert(Field::Title);
    fs::rename(&path, dir.path().join("first.mp3")).unwrap();
    fixture(dir.path(), "Old", "mp3");
    let new = track::read_track(&path);
    assert_ne!(
        new.version.as_ref().unwrap().0,
        app.tracks[0].version.as_ref().unwrap().0
    );
    app.inspector_save();
    if let Some(job) = app.file_job.take() {
        job(&mut app)
    }
    let after = track::read_track(&path);
    assert_eq!(after.get(Field::Title), new.get(Field::Title));
}

#[test]
fn undo_survives_refresh() {
    let tmp = tempfile::tempdir().unwrap();
    let path = fixture(tmp.path(), "A", "mp3");
    let mut app = app_for(&[path]);
    app.folder = tmp.path().into();
    app.save_changes(0, BTreeMap::from([(Field::Title, "New title".into())]))
        .unwrap();
    assert!(app.can_undo());
    app.reload();
    app.cancel_loading();
    assert!(app.can_undo());
    app.reload();
    let start = std::time::Instant::now();
    while app.loading.is_some() {
        assert!(start.elapsed().as_secs() < 10);
        app.poll_loading();
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    app.rebuild_rows();
    assert_eq!(app.tracks[0].get(Field::Title), "New title");
    app.undo_last();
    assert_eq!(
        track::read_track(&app.tracks[0].path).get(Field::Title),
        "Original"
    );
    app.redo_last();
    assert_eq!(
        track::read_track(&app.tracks[0].path).get(Field::Title),
        "New title"
    );
    let other = tempfile::tempdir().unwrap();
    app.open_folder(other.path().to_owned());
    app.cancel_loading();
    assert!(!app.can_undo());
}
