//! The window keeps still: panels are in their final place from the first frame that is shown.

use crate::app::App;
use crate::fields::Field;
use crate::regression::{app_for, fixture};
use crate::ui_modes::Mode;
use eframe::egui;

/// Where every text is drawn, for the passes that reach the screen.
fn frames(a: &mut App, size: egui::Vec2, n: usize) -> Vec<Vec<(String, i32, i32)>> {
    let ctx = egui::Context::default();
    crate::theme::install(&ctx, &a.s);
    (0..n)
        .map(|i| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                time: Some(i as f64 / 60.0),
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| a.draw(ui));
            out.textures_delta.clear();
            out.shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    egui::Shape::Text(t) => Some((t.galley.text().to_string(), t.pos.x.round() as i32, t.pos.y.round() as i32)),
                    _ => None,
                })
                .collect()
        })
        .collect()
}

/// The first text that is somewhere else one frame later.
fn moved(f: &std::path::PathBuf, font: f32, size: egui::Vec2, mode: Mode, tab: u8, selected: bool) -> Option<String> {
    let mut a = app_for(std::slice::from_ref(f));
    a.s.font_size = font;
    a.s.show_folders = true;
    a.tracks[0].fields.insert(Field::custom("BARCODE"), "893001".into());
    a.set_mode(mode);
    a.insp.tab = tab;
    if selected {
        a.highlighted.insert(0);
        a.focus = Some(0);
    }
    let seen = frames(&mut a, size, 12);
    seen.windows(2).find_map(|w| w[0].iter().zip(&w[1]).find(|(x, y)| x != y).map(|(x, y)| format!("{x:?} -> {y:?}")))
}

#[test]
fn nothing_moves_after_the_first_frame() {
    let mut wrong = vec![];
    let modes = [(Mode::Tags, 0), (Mode::Tags, 1), (Mode::Tags, 2), (Mode::Tags, 3), (Mode::Tags, 4), (Mode::Tags, 5), (Mode::Tags, 6), (Mode::Rename, 0), (Mode::Parse, 0), (Mode::Album, 0)];
    let d = tempfile::tempdir().unwrap();
    let f = fixture(d.path(), "Một bài hát có tên khá dài để thử xem khung có giãn ra không", "mp3");
    for font in [13.0, 14.0, 17.0] {
        for size in [egui::vec2(1000.0, 650.0), egui::vec2(1210.0, 752.0), egui::vec2(1900.0, 1000.0)] {
            for (mode, tab) in modes {
                for selected in [false, true] {
                    // Other tests switch the language of the whole process for a moment: look again then.
                    let moved = (0..4).map(|_| moved(&f, font, size, mode, tab, selected)).find(Option::is_none);
                    if moved.is_none() {
                        wrong.push(format!("font {font} {size:?} {mode:?} tab {tab} selected {selected}"));
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} cases\n{}", wrong.len(), wrong.join("\n"));
}

/// The progress card stays where it is while its contents change.
#[test]
fn the_loading_card_keeps_its_place() {
    let ctx = egui::Context::default();
    let mut a = app_for(&[]);
    crate::theme::install(&ctx, &a.s);
    a.loading_sample();
    let mut place = vec![];
    let current = a.load_current.clone();
    // Looking for files, then nothing read yet, then a long name, then almost done.
    for (found, done, name) in [(0, 0, ""), (900, 0, ""), (900, 12, current.repeat(9).as_str()), (900, 890, current.as_str())] {
        (a.load_found, a.load_done, a.load_current) = (found, done, name.into());
        for _ in 0..4 {
            let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 750.0))), ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| a.loading_overlay(ui.ctx()));
            out.textures_delta.clear();
            place.extend(ctx.memory(|m| m.area_rect(egui::Id::unique("loading_card"))));
        }
    }
    // The first one is measured before it is shown.
    let r = place[1];
    assert!(place[1..].iter().all(|p| (p.min - r.min).length() < 0.5 && (p.max - r.max).length() < 0.5), "{place:?}");
}

/// While files are written on another thread the window keeps showing what was there.
#[test]
fn the_window_stays_visible_while_saving() {
    let ctx = egui::Context::default();
    let mut a = app_for(&[]);
    crate::theme::install(&ctx, &a.s);
    let input = || egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 750.0))), ..Default::default() };
    let mut frozen = vec![];
    let mut before = ctx.run_ui(input(), |ui| {
        a.draw(ui);
        frozen = crate::ui_loading::snapshot(ui.ctx());
    });
    before.textures_delta.clear();
    let mut after = ctx.run_ui(input(), |ui| crate::ui_loading::show_snapshot(ui.ctx(), &frozen));
    after.textures_delta.clear();
    let texts = |o: &egui::FullOutput| o.shapes.iter().filter(|s| matches!(s.shape, egui::Shape::Text(_))).count();
    assert!(texts(&before) > 20);
    assert_eq!(texts(&before), texts(&after));
}

/// MP3 has one frame for label and publisher, which lofty reads as the publisher.
#[test]
fn the_label_of_an_mp3_comes_back() {
    let d = tempfile::tempdir().unwrap();
    for ext in ["mp3", "flac", "m4a"] {
        let p = fixture(d.path(), "x", ext);
        let mut a = app_for(std::slice::from_ref(&p));
        for v in ["Parlophone", "Hãng Phim Trẻ", ""] {
            a.save_changes(0, std::collections::BTreeMap::from([(Field::Label, v.to_string())])).unwrap();
            assert_eq!(crate::track::read_track(&p).get(Field::Label), v, "{ext}");
        }
    }
}

/// A value of the right kind for each field.
fn sample(f: Field) -> &'static str {
    match f {
        Field::Rating => "4",
        Field::Track | Field::Disc => "3/12",
        Field::Bpm => "128",
        Field::Year => "2019",
        Field::ReleaseTime => "2019-05-01",
        Field::SeasonNr | Field::EpisodeNr | Field::VideoKind => "2",
        Field::Isrc => "VNA011900001",
        _ if f.is_flag() => "1",
        _ => match format!("{f:?}") {
            n if n.contains("Gain") => "-6.50 dB",
            n if n.contains("Peak") => "0.950000",
            n if n.contains("Url") => "https://example.com/a",
            _ => "Phố cổ",
        },
    }
}

/// What is typed into a field is there when the file is read again.
#[test]
fn every_field_comes_back() {
    let d = tempfile::tempdir().unwrap();
    let mut lost = vec![];
    for ext in ["mp3", "flac", "m4a", "ogg", "wma", "wv"] {
        for &f in crate::fields::ALL.iter() {
            if f.mp4_only() && ext != "m4a" {
                continue;
            }
            let v = sample(f);
            let p = fixture(d.path(), "x", ext);
            let mut a = app_for(std::slice::from_ref(&p));
            let r = a.save_changes(0, std::collections::BTreeMap::from([(f, v.to_string())]));
            let back = crate::track::read_track(&p).get(f).to_string();
            if r.is_err() || back != v {
                lost.push(format!("{ext} {f:?}: {v:?} -> {back:?} {r:?}"));
            }
        }
    }
    assert!(lost.is_empty(), "{} lost\n{}", lost.len(), lost.join("\n"));
}

/// Changing one field leaves every other one alone, and each can be emptied again.
#[test]
fn one_edit_keeps_the_other_fields() {
    let d = tempfile::tempdir().unwrap();
    let mut wrong = vec![];
    for ext in ["mp3", "flac", "m4a", "ogg", "wma", "wv"] {
        let p = fixture(d.path(), "x", ext);
        let mut a = app_for(std::slice::from_ref(&p));
        let fields: Vec<Field> = crate::fields::ALL.iter().copied().filter(|f| ext == "m4a" || !f.mp4_only()).collect();
        let all: std::collections::BTreeMap<_, _> = fields.iter().map(|&f| (f, sample(f).to_string())).collect();
        let _ = a.save_changes(0, all);
        a.save_changes(0, [(Field::Title, "Khác".to_string())].into()).unwrap();
        let t = crate::track::read_track(&p);
        for &f in fields.iter().filter(|&&f| f != Field::Title) {
            if t.get(f) != sample(f) {
                wrong.push(format!("{ext} {f:?} kept: {:?}", t.get(f)));
            }
        }
        let _ = a.save_changes(0, fields.iter().map(|&f| (f, String::new())).collect());
        let t = crate::track::read_track(&p);
        wrong.extend(fields.iter().filter(|&&f| !t.get(f).is_empty()).map(|&f| format!("{ext} {f:?} still there: {:?}", t.get(f))));
        wrong.extend(t.fields.keys().filter(|f| f.is_custom()).map(|f| format!("{ext} {f:?} appeared")));
    }
    assert!(wrong.is_empty(), "{} wrong\n{}", wrong.len(), wrong.join("\n"));
}

/// The app writes ID3v2.3, which has no frames for these: they must survive the change of version.
#[test]
fn an_id3v24_tag_loses_nothing() {
    use lofty::config::WriteOptions;
    use lofty::tag::{ItemKey, Tag, TagExt, TagType};
    let d = tempfile::tempdir().unwrap();
    let p = fixture(d.path(), "x", "mp3");
    let mut tag = Tag::new(TagType::Id3v2);
    for (k, v) in [
        (ItemKey::Mood, "Vui"),
        (ItemKey::TrackTitleSortOrder, "Pho"),
        (ItemKey::TrackArtistSortOrder, "Son"),
        (ItemKey::AlbumTitleSortOrder, "Ha Noi"),
        (ItemKey::ReleaseDate, "2019-05-01"),
        (ItemKey::SetSubtitle, "Đĩa một"),
        (ItemKey::UnsyncLyrics, "Lời\nbài"),
    ] {
        assert!(tag.insert_text(k, v.into()));
    }
    tag.save_to_path(&p, WriteOptions::default()).unwrap();
    let check = |when: &str| {
        let t = crate::track::read_track(&p);
        for (f, v) in [
            (Field::Mood, "Vui"),
            (Field::SortTitle, "Pho"),
            (Field::SortArtist, "Son"),
            (Field::SortAlbum, "Ha Noi"),
            (Field::ReleaseTime, "2019-05-01"),
            (Field::Lyrics, "Lời\nbài"),
        ] {
            assert_eq!(t.get(f), v, "{f:?} {when}");
        }
    };
    check("before");
    let mut a = app_for(std::slice::from_ref(&p));
    a.save_changes(0, [(Field::Title, "Khác".to_string())].into()).unwrap();
    check("after an edit");
    assert_eq!(crate::track::read_track(&p).get(Field::custom("DISCSUBTITLE")), "Đĩa một");
    crate::track::set_covers(&p, &[], &Default::default()).unwrap();
    check("after a cover change");
}

/// A value the file can't hold is an error, not "saved".
#[test]
fn a_value_that_is_lost_is_reported() {
    let d = tempfile::tempdir().unwrap();
    for (ext, f, v) in [("mp3", Field::Track, "abc"), ("m4a", Field::SeasonNr, "hai"), ("wv", Field::Disc, "x"), ("mp3", Field::ArtistUrl, "https://ví.vn/ệ")] {
        let p = fixture(d.path(), "x", ext);
        let before = std::fs::read(&p).unwrap();
        let mut a = app_for(std::slice::from_ref(&p));
        assert!(a.save_changes(0, [(f, v.to_string())].into()).is_err(), "{ext} {f:?} {v}: {:?}", crate::track::read_track(&p).get(f));
        assert!(std::fs::read(&p).unwrap() == before, "{ext} {f:?}: the file changed");
    }
    // Same meaning, written another way: no complaint.
    for (ext, f, v) in [("mp3", Field::Track, "03/012"), ("mp3", Field::Rating, "0"), ("flac", Field::Compilation, "0"), ("mp3", Field::Genre, "17")] {
        let p = fixture(d.path(), "x", ext);
        app_for(&[p]).save_changes(0, [(f, v.to_string())].into()).unwrap();
    }
}

/// "APETAGEX" at the wrong distance from the end of the file looks like an ID3v1 tag.
#[test]
fn an_ape_tag_of_any_length_is_read_back() {
    let d = tempfile::tempdir().unwrap();
    let p = fixture(d.path(), "x", "wv");
    for n in 1..80 {
        for f in [Field::Title, Field::custom("BARCODE")] {
            let v = "a".repeat(n);
            crate::track::save_fields(&p, &[(f, v.clone())].into(), &Default::default()).unwrap();
            let t = crate::track::read_track(&p);
            assert_eq!(t.get(f), v, "{f:?} {n}");
            assert!(t.fields.keys().all(|k| *k == Field::Title || *k == Field::custom("BARCODE")), "{:?}", t.fields);
        }
    }
}

/// What another program wrote stays in the file, whatever is edited here.
#[test]
fn unknown_names_survive_an_edit_and_a_cover() {
    let d = tempfile::tempdir().unwrap();
    let f = Field::custom("MY_FIELD");
    let mut lost = vec![];
    for ext in ["mp3", "flac", "m4a", "ogg", "wv", "wma"] {
        let p = fixture(d.path(), "x", ext);
        crate::track::save_fields(&p, &[(f, "Giá trị ố".to_string())].into(), &Default::default()).unwrap();
        app_for(std::slice::from_ref(&p)).save_changes(0, [(Field::Title, "New".to_string())].into()).unwrap();
        if crate::track::read_track(&p).get(f) != "Giá trị ố" {
            lost.push(format!("{ext}: by an edit"));
        }
        crate::track::save_fields(&p, &[(f, "Giá trị ố".to_string())].into(), &Default::default()).unwrap();
        crate::track::set_covers(&p, &[], &Default::default()).unwrap();
        if crate::track::read_track(&p).get(f) != "Giá trị ố" {
            lost.push(format!("{ext}: by a cover"));
        }
    }
    assert!(lost.is_empty(), "{lost:?}");
}

/// A file as another program writes it: an APE tag of 131 bytes at the very end.
pub(crate) fn with_short_ape(folder: &std::path::Path, ext: &str) -> std::path::PathBuf {
    let p = fixture(folder, "short", ext);
    let mut audio = std::fs::read(&p).unwrap();
    if ext == "wv" {
        let at = audio.windows(8).position(|w| w == b"APETAGEX").unwrap();
        audio.truncate(at);
    }
    let mut items = vec![];
    for (k, v) in [("Title", "Pho"), ("Artist", "Son"), ("MY_FIELD", "abcdefghijklmno")] {
        items.extend((v.len() as u32).to_le_bytes());
        items.extend([0; 4]);
        items.extend(k.as_bytes());
        items.push(0);
        items.extend(v.as_bytes());
    }
    let end = |flags: u32| {
        let mut b = b"APETAGEX".to_vec();
        for n in [2000, items.len() as u32 + 32, 3, flags, 0, 0] {
            b.extend(n.to_le_bytes());
        }
        b
    };
    let tag = [end(0xa000_0000), items.clone(), end(0x8000_0000)].concat();
    assert_eq!(tag.len(), 131);
    audio.extend(tag);
    std::fs::write(&p, audio).unwrap();
    p
}

#[test]
fn a_short_ape_tag_of_another_program_is_not_id3v1() {
    let d = tempfile::tempdir().unwrap();
    let (f, png) = (Field::custom("MY_FIELD"), {
        let mut b = std::io::Cursor::new(vec![]);
        image::DynamicImage::new_rgb8(4, 4).write_to(&mut b, image::ImageFormat::Png).unwrap();
        b.into_inner()
    });
    let long = "abcdefghijklmno";
    let read = |p: &std::path::Path| crate::track::read_track(p);
    let p = with_short_ape(d.path(), "wv");
    let t = read(&p);
    assert_eq!((t.get(Field::Title), t.get(Field::Artist), t.get(f), t.has_id3v1), ("Pho", "Son", long, false), "{:?}", t.fields);
    assert_eq!(t.tag_types, ["APEv2"]);
    // An edit changes only what was edited.
    let mut a = app_for(std::slice::from_ref(&p));
    a.save_changes(0, [(Field::Album, "Ha Noi".to_string())].into()).unwrap();
    let t = read(&p);
    assert_eq!((t.get(Field::Title), t.get(Field::Album), t.get(f), t.has_id3v1), ("Pho", "Ha Noi", long, false), "{:?}", t.fields);
    let bytes = std::fs::read(&p).unwrap();
    assert_eq!(bytes.windows(8).filter(|w| w == b"APETAGEX").count(), 2, "one tag");
    // So does a cover.
    let p = with_short_ape(d.path(), "wv");
    crate::track::set_covers(&p, &[png], &Default::default()).unwrap();
    let t = read(&p);
    assert_eq!((t.get(Field::Title), t.get(f), t.cover.count), ("Pho", long, 1));
    // Removing the tags leaves the sound only.
    let p = with_short_ape(d.path(), "wv");
    let sound = std::fs::read(&p).unwrap().len() - 131;
    crate::track::remove_tags(&p, &Default::default(), true).unwrap();
    assert_eq!(std::fs::read(&p).unwrap().len(), sound);
    // An MP3 may have such a tag behind its ID3v2 tag.
    let p = with_short_ape(d.path(), "mp3");
    assert!(!read(&p).has_id3v1);
    let title = read(&p).get(Field::Title).to_string();
    app_for(std::slice::from_ref(&p)).save_changes(0, [(Field::Album, "Ha Noi".to_string())].into()).unwrap();
    let t = read(&p);
    assert_eq!((t.get(Field::Title), t.get(Field::Album), t.has_id3v1), (title.as_str(), "Ha Noi", false));
    assert!(t.tag_types.iter().any(|x| x == "APEv2"), "{:?}", t.tag_types);
}
