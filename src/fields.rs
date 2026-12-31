//! Every tag field the app knows, with its label, its rename/parse variable
//! and which editor tab it lives on.

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Field {
    Title,
    Artist,
    Album,
    Year,
    Track,
    Genre,
    Comment,
    Composer,
    OrigArtist,
    Copyright,
    Url,
    EncodedBy,
    Bpm,
    TrackGain, TrackPeak, AlbumGain, AlbumPeak,
    Disc,
    Rating,
    Mood,
    Compilation,
    AlbumArtist,
    Conductor,
    Lyricist,
    OrigLyricist,
    Label,
    RemixedBy,
    RadioStation,
    FileInfoUrl,
    ArtistUrl,
    AudioSourceUrl,
    BuyCdUrl,
    RadioStationUrl,
    Isrc,
    CatalogNr,
    Grouping,
    Subtitle,
    ReleaseTime,
    InitialKey,
    VideoKind,
    Podcast,
    PodcastCategory,
    PodcastDesc,
    PodcastId,
    PodcastUrl,
    ShowTitle,
    EpisodeId,
    SeasonNr,
    EpisodeNr,
    SortTitle,
    SortArtist,
    SortAlbumArtist,
    SortAlbum,
    SortComposer,
    SortShow,
    Lyrics,
    /// A field with a name of its own (TXXX, a free Vorbis key…); see `Field::custom`. Not in `ALL`.
    Custom(&'static str),
}

/// Saved by name. A map key in JSON has to be text, also for custom fields.
impl Serialize for Field {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.key_name())
    }
}
impl<'de> Deserialize<'de> for Field {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Field, D::Error> {
        let name = String::deserialize(d)?;
        Field::from_key_name(&name).ok_or_else(|| serde::de::Error::custom(format!("unknown field {name}")))
    }
}

const CUSTOM: &str = "custom:";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab {
    General,
    Additional,
    More,
    Sorting,
    Lyrics,
    Custom,
}

pub const ALL: &[Field] = &[
    Field::Title,
    Field::Artist,
    Field::Album,
    Field::Year,
    Field::Track,
    Field::Genre,
    Field::Comment,
    Field::Composer,
    Field::AlbumArtist,
    Field::Copyright,
    Field::Url,
    Field::EncodedBy,
    Field::Bpm,
    Field::TrackGain, Field::TrackPeak, Field::AlbumGain, Field::AlbumPeak,
    Field::Disc,
    Field::Rating,
    Field::Mood,
    Field::Compilation,
    Field::OrigArtist,
    Field::Conductor,
    Field::Lyricist,
    Field::OrigLyricist,
    Field::Label,
    Field::RemixedBy,
    Field::RadioStation,
    Field::FileInfoUrl,
    Field::ArtistUrl,
    Field::AudioSourceUrl,
    Field::BuyCdUrl,
    Field::RadioStationUrl,
    Field::Isrc,
    Field::CatalogNr,
    Field::Grouping,
    Field::Subtitle,
    Field::ReleaseTime,
    Field::InitialKey,
    Field::VideoKind,
    Field::Podcast,
    Field::PodcastCategory,
    Field::PodcastDesc,
    Field::PodcastId,
    Field::PodcastUrl,
    Field::ShowTitle,
    Field::EpisodeId,
    Field::SeasonNr,
    Field::EpisodeNr,
    Field::SortTitle,
    Field::SortArtist,
    Field::SortAlbumArtist,
    Field::SortAlbum,
    Field::SortComposer,
    Field::SortShow,
    Field::Lyrics,
];

impl Field {
    pub fn label(self) -> &'static str {
        use Field::*;
        match self {
            Title => "Title",
            Artist => "Artist",
            Album => "Album",
            Year => "Year",
            Track => "Track #",
            Genre => "Genre",
            Comment => "Comment",
            Composer => "Composer",
            OrigArtist => "Orig. Artist",
            Copyright => "Copyright",
            Url => "URL",
            EncodedBy => "Encoded by",
            Bpm => "BPM",
            TrackGain=>"ReplayGain Track Gain",
            TrackPeak=>"ReplayGain Track Peak",
            AlbumGain=>"ReplayGain Album Gain",
            AlbumPeak=>"ReplayGain Album Peak",
            Disc => "Disc #",
            Rating => "Rating",
            Mood => "Mood",
            Compilation => "Part of a compilation",
            AlbumArtist => "Album Artist",
            Conductor => "Conductor",
            Lyricist => "Lyricist",
            OrigLyricist => "Original lyricist",
            Label => "Label",
            RemixedBy => "Remixed by",
            RadioStation => "Radio station name",
            FileInfoUrl => "File information webpage",
            ArtistUrl => "Artist webpage",
            AudioSourceUrl => "Audio source webpage",
            BuyCdUrl => "Buy CD webpage",
            RadioStationUrl => "Radio station webpage",
            Isrc => "ISRC #",
            CatalogNr => "Catalog #",
            Grouping => "Grouping",
            Subtitle => "Subtitle",
            ReleaseTime => "Release Time",
            InitialKey => "Initial Key",
            VideoKind => "Music/Video Kind",
            Podcast => "Podcast",
            PodcastCategory => "Podcast Category",
            PodcastDesc => "Podcast Description",
            PodcastId => "Podcast ID",
            PodcastUrl => "Podcast URL",
            ShowTitle => "Show Title",
            EpisodeId => "Episode ID",
            SeasonNr => "Season Number",
            EpisodeNr => "Episode Number",
            SortTitle => "Sort Title",
            SortArtist => "Sort Artist",
            SortAlbumArtist => "Sort Album Artist",
            SortAlbum => "Sort Album",
            SortComposer => "Sort Composer",
            SortShow => "Sort Show",
            Lyrics => "Lyrics",
            Custom(name) => name,
        }
    }

    /// The variable used in rename masks and file-name-to-tag masks.
    pub fn variable(self) -> Option<&'static str> {
        use Field::*;
        Some(match self {
            Artist => "%1",
            Title => "%2",
            Album => "%3",
            Year => "%4",
            Genre => "%5",
            Track => "%6",
            Comment => "%9",
            Bpm => "%b",
            Composer => "%cp",
            AlbumArtist => "%aa",
            Conductor => "%co",
            Disc => "%#",
            ReleaseTime => "%rt",
            Mood => "%md",
            Label => "%lb",
            RemixedBy => "%rb",
            InitialKey => "%key",
            ShowTitle => "%swt",
            EpisodeId => "%eid",
            SeasonNr => "%snr",
            EpisodeNr => "%enr",
            _ => return None,
        })
    }

    pub fn tab(self) -> Tab {
        use Field::*;
        match self {
            Title | Artist | Album | Year | Track | Genre | Comment | Composer | AlbumArtist
            | Copyright | Url | EncodedBy | Bpm | Disc | Rating | Mood | Compilation => Tab::General,
            OrigArtist | Conductor | Lyricist | OrigLyricist | Label | RemixedBy | RadioStation
            | FileInfoUrl | ArtistUrl | AudioSourceUrl | BuyCdUrl | RadioStationUrl | Isrc
            | CatalogNr | InitialKey | TrackGain | TrackPeak | AlbumGain | AlbumPeak => Tab::Additional,
            Grouping | Subtitle | ReleaseTime | VideoKind | Podcast | PodcastCategory
            | PodcastDesc | PodcastId | PodcastUrl | ShowTitle | EpisodeId | SeasonNr
            | EpisodeNr => Tab::More,
            SortTitle | SortArtist | SortAlbumArtist | SortAlbum | SortComposer | SortShow => {
                Tab::Sorting
            }
            Lyrics => Tab::Lyrics,
            Custom(_) => Tab::Custom,
        }
    }

    pub fn is_flag(self) -> bool {
        matches!(self, Field::Compilation | Field::Podcast)
    }

    pub fn multiline(self) -> bool {
        matches!(self, Field::Lyrics | Field::PodcastDesc | Field::Comment)
    }

    /// Fields only kept by iTunes-style MP4 tags (written through the MP4 atoms).
    pub fn mp4_only(self) -> bool {
        matches!(
            self,
            Field::VideoKind | Field::EpisodeId | Field::SeasonNr | Field::EpisodeNr
        )
    }

    pub fn key_name(self) -> String {
        match self {
            Field::Custom(name) => format!("{CUSTOM}{name}"),
            _ => format!("{self:?}"),
        }
    }

    /// The custom field with this name. Capitals don't matter: "Barcode" and "BARCODE" are one field.
    pub fn custom(name: &str) -> Field {
        static NAMES: OnceLock<Mutex<HashMap<String, &'static str>>> = OnceLock::new();
        let mut names = NAMES.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
        Field::Custom(names.entry(name.to_lowercase()).or_insert_with(|| Box::leak(name.to_owned().into_boxed_str())))
    }

    pub fn is_custom(self) -> bool {
        matches!(self, Field::Custom(_))
    }

    pub fn from_key_name(s: &str) -> Option<Field> {
        if let Some(name) = s.strip_prefix(CUSTOM).filter(|n| !n.is_empty()) {
            return Some(Field::custom(name));
        }
        ALL.iter().copied().find(|f| f.key_name().eq_ignore_ascii_case(s) || f.label().eq_ignore_ascii_case(s))
    }
}

/// Variables that exist only for renaming (not for reading tags from names).
pub const RENAME_ONLY_VARS: &[(&str, &str)] = &[
    ("%7", "File name"),
    ("%8", "File number"),
    ("%0", "Bitrate"),
    ("%t", "Play time"),
    ("%rnd", "Random number"),
    ("%ext", "File extension"),
    ("%khz", "Sample rate"),
    ("%dbit", "Bit depth"),
    ("%enc", "Encoder"),
];

/// The ID3v1 genre list (standard + Winamp extensions), as in the original's StandardGenresList.
pub const STANDARD_GENRES: &[&str] = &[
    "Blues", "Classic Rock", "Country", "Dance", "Disco", "Funk", "Grunge", "Hip-Hop", "Jazz",
    "Metal", "New Age", "Oldies", "Other", "Pop", "R&B", "Rap", "Reggae", "Rock", "Techno",
    "Industrial", "Alternative", "Ska", "Death Metal", "Pranks", "Soundtrack", "Euro-Techno",
    "Ambient", "Trip-Hop", "Vocal", "Jazz+Funk", "Fusion", "Trance", "Classical", "Instrumental",
    "Acid", "House", "Game", "Sound Clip", "Gospel", "Noise", "AlternRock", "Bass", "Soul",
    "Punk", "Space", "Meditative", "Instrumental Pop", "Instrumental Rock", "Ethnic", "Gothic",
    "Darkwave", "Techno-Industrial", "Electronic", "Pop-Folk", "Eurodance", "Dream",
    "Southern Rock", "Comedy", "Cult", "Gangsta", "Top 40", "Christian Rap", "Pop/Funk",
    "Jungle", "Native American", "Cabaret", "New Wave", "Psychadelic", "Rave", "Showtunes",
    "Trailer", "Lo-Fi", "Tribal", "Acid Punk", "Acid Jazz", "Polka", "Retro", "Musical",
    "Rock & Roll", "Hard Rock", "Folk", "Folk-Rock", "National Folk", "Swing", "Fast Fusion",
    "Bebob", "Latin", "Revival", "Celtic", "Bluegrass", "Avantgarde", "Gothic Rock",
    "Progressive Rock", "Psychedelic Rock", "Symphonic Rock", "Slow Rock", "Big Band", "Chorus",
    "Easy Listening", "Acoustic", "Humour", "Speech", "Chanson", "Opera", "Chamber Music",
    "Sonata", "Symphony", "Booty Bass", "Primus", "Porn Groove", "Satire", "Slow Jam", "Club",
    "Tango", "Samba", "Folklore", "Ballad", "Power Ballad", "Rhythmic Soul", "Freestyle", "Duet",
    "Punk Rock", "Drum Solo", "A capella", "Euro-House", "Dance Hall", "Goa", "Drum & Bass",
    "Club-House", "Hardcore", "Terror", "Indie", "BritPop", "Negerpunk", "Polsk Punk", "Beat",
    "Christian Gangsta Rap", "Heavy Metal", "Black Metal", "Crossover",
    "Contemporary Christian", "Christian Rock", "Merengue", "Salsa", "Thrash Metal", "Anime",
    "JPop", "Synthpop", "Rock Việt", "Nhạc Trịnh", "Trữ Tình", "V-POP",
];
