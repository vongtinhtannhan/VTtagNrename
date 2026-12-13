//! Provider boundary and shared, bounded transport. Only public GET JSON is cached.
use crate::{
    fields::Field,
    i18n::tr,
    track::Track,
    web::{self, AlbumCandidate, AlbumDetail},
};
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
#[derive(Default, Debug, Clone, Copy)]
pub enum Origin {
    #[default]
    Text,
    Lengths,
    Fingerprint(u32),
}
impl Origin {
    pub fn description(self) -> String {
        match self {
            Self::Text => format!("MusicBrainz · {}", tr("Artist / album")),
            Self::Lengths => format!("MusicBrainz · {}", tr("By track lengths")),
            Self::Fingerprint(score) => format!("AcoustID {score}% → MusicBrainz"),
        }
    }
}
pub enum Query {
    Text(String, String, String),
    Lengths(Vec<u64>),
    Fingerprint(PathBuf, u64),
}
pub trait Provider {
    fn search(&self, q: Query) -> Result<Vec<AlbumCandidate>, String>;
    fn album(&self, id: &str) -> Result<AlbumDetail, String>;
}
pub struct Catalog;
impl Provider for Catalog {
    fn search(&self, q: Query) -> Result<Vec<AlbumCandidate>, String> {
        let (mut rows, origin) = match q {
            Query::Text(a, b, y) => (web::search(&a, &b, &y)?, Origin::Text),
            Query::Lengths(secs) => (web::lookup_by_lengths(&secs)?, Origin::Lengths),
            Query::Fingerprint(p, d) => {
                let (rid, score) = identify(p, d)?;
                (web::recording_releases(&rid)?, Origin::Fingerprint(score))
            }
        };
        rows.retain(|r| !r.id.is_empty() && !r.title.is_empty());
        for r in &mut rows {
            r.origin = origin
        }
        Ok(rows)
    }
    fn album(&self, id: &str) -> Result<AlbumDetail, String> {
        let a = web::load_album(id)?;
        if a.title.is_empty() || a.tracks.is_empty() {
            return Err(tr("No albums found.").into());
        }
        Ok(a)
    }
}
#[derive(Default)]
pub struct Cancel(pub Arc<AtomicBool>);
impl Drop for Cancel {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed)
    }
}
thread_local! {static TOKEN:std::cell::RefCell<Option<Arc<AtomicBool>>>=const{std::cell::RefCell::new(None)};}
pub fn spawn(token: &mut Cancel, work: impl FnOnce() + Send + 'static) {
    *token = Cancel::default();
    let flag = token.0.clone();
    std::thread::spawn(move || {
        TOKEN.set(Some(flag));
        work()
    });
}
pub fn cancelled() -> bool {
    TOKEN.with_borrow(|t| t.as_ref().is_some_and(|x| x.load(Ordering::Relaxed)))
}
fn wait_slot() -> Result<(), String> {
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    loop {
        if cancelled() {
            return Err(tr("Cancelled").into());
        }
        {
            let mut last = LAST.lock().unwrap();
            if last.is_none_or(|t| t.elapsed() >= Duration::from_millis(1100)) {
                *last = Some(Instant::now());
                return Ok(());
            }
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}
fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(15)))
        .build()
        .into()
}
fn transport(
    mut call: impl FnMut() -> Result<ureq::http::Response<ureq::Body>, ureq::Error>,
    limit: u64,
) -> Result<Vec<u8>, String> {
    for attempt in 0..2 {
        wait_slot()?;
        match call() {
            Ok(mut r) => {
                return r
                    .body_mut()
                    .with_config()
                    .limit(limit)
                    .read_to_vec()
                    .map_err(|_| tr("Invalid or oversized response").into())
            }
            Err(ureq::Error::StatusCode(429 | 503)) => {
                return Err(tr("Service busy. Please try again later.").into())
            }
            Err(ureq::Error::StatusCode(n)) => return Err(format!("HTTP {n}")),
            Err(_) if attempt == 0 => continue,
            Err(_) => return Err(tr("Network unavailable or timed out").into()),
        }
    }
    unreachable!()
}
pub fn get(url: &str, limit: u64) -> Result<Vec<u8>, String> {
    transport(
        || {
            agent()
                .get(url)
                .header("User-Agent", "TagRenameRebuild/1.0 (desktop music tagger)")
                .call()
        },
        limit,
    )
}
pub fn json(url: &str) -> Result<Value, String> {
    static CACHE: Mutex<Vec<(String, Instant, Vec<u8>)>> = Mutex::new(Vec::new());
    {
        let mut cache = CACHE.lock().unwrap();
        cache.retain(|(_, t, _)| t.elapsed() < Duration::from_secs(300));
        if let Some((_, _, v)) = cache.iter().find(|(k, _, _)| k == url) {
            return parse(v);
        }
    }
    let bytes = get(url, 4 << 20)?;
    let v = parse(&bytes)?;
    let mut cache = CACHE.lock().unwrap();
    if cache.len() >= 8 {
        cache.remove(0);
    }
    cache.push((url.into(), Instant::now(), bytes));
    Ok(v)
}
fn parse(bytes: &[u8]) -> Result<Value, String> {
    serde_json::from_slice(bytes).map_err(|_| tr("Invalid or oversized response").into())
}
fn choose(v: &Value) -> Result<(String, u32), String> {
    let mut ids = HashMap::new();
    for hit in v["results"].as_array().into_iter().flatten() {
        let score = hit["score"].as_f64().unwrap_or(0.);
        for rec in hit["recordings"].as_array().into_iter().flatten() {
            if let Some(id) = rec["id"].as_str().filter(|id| {
                id.len() == 36 && id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
            }) {
                let n = ids.entry(id).or_insert(0f64);
                *n = n.max(score);
            }
        }
    }
    let mut ranked: Vec<_> = ids.into_iter().collect();
    ranked.sort_by(|a, b| b.1.total_cmp(&a.1));
    if let Some(&(id, n)) = ranked.first() {
        if n >= 0.8 && ranked.get(1).is_none_or(|r| n - r.1 >= 0.05) {
            return Ok((id.into(), (100. * n).round() as u32));
        }
    }
    Err(tr("No unique recording match. Try a text search.").into())
}
fn identify(path: PathBuf, duration: u64) -> Result<(String, u32), String> {
    let key = std::env::var("ACOUSTID_APP_KEY")
        .ok()
        .filter(|k| !k.trim().is_empty())
        .ok_or_else(|| tr("Set ACOUSTID_APP_KEY to enable identification").to_string())?;
    if duration < 8 {
        return Err(tr("Audio too short or unsupported").into());
    }
    let fp = crate::audio::fingerprint(&path)?;
    let form = format!("duration={duration}&meta=recordingids&fingerprint={fp}");
    let data = transport(
        || {
            agent()
                .post("https://api.acoustid.org/v2/lookup")
                .header("Acoustid-App-Key", key.trim())
                .header("Content-Type", "application/x-www-form-urlencoded")
                .send(form.as_str())
        },
        1 << 20,
    )?;
    choose(&parse(&data)?)
}

#[derive(Clone)]
pub struct Picture {
    pub id: String,
    pub kind: String,
}
pub fn pictures(release: &str) -> Result<Vec<Picture>, String> {
    let data = json(&format!(
        "https://coverartarchive.org/release/{}",
        web::enc(release)
    ))?;
    let mut list = vec![];
    for item in data["images"].as_array().into_iter().flatten().take(100) {
        let id = item["id"].as_u64().map(|n| n.to_string()).or_else(|| {
            item["id"]
                .as_str()
                .and_then(|s| s.parse::<u64>().ok())
                .map(|n| n.to_string())
        });
        if let Some(id) = id {
            list.push(Picture {
                id,
                kind: item["types"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(", "),
            })
        }
    }
    if list.is_empty() {
        return Err(tr("No artwork available").into());
    }
    Ok(list)
}
pub fn validate(data: &[u8]) -> Result<(u32, u32), String> {
    let bad = || tr("Invalid or oversized artwork").to_string();
    if data.len() > 20 << 20 {
        return Err(bad());
    }
    let mut r = image::ImageReader::new(std::io::Cursor::new(data))
        .with_guessed_format()
        .map_err(|_| bad())?;
    if !matches!(
        r.format(),
        Some(image::ImageFormat::Jpeg | image::ImageFormat::Png)
    ) {
        return Err(bad());
    }
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(6000);
    limits.max_image_height = Some(6000);
    limits.max_alloc = Some(96 << 20);
    r.limits(limits);
    let img = r.decode().map_err(|_| bad())?;
    Ok((img.width(), img.height()))
}
pub fn picture(release: &str, id: &str) -> Result<Vec<u8>, String> {
    let data = get(
        &format!(
            "https://coverartarchive.org/release/{}/{}",
            web::enc(release),
            web::enc(id)
        ),
        20 << 20,
    )?;
    validate(&data)?;
    Ok(data)
}

// Exact disc and track first. A missing or extra track must not shift subsequent pairs.
pub fn pair(files: &[usize], tracks: &[Track], a: &AlbumDetail) -> HashMap<usize, Option<usize>> {
    let mut pairs: HashMap<_, _> = files.iter().map(|&i| (i, None)).collect();
    let mut groups = std::collections::BTreeMap::new();
    for &i in pairs.keys() {
        let t = &tracks[i];
        let disc = t
            .get(Field::Disc)
            .split('/')
            .next()
            .and_then(|s| s.parse::<u32>().ok());
        for (j, r) in a.tracks.iter().enumerate() {
            if disc.is_some_and(|d| d != r.disc) {
                continue;
            }
            let exact = t.track_number() == Some(r.number);
            let unknown = t.seconds == 0 || r.seconds == 0;
            let delta = t.seconds.abs_diff(r.seconds);
            if (unknown && exact) || (!unknown && delta <= 4) {
                groups
                    .entry((!exact, if unknown { 5 } else { delta }))
                    .or_insert_with(Vec::new)
                    .push((i, j));
            }
        }
    }
    // Resolve equal scores together. Leave ambiguous matches for manual review.
    let mut done = HashSet::new();
    let mut used = HashSet::new();
    for mut edges in groups.into_values() {
        edges.retain(|(i, j)| !done.contains(i) && !used.contains(j));
        let mut left = HashMap::new();
        let mut right = HashMap::new();
        for &(i, j) in &edges {
            *left.entry(i).or_insert(0) += 1;
            *right.entry(j).or_insert(0) += 1;
        }
        for (i, j) in edges {
            done.insert(i);
            used.insert(j);
            if left[&i] == 1 && right[&j] == 1 {
                pairs.insert(i, Some(j));
            }
        }
    }
    pairs
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn offline_failures() {
        let mut count = 0;
        assert!(transport(
            || {
                count += 1;
                Err(ureq::Error::StatusCode(429))
            },
            64
        )
        .is_err());
        assert_eq!(count, 1);
        count = 0;
        assert!(transport(
            || {
                count += 1;
                Err(ureq::Error::Io(std::io::ErrorKind::NotConnected.into()))
            },
            64
        )
        .is_err());
        assert_eq!(count, 2);
        assert!(parse(b"not json").is_err());
        assert!(choose(&serde_json::json!({"results":[]})).is_err());
        TOKEN.set(Some(Arc::new(AtomicBool::new(true))));
        assert!(transport(|| panic!("sent after cancellation"), 64).is_err());
        TOKEN.set(None);
    }
    #[test]
    fn ambiguous_fingerprints() {
        let mut v = serde_json::json!({"results":[{"score":0.97,"recordings":[{"id":"00000000-0000-0000-0000-000000000001"}]},{"score":0.96,"recordings":[{"id":"00000000-0000-0000-0000-000000000002"}]}]});
        assert!(choose(&v).is_err());
        v["results"][1]["score"] = 0.4.into();
        assert_eq!(choose(&v).unwrap().1, 97);
    }
    #[test]
    fn bonus_and_multi_disc() {
        let mut tracks = vec![Track::default(); 3];
        for (t, (disc, n, seconds)) in
            tracks
                .iter_mut()
                .zip([(2, 1, 170), (1, 1, 190), (1, 3, 230)])
        {
            t.set(Field::Disc, format!("{disc}/2"));
            t.set(Field::Track, n.to_string());
            t.seconds = seconds;
        }
        let mut a = AlbumDetail::default();
        for (disc, number, seconds) in [(1, 1, 190), (1, 2, 210), (1, 3, 230), (2, 1, 170)] {
            a.tracks.push(web::TrackInfo {
                disc,
                number,
                seconds,
                ..Default::default()
            });
        }
        let p = pair(&[0, 1, 2], &tracks, &a);
        assert_eq!([p[&0], p[&1], p[&2]], [Some(3), Some(0), Some(2)]);
    }
    #[test]
    fn damaged_art_never_replaces_existing() {
        let dir = tempfile::tempdir().unwrap();
        let png = include_bytes!("../assets/app-icon.png");
        assert!(validate(png).is_ok());
        assert!(validate(&png[..20]).is_err());
        crate::track::write_folder_picture(dir.path(), "cover", png).unwrap();
        assert!(crate::track::write_folder_picture(dir.path(), "cover", &png[..20]).is_err());
        assert_eq!(std::fs::read(dir.path().join("cover.png")).unwrap(), png);
    }
}

#[cfg(test)]
mod integrations {
    use super::*;
    #[test]
    #[ignore = "requires Cover Art Archive"]
    fn live_gallery() {
        let release = "76df3287-6cda-33eb-8e9a-044b5e15ffdd";
        let list = pictures(release).unwrap();
        let front = list.iter().find(|p| p.kind.contains("Front")).unwrap();
        let bytes = picture(release, &front.id).unwrap();
        let (w, h) = validate(&bytes).unwrap();
        println!("{w}x{h} · {} bytes", bytes.len());
    }
    #[test]
    fn release_fixture_to_mp3() {
        use crate::regression::{app_for, fixture};
        let tmp = tempfile::tempdir().unwrap();
        let p = fixture(tmp.path(), "Track 01", "mp3");
        let mut app = app_for(std::slice::from_ref(&p));
        app.open_web(false, vec![0], false);
        let mut d = app.dlg.web.take().unwrap();
        let data = serde_json::json!({"title":"Mùa hạ","artist-credit":[{"name":"Bình"}],"media":[{"position":1,"tracks":[{"position":1,"title":"Mưa","length":1000},{"position":2,"title":"Nắng","length":182000}]}]});
        let a = web::parse_album("demo", &data).unwrap();
        assert_eq!(a.tracks.len(), 2);
        app.tracks[0].seconds = 1;
        d.pairs = pair(&d.files, &app.tracks, &a);
        assert_eq!(d.paired(0, 0), Some(0));
        d.pairs.insert(0, Some(1));
        d.detail = Some(a);
        d.cover = Some(include_bytes!("../assets/app-icon.png").to_vec());
        d.write_cover = true;
        d.save_folder = false;
        app.write_web_album(&d);
        assert_ne!(crate::track::read_track(&p).get(Field::Title), "Nắng");
        let plan = app.review.take().unwrap();
        app.apply_plan(plan);
        let saved = crate::track::read_track(&p);
        assert_eq!(saved.get(Field::Title), "Nắng");
        assert_eq!(saved.get(Field::Artist), "Bình");
        assert!(crate::track::read_cover(&p).is_some());
        assert_eq!(std::fs::read_dir(tmp.path()).unwrap().count(), 1);
    }
}
