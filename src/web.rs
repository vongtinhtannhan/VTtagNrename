//! Online album lookup through MusicBrainz (replaces the original's freedb / Amazon / TrackType
//! sources, which are no longer online). Cover art comes from the Cover Art Archive.

use serde_json::Value;

use crate::provider::json as get_json;
#[derive(Clone, Debug, Default)]
pub struct AlbumCandidate {
    pub origin:crate::provider::Origin,
    pub id: String,
    pub title: String,
    pub artist: String,
    pub date: String,
    pub country: String,
    pub label: String,
    pub format: String,
    pub track_count: u32,
    pub score: u32,
}

#[derive(Clone, Debug, Default)]
pub struct TrackInfo {
    pub disc: u32,
    pub disc_total: u32,
    pub number: u32,
    pub total: u32,
    pub title: String,
    pub artist: String,
    pub seconds: u64,
}

#[derive(Clone, Debug, Default)]
pub struct AlbumDetail {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub date: String,
    pub genre: String,
    pub label: String,
    pub catalog: String,
    pub tracks: Vec<TrackInfo>,
    pub compilation: bool,
}

pub(crate) fn enc(s: &str) -> String {
    let mut out = String::new();
    for b in s.as_bytes() {
        match *b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(*b as char),
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

fn lucene_escape(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if "+-&|!(){}[]^\"~*?:\\/".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

fn artist_credit(v: &Value) -> String {
    let mut s = String::new();
    if let Some(arr) = v.get("artist-credit").and_then(|a| a.as_array()) {
        for c in arr {
            s.push_str(c.get("name").and_then(|n| n.as_str()).unwrap_or(""));
            s.push_str(c.get("joinphrase").and_then(|n| n.as_str()).unwrap_or(""));
        }
    }
    s
}

fn candidate_from(r: &Value) -> AlbumCandidate {
    let media = r.get("media").and_then(|m| m.as_array());
    AlbumCandidate {
        origin:Default::default(),
        id: r["id"].as_str().unwrap_or("").to_string(),
        title: r["title"].as_str().unwrap_or("").to_string(),
        artist: artist_credit(r),
        date: r["date"].as_str().unwrap_or("").to_string(),
        country: r["country"].as_str().unwrap_or("").to_string(),
        label: r
            .get("label-info")
            .and_then(|l| l.as_array())
            .and_then(|l| l.first())
            .and_then(|l| l.get("label"))
            .and_then(|l| l.get("name"))
            .and_then(|n| n.as_str())
            .unwrap_or("")
            .to_string(),
        format: media
            .map(|m| m.iter().filter_map(|x| x.get("format").and_then(|f| f.as_str())).collect::<Vec<_>>().join(" + "))
            .unwrap_or_default(),
        track_count: r["track-count"].as_u64().map(|x| x as u32).unwrap_or_else(|| {
            media.map(|m| m.iter().map(|x| x["track-count"].as_u64().unwrap_or(0) as u32).sum()).unwrap_or(0)
        }),
        score: r["score"].as_u64().unwrap_or(0) as u32,
    }
}

/// Search albums by artist, album title and year (like "Get album titles from the Web").
pub fn search(artist: &str, album: &str, year: &str) -> Result<Vec<AlbumCandidate>, String> {
    let mut q = vec![];
    if !artist.trim().is_empty() {
        q.push(format!("artist:\"{}\"", lucene_escape(artist.trim())));
    }
    if !album.trim().is_empty() {
        q.push(format!("release:\"{}\"", lucene_escape(album.trim())));
    }
    if !year.trim().is_empty() {
        q.push(format!("date:{}*", lucene_escape(year.trim())));
    }
    if q.is_empty() {
        return Err("Fill in the artist or the album first.".into());
    }
    let url = format!("https://musicbrainz.org/ws/2/release/?query={}&fmt=json&limit=40", enc(&q.join(" AND ")));
    let v = get_json(&url)?;
    Ok(v["releases"].as_array().map(|a| a.iter().map(candidate_from).collect()).unwrap_or_default())
}

/// Find albums by the files' play times, the way freedb matched a CD (fuzzy disc TOC lookup).
pub fn lookup_by_lengths(seconds: &[u64]) -> Result<Vec<AlbumCandidate>, String> {
    if seconds.is_empty() {
        return Err("Select the files of one album first.".into());
    }
    let mut offsets = vec![];
    let mut pos: u64 = 150;
    for s in seconds {
        offsets.push(pos);
        pos += s * 75;
    }
    let toc = format!(
        "1+{}+{}+{}",
        seconds.len(),
        pos,
        offsets.iter().map(|o| o.to_string()).collect::<Vec<_>>().join("+")
    );
    let url = format!("https://musicbrainz.org/ws/2/discid/-?toc={toc}&cdstubs=no&inc=artist-credits+labels&fmt=json");
    let v = get_json(&url)?;
    Ok(v["releases"].as_array().map(|a| a.iter().map(candidate_from).collect()).unwrap_or_default())
}

pub fn load_album(id: &str) -> Result<AlbumDetail, String> {
    let url = format!("https://musicbrainz.org/ws/2/release/{}?inc=recordings+artist-credits+labels+genres+release-groups&fmt=json", enc(id));
    let v = get_json(&url)?;
    parse_album(id,&v)
}
pub(crate) fn parse_album(id:&str,v:&Value)->Result<AlbumDetail,String>{
    let mut d = AlbumDetail {
        id: id.to_string(),
        title: v["title"].as_str().unwrap_or("").to_string(),
        artist: artist_credit(v),
        date: v["date"].as_str().unwrap_or("").to_string(),
        ..Default::default()
    };
    d.compilation = d.artist.eq_ignore_ascii_case("Various Artists")
        || v["release-group"]["secondary-types"].as_array().map(|a| a.iter().any(|x| x.as_str() == Some("Compilation"))).unwrap_or(false);
    if let Some(li) = v["label-info"].as_array().and_then(|l| l.first()) {
        d.label = li["label"]["name"].as_str().unwrap_or("").to_string();
        d.catalog = li["catalog-number"].as_str().unwrap_or("").to_string();
    }
    let genre_list = v["genres"].as_array().or_else(|| v["release-group"]["genres"].as_array());
    if let Some(g) = genre_list {
        let mut g: Vec<&Value> = g.iter().collect();
        g.sort_by_key(|x| std::cmp::Reverse(x["count"].as_u64().unwrap_or(0)));
        if let Some(first) = g.first() {
            d.genre = capitalize_words(first["name"].as_str().unwrap_or(""));
        }
    }
    let media = v["media"].as_array().cloned().unwrap_or_default();
    let disc_total = media.len() as u32;
    for (mi, m) in media.iter().enumerate() {
        let tracks = m["tracks"].as_array().cloned().unwrap_or_default();
        let total = tracks.len() as u32;
        for (ti, t) in tracks.iter().enumerate() {
            let artist = {
                let a = artist_credit(t);
                if a.is_empty() { artist_credit(&t["recording"]) } else { a }
            };
            d.tracks.push(TrackInfo {
                disc: m["position"].as_u64().unwrap_or(mi as u64 + 1) as u32,
                disc_total,
                number: t["position"].as_u64().unwrap_or(ti as u64 + 1) as u32,
                total,
                title: t["title"].as_str().unwrap_or("").to_string(),
                artist: if artist.is_empty() { d.artist.clone() } else { artist },
                seconds: t["length"].as_u64().or(t["recording"]["length"].as_u64()).unwrap_or(0) / 1000,
            });
        }
    }
    Ok(d)
}

fn capitalize_words(s: &str) -> String {
    s.split(' ')
        .map(|w| {
            let mut c = w.chars();
            match c.next() {
                Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn recording_releases(id:&str)->Result<Vec<AlbumCandidate>,String>{
 let v=get_json(&format!("https://musicbrainz.org/ws/2/release?recording={}&inc=artist-credits+media&fmt=json&limit=40",enc(id)))?;
 Ok(v["releases"].as_array().into_iter().flatten().map(candidate_from).collect())
}
pub fn cover_search_url(template: &str, artist: &str, album: &str, year: &str, title: &str) -> String {
    let plus = |s: &str| enc(s).replace("%20", "+");
    template.replace("%1", &plus(artist)).replace("%2", &plus(album)).replace("%3", &plus(year)).replace("%4", &plus(title))
}
