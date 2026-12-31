//! Tags of WMA / ASF files, which lofty can't read. An ASF file starts with a header made of
//! objects (id, size, content); only the text ones are changed. The sound is copied as it is.

use crate::fields::{Field, ALL};
use crate::history::Values;
use crate::i18n::tr;
use lofty::picture::PictureType;
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

type Id = [u8; 16];
const fn id(a: u32, b: u16, c: u16, d: [u8; 8]) -> Id {
    let (a, b, c) = (a.to_le_bytes(), b.to_le_bytes(), c.to_le_bytes());
    [a[0], a[1], a[2], a[3], b[0], b[1], c[0], c[1], d[0], d[1], d[2], d[3], d[4], d[5], d[6], d[7]]
}
const HEADER: Id = id(0x75B22630, 0x668E, 0x11CF, [0xA6, 0xD9, 0x00, 0xAA, 0x00, 0x62, 0xCE, 0x6C]);
const FILE: Id = id(0x8CABDCA1, 0xA947, 0x11CF, [0x8E, 0xE4, 0x00, 0xC0, 0x0C, 0x20, 0x53, 0x65]);
const STREAM: Id = id(0xB7DC0791, 0xA9B7, 0x11CF, [0x8E, 0xE6, 0x00, 0xC0, 0x0C, 0x20, 0x53, 0x65]);
const AUDIO: Id = id(0xF8699E40, 0x5B4D, 0x11CF, [0xA8, 0xFD, 0x00, 0x80, 0x5F, 0x5C, 0x44, 0x2B]);
const EXTENSION: Id = id(0x5FBF03B5, 0xA92E, 0x11CF, [0x8E, 0xE3, 0x00, 0xC0, 0x0C, 0x20, 0x53, 0x65]);
const EXTENSION_START: Id = id(0xABD3D211, 0xA9BA, 0x11CF, [0x8E, 0xE6, 0x00, 0xC0, 0x0C, 0x20, 0x53, 0x65]);
/// Title, author, copyright, description, rating.
const CONTENT: Id = id(0x75B22633, 0x668E, 0x11CF, [0xA6, 0xD9, 0x00, 0xAA, 0x00, 0x62, 0xCE, 0x6C]);
/// Named values up to 64 KB.
const EXTENDED: Id = id(0xD2D0A440, 0xE307, 0x11D2, [0x97, 0xF0, 0x00, 0xA0, 0xC9, 0x5E, 0xA8, 0x50]);
const METADATA: Id = id(0xC5F8CBEA, 0x5BAF, 0x4877, [0x84, 0x67, 0xAA, 0x8C, 0x44, 0xFA, 0x4C, 0xCA]);
/// Named values of any size.
const LIBRARY: Id = id(0x44231C94, 0x9498, 0x49D1, [0xA1, 0x41, 0x1D, 0x13, 0x4E, 0x45, 0x70, 0x54]);
const PADDING: Id = id(0x1806D474, 0xCADF, 0x4509, [0xA4, 0xBA, 0x9A, 0xAB, 0xCB, 0x96, 0xAA, 0xE8]);
/// Signs the header, so it is wrong after any change.
const SIGNATURE: Id = id(0x2211B3FB, 0xBD23, 0x11D2, [0xB4, 0xB7, 0x00, 0xA0, 0xC9, 0x55, 0xFC, 0x6E]);

const TEXT: u16 = 0;
const BYTES: u16 = 1;
const BOOL: u16 = 2;
const DWORD: u16 = 3;
const PICTURE: &str = "WM/Picture";
const MAX_HEADER: u64 = 256 << 20;

struct Object {
    id: Id,
    data: Vec<u8>,
}

#[derive(Clone)]
struct Value {
    name: String,
    kind: u16,
    data: Vec<u8>,
    /// Language and stream, in the objects that have them.
    place: [u8; 4],
}

#[derive(Default)]
pub struct Asf {
    header_len: u64,
    /// Objects that are kept as they are.
    objects: Vec<Object>,
    extension: Vec<Object>,
    content: [String; 5],
    extended: Vec<Value>,
    metadata: Vec<Value>,
    library: Vec<Value>,
    pub seconds: u64,
    pub sample_rate: u32,
    pub channels: u8,
    pub bitrate: u32,
    pub bit_depth: u8,
    pub codec: String,
}

pub struct Cover {
    pub data: Vec<u8>,
    pub kind: PictureType,
}

/// Fields of the `CONTENT` object. Some programs repeat them as named values.
const CONTENT_FIELDS: [(Field, &str); 4] = [(Field::Title, "Title"), (Field::Artist, "Author"), (Field::Copyright, "Copyright"), (Field::Comment, "Description")];

fn content_slot(f: Field) -> Option<usize> {
    CONTENT_FIELDS.iter().position(|x| x.0 == f)
}

fn name_of(f: Field) -> String {
    use Field::*;
    if let Some(i) = content_slot(f) {
        return CONTENT_FIELDS[i].1.into();
    }
    match f {
        Album => "WM/AlbumTitle",
        AlbumArtist => "WM/AlbumArtist",
        Year => "WM/Year",
        Track => "WM/TrackNumber",
        Disc => "WM/PartOfSet",
        Genre => "WM/Genre",
        Composer => "WM/Composer",
        OrigArtist => "WM/OriginalArtist",
        Url => "WM/UserWebURL",
        EncodedBy => "WM/EncodedBy",
        Bpm => "WM/BeatsPerMinute",
        TrackGain => "REPLAYGAIN_TRACK_GAIN",
        TrackPeak => "REPLAYGAIN_TRACK_PEAK",
        AlbumGain => "REPLAYGAIN_ALBUM_GAIN",
        AlbumPeak => "REPLAYGAIN_ALBUM_PEAK",
        Rating => "WM/SharedUserRating",
        Mood => "WM/Mood",
        Compilation => "WM/IsCompilation",
        Conductor => "WM/Conductor",
        Lyricist => "WM/Writer",
        OrigLyricist => "WM/OriginalLyricist",
        Label => "WM/Publisher",
        RemixedBy => "WM/ModifiedBy",
        RadioStation => "WM/RadioStationName",
        FileInfoUrl => "WM/AudioFileURL",
        ArtistUrl => "WM/AuthorURL",
        AudioSourceUrl => "WM/AudioSourceURL",
        BuyCdUrl => "WM/PromotionURL",
        Isrc => "WM/ISRC",
        CatalogNr => "WM/CatalogNo",
        Grouping => "WM/ContentGroupDescription",
        Subtitle => "WM/SubTitle",
        InitialKey => "WM/InitialKey",
        SortTitle => "WM/TitleSortOrder",
        SortArtist => "WM/ArtistSortOrder",
        SortAlbumArtist => "WM/AlbumArtistSortOrder",
        SortAlbum => "WM/AlbumSortOrder",
        SortComposer => "WM/ComposerSortOrder",
        Lyrics => "WM/Lyrics",
        Custom(name) => name,
        _ => return format!("TagRename/{}", f.key_name()),
    }
    .to_string()
}

/// Notes of the encoder, kept when tags are removed.
fn technical(name: &str) -> bool {
    crate::custom::technical(name)
        || ["IsVBR", "VBR Peak", "Buffer Average", "DeviceConformanceTemplate", "WM/EncodingSettings", "WM/EncodingTime", "WM/ToolName", "WM/ToolVersion"]
            .iter()
            .any(|n| n.eq_ignore_ascii_case(name))
}

fn damaged() -> String {
    tr("The file is damaged").into()
}

struct Bytes<'a>(&'a [u8]);
impl<'a> Bytes<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let (a, b) = self.0.split_at_checked(n).ok_or_else(damaged)?;
        self.0 = b;
        Ok(a)
    }
    fn num<const N: usize>(&mut self) -> Result<[u8; N], String> {
        Ok(self.take(N)?.try_into().unwrap())
    }
    fn u16(&mut self) -> Result<u16, String> {
        Ok(u16::from_le_bytes(self.num()?))
    }
    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.num()?))
    }
    fn u64(&mut self) -> Result<u64, String> {
        Ok(u64::from_le_bytes(self.num()?))
    }
    fn text(&mut self, n: usize) -> Result<String, String> {
        Ok(from_utf16(self.take(n)?))
    }
    /// Text up to its closing zero.
    fn text_z(&mut self) -> Result<String, String> {
        let n = self.0.as_chunks::<2>().0.iter().position(|c| *c == [0, 0]).ok_or_else(damaged)?;
        let s = self.text(n * 2)?;
        self.take(2)?;
        Ok(s)
    }
    fn objects(&mut self) -> Result<Vec<Object>, String> {
        let mut out = vec![];
        while !self.0.is_empty() {
            let id = self.num()?;
            let size = usize::try_from(self.u64()?).ok().and_then(|n| n.checked_sub(24)).ok_or_else(damaged)?;
            out.push(Object { id, data: self.take(size)?.to_vec() });
        }
        Ok(out)
    }
}

fn from_utf16(b: &[u8]) -> String {
    let units: Vec<u16> = b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
    String::from_utf16_lossy(&units).trim_end_matches('\0').to_string()
}
fn to_utf16(s: &str) -> Vec<u8> {
    s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
}
fn put_object(out: &mut Vec<u8>, id: &Id, data: &[u8]) {
    out.extend(id);
    out.extend((data.len() as u64 + 24).to_le_bytes());
    out.extend(data);
}

impl Value {
    fn text(&self) -> String {
        let n = self.data.iter().take(8).rev().fold(0u64, |n, &b| n << 8 | u64::from(b));
        match self.kind {
            TEXT => from_utf16(&self.data),
            BYTES | 6.. => String::new(),
            _ => n.to_string(),
        }
    }
    fn is(&self, name: &str) -> bool {
        self.name.to_lowercase() == name.to_lowercase()
    }
}

fn read_extended(b: &[u8]) -> Result<Vec<Value>, String> {
    let mut b = Bytes(b);
    let n = b.u16()?;
    (0..n)
        .map(|_| {
            let len = b.u16()?;
            let name = b.text(len.into())?;
            let kind = b.u16()?;
            let len = b.u16()?;
            Ok(Value { name, kind, data: b.take(len.into())?.to_vec(), place: [0; 4] })
        })
        .collect()
}
fn put_extended(values: &[Value]) -> Vec<u8> {
    let mut out = (values.len() as u16).to_le_bytes().to_vec();
    for v in values {
        let name = to_utf16(&v.name);
        out.extend((name.len() as u16).to_le_bytes());
        out.extend(name);
        out.extend(v.kind.to_le_bytes());
        out.extend((v.data.len() as u16).to_le_bytes());
        out.extend(&v.data);
    }
    out
}
fn read_library(b: &[u8]) -> Result<Vec<Value>, String> {
    let mut b = Bytes(b);
    let n = b.u16()?;
    (0..n)
        .map(|_| {
            let place = b.num()?;
            let name = b.u16()?;
            let kind = b.u16()?;
            let len = b.u32()?;
            Ok(Value { name: b.text(name.into())?, kind, data: b.take(len as usize)?.to_vec(), place })
        })
        .collect()
}
fn put_library(values: &[Value]) -> Vec<u8> {
    let mut out = (values.len() as u16).to_le_bytes().to_vec();
    for v in values {
        let name = to_utf16(&v.name);
        out.extend(v.place);
        out.extend((name.len() as u16).to_le_bytes());
        out.extend(v.kind.to_le_bytes());
        out.extend((v.data.len() as u32).to_le_bytes());
        out.extend(name);
        out.extend(&v.data);
    }
    out
}

/// Whether the file starts like an ASF file, whatever its extension.
pub fn is_asf(path: &Path) -> bool {
    let mut b = Id::default();
    File::open(path).and_then(|mut f| f.read_exact(&mut b)).is_ok() && b == HEADER
}

pub fn read(path: &Path) -> Result<Asf, String> {
    Asf::read(&mut File::open(path).map_err(|e| e.to_string())?)
}

impl Asf {
    pub fn read(f: &mut (impl Read + Seek)) -> Result<Asf, String> {
        let err = |e: std::io::Error| e.to_string();
        let total = f.seek(SeekFrom::End(0)).map_err(err)?;
        f.rewind().map_err(err)?;
        let mut start = [0; 30];
        f.read_exact(&mut start).map_err(|_| damaged())?;
        let header_len = u64::from_le_bytes(start[16..24].try_into().unwrap());
        if start[..16] != HEADER || header_len < 30 || header_len > total.min(MAX_HEADER) {
            return Err(damaged());
        }
        let mut body = vec![0; header_len as usize - 30];
        f.read_exact(&mut body).map_err(err)?;
        let mut a = Asf { header_len, ..Default::default() };
        let mut stream_seen = false;
        for o in Bytes(&body).objects()? {
            match o.id {
                CONTENT => {
                    let mut b = Bytes(&o.data);
                    let mut lens = [0; 5];
                    for n in &mut lens {
                        *n = b.u16()?;
                    }
                    for (s, n) in a.content.iter_mut().zip(lens) {
                        *s = b.text(n.into())?;
                    }
                }
                EXTENDED => a.extended.extend(read_extended(&o.data)?),
                EXTENSION => {
                    let mut b = Bytes(&o.data);
                    b.take(22)?;
                    for o in b.objects()? {
                        match o.id {
                            METADATA => a.metadata.extend(read_library(&o.data)?),
                            LIBRARY => a.library.extend(read_library(&o.data)?),
                            PADDING => {}
                            _ => a.extension.push(o),
                        }
                    }
                }
                PADDING | SIGNATURE => {}
                _ => {
                    if o.id == FILE {
                        a.read_times(&o.data)?;
                    } else if o.id == STREAM && !stream_seen && o.data.starts_with(&AUDIO) {
                        stream_seen = true;
                        a.read_audio(&o.data)?;
                    }
                    a.objects.push(o);
                }
            }
        }
        if !a.objects.iter().any(|o| o.id == FILE) {
            return Err(damaged());
        }
        Ok(a)
    }

    fn read_times(&mut self, data: &[u8]) -> Result<(), String> {
        let mut b = Bytes(data);
        b.take(40)?;
        let play = b.u64()?;
        b.take(8)?;
        let preroll = b.u64()?;
        let live = b.u32()? & 1 != 0;
        b.take(12)?;
        if !live {
            self.seconds = (play / 10_000).saturating_sub(preroll) / 1000;
        }
        Ok(())
    }

    fn read_audio(&mut self, data: &[u8]) -> Result<(), String> {
        let mut b = Bytes(data);
        b.take(54)?;
        self.codec = match b.u16()? {
            0x0A => "WMA Voice",
            0x160 | 0x161 => "WMA",
            0x162 => "WMA Pro",
            0x163 => "WMA Lossless",
            0x55 => "MP3",
            _ => "ASF",
        }
        .into();
        self.channels = b.u16()?.min(255) as u8;
        self.sample_rate = b.u32()?;
        self.bitrate = ((u64::from(b.u32()?) * 8 + 500) / 1000) as u32;
        b.take(2)?;
        self.bit_depth = b.u16()?.min(255) as u8;
        Ok(())
    }

    fn values(&self) -> impl Iterator<Item = &Value> {
        self.extended.iter().chain(&self.library).chain(&self.metadata)
    }

    pub fn has_tag(&self) -> bool {
        self.content.iter().any(|s| !s.is_empty()) || self.values().any(|v| !technical(&v.name))
    }

    pub fn encoder(&self) -> String {
        ["WM/ToolName", "WM/EncodingSettings"].iter().find_map(|n| self.values().find(|v| v.is(n))).map(Value::text).unwrap_or_default()
    }

    pub fn fields(&self) -> Values {
        let mut out = Values::new();
        let mut names = vec![PICTURE.to_lowercase()];
        for &f in ALL {
            let name = name_of(f);
            names.push(name.to_lowercase());
            let v = match content_slot(f) {
                Some(i) if !self.content[i].is_empty() => self.content[i].clone(),
                _ => self.values().filter(|v| v.is(&name)).map(Value::text).find(|v| !v.is_empty()).unwrap_or_default(),
            };
            let v = match f {
                Field::Rating => match v.parse::<u32>().unwrap_or(0) {
                    0 => String::new(),
                    // The ranges Windows uses for 1 to 5 stars.
                    n => (n.min(99) + 12).div_euclid(25).saturating_add(1).to_string(),
                },
                _ if f.is_flag() => if v.is_empty() || v == "0" || v.eq_ignore_ascii_case("false") { String::new() } else { "1".into() },
                _ => v,
            };
            if !v.is_empty() {
                out.insert(f, v);
            }
        }
        for v in self.values().filter(|v| v.kind == TEXT && !technical(&v.name) && !names.contains(&v.name.to_lowercase())) {
            let text = v.text();
            if !text.is_empty() && !v.name.is_empty() {
                out.entry(Field::custom(&v.name)).or_insert(text);
            }
        }
        out
    }

    fn remove(&mut self, name: &str) {
        for list in [&mut self.extended, &mut self.library, &mut self.metadata] {
            list.retain(|v| !v.is(name));
        }
    }
    fn add(&mut self, name: String, kind: u16, data: Vec<u8>) {
        let list = if data.len() > u16::MAX.into() { &mut self.library } else { &mut self.extended };
        list.push(Value { name, kind, data, place: [0; 4] });
    }

    pub fn apply(&mut self, changes: &Values) {
        for (&f, v) in changes.iter().filter(|(f, _)| !f.mp4_only()) {
            // This object only has room for 64 KB; no title is that long.
            if let Some(i) = content_slot(f) {
                self.content[i] = v.chars().take(16_000).collect();
                self.remove(&name_of(f));
                continue;
            }
            let old = self.values().find(|x| x.is(&name_of(f))).map(|x| x.name.clone());
            let name = old.unwrap_or_else(|| name_of(f));
            self.remove(&name);
            let stars = v.trim().parse::<usize>().unwrap_or(0).min(5);
            match f {
                _ if v.is_empty() => {}
                Field::Rating if stars == 0 => {}
                Field::Rating => self.add(name, DWORD, [0u32, 1, 25, 50, 75, 99][stars].to_le_bytes().to_vec()),
                _ if f.is_flag() => if v == "1" { self.add(name, BOOL, 1u32.to_le_bytes().to_vec()) },
                _ => self.add(name, TEXT, to_utf16(v)),
            }
        }
    }

    pub fn clear(&mut self) {
        self.content = Default::default();
        for list in [&mut self.extended, &mut self.library, &mut self.metadata] {
            list.retain(|v| technical(&v.name));
        }
    }

    pub fn covers(&self) -> Vec<Cover> {
        let read = |v: &Value| {
            let mut b = Bytes(&v.data);
            let kind = PictureType::from_u8(b.num::<1>()?[0]);
            let len = b.u32()?;
            b.text_z()?;
            b.text_z()?;
            Ok::<_, String>(Cover { kind, data: b.take(len as usize)?.to_vec() })
        };
        self.values().filter(|v| v.is(PICTURE) && v.kind == BYTES).filter_map(|v| read(v).ok()).collect()
    }

    pub fn set_covers(&mut self, images: &[Vec<u8>], mark_front: bool) {
        self.remove(PICTURE);
        for (i, image) in images.iter().enumerate() {
            let kind = if i == 0 && mark_front { PictureType::CoverFront } else { PictureType::Other };
            let mut data = vec![kind.as_u8()];
            data.extend((image.len() as u32).to_le_bytes());
            data.extend(to_utf16(crate::track::mime_for(image).as_str()));
            data.extend(to_utf16(""));
            data.extend(image);
            self.add(PICTURE.into(), BYTES, data);
        }
    }

    /// The header with `padding` free bytes at its end (0, or at least 24).
    fn render(&self, padding: usize, file_len: u64) -> Vec<u8> {
        let mut body = vec![];
        let mut count = 0u32;
        let mut put = |id: &Id, data: &[u8]| {
            put_object(&mut body, id, data);
            count += 1;
        };
        for o in &self.objects {
            if o.id == FILE {
                let mut data = o.data.clone();
                data[16..24].copy_from_slice(&file_len.to_le_bytes());
                put(&o.id, &data);
            } else {
                put(&o.id, &o.data);
            }
        }
        if self.content.iter().any(|s| !s.is_empty()) {
            let texts = self.content.each_ref().map(|s| if s.is_empty() { vec![] } else { to_utf16(s) });
            let mut data: Vec<u8> = texts.iter().flat_map(|t| (t.len() as u16).to_le_bytes()).collect();
            data.extend(texts.concat());
            put(&CONTENT, &data);
        }
        if !self.extended.is_empty() {
            put(&EXTENDED, &put_extended(&self.extended));
        }
        let mut inner = vec![];
        for o in &self.extension {
            put_object(&mut inner, &o.id, &o.data);
        }
        for (id, list) in [(&METADATA, &self.metadata), (&LIBRARY, &self.library)] {
            if !list.is_empty() {
                put_object(&mut inner, id, &put_library(list));
            }
        }
        let mut data = EXTENSION_START.to_vec();
        data.extend(6u16.to_le_bytes());
        data.extend((inner.len() as u32).to_le_bytes());
        data.extend(inner);
        put(&EXTENSION, &data);
        if padding >= 24 {
            put(&PADDING, &vec![0; padding - 24]);
        }
        let mut out = HEADER.to_vec();
        out.extend((body.len() as u64 + 30).to_le_bytes());
        out.extend(count.to_le_bytes());
        out.extend([1, 2]);
        out.extend(body);
        out
    }

    /// Put the tags into the file they were read from.
    pub fn save(&self, path: &Path, padding_kb: u32) -> Result<(), String> {
        let err = |e: std::io::Error| e.to_string();
        if [&self.extended, &self.metadata, &self.library].iter().any(|l| l.len() > u16::MAX.into()) {
            return Err(tr("Too much tag data").into());
        }
        let mut old = OpenOptions::new().read(true).write(true).open(path).map_err(err)?;
        let len = old.metadata().map_err(err)?.len();
        let size = self.render(0, 0).len() as u64;
        if size > MAX_HEADER / 2 {
            return Err(tr("Too much tag data").into());
        }
        // Use the free space of the old header when the new one fits.
        if let Some(room) = self.header_len.checked_sub(size).filter(|&r| r == 0 || r >= 24) {
            return old.write_all(&self.render(room as usize, len)).map_err(err);
        }
        let room = padding_kb.clamp(1, 1024) as usize * 1024;
        let new_len = len - self.header_len + size + room as u64;
        let mut new = tempfile::Builder::new()
            .prefix(crate::file_ops::TEMP_PREFIX)
            .tempfile_in(path.parent().ok_or("Missing parent directory")?)
            .map_err(err)?;
        new.write_all(&self.render(room, new_len)).map_err(err)?;
        old.seek(SeekFrom::Start(self.header_len)).map_err(err)?;
        std::io::copy(&mut old, &mut new).map_err(err)?;
        drop(old);
        new.as_file().sync_all().map_err(err)?;
        new.persist(path).map(drop).map_err(|e| e.error.to_string())
    }
}
