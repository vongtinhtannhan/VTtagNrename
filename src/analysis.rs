//! Streaming, read-only analysis. Only a reviewed plan can update tags.
use crate::{
    app::App,
    fields::Field,
    history::Values,
    i18n::{tr, trf},
    review::{version, Version},
    theme,
    track::Track,
};
use ebur128::{EbuR128, Mode};
use eframe::egui::{self, Context};
use std::{
    collections::{BTreeMap, HashSet, VecDeque},
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    sync::Arc,
};

/// Inspect only the first MPEG frame, after ID3v2. Never infer CBR from average bitrate.
pub fn mpeg_info(t: &mut Track,f:&mut std::fs::File) {
    if f.rewind().is_err(){return;}
    let mut buf = [0; 10];
    if f.read_exact(&mut buf).is_err() {
        return;
    }
    let start = if &buf[..3] == b"ID3" {
        10 + buf[6..]
            .iter()
            .fold(0u64, |n, &b| n * 128 + (b & 127) as u64)
    } else {
        0
    };
    let mut frame = [0; 64];
    if f.seek(SeekFrom::Start(start))
        .and_then(|_| f.read_exact(&mut frame))
        .is_err()
    {
        return;
    }
    let v = (frame[1] >> 3) & 3;
    let layer = (frame[1] >> 1) & 3;
    if frame[0] != 255 || frame[1] & 224 != 224 || v == 1 || layer == 0 {
        return;
    }
    t.codec = format!("MP{}", 4 - layer);
    if layer != 1 {
        return;
    }
    let offset = 4 + match (v == 3, frame[3] >> 6 == 3) {
        (true, false) => 32,
        (false, true) => 9,
        _ => 17,
    };
    t.bitrate_mode = match &frame[offset..offset + 4] {
        b"Info" => "CBR",
        b"Xing" => "VBR",
        _ if &frame[36..40] == b"VBRI" => "VBR",
        _ => "",
    }
    .into();
}

// 400 ms momentary blocks at 100 ms hops. Store energy sums at 0.1 LU
// resolution to apply the relative gate once across the whole album.
#[derive(Default, Clone)]
struct Levels {
    bins: BTreeMap<i16, (u64, f64)>,
    peak: f64,
}
impl Levels {
    fn push(&mut self, l: f64) {
        if l.is_finite() && l >= -70. {
            let bin = self.bins.entry((l * 10.).round() as i16).or_default();
            bin.0 += 1;
            bin.1 += 10f64.powf(l / 10.);
        }
    }
    fn merge(&mut self, other: &Self) {
        self.peak = self.peak.max(other.peak);
        for (&key, &(n, sum)) in &other.bins {
            let b = self.bins.entry(key).or_default();
            b.0 += n;
            b.1 += sum
        }
    }
    fn gain(&self) -> Option<f64> {
        let loudness = |threshold: f64| {
            let mut energy = 0.;
            let mut count = 0u64;
            for (&bin, &(n, sum)) in &self.bins {
                if bin as f64 / 10. >= threshold {
                    count += n;
                    energy += sum
                }
            }
            (count > 0).then(|| 10. * (energy / count as f64).log10())
        };
        let gate = loudness(-70.)? - 10.;
        Some(-18. - loudness(gate)?)
    }
}
#[derive(Clone, Copy, Default)]
struct Tempo {
    bpm: u16,
    confidence: u8,
    variable: bool,
}
/// Autocorrelation of positive energy changes at 200 Hz. Prefer the shortest
/// near-equal period to avoid counting a second beat as one long beat.
fn period(x: &[f32]) -> Option<(f64, f64)> {
    let mut flux = Vec::with_capacity(x.len());
    let mut prev = 0.;
    for &v in x {
        flux.push((v - prev).max(0.) as f64);
        prev = v
    }
    if flux.iter().sum::<f64>() < 0.001 {
        return None;
    }
    let smooth: Vec<_> = flux.windows(3).map(|w| w[0] + 2. * w[1] + w[2]).collect();
    let mut scores = [0.; 243];
    for lag in 49..=241 {
        let (mut xy, mut xx, mut yy) = (0., 0., 0.);
        for (&a, &b) in smooth.iter().zip(&smooth[lag..]) {
            xy += a * b;
            xx += a * a;
            yy += b * b
        }
        scores[lag] = xy / (xx * yy).sqrt().max(1e-15);
    }
    let best = scores[50..=240].iter().copied().fold(0., f64::max);
    if best < 0.32 {
        return None;
    }
    let k = (50..=240).find(|&k| {
        scores[k] >= best * 0.88 && scores[k] >= scores[k - 1] && scores[k] >= scores[k + 1]
    })?;
    let (l, m, r) = (scores[k - 1], scores[k], scores[k + 1]);
    let off = 0.5 * (r - l) / (2. * m - l - r).max(1e-10);
    Some((12000. / (k as f64 + off), m))
}
fn tempo(env: &[f32]) -> Tempo {
    let mut votes: Vec<_> = env
        .chunks(2000)
        .filter(|s| s.len() >= 1200)
        .filter_map(period)
        .collect();
    if votes.is_empty() {
        return Tempo::default();
    }
    votes.sort_by(|a, b| a.0.total_cmp(&b.0));
    let bpm = votes[votes.len() / 2].0;
    let agree: Vec<_> = votes
        .iter()
        .filter(|v| (v.0 - bpm).abs() < bpm * 0.04)
        .collect();
    let score = agree.iter().map(|v| v.1).sum::<f64>() / votes.len() as f64;
    Tempo {
        bpm: bpm.round() as u16,
        confidence: (100. * score).round().min(100.) as u8,
        variable: agree.len() * 4 < votes.len() * 3,
    }
}
struct Stats {
    tempo: Tempo,
    levels: Levels,
}
#[derive(Default)]
pub struct Cache(VecDeque<(blake3::Hash, Arc<Stats>)>);
fn digest(path: &Path, stop: &impl Fn() -> bool) -> Result<blake3::Hash, String> {
    let mut hash = blake3::Hasher::new();
    hash.update(b"tagrename-rg2-bpm-v1");
    let mut file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut buf = vec![0; 128 * 1024];
    loop {
        if stop() {
            return Err(tr("Cancelled").into());
        }
        let n = file.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            return Ok(hash.finalize());
        }
        hash.update(&buf[..n]);
    }
}
fn measure(t: &Track, stop: impl Fn() -> bool) -> Result<Stats, String> {
    let ch = t.channels as usize;
    let rate = t.sample_rate;
    if !(1..=2).contains(&ch) || !(8000..=192000).contains(&rate) {
        return Err(tr("Only mono and stereo from 8 to 192 kHz are supported").into());
    }
    let mut meter = EbuR128::new(ch as u32, rate, Mode::M).map_err(|e| e.to_string())?;
    let mut levels = Levels::default();
    let mut env = vec![];
    let mut block = Vec::new();
    let mut frames = 0u64;
    let mut energy = 0f32;
    let mut hop = 1u64;
    crate::audio::stream(&t.path, ch as u32, rate, stop, |pcm| {
        for frame in pcm.chunks_exact(ch) {
            for &v in frame {
                if !v.is_finite() {
                    return Err(tr("Invalid audio samples").into());
                }
                levels.peak = levels.peak.max(v.abs() as f64);
                energy += v * v;
            }
            frames += 1;
            if frames * 200 / rate as u64 > (frames - 1) * 200 / rate as u64 {
                if env.len() < 200 * 180 {
                    env.push(energy.sqrt())
                }
                energy = 0.;
            }
            block.extend_from_slice(frame);
            if frames >= hop * rate as u64 / 10 {
                meter.add_frames_f32(&block).map_err(|e| e.to_string())?;
                if hop >= 4 {
                    levels.push(meter.loudness_momentary().map_err(|e| e.to_string())?)
                }
                hop += 1;
                block.clear();
            }
        }
        Ok(())
    })?;
    if frames == 0 || t.seconds > frames / rate as u64 + 2 {
        return Err(tr("Audio too short or unsupported").into());
    }
    Ok(Stats {
        tempo: tempo(&env),
        levels,
    })
}
struct Row {
    i: usize,
    path: PathBuf,
    version: Option<Version>,
    stats: Arc<Stats>,
    bpm: u16,
    use_bpm: bool,
    use_gain: bool,
    cached: bool,
}
pub struct Report {
    rows: Vec<Row>,
    errors: Vec<String>,
    album: Levels,
    album_ok: bool,
    album_on: bool,
    unknown: bool,
    confirmed: bool,
}

fn album_complete(tracks: &[Track], ids: &[usize]) -> (bool, bool) {
    let Some(&i) = ids.first() else {
        return (false, false);
    };
    let first = &tracks[i];
    let album = first.get(Field::Album);
    let artist = first.get(Field::AlbumArtist);
    if album.trim().is_empty() {
        return (false, false);
    }
    let same = |t: &Track| t.get(Field::Album) == album && t.get(Field::AlbumArtist) == artist;
    let selected: HashSet<_> = ids.iter().copied().collect();
    if ids.iter().any(|&j| !same(&tracks[j]))
        || tracks
            .iter()
            .enumerate()
            .any(|(j, t)| same(t) && !selected.contains(&j))
    {
        return (false, false);
    }
    let mut discs: BTreeMap<u32, (HashSet<u32>, Option<u32>)> = BTreeMap::new();
    let mut total_discs = None;
    let mut unknown = false;
    for &j in ids {
        let t = &tracks[j];
        let parse = |s: &str| s.trim().parse::<u32>().ok().filter(|n| *n > 0);
        let total = |s: &str| s.split_once('/').and_then(|(_, n)| parse(n));
        let disc = t.get(Field::Disc);
        let d = parse(disc.split('/').next().unwrap_or("")).unwrap_or(1);
        if let Some(n) = total(disc) {
            if total_discs.replace(n).is_some_and(|a| a != n) {
                return (false, false);
            }
        }
        let (seen, expected) = discs.entry(d).or_default();
        if let Some(n) = t.track_number().filter(|n| *n > 0) {
            if !seen.insert(n) {
                return (false, false);
            }
        } else {
            unknown = true
        }
        if let Some(n) = total(t.get(Field::Track)) {
            if expected.replace(n).is_some_and(|a| a != n) {
                return (false, false);
            }
        }
    }
    if discs.keys().last().copied() != Some(discs.len() as u32)
        || total_discs.is_some_and(|n| n != discs.len() as u32)
    {
        return (false, false);
    }
    for (seen, n) in discs.values() {
        if n.is_some_and(|count| count != seen.len() as u32)
            || seen.iter().any(|&k| k > seen.len() as u32)
        {
            return (false, false);
        }
        unknown |= n.is_none();
    }
    (true, unknown || total_discs.is_none())
}
impl App {
    pub fn analyze_audio(&mut self) {
        let files = self.selection_or_focus();
        if files.is_empty() {
            return;
        }
        if self.inspector_has_edits() {
            self.dlg.message = Some(tr("Save or discard pending edits first.").into());
            return;
        }
        self.file_job = Some(Box::new(move |app| app.scan_audio(files)));
    }
    fn scan_audio(&mut self, files: Vec<usize>) {
        self.progress_init(tr("Analyzing audio"), "", files.len());
        let (ok, unknown) = album_complete(&self.tracks, &files);
        let mut report = Report {
            rows: vec![],
            errors: vec![],
            album: Default::default(),
            album_ok: ok,
            album_on: false,
            unknown,
            confirmed: false,
        };
        for i in files {
            let t = &self.tracks[i];
            self.progress_file(t.file_name());
            let mut cached = false;
            let progress = self.file_progress.clone();
            let cancelled = || {
                progress.as_ref().is_some_and(|p| {
                    p.lock()
                        .unwrap()
                        .cancel
                        .load(std::sync::atomic::Ordering::Relaxed)
                })
            };
            let result = (|| -> Result<Arc<Stats>, String> {
                if t.version.is_none() || version(&t.path) != t.version {
                    return Err(tr("File changed since review. Compare again.").into());
                }
                let key = digest(&t.path, &cancelled)?;
                let stats = if let Some((_, s)) = self.audio_cache.0.iter().find(|(k, _)| *k == key)
                {
                    cached = true;
                    s.clone()
                } else {
                    let s = Arc::new(measure(t, cancelled)?);
                    if version(&t.path) != t.version {
                        return Err(tr("File changed since review. Compare again.").into());
                    }
                    self.audio_cache.0.push_back((key, s.clone()));
                    if self.audio_cache.0.len() > 512 {
                        self.audio_cache.0.pop_front();
                    }
                    s
                };
                if version(&t.path) != t.version {
                    return Err(tr("File changed since review. Compare again.").into());
                }
                Ok(stats)
            })();
            if self.progress_cancelled() {
                self.status = tr("Cancelled").into();
                return;
            }
            self.progress_result(Some(result.is_ok()));
            match result {
                Ok(stats) => {
                    report.album.merge(&stats.levels);
                    let tempo = stats.tempo;
                    report.rows.push(Row {
                        i,
                        path: t.path.clone(),
                        version: t.version.clone(),
                        bpm: tempo.bpm,
                        use_bpm: tempo.bpm > 0 && tempo.confidence >= 60 && !tempo.variable,
                        use_gain: stats.levels.gain().is_some(),
                        stats,
                        cached,
                    });
                }
                Err(e) => {
                    report.errors.push(format!("{} · {}", t.file_name(), e));
                    report.album_ok = false
                }
            }
        }
        self.analysis = Some(report);
    }
    pub fn analysis_sample(&mut self) {
        let mut levels = Levels::default();
        levels.push(-14.6);
        levels.peak = 0.94;
        let rows = self
            .tracks
            .iter()
            .take(5)
            .enumerate()
            .map(|(i, t)| {
                let bpm = [90, 120, 75, 180, 0][i];
                let mut l = levels.clone();
                l.push(-23. + i as f64 * 2.);
                Row {
                    i,
                    path: t.path.clone(),
                    version: None,
                    stats: Arc::new(Stats {
                        tempo: Tempo {
                            bpm,
                            confidence: [94, 89, 45, 95, 0][i],
                            variable: i == 2,
                        },
                        levels: l,
                    }),
                    bpm,
                    use_bpm: matches!(i, 0 | 1 | 3),
                    use_gain: true,
                    cached: false,
                }
            })
            .collect();
        self.analysis = Some(Report {
            rows,
            errors: vec![],
            album: levels,
            album_ok: false,
            album_on: false,
            unknown: false,
            confirmed: false,
        });
    }
}

fn gain_str(v: f64) -> String {
    format!("{v:+.2} dB")
}
fn peak_str(v: f64) -> String {
    format!("{v:.8}")
}
impl Report {
    fn album_enabled(&self) -> bool {
        self.album_ok && self.album.gain().is_some() && (!self.unknown || self.confirmed)
    }
    fn edits(&self) -> Vec<(usize, Values)> {
        let mut edits = vec![];
        for row in &self.rows {
            let mut fields = Values::new();
            if row.use_bpm && row.bpm > 0 {
                fields.insert(Field::Bpm, row.bpm.to_string());
            }
            if row.use_gain {
                if let Some(g) = row.stats.levels.gain() {
                    fields.insert(Field::TrackGain, gain_str(g));
                    fields.insert(Field::TrackPeak, peak_str(row.stats.levels.peak));
                }
            }
            if self.album_on && self.album_enabled() {
                fields.insert(Field::AlbumGain, gain_str(self.album.gain().unwrap()));
                fields.insert(Field::AlbumPeak, peak_str(self.album.peak));
            }
            if !fields.is_empty() {
                edits.push((row.i, fields));
            }
        }
        edits
    }
}
impl App {
    fn review_audio(&mut self, report: Report) {
        if report.rows.iter().any(|r| {
            r.version.is_none()
                || self.tracks.get(r.i).is_none_or(|t| t.path != r.path)
                || version(&r.path) != r.version
        }) {
            self.dlg.message = Some(tr("File changed since review. Compare again.").into());
            return;
        }
        self.prepare_review(report.edits(), Default::default(), report.errors);
        if let Some(plan) = &mut self.review {
            let versions: std::collections::HashMap<_, _> =
                report.rows.iter().map(|r| (r.i, &r.version)).collect();
            for row in &mut plan.rows {
                row.values.retain(|f, _| {
                    matches!(
                        f,
                        Field::Bpm
                            | Field::TrackGain
                            | Field::TrackPeak
                            | Field::AlbumGain
                            | Field::AlbumPeak
                    )
                });
                if versions.get(&row.i).copied() != Some(&row.version) {
                    self.review = None;
                    self.dlg.message = Some(tr("File changed since review. Compare again.").into());
                    return;
                }
            }
        }
    }
    pub fn analysis_window(&mut self, ctx: &Context) {
        let Some(mut d) = self.analysis.take() else {
            return;
        };
        let mut open = true;
        let mut close = false;
        let mut review = false;
        egui::Window::new(tr("BPM and ReplayGain")).default_width(880.).open(&mut open).show(ctx,|ui|{
 let p=theme::pal(ui);
 ui.label(tr("ReplayGain 2.0 · −18 LUFS · Sample peak. Only reviewed tags will be written."));
 ui.horizontal_wrapped(|ui|{
 ui.label(trf("{} analyzed · {} cached · {} failed",&[&d.rows.len(),&d.rows.iter().filter(|r|r.cached).count(),&d.errors.len()]));
 if ui.button(tr("Clear BPM selection")).clicked(){for r in &mut d.rows{r.use_bpm=false}}
 if ui.button(tr("Clear track gain selection")).clicked(){for r in &mut d.rows{r.use_gain=false}}
 });
 if !d.errors.is_empty(){egui::ScrollArea::vertical().id_salt("audio_errors").max_height(82.).show(ui,|ui|{for e in &d.errors{ui.colored_label(p.err,e);}});}
 ui.separator();
 egui::ScrollArea::both().id_salt("audio_results").max_height(360.).show(ui,|ui|{
 egui::Grid::new("rg").striped(true).spacing([12.,9.]).show(ui,|ui|{
 for title in [tr("File name"),tr("Listen"),tr("BPM"),tr("Confidence"),tr("Track gain"),tr("Sample peak")]{ui.strong(title);}
 ui.end_row();
 for r in &mut d.rows{
 let t=&self.tracks[r.i];let tempo=r.stats.tempo;
 ui.add_sized([215.,22.],egui::Label::new(t.file_name()).truncate()).on_hover_text(r.path.display().to_string());
 if ui.button("▶").on_hover_text(tr("Listen")).clicked(){self.play_path(&r.path);}
 ui.horizontal(|ui|{
 ui.checkbox(&mut r.use_bpm,"");
 if ui.small_button("½").clicked()&&r.bpm>0{r.bpm=r.bpm.div_ceil(2);r.use_bpm=true}
 if ui.add(egui::DragValue::new(&mut r.bpm).range(0..=999)).changed(){r.use_bpm=r.bpm>0;}
 if ui.small_button("×2").clicked()&&r.bpm>0{r.bpm=(r.bpm*2).min(999);r.use_bpm=true}
 });
 if tempo.variable{ui.colored_label(p.warn,tr("Variable tempo"));}
 else if tempo.bpm==0{ui.weak(tr("No clear beat"));}
 else{ui.colored_label(if tempo.confidence>=60{p.ok}else{p.warn},format!("{}%",tempo.confidence));}
 if let Some(g)=r.stats.levels.gain(){ui.checkbox(&mut r.use_gain,gain_str(g));}else{ui.weak("—");}
 ui.label(peak_str(r.stats.levels.peak));ui.end_row();
 }
 });
 });
 ui.separator();
 if !d.album_ok{ui.colored_label(p.warn,tr("Album gain unavailable. Check album tags, missing tracks or discs and failed files."));}
 else if let Some(g)=d.album.gain(){
 if d.unknown{ui.checkbox(&mut d.confirmed,tr("Totals missing. I confirm this selection is the complete album."));}
 if !d.album_enabled(){d.album_on=false}
 ui.add_enabled(d.album_enabled(),egui::Checkbox::new(&mut d.album_on,trf("Album gain {} · peak {}",&[&gain_str(g),&peak_str(d.album.peak)])));
 }
 ui.horizontal(|ui|{
 let enabled=d.rows.iter().any(|r|r.use_gain||(r.use_bpm&&r.bpm>0))||d.album_on;
 review=ui.add_enabled(enabled,theme::primary(ui,tr("Review changes"))).clicked();
 close=ui.button(tr("Close")).clicked();
 });
 });
        if review {
            self.file_job = Some(Box::new(move |app| app.review_audio(d)));
        } else if open && !close {
            self.analysis = Some(d)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;
    fn clicks(bpm: u32, seconds: usize) -> Vec<f32> {
        (0..seconds * 200)
            .map(|i| {
                if (i as u32 * bpm) % 12000 < bpm {
                    1.
                } else {
                    0.
                }
            })
            .collect()
    }
    #[test]
    fn rhythm_silence_and_changes() {
        for rate in [60, 90, 120, 180] {
            let t = tempo(&clicks(rate, 20));
            assert!(t.bpm.abs_diff(rate as u16) <= 1, "{rate}: {}", t.bpm);
            assert!(t.confidence >= 60);
        }
        assert_eq!(tempo(&[0.; 4000]).bpm, 0);
        assert!(tempo(&[clicks(90, 10), clicks(150, 10)].concat()).variable);
        assert!(Levels::default().gain().is_none());
    }
    #[test]
    fn album_gaps_totals_and_gate() {
        let mut tracks = vec![Track::default(); 3];
        for (i, t) in tracks.iter_mut().enumerate() {
            t.set(Field::Album, "Album".into());
            t.set(Field::Disc, "1/1".into());
            t.set(Field::Track, format!("{}/3", i + 1));
        }
        assert!(!album_complete(&tracks, &[0, 2]).0);
        assert_eq!(album_complete(&tracks, &[0, 1, 2]), (true, false));
        tracks[2].set(Field::Track, "4/4".into());
        assert!(!album_complete(&tracks, &[0, 1, 2]).0);
        let mut a = Levels::default();
        a.push(-20.);
        a.peak = 0.25;
        let mut b = Levels::default();
        b.push(-55.);
        b.peak = 0.8;
        a.merge(&b);
        assert_eq!(a.peak, 0.8);
        assert!((a.gain().unwrap() - 2.).abs() < 0.01);
    }
    #[test]
    fn digest_detects_replacement_and_cancel() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("a");
        std::fs::write(&p, b"abc").unwrap();
        let old = digest(&p, &|| false).unwrap();
        std::fs::write(&p, b"xyz").unwrap();
        assert_ne!(old, digest(&p, &|| false).unwrap());
        assert!(digest(&p, &|| true).is_err());
    }
    #[test]
    fn reviewed_tags_roundtrip() {
        let tmp = tempfile::tempdir().unwrap();
        for ext in ["mp3", "flac", "m4a"] {
            let path = crate::regression::fixture(tmp.path(), "Gain", ext);
            let mut app = crate::regression::app_for(std::slice::from_ref(&path));
            let changes = Values::from([
                (Field::Bpm, "120".into()),
                (Field::TrackGain, "-2.50 dB".into()),
                (Field::TrackPeak, "0.76000000".into()),
                (Field::AlbumGain, "+1.00 dB".into()),
                (Field::AlbumPeak, "0.95000000".into()),
            ]);
            app.prepare_review(vec![(0, changes.clone())], Default::default(), vec![]);
            let plan = app.review.take().unwrap();
            app.apply_plan(plan);
            let saved = crate::track::read_track(&path);
            for (k, v) in changes {
                assert_eq!(saved.get(k), v, "{ext} {k:?} {:?}", app.dlg.message)
            }
        }
    }
    #[test]
    #[ignore = "requires ffmpeg"]
    fn reference_pcm() {
        let exe = std::env::var_os("TAGRENAME_TEST_FFMPEG").unwrap_or_else(|| "ffmpeg".into());
        let tmp = tempfile::tempdir().unwrap();
        let pcm = |p: &Path| {
            let out = Command::new(&exe)
                .args(["-v", "error", "-i"])
                .arg(p)
                .args(["-map", "0:a:0", "-f", "f32le", "pipe:1"])
                .output()
                .unwrap();
            assert!(out.status.success() && !out.stdout.is_empty());
            blake3::hash(&out.stdout)
        };
        for (rate, ext) in [
            (60, "mp3"),
            (90, "flac"),
            (120, "m4a"),
            (180, "flac"),
            (0, "flac"),
        ] {
            let path = tmp.path().join(format!("Nhịp {rate}.{ext}"));
            let signal = if rate == 0 {
                "anullsrc=r=44100:cl=stereo".to_string()
            } else {
                format!(r"aevalsrc=0.4*sin(2*PI*880*t)*lt(mod(t\,60/{rate})\,0.06):s=44100")
            };
            assert!(Command::new(&exe)
                .args(["-v", "error", "-f", "lavfi", "-i", &signal, "-ac", "2", "-t", "20"])
                .arg(&path)
                .status()
                .unwrap()
                .success());
            let before = pcm(&path);
            let mut app = crate::regression::app_for(std::slice::from_ref(&path));
            app.scan_audio(vec![0]);
            let report = app.analysis.take().unwrap();
            assert!(report.errors.is_empty(), "{:?}", report.errors);
            let r = &report.rows[0];
            if rate == 0 {
                assert_eq!(r.bpm, 0);
                assert!(r.stats.levels.gain().is_none());
                assert!(report.edits().is_empty());
                continue;
            }
            let out = Command::new(&exe)
                .args(["-hide_banner", "-i"])
                .arg(&path)
                .args(["-af", "ebur128=peak=sample", "-f", "null", "-"])
                .output()
                .unwrap();
            let log = String::from_utf8_lossy(&out.stderr);
            let reference: f64 = log
                .rsplit("I:")
                .next()
                .unwrap()
                .split_whitespace()
                .next()
                .unwrap()
                .parse()
                .unwrap();
            let peak: f64 = log
                .rsplit("Peak:")
                .next()
                .unwrap()
                .split_whitespace()
                .next()
                .unwrap()
                .parse()
                .unwrap();
            let measured = -18. - r.stats.levels.gain().unwrap();
            let db = 20. * r.stats.levels.peak.log10();
            println!("{rate} {ext} · {} bpm {}% · {measured:.3} vs {reference} LUFS · {db:.3} vs {peak} dBFS · {} {}",r.bpm,r.stats.tempo.confidence,app.tracks[0].codec,app.tracks[0].bitrate_mode);
            assert!(r.bpm.abs_diff(rate) <= 1 && r.use_bpm);
            assert!((measured - reference).abs() < 0.15);
            assert!((db - peak).abs() < 0.1);
            app.scan_audio(vec![0]);
            assert!(app.analysis.take().unwrap().rows[0].cached);
            app.review_audio(report);
            let plan = app.review.take().unwrap();
            assert_eq!(pcm(&path), before);
            app.apply_plan(plan);
            assert_eq!(
                app.tracks[0].get(Field::Bpm),
                rate.to_string(),
                "{:?}",
                app.dlg.message
            );
            assert_eq!(pcm(&path), before);
        }
    }
}
