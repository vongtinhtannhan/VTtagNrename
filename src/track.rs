//! Reading and writing music file tags (through the lofty library).

use crate::fields::Field;
use lofty::config::WriteOptions;
use lofty::file::{AudioFile, FileType, TaggedFile, TaggedFileExt};
use lofty::picture::{MimeType, Picture, PictureType};
use lofty::tag::items::popularimeter::{Popularimeter, StarRating};
use lofty::tag::{ItemKey, Tag, TagExt, TagType};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const MUSIC_EXTENSIONS: &[&str] = &[
    "mp3", "mp2", "mp1", "ogg", "oga", "opus", "spx", "flac", "m4a", "m4b", "m4r", "m4p", "mp4",
    "aac", "ape", "mpc", "mp+", "wv", "ofr", "ofs", "tta", "wav", "aif", "aiff", "aifc", "wma",
    "asf", "wmv", "dsf",
];

pub fn is_music_file(p: &Path) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .map(|e| MUSIC_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

#[derive(Clone, Debug, Default)]
pub struct CoverInfo {
    pub count: usize,
    pub bytes: usize,
    pub width: u32,
    pub height: u32,
    pub format: String,
}

#[derive(Clone, Debug, Default)]
pub struct Track {
    pub version:Option<crate::review::Version>,
    pub path: PathBuf,
    pub fields: BTreeMap<Field, String>,
    pub size: u64,
    pub modified: Option<std::time::SystemTime>,
    pub created: Option<std::time::SystemTime>,
    pub seconds: u64,
    pub bitrate: u32,
    pub codec:String,
    pub bitrate_mode:String,
    pub sample_rate: u32,
    pub bit_depth: u8,
    pub channels: u8,
    pub tag_types: Vec<String>,
    pub has_id3v1: bool,
    pub has_tag: bool,
    pub encoder: String,
    pub cover: CoverInfo,
    pub file_type: String,
    pub error: Option<String>,
    pub readable: bool,
}

impl Track {
    pub fn get(&self, f: Field) -> &str {
        self.fields.get(&f).map(|s| s.as_str()).unwrap_or("")
    }
    pub fn set(&mut self, f: Field, v: String) {
        if v.is_empty() {
            self.fields.remove(&f);
        } else {
            self.fields.insert(f, v);
        }
    }
    pub fn file_name(&self) -> String {
        self.path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()
    }
    pub fn stem(&self) -> String {
        self.path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()
    }
    pub fn ext(&self) -> String {
        self.path.extension().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()
    }
    pub fn folder(&self) -> PathBuf {
        self.path.parent().map(|p| p.to_path_buf()).unwrap_or_default()
    }
    pub fn play_time(&self) -> String {
        let s = self.seconds;
        if s >= 3600 {
            format!("{}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60)
        } else {
            format!("{}:{:02}", s / 60, s % 60)
        }
    }
    pub fn track_number(&self) -> Option<u32> {
        self.get(Field::Track).split('/').next().and_then(|s| s.trim().parse().ok())
    }
}

fn key_for(f: Field) -> Option<ItemKey> {
    use Field::*;
    Some(match f {
        Title => ItemKey::TrackTitle,
        Artist => ItemKey::TrackArtist,
        Album => ItemKey::AlbumTitle,
        Year => ItemKey::RecordingDate,
        Genre => ItemKey::Genre,
        Comment => ItemKey::Comment,
        Composer => ItemKey::Composer,
        OrigArtist => ItemKey::OriginalArtist,
        Copyright => ItemKey::CopyrightMessage,
        Url => ItemKey::PublisherUrl,
        EncodedBy => ItemKey::EncodedBy,
        Bpm => ItemKey::Bpm,
        TrackGain=>ItemKey::ReplayGainTrackGain,
        TrackPeak=>ItemKey::ReplayGainTrackPeak,
        AlbumGain=>ItemKey::ReplayGainAlbumGain,
        AlbumPeak=>ItemKey::ReplayGainAlbumPeak,
        Mood => ItemKey::Mood,
        Compilation => ItemKey::FlagCompilation,
        AlbumArtist => ItemKey::AlbumArtist,
        Conductor => ItemKey::Conductor,
        Lyricist => ItemKey::Lyricist,
        OrigLyricist => ItemKey::OriginalLyricist,
        Label => ItemKey::Label,
        RemixedBy => ItemKey::Remixer,
        RadioStation => ItemKey::InternetRadioStationName,
        FileInfoUrl => ItemKey::AudioFileUrl,
        ArtistUrl => ItemKey::TrackArtistUrl,
        AudioSourceUrl => ItemKey::AudioSourceUrl,
        BuyCdUrl => ItemKey::CommercialInformationUrl,
        RadioStationUrl => ItemKey::RadioStationUrl,
        Isrc => ItemKey::Isrc,
        CatalogNr => ItemKey::CatalogNumber,
        Grouping => ItemKey::ContentGroup,
        Subtitle => ItemKey::TrackSubtitle,
        ReleaseTime => ItemKey::ReleaseDate,
        InitialKey => ItemKey::InitialKey,
        Podcast => ItemKey::FlagPodcast,
        PodcastCategory => ItemKey::PodcastSeriesCategory,
        PodcastDesc => ItemKey::PodcastDescription,
        PodcastId => ItemKey::PodcastGlobalUniqueId,
        PodcastUrl => ItemKey::PodcastUrl,
        ShowTitle => ItemKey::ShowName,
        SortTitle => ItemKey::TrackTitleSortOrder,
        SortArtist => ItemKey::TrackArtistSortOrder,
        SortAlbumArtist => ItemKey::AlbumArtistSortOrder,
        SortAlbum => ItemKey::AlbumTitleSortOrder,
        SortComposer => ItemKey::ComposerSortOrder,
        SortShow => ItemKey::ShowNameSortOrder,
        Lyrics => ItemKey::Lyrics,
        Track | Disc | Rating | VideoKind | EpisodeId | SeasonNr | EpisodeNr => return None,
    })
}

const MP4_EXTRA: &[(Field, [u8; 4])] = &[
    (Field::VideoKind, *b"stik"),
    (Field::EpisodeId, *b"tven"),
    (Field::SeasonNr, *b"tvsn"),
    (Field::EpisodeNr, *b"tves"),
];

fn tag_type_name(t: TagType) -> &'static str {
    match t {
        TagType::Ape => "APEv2",
        TagType::Id3v1 => "ID3v1",
        TagType::Id3v2 => "ID3v2",
        TagType::Mp4Ilst => "MP4",
        TagType::VorbisComments => "Vorbis",
        TagType::RiffInfo => "RIFF INFO",
        TagType::AiffText => "AIFF",
        _ => "Other",
    }
}

pub fn file_type_name(t: FileType) -> String {
    match t {
        FileType::Aac => "AAC",
        FileType::Aiff => "AIFF",
        FileType::Ape => "APE",
        FileType::Flac => "FLAC",
        FileType::Mpeg => "MPEG",
        FileType::Mp4 => "MP4",
        FileType::Mpc => "MPC",
        FileType::Opus => "Opus",
        FileType::Vorbis => "Ogg Vorbis",
        FileType::Speex => "Speex",
        FileType::Wav => "WAV",
        FileType::WavPack => "WavPack",
        _ => "Other",
    }
    .to_string()
}

/// Fields read from one lofty tag into our map.
pub fn fields_from_tag(tag: &Tag) -> BTreeMap<Field, String> {
    let mut m = BTreeMap::new();
    for &f in crate::fields::ALL {
        if let Some(k) = key_for(f) {
            let mut v = tag.get_string(k).map(|s| s.to_string());
            if f==Field::Bpm {v=tag.get_string(ItemKey::IntegerBpm).map(str::to_owned).or(v);}
            if f == Field::Year && v.is_none() {
                v = tag.get_string(ItemKey::Year).map(|s| s.to_string());
            }
            if let Some(v) = v {
                if !v.is_empty() {
                    m.insert(f, v);
                }
            }
        }
    }
    let tn = tag.get_string(ItemKey::TrackNumber).unwrap_or("");
    let tt = tag.get_string(ItemKey::TrackTotal).unwrap_or("");
    if !tn.is_empty() {
        m.insert(Field::Track, if tt.is_empty() || tn.contains('/') { tn.to_string() } else { format!("{tn}/{tt}") });
    }
    let dn = tag.get_string(ItemKey::DiscNumber).unwrap_or("");
    let dt = tag.get_string(ItemKey::DiscTotal).unwrap_or("");
    if !dn.is_empty() {
        m.insert(Field::Disc, if dt.is_empty() || dn.contains('/') { dn.to_string() } else { format!("{dn}/{dt}") });
    }
    if let Some(r) = tag.ratings().next() {
        m.insert(Field::Rating, (r.rating() as u8).to_string());
    }
    for f in [Field::Compilation, Field::Podcast] {
        if let Some(v) = m.get(&f) {
            if v == "0" || v.eq_ignore_ascii_case("false") {
                m.remove(&f);
            } else {
                m.insert(f, "1".into());
            }
        }
    }
    m
}

fn read_mp4_extra(path: &Path, m: &mut BTreeMap<Field, String>,codec:&mut String) {
    use lofty::mp4::{AtomData, AtomIdent, Mp4File};
    let Ok(mut f) = std::fs::File::open(path) else { return };
    let Ok(mp4) = Mp4File::read_from(&mut f, lofty::config::ParseOptions::new()) else { return };
    if let Some(c)=mp4.properties().codec(){*codec=format!("{c:?}");}
    let Some(ilst) = mp4.ilst() else { return };
    for (field, code) in MP4_EXTRA {
        if let Some(atom) = ilst.get(&AtomIdent::Fourcc(*code)) {
            if let Some(d) = atom.data().next() {
                let v = match d {
                    AtomData::UTF8(s) | AtomData::UTF16(s) => s.clone(),
                    AtomData::SignedInteger(i) => i.to_string(),
                    AtomData::UnsignedInteger(i) => i.to_string(),
                    AtomData::Unknown { data, .. } => {
                        let mut n: u64 = 0;
                        for b in data.iter().take(8) {
                            n = (n << 8) | *b as u64;
                        }
                        n.to_string()
                    }
                    _ => String::new(),
                };
                if !v.is_empty() {
                    m.insert(*field, v);
                }
            }
        }
    }
}

fn picture_info(p: &Picture) -> CoverInfo {
    let data = p.data();
    let mut ci = CoverInfo { count: 1, bytes: data.len(), ..Default::default() };
    ci.format = match p.mime_type() {
        Some(MimeType::Jpeg) => "JPEG".into(),
        Some(MimeType::Png) => "PNG".into(),
        Some(MimeType::Gif) => "GIF".into(),
        Some(MimeType::Bmp) => "BMP".into(),
        Some(m) => m.as_str().to_string(),
        None => "?".into(),
    };
    if let Ok(sz) = image::ImageReader::new(std::io::Cursor::new(data))
        .with_guessed_format()
        .map_err(|_| ())
        .and_then(|r| r.into_dimensions().map_err(|_| ()))
    {
        ci.width = sz.0;
        ci.height = sz.1;
    }
    ci
}

pub fn read_track(path: &Path) -> Track {
    let mut t = Track { path: path.to_path_buf(), ..Default::default() };
    let mut file=match std::fs::File::open(path){
        Ok(f)=>f,Err(e)=>{t.error=Some(e.to_string());t.file_type=t.ext().to_uppercase();return t;}
    };
    if let Ok(md) = file.metadata() {
        t.version=crate::review::version_from_file(&file,&md);
        t.size = md.len();
        t.modified = md.modified().ok();
        t.created = md.created().ok();
    }
    let parsed=match FileType::from_path(path){
        Some(kind)=>lofty::probe::Probe::with_file_type(std::io::BufReader::new(&mut file),kind).read(),
        None=>lofty::read_from(&mut file),
    };
    match parsed {
        Ok(tf) => {
            t.readable = true;
            fill_from_tagged(&mut t, &tf,&mut file);
            if tf.file_type() == FileType::Mp4 {
                read_mp4_extra(path, &mut t.fields,&mut t.codec);
            }
        }
        Err(e) => {
            t.error = Some(e.to_string());
            t.file_type = t.ext().to_uppercase();
        }
    }
    t
}

fn fill_from_tagged(t: &mut Track, tf: &TaggedFile,file:&mut std::fs::File) {
    let p = tf.properties();
    t.seconds = p.duration().as_secs();
    t.bitrate = p.audio_bitrate().or(p.overall_bitrate()).unwrap_or(0);
    t.sample_rate = p.sample_rate().unwrap_or(0);
    t.bit_depth = p.bit_depth().unwrap_or(0);
    t.channels = p.channels().unwrap_or(0);
    t.file_type = file_type_name(tf.file_type());
    match tf.file_type(){
        FileType::Mpeg=>crate::analysis::mpeg_info(t,file),
        FileType::Vorbis=>t.codec="Vorbis".into(),
        FileType::Aac|FileType::Flac|FileType::Opus|FileType::Speex|FileType::Ape|FileType::Mpc|FileType::WavPack=>t.codec=t.file_type.clone(),
        _=>{}
    }
    t.tag_types = tf.tags().iter().map(|x| tag_type_name(x.tag_type()).to_string()).collect();
    t.has_id3v1 = tf.tag(TagType::Id3v1).is_some();
    // Prefer the file's main tag; fall back to any tag it has (e.g. only ID3v1).
    let tag = tf.primary_tag().or_else(|| tf.first_tag());
    if let Some(tag) = tag {
        t.has_tag = true;
        t.fields = fields_from_tag(tag);
        t.encoder = tag.get_string(ItemKey::EncoderSoftware).unwrap_or("").to_string();
        let pics = tag.pictures();
        if let Some(first) = pics.first() {
            t.cover = picture_info(first);
            t.cover.count = pics.len();
        }
    }
}

#[derive(Clone, Debug)]
pub struct SaveOpts {
    pub padding_kb: u32,
    pub dont_change_time: bool,
    /// What to do with an mp3's ID3v1 tag when its ID3v2 tag is saved:
    /// 0 = leave it, 1 = update it if it exists, 2 = always write it, 3 = remove it.
    pub id3v1_policy: u8,
    pub skip_id3v1_comment: bool,
    pub artist_to_album_artist_if_empty: bool,
    pub always_artist_to_album_artist: bool,
    pub various_when_compilation: bool,
    pub trim_year_timestamp: bool,
    pub mark_cover_front: bool,
}

impl Default for SaveOpts {
    fn default() -> Self {
        SaveOpts {
            padding_kb: 1,
            dont_change_time: false,
            id3v1_policy: 1,
            skip_id3v1_comment: false,
            artist_to_album_artist_if_empty: false,
            always_artist_to_album_artist: false,
            various_when_compilation: false,
            trim_year_timestamp: true,
            mark_cover_front: true,
        }
    }
}

fn write_options(o: &SaveOpts) -> WriteOptions {
    let mut w = WriteOptions::default().preferred_padding(o.padding_kb.max(1) * 1024);
    // The original always writes ID3v2.3 for compatibility.
    w.use_id3v23(true)
}

fn apply_to_tag(tag: &mut Tag, changes: &BTreeMap<Field, String>) {
    for (&f, v) in changes {
        let v = v.clone();
        match f {
            Field::Track | Field::Disc => {
                let (nk, tk) = if f == Field::Track {
                    (ItemKey::TrackNumber, ItemKey::TrackTotal)
                } else {
                    (ItemKey::DiscNumber, ItemKey::DiscTotal)
                };
                tag.remove_key(nk);
                tag.remove_key(tk);
                if !v.is_empty() {
                    let mut it = v.splitn(2, '/');
                    let n = it.next().unwrap_or("").trim().to_string();
                    let total = it.next().unwrap_or("").trim().to_string();
                    if !n.is_empty() {
                        tag.insert_text(nk, n);
                    }
                    if !total.is_empty() {
                        tag.insert_text(tk, total);
                    }
                }
            }
            Field::Rating => {
                tag.remove_key(ItemKey::Popularimeter);
                let stars = match v.trim().parse::<u8>().unwrap_or(0) {
                    1 => Some(StarRating::One),
                    2 => Some(StarRating::Two),
                    3 => Some(StarRating::Three),
                    4 => Some(StarRating::Four),
                    5 => Some(StarRating::Five),
                    _ => None,
                };
                if let Some(s) = stars {
                    tag.insert_text(ItemKey::Popularimeter, Popularimeter::windows_media_player(s, 0).to_string());
                }
            }
            Field::Bpm=>{
                tag.remove_key(ItemKey::Bpm);tag.remove_key(ItemKey::IntegerBpm);
                if !v.is_empty(){
                    let key=if matches!(tag.tag_type(),TagType::Id3v2|TagType::Mp4Ilst)&&v.parse::<u16>().is_ok(){ItemKey::IntegerBpm}else{ItemKey::Bpm};
                    tag.insert_text(key,v);
                }
            }
            Field::Compilation | Field::Podcast => {
                let k = key_for(f).unwrap();
                tag.remove_key(k);
                if v == "1" {
                    tag.insert_text(k, "1".into());
                }
            }
            Field::Year => {
                tag.remove_key(ItemKey::RecordingDate);
                tag.remove_key(ItemKey::Year);
                if !v.is_empty() {
                    tag.insert_text(ItemKey::RecordingDate, v);
                }
            }
            _ => {
                if let Some(k) = key_for(f) {
                    tag.remove_key(k);
                    if !v.is_empty() {
                        tag.insert_text(k, v);
                    }
                }
            }
        }
    }
}

fn preferred_tag_type(tf: &TaggedFile) -> TagType {
    tf.primary_tag_type()
}

struct TimeKeeper {
    path: PathBuf,
    modified: Option<std::time::SystemTime>,
    accessed: Option<std::time::SystemTime>,
}

impl TimeKeeper {
    fn new(path: &Path, keep: bool) -> Option<TimeKeeper> {
        if !keep {
            return None;
        }
        let md = std::fs::metadata(path).ok()?;
        Some(TimeKeeper { path: path.to_path_buf(), modified: md.modified().ok(), accessed: md.accessed().ok() })
    }
    fn restore(&self) {
        if let Ok(f) = std::fs::OpenOptions::new().write(true).open(&self.path) {
            let mut times = std::fs::FileTimes::new();
            if let Some(m) = self.modified {
                times = times.set_modified(m);
            }
            if let Some(a) = self.accessed {
                times = times.set_accessed(a);
            }
            let _ = f.set_times(times);
        }
    }
}

/// Apply the option rules that the original runs on every save.
pub fn apply_save_rules(changes: &mut BTreeMap<Field, String>, current: &Track, o: &SaveOpts) -> Vec<String> {
    let mut notes = vec![];
    let get = |c: &BTreeMap<Field, String>, f: Field| c.get(&f).cloned().unwrap_or_else(|| current.get(f).to_string());
    if o.trim_year_timestamp {
        let y = get(changes, Field::Year);
        if y.len() > 4 && y.as_bytes()[..4].iter().all(|b| b.is_ascii_digit()) && y.contains('-') {
            changes.insert(Field::Year, y[..4].to_string());
        }
    }
    let artist = get(changes, Field::Artist);
    if o.always_artist_to_album_artist && !artist.is_empty() {
        changes.insert(Field::AlbumArtist, artist.clone());
    } else if o.artist_to_album_artist_if_empty && get(changes, Field::AlbumArtist).is_empty() && !artist.is_empty() {
        changes.insert(Field::AlbumArtist, artist.clone());
    }
    if o.various_when_compilation && get(changes, Field::Compilation) == "1" && get(changes, Field::AlbumArtist) != "Various Artists" {
        changes.insert(Field::AlbumArtist, "Various Artists".into());
        notes.push("Album Artist was set to \"Various Artists\" because the file is part of a compilation.".into());
    }
    notes
}

/// Write the given field values into the file's main tag (creating it if needed).
#[cfg(test)]
pub fn save_fields(path: &Path, changes: &BTreeMap<Field, String>, o: &SaveOpts) -> Result<(), String> {
    crate::file_ops::edit_copy(path, o.dont_change_time, |copy| write_fields(copy, changes, o))
}

pub(crate) fn write_fields(path: &Path, changes: &BTreeMap<Field, String>, o: &SaveOpts) -> Result<(), String> {
    write_fields_then(path, changes, o, |tf, tag| finish_fields(path, changes, o, tf, tag))
}

pub(crate) fn write_fields_then(path: &Path, changes: &BTreeMap<Field, String>, o: &SaveOpts,
    finish: impl FnOnce(&mut TaggedFile, &Tag) -> Result<(), String>) -> Result<(), String> {
    write_checked(path,changes,o,None,finish)
}

pub(crate) fn write_checked(path:&Path, changes:&BTreeMap<Field,String>,o:&SaveOpts,
    expected:Option<&BTreeMap<Field,String>>,
    finish:impl FnOnce(&mut TaggedFile,&Tag)->Result<(),String>)->Result<(),String>{
    let mut tf = lofty::read_from_path(path).map_err(|e| e.to_string())?;
    if let Some(expected)=expected {
        let mut fields=tf.primary_tag().or_else(||tf.first_tag()).map(fields_from_tag).unwrap_or_default();
        if tf.file_type()==FileType::Mp4 && expected.keys().any(|f|f.mp4_only()){
            read_mp4_extra(path,&mut fields,&mut String::new());
        }
        if expected.iter().any(|(f,v)|fields.get(f).map(String::as_str).unwrap_or("")!=v){
            return Err(crate::i18n::tr("Tags changed outside the application. Skipped.").into());
        }
    }
    let tt = preferred_tag_type(&tf);
    let mut tag = match tf.tag(tt) {
        Some(t) => t.clone(),
        None => {
            // Start the new tag from whatever the file had (e.g. an ID3v1 tag).
            let mut t = Tag::new(tt);
            if let Some(other) = tf.first_tag() {
                let old = fields_from_tag(other);
                apply_to_tag(&mut t, &old);
            }
            t
        }
    };
    let generic: BTreeMap<Field, String> = changes.iter().filter(|(f, _)| !f.mp4_only()).map(|(f, v)| (*f, v.clone())).collect();
    apply_to_tag(&mut tag, &generic);
    let w = write_options(o);
    tag.save_to_path(path, w).map_err(|e| e.to_string())?;
    finish(&mut tf, &tag)
}

pub(crate) fn finish_fields(path: &Path, changes: &BTreeMap<Field, String>, o: &SaveOpts, tf: &mut TaggedFile, tag: &Tag) -> Result<(), String> {
    if tf.file_type() == FileType::Mpeg {
        sync_id3v1_after_save(path, tf, tag, o)?;
    }
    if tf.file_type() == FileType::Mp4 {
        let extra: Vec<(Field, String)> = changes.iter().filter(|(f, _)| f.mp4_only()).map(|(f, v)| (*f, v.clone())).collect();
        if !extra.is_empty() {
            save_mp4_extra(path, &extra, write_options(o))?;
        }
    }
    Ok(())
}

fn sync_id3v1_after_save(path: &Path, tf: &mut TaggedFile, v2: &Tag, o: &SaveOpts) -> Result<(), String> {
    let exists = tf.tag(TagType::Id3v1).is_some();
    let write = match o.id3v1_policy {
        1 => exists,
        2 => true,
        3 => {
            if exists {
                TagType::Id3v1.remove_from_path(path, write_options(o)).map_err(|e| e.to_string())?;
            }
            false
        }
        _ => false,
    };
    if write {
        let mut v1 = Tag::new(TagType::Id3v1);
        let mut f = fields_from_tag(v2);
        if o.skip_id3v1_comment {
            f.remove(&Field::Comment);
            if let Some(old) = tf.tag(TagType::Id3v1) {
                if let Some(c) = old.get_string(ItemKey::Comment) {
                    f.insert(Field::Comment, c.to_string());
                }
            }
        }
        apply_to_tag(&mut v1, &f);
        v1.save_to_path(path, write_options(o)).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn save_mp4_extra(path: &Path, extra: &[(Field, String)], w: WriteOptions) -> Result<(), String> {
    use lofty::mp4::{Atom, AtomData, AtomIdent, Ilst, Mp4File};
    let mut f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mp4 = Mp4File::read_from(&mut f, lofty::config::ParseOptions::new()).map_err(|e| e.to_string())?;
    drop(f);
    let mut ilst = mp4.ilst().cloned().unwrap_or_else(Ilst::new);
    for (field, v) in extra {
        let code = MP4_EXTRA.iter().find(|(x, _)| x == field).map(|(_, c)| *c).unwrap();
        let ident = AtomIdent::Fourcc(code);
        ilst.remove(&ident).for_each(drop);
        if v.is_empty() {
            continue;
        }
        let data = match field {
            Field::EpisodeId => AtomData::UTF8(v.clone()),
            Field::VideoKind => AtomData::Unknown { code: lofty::mp4::DataType::BeSignedInteger, data: vec![v.trim().parse::<u8>().unwrap_or(1)] },
            _ => AtomData::Unknown {
                code: lofty::mp4::DataType::BeSignedInteger,
                data: v.trim().parse::<u32>().unwrap_or(0).to_be_bytes().to_vec(),
            },
        };
        ilst.insert(Atom::new(AtomIdent::Fourcc(code), data));
    }
    ilst.save_to_path(path, w).map_err(|e| e.to_string())
}

/// Remove every tag from a file (or only some kinds).
pub fn remove_tags(path: &Path, o: &SaveOpts, also_id3v1: bool) -> Result<(), String> {
    let keeper = TimeKeeper::new(path, o.dont_change_time);
    let tf = lofty::read_from_path(path).map_err(|e| e.to_string())?;
    for t in tf.tags() {
        let tt = t.tag_type();
        if tt == TagType::Id3v1 && !also_id3v1 {
            continue;
        }
        tt.remove_from_path(path, write_options(o)).map_err(|e| e.to_string())?;
    }
    if let Some(k) = keeper {
        k.restore();
    }
    Ok(())
}

/// The first picture in the file's tag, if any.
pub fn read_cover(path: &Path) -> Option<(Vec<u8>, String)> {
    let tf = lofty::read_from_path(path).ok()?;
    let tag = tf.primary_tag().or_else(|| tf.first_tag())?;
    let p = tag.get_picture_type(PictureType::CoverFront).or_else(|| tag.pictures().first())?;
    Some((p.data().to_vec(), p.mime_type().and_then(|m| m.ext()).unwrap_or("jpg").to_string()))
}

pub fn read_all_covers(path: &Path) -> Vec<(Vec<u8>, String, String)> {
    let Ok(tf) = lofty::read_from_path(path) else { return vec![] };
    let Some(tag) = tf.primary_tag().or_else(|| tf.first_tag()) else { return vec![] };
    tag.pictures()
        .iter()
        .map(|p| (p.data().to_vec(), p.mime_type().and_then(|m| m.ext()).unwrap_or("jpg").to_string(), format!("{:?}", p.pic_type())))
        .collect()
}

pub fn write_folder_picture(folder: &Path, stem: &str, data: &[u8]) -> Result<(), String> {
    let format = image::guess_format(data).map_err(|e| e.to_string())?;
    if matches!(format,image::ImageFormat::Png|image::ImageFormat::Jpeg){crate::provider::validate(data)?;}
    let ext = format.extensions_str().first().ok_or("Unknown image format")?;
    let path = folder.join(format!("{stem}.{ext}"));
    crate::file_ops::write_new(&path,data)
}

pub fn mime_for(data: &[u8]) -> MimeType {
    if data.starts_with(&[0x89, b'P', b'N', b'G']) {
        MimeType::Png
    } else if data.starts_with(b"GIF") {
        MimeType::Gif
    } else if data.starts_with(b"BM") {
        MimeType::Bmp
    } else {
        MimeType::Jpeg
    }
}

/// Replace the file's pictures with these images (empty list removes them).
pub fn set_covers(path: &Path, images: &[Vec<u8>], o: &SaveOpts) -> Result<(), String> {
    let keeper = TimeKeeper::new(path, o.dont_change_time);
    let tf = lofty::read_from_path(path).map_err(|e| e.to_string())?;
    let tt = tf.primary_tag_type();
    let mut tag = tf.tag(tt).cloned().unwrap_or_else(|| Tag::new(tt));
    while !tag.pictures().is_empty() {
        tag.remove_picture(0);
    }
    for (i, data) in images.iter().enumerate() {
        let pt = if i == 0 && o.mark_cover_front { PictureType::CoverFront } else { PictureType::Other };
        let pic = Picture::unchecked(data.clone()).pic_type(pt).mime_type(mime_for(data)).build();
        tag.push_picture(pic);
    }
    tag.save_to_path(path, write_options(o)).map_err(|e| e.to_string())?;
    if let Some(k) = keeper {
        k.restore();
    }
    Ok(())
}

/// Resize an image so neither side is bigger than `max_dim`; optionally convert to JPEG.
pub fn resize_image(data: &[u8], max_dim: u32, quality: u8, to_jpeg: bool) -> Option<Vec<u8>> {
    let img = image::load_from_memory(data).ok()?;
    if img.width() <= max_dim && img.height() <= max_dim {
        return None;
    }
    let img = img.resize(max_dim, max_dim, image::imageops::FilterType::Lanczos3);
    let mut out = Vec::new();
    let is_png = data.starts_with(&[0x89, b'P', b'N', b'G']);
    if is_png && !to_jpeg {
        img.write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png).ok()?;
    } else {
        let rgb = img.to_rgb8();
        let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality.clamp(1, 100));
        enc.encode_image(&rgb).ok()?;
    }
    Some(out)
}

/// For the mp3 synchronization wizard: copy between ID3v1 and ID3v2.
/// mode 0: ID3v1 -> ID3v2, 1: ID3v2 -> ID3v1. exists: 0 skip, 1 only blank fields, 2 overwrite all.
pub fn sync_id3(path: &Path, mode: u8, exists_policy: u8, case: Option<&dyn Fn(&str) -> String>, o: &SaveOpts) -> Result<bool, String> {
    let keeper = TimeKeeper::new(path, o.dont_change_time);
    let tf = lofty::read_from_path(path).map_err(|e| e.to_string())?;
    if tf.file_type() != FileType::Mpeg {
        return Ok(false);
    }
    let (src_t, dst_t) = if mode == 0 { (TagType::Id3v1, TagType::Id3v2) } else { (TagType::Id3v2, TagType::Id3v1) };
    let Some(src) = tf.tag(src_t) else { return Ok(false) };
    let mut src_f = fields_from_tag(src);
    if dst_t == TagType::Id3v1 {
        src_f.retain(|f, _| matches!(f, Field::Title | Field::Artist | Field::Album | Field::Year | Field::Comment | Field::Track | Field::Genre));
    }
    if let Some(c) = case {
        for v in src_f.values_mut() {
            *v = c(v);
        }
    }
    let existing = tf.tag(dst_t);
    if existing.is_some() && exists_policy == 0 {
        return Ok(false);
    }
    let mut dst = existing.cloned().unwrap_or_else(|| Tag::new(dst_t));
    let dst_f = fields_from_tag(&dst);
    let changes: BTreeMap<Field, String> = src_f
        .into_iter()
        .filter(|(f, _)| exists_policy != 1 || dst_f.get(f).map(|s| s.is_empty()).unwrap_or(true))
        .collect();
    apply_to_tag(&mut dst, &changes);
    dst.save_to_path(path, write_options(o)).map_err(|e| e.to_string())?;
    if let Some(k) = keeper {
        k.restore();
    }
    Ok(true)
}

/// Fields of the file's ID3v1 tag (for "Copy from ID3v1 Tag" in the editor).
pub fn read_id3v1(path: &Path) -> Option<BTreeMap<Field, String>> {
    let tf = lofty::read_from_path(path).ok()?;
    tf.tag(TagType::Id3v1).map(fields_from_tag)
}
