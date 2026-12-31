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
        Track | Disc | Rating | VideoKind | EpisodeId | SeasonNr | EpisodeNr | Custom(_) => return None,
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
            // Web addresses are locators in ID3v2 and may be in APE.
            let mut v = tag.get_string(k).or_else(|| tag.get_locators(k).next()).map(|s| s.to_string());
            if f == Field::Lyrics && v.is_none() {
                v = tag.get_string(ItemKey::UnsyncLyrics).map(|s| s.to_string());
            }
            if f==Field::Bpm {v=tag.get_string(ItemKey::IntegerBpm).map(str::to_owned).or(v);}
            if f == Field::Label && v.is_none() && tag.tag_type() == TagType::Id3v2 {
                // One frame (TPUB) for both.
                v = tag.get_string(ItemKey::Publisher).map(|s| s.to_string());
            }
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

/// lofty leaves the pictures of an APE tag among the items it doesn't know: bring them out.
fn ape_pictures(tf: &mut TaggedFile) {
    use lofty::ape::{ApeTag, APE_PICTURE_TYPES};
    let Some(tag) = tf.tag_mut(TagType::Ape) else { return };
    let items = ApeTag::from(tag.clone());
    for key in APE_PICTURE_TYPES {
        if let Some(lofty::tag::ItemValue::Binary(data)) = items.get(key).map(|i| i.value()) {
            // "file name", zero, image
            let start = data.iter().position(|&b| b == 0).map_or(0, |n| n + 1);
            let image = data[start..].to_vec();
            let mime = mime_for(&image);
            tag.push_picture(Picture::unchecked(image).pic_type(PictureType::from_ape_key(key)).mime_type(mime).build());
        }
    }
}

fn load(path: &Path) -> Result<TaggedFile, String> {
    parse(path, std::fs::File::open(path).map_err(|e| e.to_string())?)
}

fn save_tag(path: &Path, tag: &Tag, w: WriteOptions) -> Result<(), String> {
    if tag.tag_type() == TagType::Id3v2 {
        let mut id3 = lofty::id3::v2::Id3v2Tag::from(tag.clone());
        // ID3v2.3 has no frames for these: keep them under a name.
        let named = [Field::Mood, Field::SortTitle, Field::SortArtist, Field::SortAlbum, Field::ReleaseTime];
        let named = named.into_iter().filter_map(|f| Some((key_for(f)?, crate::custom::alias(TagType::Id3v2, f)?)));
        for (key, name) in named.chain([(ItemKey::SetSubtitle, "DISCSUBTITLE")]) {
            let v = tag.get_strings(key).collect::<Vec<_>>().join("; ");
            if !v.is_empty() {
                id3.insert_user_text(name.into(), v);
            }
        }
        return id3.save_to_path(path, w).map_err(|e| e.to_string());
    }
    if tag.tag_type() == TagType::VorbisComments {
        // Saved as a common tag, it would lose every comment lofty doesn't know.
        return lofty::ogg::tag::VorbisComments::from(tag.clone()).save_to_path(path, w).map_err(|e| e.to_string());
    }
    if tag.tag_type() != TagType::Ape {
        return tag.save_to_path(path, w).map_err(|e| e.to_string());
    }
    // Saved as a common tag, an APE tag would lose its pictures and unknown items.
    let mut ape = lofty::ape::ApeTag::from(tag.clone());
    for key in lofty::ape::APE_PICTURE_TYPES {
        if !tag.pictures().iter().any(|p| p.pic_type().as_ape_key() == Some(key)) {
            ape.remove(key);
        }
    }
    save_ape(path, ape, w)
}

/// An item without meaning, see `lengthen_ape`.
pub const APE_FILLER: &str = "TAGRENAME_FILLER";

/// An APE tag of exactly 131 bytes has the "TAG" of its "APETAGEX" where an ID3v1 tag starts,
/// and lofty takes it for one. Returns such a tag at the end of the file.
pub fn short_ape(f: &mut std::fs::File) -> std::io::Result<Option<[u8; 131]>> {
    use std::io::{Read, Seek, SeekFrom};
    let mut b = [0; 131];
    let len = f.metadata()?.len();
    if len >= 131 {
        f.seek(SeekFrom::End(-131))?;
        f.read_exact(&mut b)?;
    }
    f.rewind()?;
    let size = u32::from_le_bytes([b[111], b[112], b[113], b[114]]);
    Ok((b.starts_with(b"APETAGEX") && b[99..].starts_with(b"APETAGEX") && size == 99).then_some(b))
}

/// A file for lofty to read. After a tag as in `short_ape` it seems to have an empty ID3v1 tag,
/// so that the APE tag is found; `read` takes the empty one away again.
pub struct Source {
    file: std::fs::File,
    len: u64,
    pos: u64,
    pub extended: bool,
}

const EMPTY_ID3V1: [u8; 128] = {
    let mut b = [0; 128];
    (b[0], b[1], b[2]) = (b'T', b'A', b'G');
    b
};

impl Source {
    pub fn new(mut file: std::fs::File) -> std::io::Result<std::io::BufReader<Source>> {
        let extended = short_ape(&mut file)?.is_some();
        let len = file.metadata()?.len();
        Ok(std::io::BufReader::new(Source { file, len, pos: 0, extended }))
    }
}

impl std::io::Read for Source {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = if self.extended && self.pos >= self.len {
            let rest = EMPTY_ID3V1.get((self.pos - self.len) as usize..).unwrap_or_default();
            let n = rest.len().min(buf.len());
            buf[..n].copy_from_slice(&rest[..n]);
            n
        } else {
            self.file.read(buf)?
        };
        self.pos += n as u64;
        Ok(n)
    }
}

impl std::io::Seek for Source {
    fn seek(&mut self, to: std::io::SeekFrom) -> std::io::Result<u64> {
        use std::io::SeekFrom;
        let end = self.len + if self.extended { 128 } else { 0 };
        let to = match to {
            SeekFrom::Start(n) => Some(n),
            SeekFrom::End(n) => end.checked_add_signed(n),
            SeekFrom::Current(n) => self.pos.checked_add_signed(n),
        };
        let to = to.ok_or_else(|| std::io::Error::from(std::io::ErrorKind::InvalidInput))?;
        self.pos = self.file.seek(SeekFrom::Start(to))?;
        Ok(self.pos)
    }
}

/// Read with lofty; the type comes from the name, or else from the content.
fn parse(path: &Path, file: std::fs::File) -> Result<TaggedFile, String> {
    let source = Source::new(file).map_err(|e| e.to_string())?;
    let extended = source.get_ref().extended;
    let read = match FileType::from_path(path) {
        Some(kind) => lofty::probe::Probe::with_file_type(source, kind).read(),
        None => {
            let probe = lofty::probe::Probe::new(source).guess_file_type().map_err(|e| e.to_string())?;
            probe.read()
        }
    };
    let mut tf = read.map_err(|e| e.to_string())?;
    if extended {
        tf.remove(TagType::Id3v1);
    }
    ape_pictures(&mut tf);
    Ok(tf)
}

/// Make a tag as in `short_ape` longer, so that lofty can also write to the file.
fn lengthen_ape(path: &Path) -> std::io::Result<()> {
    use std::io::{Seek, SeekFrom, Write};
    let Some(old) = short_ape(&mut std::fs::File::open(path)?)? else { return Ok(()) };
    let mut filler = 1u32.to_le_bytes().to_vec();
    filler.extend([0; 4]);
    filler.extend(APE_FILLER.as_bytes());
    filler.extend(b"\x001");
    let count = u32::from_le_bytes([old[115], old[116], old[117], old[118]]) + 1;
    let ends = |from: usize| {
        let mut b = old[from..from + 32].to_vec();
        b[12..16].copy_from_slice(&(99 + filler.len() as u32).to_le_bytes());
        b[16..20].copy_from_slice(&count.to_le_bytes());
        b
    };
    let tag = [ends(0), old[32..99].to_vec(), filler.clone(), ends(99)].concat();
    let mut f = std::fs::OpenOptions::new().write(true).open(path)?;
    f.seek(SeekFrom::End(-131))?;
    f.write_all(&tag)
}

/// `load` for a file that is going to be changed.
fn load_to_edit(path: &Path) -> Result<TaggedFile, String> {
    lengthen_ape(path).map_err(|e| e.to_string())?;
    load(path)
}

pub fn save_ape(path: &Path, mut ape: lofty::ape::ApeTag, w: WriteOptions) -> Result<(), String> {
    ape.remove(APE_FILLER);
    ape.save_to_path(path, w).map_err(|e| e.to_string())?;
    lengthen_ape(path).map_err(|e| e.to_string())
}

/// Whether the app can read this file.
pub fn check(path: &Path) -> Result<(), String> {
    if crate::asf::is_asf(path) {
        return crate::asf::read(path).map(drop);
    }
    load(path).map(drop)
}

/// Whether a field shows this key.
pub fn has_field(k: ItemKey) -> bool {
    crate::fields::ALL.iter().any(|&f| key_for(f) == Some(k))
}

fn read_asf(t: &mut Track, file: &mut std::fs::File) -> Result<(), String> {
    let a = crate::asf::Asf::read(file)?;
    t.fields = a.fields();
    t.encoder = a.encoder();
    t.has_tag = a.has_tag();
    t.tag_types = if t.has_tag { vec!["WMA".into()] } else { vec![] };
    t.file_type = "WMA".into();
    (t.seconds, t.bitrate, t.sample_rate, t.bit_depth, t.channels, t.codec) = (a.seconds, a.bitrate, a.sample_rate, a.bit_depth, a.channels, a.codec.clone());
    let covers = a.covers();
    if let Some(c) = covers.first() {
        t.cover = picture_info(&Picture::unchecked(c.data.clone()).mime_type(mime_for(&c.data)).build());
        t.cover.count = covers.len();
    }
    t.readable = true;
    Ok(())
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
    if crate::asf::is_asf(path) {
        if let Err(e) = read_asf(&mut t, &mut file) {
            t.error = Some(e);
            t.file_type = t.ext().to_uppercase();
        }
        return t;
    }
    match file.try_clone().map_err(|e|e.to_string()).and_then(|f|parse(path,f)) {
        Ok(tf) => {
            t.readable = true;
            fill_from_tagged(&mut t, &tf,&mut file);
            if tf.file_type() == FileType::Mp4 {
                read_mp4_extra(path, &mut t.fields,&mut t.codec);
            }
            crate::custom::read_into(&mut t.fields, path, tf.file_type());
        }
        Err(e) => {
            t.error = Some(e);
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
                    // lofty reads the rating of an MP4 on MusicBee's scale.
                    let make = if tag.tag_type() == TagType::Mp4Ilst { Popularimeter::musicbee } else { Popularimeter::windows_media_player };
                    tag.insert_text(ItemKey::Popularimeter, make(s, 0).to_string());
                }
            }
            Field::Bpm=>{
                tag.remove_key(ItemKey::Bpm);tag.remove_key(ItemKey::IntegerBpm);
                if !v.is_empty(){
                    let key=if matches!(tag.tag_type(),TagType::Id3v2|TagType::Mp4Ilst)&&v.parse::<u16>().is_ok(){ItemKey::IntegerBpm}else{ItemKey::Bpm};
                    tag.insert_text(key,v);
                }
            }
            Field::Lyrics => {
                tag.remove_key(ItemKey::Lyrics);
                tag.remove_key(ItemKey::UnsyncLyrics);
                if !v.is_empty() {
                    let key = if tag.tag_type() == TagType::Id3v2 { ItemKey::UnsyncLyrics } else { ItemKey::Lyrics };
                    tag.insert_text(key, v);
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
                    if f == Field::Label && tag.tag_type() == TagType::Id3v2 {
                        tag.remove_key(ItemKey::Publisher);
                    }
                    if !v.is_empty() {
                        tag.insert_text(k, v);
                    }
                }
            }
        }
    }
}

/// The file's tag of this type, or a new one with the fields of whatever tag it had (e.g. ID3v1).
fn tag_or_new(tf: &TaggedFile, tt: TagType) -> Tag {
    tf.tag(tt).cloned().unwrap_or_else(|| {
        let mut t = Tag::new(tt);
        if let Some(other) = tf.first_tag() {
            apply_to_tag(&mut t, &fields_from_tag(other));
        }
        t
    })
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
    let outside=|fields:&BTreeMap<Field,String>|{
        let differ=expected.is_some_and(|x|x.iter().any(|(f,v)|fields.get(f).map(String::as_str).unwrap_or("")!=v));
        if differ {Err(crate::i18n::tr("Tags changed outside the application. Skipped.").to_string())} else {Ok(())}
    };
    if crate::asf::is_asf(path) {
        let mut a = crate::asf::read(path)?;
        outside(&a.fields())?;
        a.apply(changes);
        return a.save(path, o.padding_kb);
    }
    let mut tf = load_to_edit(path)?;
    if let Some(expected)=expected {
        let mut fields=tf.primary_tag().or_else(||tf.first_tag()).map(fields_from_tag).unwrap_or_default();
        if tf.file_type()==FileType::Mp4 && expected.keys().any(|f|f.mp4_only()){
            read_mp4_extra(path,&mut fields,&mut String::new());
        }
        if expected.keys().any(|f|f.is_custom()||crate::custom::alias(tf.primary_tag_type(),*f).is_some()) {
            crate::custom::read_into(&mut fields,path,tf.file_type());
        }
        outside(&fields)?;
    }
    let tt = preferred_tag_type(&tf);
    let mut tag = tag_or_new(&tf, tt);
    let generic: BTreeMap<Field, String> = changes.iter().filter(|(f, _)| !f.mp4_only()).map(|(f, v)| (*f, v.clone())).collect();
    apply_to_tag(&mut tag, &generic);
    let w = write_options(o);
    save_tag(path, &tag, w)?;
    finish(&mut tf, &tag)?;
    crate::custom::write(path, tf.file_type(), changes, w)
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

fn edit_asf(path: &Path, o: &SaveOpts, keeper: Option<TimeKeeper>, edit: impl FnOnce(&mut crate::asf::Asf)) -> Result<(), String> {
    let mut a = crate::asf::read(path)?;
    edit(&mut a);
    a.save(path, o.padding_kb)?;
    if let Some(k) = keeper {
        k.restore();
    }
    Ok(())
}

/// Remove every tag from a file (or only some kinds).
pub fn remove_tags(path: &Path, o: &SaveOpts, also_id3v1: bool) -> Result<(), String> {
    let keeper = TimeKeeper::new(path, o.dont_change_time);
    if crate::asf::is_asf(path) {
        return edit_asf(path, o, keeper, |a| a.clear());
    }
    let tf = load_to_edit(path)?;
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

/// `read` one file; a crash inside the tag library becomes an unreadable row.
pub(crate) fn read_or_error(path: &Path, read: impl FnOnce(&Path) -> Track) -> Track {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| read(path))).unwrap_or_else(|_| Track {
        path: path.to_path_buf(),
        error: Some(crate::i18n::tr("The file is damaged").into()),
        ..Default::default()
    })
}

/// The first picture in the file's tag, if any.
pub fn read_cover(path: &Path) -> Option<(Vec<u8>, String)> {
    if crate::asf::is_asf(path) {
        let mut all = crate::asf::read(path).ok()?.covers();
        let front = all.iter().position(|c| c.kind == PictureType::CoverFront).unwrap_or(0);
        return (!all.is_empty()).then(|| asf_cover(all.swap_remove(front))).map(|(data, ext, _)| (data, ext));
    }
    let tf = load(path).ok()?;
    let tag = tf.primary_tag().or_else(|| tf.first_tag())?;
    let p = tag.get_picture_type(PictureType::CoverFront).or_else(|| tag.pictures().first())?;
    Some((p.data().to_vec(), p.mime_type().and_then(|m| m.ext()).unwrap_or("jpg").to_string()))
}

fn asf_cover(c: crate::asf::Cover) -> (Vec<u8>, String, String) {
    let ext = mime_for(&c.data).ext().unwrap_or("jpg").to_string();
    (c.data, ext, format!("{:?}", c.kind))
}

pub fn read_all_covers(path: &Path) -> Vec<(Vec<u8>, String, String)> {
    if crate::asf::is_asf(path) {
        return crate::asf::read(path).map(|a| a.covers().into_iter().map(asf_cover).collect()).unwrap_or_default();
    }
    let Ok(tf) = load(path) else { return vec![] };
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
    if crate::asf::is_asf(path) {
        return edit_asf(path, o, keeper, |a| a.set_covers(images, o.mark_cover_front));
    }
    let tf = load_to_edit(path)?;
    let tt = tf.primary_tag_type();
    let mut tag = tag_or_new(&tf, tt);
    while !tag.pictures().is_empty() {
        tag.remove_picture(0);
    }
    for (i, data) in images.iter().enumerate() {
        let pt = if i == 0 && o.mark_cover_front { PictureType::CoverFront } else { PictureType::Other };
        let pic = Picture::unchecked(data.clone()).pic_type(pt).mime_type(mime_for(data)).build();
        tag.push_picture(pic);
    }
    save_tag(path, &tag, write_options(o))?;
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
    if crate::asf::is_asf(path) {
        return Ok(false);
    }
    let tf = load_to_edit(path)?;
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
    save_tag(path, &dst, write_options(o))?;
    if let Some(k) = keeper {
        k.restore();
    }
    Ok(true)
}

/// Fields of the file's ID3v1 tag (for "Copy from ID3v1 Tag" in the editor).
pub fn read_id3v1(path: &Path) -> Option<BTreeMap<Field, String>> {
    let tf = load(path).ok()?;
    tf.tag(TagType::Id3v1).map(fields_from_tag)
}
