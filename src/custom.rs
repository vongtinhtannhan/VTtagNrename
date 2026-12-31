//! Fields with a name of their own: TXXX frames, free Vorbis and APE keys, iTunes "----" atoms.
//! lofty's common `Tag` drops their names, so they are read and written in each format's own way.

use crate::fields::Field;
use crate::history::Values;
use crate::i18n::tr;
use lofty::ape::{ApeFile, ApeItem, ApeTag};
use lofty::config::{ParseOptions, WriteOptions};
use lofty::file::{AudioFile, FileType};
use lofty::flac::FlacFile;
use lofty::id3::v2::{BinaryFrame, Frame, FrameId, Id3v2Tag};
use lofty::mp4::{Atom, AtomData, AtomIdent, Ilst, Mp4File};
use lofty::ogg::tag::VorbisComments;
use lofty::ogg::{OpusFile, SpeexFile, VorbisFile};
use lofty::tag::{ItemKey, ItemValue, TagExt, TagType};
use std::fs::File;
use std::path::Path;

/// Written by programs for themselves; of no use to a person.
pub fn technical(name: &str) -> bool {
    let n = name.to_uppercase();
    ["ITUN", "COVERART", "WMFSDK"].iter().any(|p| n.starts_with(p)) || ["ENCODER", crate::track::APE_FILLER, "ENCODER_OPTIONS", "ENCODERSETTINGS", "CUESHEET", "ACCURATERIP"].contains(&n.as_str())
}

/// The names under which these fields are kept where the format, or lofty, has no place for them.
/// They are the names other tag editors use.
fn aliases(tag: TagType) -> &'static [(Field, &'static str)] {
    use Field::*;
    match tag {
        // All but the last three exist in ID3v2.4 only, and the app writes ID3v2.3.
        TagType::Id3v2 => &[
            (Mood, "MOOD"),
            (SortTitle, "TITLESORT"),
            (SortArtist, "ARTISTSORT"),
            (SortAlbum, "ALBUMSORT"),
            (ReleaseTime, "RELEASETIME"),
            (ShowTitle, "TVSHOW"),
            (SortShow, "TVSHOWSORT"),
            (Podcast, PODCAST),
        ],
        TagType::VorbisComments => &[
            (Url, "WWW"),
            (OrigArtist, "ORIGARTIST"),
            (OrigLyricist, "ORIGLYRICIST"),
            (RadioStation, "NETRADIOSTATION"),
            (FileInfoUrl, "WWWAUDIOFILE"),
            (ArtistUrl, "WWWARTIST"),
            (AudioSourceUrl, "WWWAUDIOSOURCE"),
            (BuyCdUrl, "WWWCOMMERCIALINFO"),
            (RadioStationUrl, "WWWRADIOPAGE"),
            (Podcast, PODCAST),
            (PodcastCategory, "PODCASTCATEGORY"),
            (PodcastDesc, "PODCASTDESC"),
            (PodcastId, "PODCASTID"),
            (PodcastUrl, "PODCASTURL"),
            (ShowTitle, "TVSHOW"),
            (SortComposer, "COMPOSERSORT"),
            (SortShow, "TVSHOWSORT"),
        ],
        TagType::Mp4Ilst => &[
            (Url, "WWW"),
            (OrigArtist, "ORIGARTIST"),
            (OrigLyricist, "ORIGLYRICIST"),
            (RadioStation, "NETRADIOSTATION"),
            (FileInfoUrl, "WWWAUDIOFILE"),
            (ArtistUrl, "WWWARTIST"),
            (AudioSourceUrl, "WWWAUDIOSOURCE"),
            (BuyCdUrl, "WWWCOMMERCIALINFO"),
            (RadioStationUrl, "WWWRADIOPAGE"),
        ],
        TagType::Ape => &[
            (Url, "WWW"),
            (Bpm, "BPM"),
            (Rating, "RATING"),
            (OrigArtist, "ORIGARTIST"),
            (OrigLyricist, "ORIGLYRICIST"),
            (RadioStation, "NETRADIOSTATION"),
            (FileInfoUrl, "WWWAUDIOFILE"),
            (ArtistUrl, "WWWARTIST"),
            (AudioSourceUrl, "WWWAUDIOSOURCE"),
            (BuyCdUrl, "WWWCOMMERCIALINFO"),
            (RadioStationUrl, "WWWRADIOPAGE"),
            (InitialKey, "INITIALKEY"),
            (Podcast, PODCAST),
            (PodcastCategory, "PODCASTCATEGORY"),
            (PodcastDesc, "PODCASTDESC"),
            (PodcastId, "PODCASTID"),
            (PodcastUrl, "PODCASTURL"),
            (ShowTitle, "TVSHOW"),
            (SortComposer, "COMPOSERSORT"),
            (SortShow, "TVSHOWSORT"),
        ],
        _ => &[],
    }
}
const PODCAST: &str = "PODCAST";
/// iTunes marks a podcast with this frame; lofty can write but not read it.
const PCST: &str = "PCST";

pub fn alias(tag: TagType, f: Field) -> Option<&'static str> {
    aliases(tag).iter().find(|a| a.0 == f).map(|a| a.1)
}

/// The value as the app shows it ("" = none).
fn tidy(f: Field, v: String) -> String {
    match f {
        _ if f.is_flag() => if v.is_empty() || v == "0" || v.eq_ignore_ascii_case("false") { String::new() } else { "1".into() },
        // Stars, or per cent.
        Field::Rating => match v.trim().parse::<u32>() {
            Ok(0) | Err(_) => String::new(),
            Ok(n @ 1..=5) => n.to_string(),
            Ok(n) => n.div_ceil(20).min(5).to_string(),
        },
        _ => v,
    }
}

/// The app has a field of its own for this name.
fn shown(tag: TagType, name: &str) -> bool {
    use ItemKey::*;
    let known = |k: ItemKey| {
        crate::track::has_field(k)
            || matches!(k, TrackNumber | TrackTotal | DiscNumber | DiscTotal | Popularimeter | Year | IntegerBpm | UnsyncLyrics | EncoderSoftware | EncoderSettings)
    };
    technical(name) || [name.to_string(), name.to_uppercase()].iter().any(|n| ItemKey::from_key(tag, n).is_some_and(known))
}

/// The field for a name typed by the user, or why it can't be used.
pub fn new_field(name: &str) -> Result<Field, &'static str> {
    let name = name.trim();
    if name.len() < 2 || name.len() > 100 {
        return Err(tr("Type a name of 2 to 100 characters."));
    }
    // Vorbis and APE allow no other letters.
    if name.contains('=') || !name.chars().all(|c| c == ' ' || c.is_ascii_graphic()) {
        return Err(tr("Use letters without accents, digits, spaces and signs except =."));
    }
    let known = Field::from_key_name(name).is_some_and(|f| !f.is_custom()) || [TagType::VorbisComments, TagType::Id3v2, TagType::Ape].iter().any(|&t| {
        shown(t, name) || aliases(t).iter().any(|a| a.1.eq_ignore_ascii_case(name))
    });
    if known || name.to_lowercase().starts_with("custom:") {
        return Err(tr("The app already has a field for this. Look in the other tabs."));
    }
    Ok(Field::custom(name))
}

/// Calls `$act` with the tag of the opened file, whatever its concrete type.
macro_rules! with_tag {
    ($kind:expr, $file:expr, $opts:expr, id3 $id3:expr, vorbis $vorbis:expr, ilst $ilst:expr, ape $ape:expr) => {{
        let (f, o) = ($file, $opts);
        match $kind {
            FileType::Mpeg => lofty::mpeg::MpegFile::read_from(f, o).map(|x| $id3(x.id3v2())),
            FileType::Aac => lofty::aac::AacFile::read_from(f, o).map(|x| $id3(x.id3v2())),
            FileType::Wav => lofty::iff::wav::WavFile::read_from(f, o).map(|x| $id3(x.id3v2())),
            FileType::Aiff => lofty::iff::aiff::AiffFile::read_from(f, o).map(|x| $id3(x.id3v2())),
            FileType::Flac => FlacFile::read_from(f, o).map(|x| $vorbis(x.vorbis_comments())),
            FileType::Vorbis => VorbisFile::read_from(f, o).map(|x| $vorbis(Some(x.vorbis_comments()))),
            FileType::Opus => OpusFile::read_from(f, o).map(|x| $vorbis(Some(x.vorbis_comments()))),
            FileType::Speex => SpeexFile::read_from(f, o).map(|x| $vorbis(Some(x.vorbis_comments()))),
            FileType::Mp4 => Mp4File::read_from(f, o).map(|x| $ilst(x.ilst())),
            FileType::Ape => ApeFile::read_from(f, o).map(|x| $ape(x.ape())),
            FileType::Mpc => lofty::musepack::MpcFile::read_from(f, o).map(|x| $ape(x.ape())),
            FileType::WavPack => lofty::wavpack::WavPackFile::read_from(f, o).map(|x| $ape(x.ape())),
            _ => return Default::default(),
        }
    }};
}

type Pairs = Vec<(String, String)>;

fn id3_pairs(t: Option<&Id3v2Tag>) -> Pairs {
    let text = |f: &Frame| match f {
        Frame::UserText(x) => Some((x.description.to_string(), x.content.replace('\0', "; "))),
        _ if f.id().as_str() == PCST => Some((PODCAST.into(), "1".into())),
        _ => None,
    };
    t.into_iter().flat_map(|t| t.into_iter().filter_map(text)).filter(|(n, _)| !shown(TagType::Id3v2, n)).collect()
}
fn vorbis_pairs(t: Option<&VorbisComments>) -> Pairs {
    let all = t.into_iter().flat_map(|t| t.items());
    all.filter(|(n, _)| !shown(TagType::VorbisComments, n)).map(|(n, v)| (n.to_string(), v.to_string())).collect()
}
fn ilst_pairs(t: Option<&Ilst>) -> Pairs {
    let text = |a: &Atom| match (a.ident(), a.data().next()) {
        (AtomIdent::Freeform { mean, name }, Some(AtomData::UTF8(v) | AtomData::UTF16(v))) => {
            let known = shown(TagType::Mp4Ilst, &format!("----:{mean}:{name}")) || shown(TagType::VorbisComments, name);
            (!known).then(|| (name.to_string(), v.clone()))
        }
        _ => None,
    };
    t.into_iter().flat_map(|t| t.into_iter().filter_map(text)).collect()
}
fn ape_pairs(t: Option<&ApeTag>) -> Pairs {
    let text = |i: &ApeItem| match i.value() {
        ItemValue::Text(v) | ItemValue::Locator(v) => Some((i.key().to_string(), v.replace('\0', "; "))),
        _ => None,
    };
    t.into_iter().flat_map(|t| t.into_iter().filter_map(text)).filter(|(n, _)| !shown(TagType::Ape, n)).collect()
}

/// Add the custom fields, and the fields kept under a name (see `aliases`), to those of the common tag.
pub fn read_into(fields: &mut Values, path: &Path, kind: FileType) {
    for (f, v) in read(path, kind) {
        fields.entry(f).or_insert(v);
    }
}

fn read(path: &Path, kind: FileType) -> Values {
    let Ok(mut f) = File::open(path).and_then(crate::track::Source::new) else { return Default::default() };
    let options = ParseOptions::new().read_properties(false).read_cover_art(false);
    let pairs = with_tag!(kind, &mut f, options, id3 id3_pairs, vorbis vorbis_pairs, ilst ilst_pairs, ape ape_pairs);
    let mut out = Values::new();
    for (name, v) in pairs.unwrap_or_default() {
        if name.trim().is_empty() || v.is_empty() {
            continue;
        }
        let known = aliases(kind.primary_tag_type()).iter().find(|a| a.1.eq_ignore_ascii_case(&name));
        let f = known.map_or_else(|| Field::custom(&name), |a| a.0);
        // A key may be there several times.
        out.entry(f).and_modify(|old| *old = format!("{old}; {v}")).or_insert(v);
    }
    for (f, v) in out.iter_mut() {
        *v = tidy(*f, std::mem::take(v));
    }
    out.retain(|_, v| !v.is_empty());
    out
}

enum Tag {
    Id3(Id3v2Tag),
    Vorbis(VorbisComments),
    Ilst(Ilst),
    Ape(ApeTag),
}

/// Set the custom fields and those kept under a name (empty = remove). Everything else in the tag stays.
pub fn write(path: &Path, kind: FileType, changes: &Values, w: WriteOptions) -> Result<(), String> {
    let named = |(f, v): (&Field, &String)| match *f {
        Field::Custom(n) => Some((n, v.clone())),
        f => alias(kind.primary_tag_type(), f).map(|n| (n, tidy(f, v.clone()))),
    };
    let changes: Vec<(&str, String)> = changes.iter().filter_map(named).collect();
    let changes: Vec<(&str, &str)> = changes.iter().map(|(n, v)| (*n, v.as_str())).collect();
    if changes.is_empty() {
        return Ok(());
    }
    let err = |e: lofty::error::FileEncodingError| e.to_string();
    let same = |a: &str, b: &str| a.to_lowercase() == b.to_lowercase();
    // The pictures of a FLAC file are outside its comments: save the file as a whole.
    if kind == FileType::Flac {
        let mut flac = FlacFile::read_from(&mut File::open(path).map_err(|e| e.to_string())?, ParseOptions::new()).map_err(|e| e.to_string())?;
        let mut tag = flac.remove_vorbis_comments().unwrap_or_default();
        set_vorbis(&mut tag, &changes);
        flac.set_vorbis_comments(tag);
        return flac.save_to_path(path, w).map_err(err);
    }
    let tag = {
        let mut f = File::open(path).map_err(|e| e.to_string())?;
        read_tag(&mut f, kind)?
    };
    match tag {
        Tag::Id3(mut t) => {
            for (name, v) in changes {
                if name == PODCAST {
                    let id = FrameId::new(PCST).map_err(|e| e.to_string())?;
                    t.remove(&id).for_each(drop);
                    if !v.is_empty() {
                        t.insert(Frame::Binary(BinaryFrame::new(id, vec![0; 4])));
                    }
                    continue;
                }
                let old: Vec<String> = (&t).into_iter().filter_map(|f| if let Frame::UserText(x) = f { Some(x.description.to_string()) } else { None }).filter(|d| same(d, name)).collect();
                for d in &old {
                    t.remove_user_text(d);
                }
                if !v.is_empty() {
                    t.insert_user_text(old.into_iter().next().unwrap_or(name.into()), v.into());
                }
            }
            t.save_to_path(path, w).map_err(err)
        }
        Tag::Vorbis(mut t) => {
            set_vorbis(&mut t, &changes);
            t.save_to_path(path, w).map_err(err)
        }
        Tag::Ilst(mut t) => {
            for (name, v) in changes {
                let is = |a: &Atom| matches!(a.ident(), AtomIdent::Freeform { name: n, .. } if same(n, name));
                let old = (&t).into_iter().find(|a| is(a)).map(|a| a.ident().clone().into_owned());
                t.retain(|a| !is(a));
                if !v.is_empty() {
                    let ident = old.unwrap_or(AtomIdent::Freeform { mean: "com.apple.iTunes".into(), name: name.to_string().into() });
                    t.insert(Atom::new(ident, AtomData::UTF8(v.into())));
                }
            }
            t.save_to_path(path, w).map_err(err)
        }
        Tag::Ape(mut t) => {
            for (name, v) in changes {
                let old = (&t).into_iter().map(|i| i.key().to_string()).find(|k| same(k, name));
                let key = old.unwrap_or(name.into());
                t.remove(&key);
                if !v.is_empty() {
                    t.insert(ApeItem::new(key, ItemValue::Text(v.into())).map_err(|e| e.to_string())?);
                }
            }
            crate::track::save_ape(path, t, w)
        }
    }
}

fn read_tag(f: &mut File, kind: FileType) -> Result<Tag, String> {
    fn owned<T: Clone + Default>(t: Option<&T>) -> T {
        t.cloned().unwrap_or_default()
    }
    // `Default` of a Result doesn't exist, so an unknown kind is an empty Option here.
    let read = |f: &mut File| -> Option<Result<Tag, String>> {
        let r = with_tag!(kind, f, ParseOptions::new().read_properties(false),
            id3 |t| Tag::Id3(owned(t)), vorbis |t| Tag::Vorbis(owned(t)), ilst |t| Tag::Ilst(owned(t)), ape |t| Tag::Ape(owned(t)));
        Some(r.map_err(|e| e.to_string()))
    };
    read(f).unwrap_or_else(|| Err(tr("This format has no custom fields").into()))
}

fn set_vorbis(t: &mut VorbisComments, changes: &[(&str, &str)]) {
    for (name, v) in changes {
        let old = t.items().map(|(k, _)| k.to_string()).find(|k| k.eq_ignore_ascii_case(name));
        let key = old.unwrap_or(name.to_string());
        t.remove(&key).for_each(drop);
        if !v.is_empty() {
            t.push(key, v.to_string());
        }
    }
}
