//! Application state and the operations behind every menu command.

use crate::dialogs::Dialogs;
use crate::file_ops::{self, file_id};
use crate::history::{History,Item,Change,Values};
use crate::fields::Field;
use crate::settings::Settings;
use crate::text::{self, CaseMode, MaskContext, RenameStyle};
use crate::track::{self, Track};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use crate::i18n::{tr, trf};

#[derive(Clone, Debug)]
pub struct RenameStep {
    pub file: usize,
    pub requested: Option<PathBuf>,
    pub target: Result<Option<PathBuf>, String>,
}

pub enum LoadMsg {
    /// Still looking for files: how many music files so far, and the folder being searched.
    Scanning(usize, PathBuf),
    Found(usize),
    /// Playlist entries whose file is gone.
    Missing(usize),
    Failed(String),
    Batch(Vec<Track>),
    Done,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Row {
    Folder(PathBuf, usize),
    File(usize),
}

pub struct Screenshot {
    pub path: PathBuf,
    pub frames: u32,
    pub requested: bool,
    pub done: std::sync::Arc<std::sync::Mutex<Option<Result<(), String>>>>,
}

pub struct Cover {
    pub key: String,
    pub texture: Option<eframe::egui::TextureHandle>,
    pub info: String,
    pub path: Option<PathBuf>,
    pub pending: Option<(String, std::sync::mpsc::Receiver<Option<eframe::egui::ColorImage>>)>,
}

pub type FileJob = Box<dyn FnOnce(&mut App) + Send>;
#[derive(Clone, Default)]
pub struct FileProgress {
    pub title: String,
    pub subtitle: String,
    pub total: usize,
    pub saved: usize,
    pub failed: usize,
    pub skipped: usize,
    pub current: String,
    pub cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

#[derive(Clone)]
pub struct Toast {
    pub message: String,
    pub is_err: bool,
    pub since: std::time::Instant,
}

#[derive(Clone, Debug)]
enum Filter {
    Pattern(String),
    Words(Vec<String>),
}

pub struct App {
    pub file_progress: Option<std::sync::Arc<std::sync::Mutex<FileProgress>>>,
    pub file_job: Option<FileJob>,
    pub s: Settings,
    pub folder: PathBuf,
    pub address: String,
    pub tracks: Vec<Track>,
    pub hidden: HashSet<usize>,
    /// Field, and either a pattern for a whole value or words to look for.
    active_filter: Option<(String, Filter)>,
    pub(crate) load_cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
    pub manual_order: Option<Vec<usize>>,
    pub rows: Vec<Row>,
    pub rows_dirty: bool,
    pub highlighted: BTreeSet<usize>,
    pub focus: Option<usize>,
    pub anchor: Option<usize>,
    pub collapsed: HashSet<PathBuf>,
    pub sort_col: Option<String>,
    pub sort_asc: bool,
    pub loading: Option<Receiver<LoadMsg>>,
    /// Details for the loading card: when it started, what is being read right now.
    pub load_started: Option<std::time::Instant>,
    pub load_scanned: usize,
    pub load_scan_dir: String,
    pub load_current: String,
    /// When the current web job (album lookup) started, for its loading card.
    pub web_job_since: Option<std::time::Instant>,
    /// Where the file list is drawn (the loading card is centred on it).
    pub central_rect: Option<eframe::egui::Rect>,
    /// What the side panel showed when it was last laid out.
    /// Passes still to draw unseen before showing it.
    pub settle: u8,
    pub laid_out: Option<(crate::ui_modes::Mode, u8, Vec<usize>)>,
    pub load_found: usize,
    pub load_done: usize,
    pub tree_children: HashMap<PathBuf, Vec<PathBuf>>,
    pub tree_open: HashSet<PathBuf>,
    pub analysis:Option<crate::analysis::Report>,
    pub audio_cache:crate::analysis::Cache,
    pub watch:crate::watch::Watch,
    pub action_plan:Option<crate::automation::Plan>,
    pub review:Option<crate::review::Plan>,
    pub library:Option<crate::library::Library>,
    pub history: History,
    pub safety: crate::safety::Safety,
    pub fit_pending: bool,
    pub fit_columns: bool,
    /// File indices in display order, valid while `rows_dirty` is false.
    pub display_cache: Vec<usize>,
    /// Put the keyboard focus in the address bar (Ctrl+L).
    pub focus_address: bool,
    /// The path is being typed; otherwise its parts are shown as buttons.
    pub editing_address: bool,
    pub tag_clip: Option<BTreeMap<Field, String>>,
    pub status: String,
    pub dlg: Dialogs,
    pub insp: crate::ui_inspector::Inspector,
    /// "→" preview columns of the current mode (see ui_modes.rs).
    pub preview_due:Option<std::time::Instant>,
    pub folder_pending:Option<std::sync::mpsc::Receiver<Option<(PathBuf,String,Option<eframe::egui::ColorImage>)>>>,
    pub preview: Option<crate::ui_modes::Preview>,
    /// Bumped whenever the list is rebuilt, so caches know the data changed.
    pub data_rev: u64,
    /// Ctrl+Enter in a mode whose panel does the work (Album lookup).
    pub apply_requested: bool,
    pub filter_field: String,
    pub filter_text: String,
    pub folder_cover: Cover,
    pub file_cover: Cover,
    pub screenshot: Option<Screenshot>,
    pub frame_no: u64,
    pub scroll_to_focus: bool,
    pub dragging_col: Option<String>,
    pub widths_dirty: bool,
    pub table_rev: u64,
    pub toast: Option<Toast>,
    /// Drives shown in the folder tree and when they were last looked up.
    pub drives_cache: Option<(std::time::Instant, Vec<PathBuf>)>,
    /// Close the window once the pending tag edits are saved or discarded.
    pub close_pending: bool,
    pub nav: crate::nav::Nav,
    pub player: crate::player::Player,
    /// The playlist shown instead of a folder's files.
    pub playlist: Option<PathBuf>,
    /// Scroll the folder tree to the open folder on the next frame.
    pub scroll_tree: bool,
    /// Rows that fit in the list (PageUp / PageDown).
    pub page_rows: usize,
    /// Scroll position of the list, and the one to go back to after a refresh.
    pub table_offset: f32,
    pub restore_offset: Option<f32>,
    /// The place `tracks` was read from, and what to put back after reading it again.
    loaded: Option<PathBuf>,
    keep: Option<crate::nav::Keep>,
    load_problem: String,
}

#[derive(Clone, Copy, PartialEq)]
enum Part {
    Move,
    Park,
    Unpark,
}

/// The order that never needs a name still in use. Files that pass their names around in a
/// ring have no such order: the first one steps aside (`Park`) and moves last (`Unpark`).
fn rename_order(tracks: &[Track], plan: &[RenameStep]) -> Vec<(usize, Part)> {
    let key = |p: &Path| p.to_string_lossy().to_lowercase();
    let moves = |s: &RenameStep| matches!(&s.target, Ok(Some(t)) if *t != tracks[s.file].path);
    let sources: HashMap<String, usize> = plan.iter().enumerate().filter(|(_, s)| moves(s)).map(|(k, s)| (key(&tracks[s.file].path), k)).collect();
    let next = |k: usize| match &plan[k].target {
        Ok(Some(t)) if moves(&plan[k]) => sources.get(&key(t)).copied().filter(|&j| j != k),
        _ => None,
    };
    let mut seen = vec![false; plan.len()];
    let mut out = vec![];
    for k in 0..plan.len() {
        if std::mem::replace(&mut seen[k], true) {
            continue;
        }
        let mut chain = vec![k];
        let mut at = k;
        let mut ring = false;
        while let Some(j) = next(at) {
            ring = j == k;
            if std::mem::replace(&mut seen[j], true) {
                break;
            }
            chain.push(j);
            at = j;
        }
        if ring {
            out.push((k, Part::Park));
            out.extend(chain[1..].iter().rev().map(|&j| (j, Part::Move)));
            out.push((k, Part::Unpark));
        } else {
            out.extend(chain.iter().rev().map(|&j| (j, Part::Move)));
        }
    }
    out
}

fn empty_cover() -> Cover {
    Cover { key: String::new(), texture: None, info: String::new(), path: None, pending: None }
}

impl App {
    pub fn new(start: Option<PathBuf>, screenshot: Option<PathBuf>) -> App {
        let (s, problem) = Settings::load();
        crate::i18n::set_lang(crate::i18n::Lang::from_code(&s.language));
        let mut app = App {
            folder: PathBuf::new(),
            address: String::new(),
            tracks: vec![],
            file_job: None,
            file_progress: None,
            hidden: HashSet::new(),
            active_filter: None,
            load_cancel: Default::default(),
            manual_order: None,
            rows: vec![],
            rows_dirty: true,
            highlighted: BTreeSet::new(),
            focus: None,
            anchor: None,
            collapsed: HashSet::new(),
            sort_col: None,
            sort_asc: true,
            loading: None,
            load_started: None,
            load_scanned: 0,
            load_scan_dir: String::new(),
            load_current: String::new(),
            web_job_since: None,
            central_rect: None,
            settle: 0,
            laid_out: None,
            load_found: 0,
            load_done: 0,
            tree_children: HashMap::new(),
            tree_open: HashSet::new(),
            analysis:None,audio_cache:Default::default(),watch:Default::default(),action_plan:None,review:None,library:None,
            history: Default::default(),
            safety: Default::default(),
            fit_pending: true,
            fit_columns: false,

            display_cache: vec![],
            focus_address: false,
            editing_address: false,
            tag_clip: None,
            status: tr("Ready").into(),
            dlg: Dialogs::default(),
            insp: Default::default(),
            preview_due:None,folder_pending:None,preview: None,
            data_rev: 0,
            apply_requested: false,
            filter_field: crate::nav::ANY_FIELD.into(),
            filter_text: String::new(),
            folder_cover: empty_cover(),
            file_cover: empty_cover(),
            screenshot: screenshot.map(|p| Screenshot { path: p, frames: 0, requested: false, done: Default::default() }),
            frame_no: 0,
            scroll_to_focus: false,
            dragging_col: None,
            widths_dirty: false,
            table_rev: 0,
            toast: None,
            drives_cache: None,
            close_pending: false,
            nav: Default::default(),
            player: Default::default(),
            playlist: None,
            scroll_tree: false,
            page_rows: 20,
            table_offset: 0.0,
            restore_offset: None,
            loaded: None,
            keep: None,
            load_problem: String::new(),
            s,
        };
        app.dlg.message = problem.map(|p| match p {
            Ok(kept) => trf("Some settings could not be read and were reset. The old settings file was kept as:\n{}", &[&kept.display()]),
            Err(e) => trf("The settings could not be read: {}", &[&e]),
        });
        let start = start.or_else(|| {
            if app.screenshot.is_some() {
                return None;
            }
            let f = if app.s.start_specific_folder { app.s.start_folder.clone() } else { app.s.last_folder.clone() };
            if !f.is_empty() && Path::new(&f).is_dir() {
                Some(PathBuf::from(f))
            } else {
                None
            }
        });
        if let Some(f) = start {
            app.open_folder(f);
        } else if app.screenshot.is_some() {
            app.load_sample();
        }
        app
    }

    /// A few example rows so the check picture shows a filled list (only with --screenshot).
    fn load_sample(&mut self) {
        let sample = [
            ("Northern Lights", "Aurora Field", "Open Skies", "2019", "1/8", "Ambient", 245, 320),
            ("Paper Boats", "Aurora Field", "Open Skies", "2019", "2/8", "Ambient", 198, 320),
            ("City at Dawn", "Aurora Field", "Open Skies", "2019", "3/8", "Ambient", 271, 320),
            ("Slow River", "Aurora Field", "Open Skies", "2019", "4/8", "Ambient", 233, 256),
            ("Glass Garden", "The Quiet Hours", "Lanterns", "2021", "1/10", "Indie", 212, 256),
            ("Small Talk", "The Quiet Hours", "Lanterns", "2021", "2/10", "Indie", 187, 192),
            ("Lantern Song", "The Quiet Hours", "Lanterns", "2021", "3/10", "Indie", 204, 128),
            ("untitled_track_08", "", "", "", "", "", 156, 64),
        ];
        self.folder = PathBuf::from("C:\\Music\\Examples");
        self.address = self.folder.to_string_lossy().to_string();
        for (i, (title, artist, album, year, trk, genre, secs, br)) in sample.iter().enumerate() {
            let mut t = Track::default();
            let name = if artist.is_empty() { format!("{title}.mp3") } else { format!("{:02} {} - {}.mp3", i % 4 + 1, artist, title) };
            t.path = self.folder.join(name);
            for (f, v) in [(Field::Title, *title), (Field::Artist, *artist), (Field::Album, *album), (Field::Year, *year), (Field::Track, *trk), (Field::Genre, *genre)] {
                t.set(f, v.to_string());
            }
            t.has_tag = !artist.is_empty();
            t.readable = true;
            t.seconds = *secs;
            t.bitrate = *br;
            t.sample_rate = 44100;
            t.size = (*secs as u64) * (*br as u64) * 125;
            t.file_type = "MPEG".into();
            t.tag_types = if t.has_tag { vec!["ID3v2".into(), "ID3v1".into()] } else { vec![] };
            self.tracks.push(t);
        }
        self.highlighted.insert(1);
        self.focus = Some(1);
        self.rows_dirty = true;
    }

    // ---------- loading ----------

    /// Open a folder, or a playlist as a list of files.
    pub fn open_folder(&mut self, to: PathBuf) {
        let here = self.place();
        if self.enter(to) && !here.as_os_str().is_empty() && self.place() != here {
            self.nav.back.push(here);
            self.nav.forward.clear();
        }
    }

    /// `open_folder` without touching the back and forward lists. False when it stays here.
    pub(crate) fn enter(&mut self, to: PathBuf) -> bool {
        let playlist = to.is_file() && crate::playlist::is_playlist(&to);
        if !playlist && !to.is_dir() {
            self.status = trf("Folder not found: {}", &[&to.display()]);
            return false;
        }
        if self.inspector_has_edits() {
            self.dlg.message=Some(tr("Save or discard pending edits first.").into());
            return false;
        }
        let to = self.on_disk(&to);
        if self.place() != to {
            self.history = Default::default();
            self.safety.retries.clear();
        }
        self.folder = if playlist { to.parent().unwrap_or(Path::new("")).to_path_buf() } else { to.clone() };
        self.address = to.to_string_lossy().to_string();
        self.playlist = playlist.then_some(to);
        self.s.push_history(&self.address);
        self.s.last_folder = self.folder.to_string_lossy().to_string();
        let folder = self.folder.clone();
        self.expand_tree_to(&folder);
        self.scroll_tree = true;
        self.reload();
        true
    }

    /// Dialogs that keep indices into `tracks` must close when the list is rebuilt,
    /// otherwise they point at the wrong file (or past the end and panic).
    pub fn close_index_dialogs(&mut self) {
        self.analysis=None;self.action_plan=None;self.review=None;self.library=None;
        self.insp.clear();
        self.dlg.edit_name = None;
        self.dlg.web = None;
        self.dlg.confirm = None;
    }

    pub fn reload(&mut self) {
        if self.inspector_has_edits() {
            self.dlg.message=Some(tr("Save or discard pending edits first.").into());
            return;
        }
        // Reading the same place again keeps the selection and the scroll position.
        let place = Some(self.place());
        self.keep = if self.loaded != place {
            None
        } else if self.loading.is_some() && self.keep.is_some() {
            self.keep.take()
        } else {
            Some(self.keep_view())
        };
        self.loaded = place;
        self.load_problem.clear();
        self.close_index_dialogs();
        self.tracks.clear();
        self.hidden.clear();
        self.manual_order = None;
        self.highlighted.clear();
        self.focus = None;
        self.anchor = None;

        self.fit_pending = true;
        self.rows_dirty = true;
        self.collapsed.clear();
        let folder = self.folder.clone();
        let playlist = self.playlist.clone();
        let recursive = self.s.search_subfolders;
        self.load_cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        self.load_cancel = Default::default();
        let cancel = self.load_cancel.clone();
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let mut files = vec![];
            // Report the search every 150 ms so the loading card can show progress.
            let mut last = std::time::Instant::now();
            let mut report = |n: usize, d: &Path| {
                if last.elapsed() >= std::time::Duration::from_millis(150) {
                    last = std::time::Instant::now();
                    let _ = tx.send(LoadMsg::Scanning(n, d.to_path_buf()));
                }
            };
            if let Some(list) = playlist {
                match crate::playlist::read(&list) {
                    Ok(entries) => files = entries,
                    Err(e) => { let _ = tx.send(LoadMsg::Failed(format!("{}: {e}", list.display()))); }
                }
                let named = files.len();
                files.retain(|p| p.is_file());
                let _ = tx.send(LoadMsg::Missing(named - files.len()));
                files.retain(|p| track::is_music_file(p));
            } else {
                collect_files(&folder, recursive, &mut files, &cancel, &mut report);
                files.sort_by_cached_key(|p| p.to_string_lossy().to_lowercase());
            }
            if cancel.load(std::sync::atomic::Ordering::Relaxed) { return; }
            let _ = tx.send(LoadMsg::Found(files.len()));
            let mut batch = vec![];
            let mut sent = std::time::Instant::now();
            // Debug builds only: TAGRENAME_SLOW_LOAD_MS=30 slows reading down to see the loading card.
            let slow = if cfg!(debug_assertions) { std::env::var("TAGRENAME_SLOW_LOAD_MS").ok().and_then(|v| v.parse::<u64>().ok()) } else { None };
            for p in files {
                if cancel.load(std::sync::atomic::Ordering::Relaxed) { return; }
                if let Some(ms) = slow {
                    std::thread::sleep(std::time::Duration::from_millis(ms));
                }
                batch.push(track::read_or_error(&p, track::read_track));
                // Send in small groups, and at least every 120 ms for slow files.
                if batch.len() >= 16 || sent.elapsed() >= std::time::Duration::from_millis(120) {
                    sent = std::time::Instant::now();
                    if tx.send(LoadMsg::Batch(std::mem::take(&mut batch))).is_err() {
                        return; // loading was cancelled or another folder was opened
                    }
                }
            }
            let _ = tx.send(LoadMsg::Batch(batch));
            let _ = tx.send(LoadMsg::Done);
        });
        self.loading = Some(rx);
        self.load_found = 0;
        self.load_done = 0;
        self.load_started = Some(std::time::Instant::now());
        self.load_scanned = 0;
        self.load_scan_dir = self.folder.to_string_lossy().to_string();
        self.load_current.clear();
        self.status = trf("Reading {} ...", &[&self.folder.display()]);
    }

    pub fn set_subfolders(&mut self, on: bool) {
        if self.inspector_has_edits() {
            self.dlg.message = Some(tr("Save or discard pending edits first.").into());
            return;
        }
        self.s.search_subfolders = on;
        self.reload();
    }

    /// The window may close now; otherwise the user is asked about unsaved edits.
    pub fn allow_close(&mut self) -> bool {
        self.dlg.closing = self.inspector_has_edits();
        !self.dlg.closing
    }

    pub fn close_choice(&mut self, save: bool) {
        self.dlg.closing = false;
        self.close_pending = true;
        if save {
            self.inspector_save();
        } else {
            self.inspector_discard();
        }
    }

    /// True once, when a close that waited for unsaved edits can go on.
    pub fn close_ready(&mut self) -> bool {
        // Saving several files first shows a review; a failed save shows a message.
        if !self.close_pending || self.file_job.is_some() || self.any_dialog() {
            return false;
        }
        self.close_pending = false;
        !self.inspector_has_edits()
    }

    pub fn poll_loading(&mut self) {
        let Some(rx) = &self.loading else { return };
        let mut finished = false;
        // `broken`: the reader ended without saying it was done.
        let broken = loop {
            let m = match rx.try_recv() {
                Ok(m) => m,
                Err(e) => break !finished && e == std::sync::mpsc::TryRecvError::Disconnected,
            };
            match m {
                LoadMsg::Scanning(n, d) => {
                    self.load_scanned = n;
                    self.load_scan_dir = d.to_string_lossy().to_string();
                }
                LoadMsg::Found(n) => self.load_found = n,
                LoadMsg::Missing(0) => {}
                LoadMsg::Missing(n) => self.load_problem = trf("{} file(s) in the playlist were not found", &[&n]),
                LoadMsg::Failed(e) => self.load_problem = e,
                LoadMsg::Batch(b) => {
                    self.load_done += b.len();
                    if let Some(t) = b.last() {
                        self.load_current = t.file_name();
                    }
                    self.tracks.extend(b);
                    self.rows_dirty = true;
                }
                LoadMsg::Done => finished = true,
            }
        };
        if finished || broken {
            self.loading = None;
            self.load_started = None;
            self.after_open_selection();
            self.status = trf("{} files in {}", &[&self.tracks.len(), &self.place().display()]);
            if self.s.random_sort {
                self.shuffle();
            }
            if !self.load_problem.is_empty() {
                let problem = std::mem::take(&mut self.load_problem);
                self.notify(problem, true);
            }
            if broken {
                self.notify(trf("Reading stopped unexpectedly: {} of {} files read", &[&self.load_done, &self.load_found]), true);
            }
        }
    }

    /// "Stop" on the loading card: keep what was read so far.
    pub fn cancel_loading(&mut self) {
        self.load_cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        if self.loading.take().is_some() {
            self.load_started = None;
            self.rows_dirty = true;
            if let Some(k) = self.keep.take() {
                self.restore_view(k);
            }
            self.status = trf("Stopped: {} of {} files read", &[&self.load_done, &self.load_found]);
        }
    }

    fn after_open_selection(&mut self) {
        let all: Vec<usize> = (0..self.tracks.len()).collect();
        let target: BTreeSet<usize> = match self.s.after_open_selection {
            0 if self.playlist.is_none() => all.iter().copied().filter(|&i| self.tracks[i].folder() == self.folder).collect(),
            0 | 1 => all.into_iter().collect(),
            _ => BTreeSet::new(),
        };
        if self.s.use_checkboxes {
            self.highlighted = target;
        }
        if !self.s.autoexpand_folders && self.grouped() {
            for t in &self.tracks {
                if t.folder() != self.folder {
                    self.collapsed.insert(t.folder());
                }
            }
            self.rows_dirty = true;
        }
        if let Some(k) = self.keep.take() {
            self.restore_view(k);
        }
    }

    pub fn shuffle(&mut self) {
        let mut v: Vec<usize> = self.display_files();
        use rand::seq::SliceRandom;
        v.shuffle(&mut rand::rng());
        self.manual_order = Some(v);
        self.sort_col = None;
        self.rows_dirty = true;
    }

    // ---------- folder tree ----------

    pub fn children_of(&mut self, p: &Path) -> Vec<PathBuf> {
        if let Some(c) = self.tree_children.get(p) {
            return c.clone();
        }
        let mut v: Vec<PathBuf> = std::fs::read_dir(p)
            .map(|rd| {
                rd.filter_map(|e| e.ok())
                    .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
                    .filter(|e| !is_hidden(&e.path()))
                    .map(|e| e.path())
                    .collect()
            })
            .unwrap_or_default();
        v.sort_by_key(|p| p.to_string_lossy().to_lowercase());
        self.tree_children.insert(p.to_path_buf(), v.clone());
        v
    }

    pub fn expand_tree_to(&mut self, p: &Path) {
        let mut cur = p.parent();
        while let Some(c) = cur {
            self.tree_open.insert(c.to_path_buf());
            cur = c.parent();
        }
    }

    /// Drives for the folder tree. Probing them is slow, so it isn't done on every frame.
    pub fn drive_list(&mut self) -> Vec<PathBuf> {
        match &self.drives_cache {
            Some((at, d)) if at.elapsed() < std::time::Duration::from_secs(3) => d.clone(),
            _ => {
                let d = drives();
                self.drives_cache = Some((std::time::Instant::now(), d.clone()));
                d
            }
        }
    }

    pub fn create_subfolder(&mut self) {
        let mut n = 1;
        let mut p = self.folder.join(tr("New Folder"));
        while p.exists() {
            n += 1;
            p = self.folder.join(trf("New Folder ({})", &[&n]));
        }
        match std::fs::create_dir(&p) {
            Ok(()) => {
                self.refresh_tree();
                self.status = trf("Created {}", &[&p.display()]);
            }
            Err(e) => self.dlg.message = Some(format!("{}: {e}", p.display())),
        }
    }

    pub fn refresh_tree(&mut self) {
        self.tree_children.clear();
        self.drives_cache = None;
    }

    // ---------- rows, sorting, filtering ----------

    pub fn sort_key(&self, i: usize, col: &str) -> String {
        let t = &self.tracks[i];
        match col {
            "Year" => {
                // The year first, then the rest of a full date such as 2021-05-01.
                let y = t.get(Field::Year).trim();
                let digits: String = y.chars().take_while(|c| c.is_ascii_digit()).take(4).collect();
                format!("{:0>4}{y}", digits)
            }
            "BPM" => {
                let n: f64 = t.get(Field::Bpm).trim().replace(',', ".").parse().unwrap_or(0.0);
                format!("{:016.3}", if n.is_finite() { n.max(0.0) } else { 0.0 })
            }
            "Track #" | "Disc #" => {
                let f = if col == "Track #" { Field::Track } else { Field::Disc };
                let n: u64 = t.get(f).split('/').next().and_then(|s| s.trim().parse().ok()).unwrap_or(0);
                format!("{:012}", n)
            }
            "Bitrate" => format!("{:012}", t.bitrate),
            "Play time" => format!("{:012}", t.seconds),
            "Size" => format!("{:015}", t.size),
            "Cover size" => format!("{:015}", if t.cover.count > 0 { t.cover.bytes } else { 0 }),
            "Sample rate" => format!("{:012}", t.sample_rate),
            "Bit depth" => format!("{:012}", t.bit_depth),
            "Channels"=>format!("{:012}",t.channels),
            "Date modified" | "Date created" => {
                let tm = if col == "Date modified" { t.modified } else { t.created };
                let secs = tm.and_then(|x| x.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
                format!("{:015}", secs)
            }
            _ => crate::export::column_value(t, col).to_lowercase(),
        }
    }

    pub fn mode_ok(&self, t: &Track) -> bool {
        let e = t.ext().to_lowercase();
        match self.s.mode_filter {
            0 => true,
            1 => matches!(e.as_str(), "mp3" | "mp2" | "mp1" | "wav" | "aif" | "aiff" | "aifc" | "dsf"),
            2 => matches!(e.as_str(), "wma" | "asf" | "wmv"),
            3 => matches!(e.as_str(), "ogg" | "oga" | "flac" | "opus" | "spx"),
            4 => matches!(e.as_str(), "m4a" | "m4b" | "m4r" | "m4p" | "mp4" | "aac"),
            5 => matches!(e.as_str(), "ape" | "mpc" | "mp+" | "wv" | "ofr" | "ofs" | "tta"),
            _ => true,
        }
    }

    /// File indices in the order they're shown (ignores collapsed folders).
    /// Cached between list changes: everything that changes the order sets `rows_dirty`.
    pub fn display_files(&self) -> Vec<usize> {
        if self.rows_dirty {
            self.compute_display_files()
        } else {
            self.display_cache.clone()
        }
    }

    pub fn shown_count(&self) -> usize {
        if self.rows_dirty { self.compute_display_files().len() } else { self.display_cache.len() }
    }

    pub fn selected_count(&self) -> usize {
        if self.active_filter.is_none() && self.hidden.is_empty() && self.s.mode_filter == 0 {
            self.highlighted.len()
        } else { self.selection().len() }
    }

    fn compute_display_files(&self) -> Vec<usize> {
        let mut v: Vec<usize> = match &self.manual_order {
            Some(o) => {
                let mut o: Vec<usize> = o.iter().copied().filter(|&i| i < self.tracks.len()).collect();
                let seen: HashSet<usize> = o.iter().copied().collect();
                o.extend((0..self.tracks.len()).filter(|i| !seen.contains(i)));
                o
            }
            None => (0..self.tracks.len()).collect(),
        };
        v.retain(|i| !self.hidden.contains(i) && self.matches_filter(*i) && self.mode_ok(&self.tracks[*i]));
        if self.manual_order.is_none() {
            if let Some(col) = &self.sort_col {
                let second = self.s.second_sort_column.clone();
                let mut keyed: Vec<(String, String, String, usize)> = v
                    .iter()
                    .map(|&i| {
                        (
                            self.sort_key(i, col),
                            second.as_ref().map(|c| self.sort_key(i, c)).unwrap_or_default(),
                            self.tracks[i].file_name().to_lowercase(),
                            i,
                        )
                    })
                    .collect();
                keyed.sort();
                if !self.sort_asc {
                    keyed.reverse();
                }
                v = keyed.into_iter().map(|k| k.3).collect();
            }
        }
        if self.grouped() {
            // Keep files grouped by folder (stable inside each folder).
            let mut order: Vec<PathBuf> = vec![];
            let mut groups: HashMap<PathBuf, Vec<usize>> = HashMap::new();
            for i in v {
                let f = self.tracks[i].folder();
                if !groups.contains_key(&f) {
                    order.push(f.clone());
                }
                groups.entry(f).or_default().push(i);
            }
            order.sort_by_key(|p| p.to_string_lossy().to_lowercase());
            v = order.into_iter().flat_map(|f| groups.remove(&f).unwrap_or_default()).collect();
        }
        v
    }

    pub fn rebuild_rows(&mut self) {
        let files = self.compute_display_files();
        self.display_cache = files.clone();
        let mut rows = vec![];
        if self.grouped() {
            let mut cur: Option<PathBuf> = None;
            let mut counts: HashMap<PathBuf, usize> = HashMap::new();
            for &i in &files {
                *counts.entry(self.tracks[i].folder()).or_default() += 1;
            }
            for i in files {
                let f = self.tracks[i].folder();
                if cur.as_ref() != Some(&f) {
                    rows.push(Row::Folder(f.clone(), counts[&f]));
                    cur = Some(f.clone());
                }
                if !self.collapsed.contains(&f) {
                    rows.push(Row::File(i));
                }
            }
        } else {
            rows = files.into_iter().map(Row::File).collect();
        }
        self.rows = rows;
        self.rows_dirty = false;
        self.data_rev += 1;
    }

    fn matches_filter(&self, i: usize) -> bool {
        let Some((field, filter)) = &self.active_filter else { return true };
        let t = &self.tracks[i];
        let fold = |s: &str| crate::commands::fold(s);
        let values: Vec<String> = if field == crate::nav::ANY_FIELD {
            let tags = t.fields.iter().filter(|(f, _)| **f != Field::Lyrics).map(|(_, v)| fold(v));
            std::iter::once(fold(&t.file_name())).chain(tags).collect()
        } else {
            vec![fold(&crate::export::column_value(t, field))]
        };
        match filter {
            Filter::Pattern(p) => values.iter().any(|v| text::wildcard_match(p, v)),
            Filter::Words(w) => w.iter().all(|w| values.iter().any(|v| v.contains(w))),
        }
    }

    pub fn apply_filter(&mut self) {
        // Accents and capitals never matter.
        let p = crate::commands::fold(self.filter_text.trim());
        self.active_filter = (!p.is_empty()).then(|| {
            let filter = if p.contains(['*', '?']) { Filter::Pattern(p) } else { Filter::Words(p.split_whitespace().map(str::to_owned).collect()) };
            (self.filter_field.clone(), filter)
        });
        self.rows_dirty = true;
        let shown = self.display_files().len();
        self.status = trf("{} files shown, {} hidden", &[&shown, &(self.tracks.len() - shown)]);
    }

    pub fn show_all(&mut self) {
        self.filter_text.clear();
        self.active_filter = None;
        self.hidden.clear();
        self.rows_dirty = true;
    }

    // ---------- selection ----------

    /// The files commands work on, in list order. There is one selection set
    /// (`highlighted`); in check-box mode the boxes only show it.
    pub fn selection(&self) -> Vec<usize> {
        if self.highlighted.is_empty() { return Vec::new(); }
        if self.rows_dirty { return self.compute_display_files().into_iter().filter(|i| self.highlighted.contains(i)).collect(); }
        self.display_cache.iter().copied().filter(|i| self.highlighted.contains(i)).collect()
    }

    pub fn selection_or_focus(&self) -> Vec<usize> {
        let s = self.selection();
        if s.is_empty() {
            self.focus.into_iter().filter(|&i| i < self.tracks.len() && !self.hidden.contains(&i) && self.matches_filter(i) && self.mode_ok(&self.tracks[i])).collect()
        } else {
            s
        }
    }

    pub fn select_all(&mut self) {
        self.highlighted = self.display_files().into_iter().collect();
    }
    pub fn select_none(&mut self) {
        self.highlighted.clear();
    }
    pub fn invert_selection(&mut self) {
        let all: BTreeSet<usize> = self.display_files().into_iter().collect();
        self.highlighted = all.difference(&self.highlighted).copied().collect();
    }

    pub fn focused(&self) -> Option<&Track> {
        self.focus.and_then(|i| self.tracks.get(i))
    }

    /// Files are listed under their folder. A playlist keeps its own order instead.
    pub fn grouped(&self) -> bool {
        self.s.search_subfolders && !self.s.flat_list && self.playlist.is_none()
    }

    pub fn in_collapsed_folder(&self, i: usize) -> bool {
        self.grouped() && self.collapsed.contains(&self.tracks[i].folder())
    }

    /// Go to the previous (-1) or next (1) row of the list.
    pub fn move_focus(&mut self, delta: i32) -> bool {
        self.focus.is_some() && self.move_row(crate::nav::Step::Rows(delta), false)
    }

    pub fn move_file(&mut self, up: bool) {
        let Some(f) = self.focus else { return };
        let mut order = self.display_files();
        let Some(pos) = order.iter().position(|&x| x == f) else { return };
        let np = if up { pos.checked_sub(1) } else { Some(pos + 1).filter(|&p| p < order.len()) };
        if let Some(np) = np {
            order.swap(pos, np);
            let mut full = order.clone();
            full.extend(self.hidden.iter().copied());
            self.manual_order = Some(full);
            self.sort_col = None;
            self.rows_dirty = true;
            self.scroll_to_focus = true;
        }
    }

    pub fn refresh_track(&mut self, i: usize) {
        if let Some(t) = self.tracks.get(i) {
            let p = t.path.clone();
            self.tracks[i] = track::read_track(&p);
        }
        self.file_cover.key.clear();
        self.folder_cover.key.clear();
        self.rows_dirty = true;
        // Show the new values in the Inspector (unless the user has unsaved edits there).
        if self.insp.dirty.is_empty() {
            self.insp.built = false;
        }
    }

    // ---------- saving tags ----------

    pub fn save_changes(&mut self, i: usize, changes: BTreeMap<Field, String>) -> Result<(), String> {
        self.save_with_cover(i, changes, None)
    }

    pub fn save_with_cover(&mut self, i: usize, mut changes: BTreeMap<Field, String>, cover: Option<&Vec<u8>>) -> Result<(), String> {
        let o = self.s.save_opts();
        let notes = track::apply_save_rules(&mut changes, &self.tracks[i], &o);
        if let Some(n) = notes.first() {
            self.status = n.clone();
        }
        self.save_approved(i,changes,cover,None)
    }

    pub(crate) fn save_approved(&mut self,i:usize,changes:Values,cover:Option<&Vec<u8>>,approved:Option<&crate::review::Version>)->Result<(),String>{
        let o=self.s.save_opts();
        let path = self.tracks[i].path.clone();
        let loaded=self.tracks[i].version.clone();
        if loaded.is_none() || approved.is_some_and(|v|Some(v)!=loaded.as_ref()) || crate::review::version(&path)!=loaded {
            return Err(tr("File changed since review. Compare again.").into());
        }
        let original_id=loaded.as_ref().map(|v|v.0);
        let expected: Values = changes.keys().map(|f| (*f,self.tracks[i].get(*f).to_owned())).collect();
        let result = self.guarded_edit(&path,"tags", |stage|{
            if crate::review::version(&path)!=loaded{return Err(tr("File changed since review. Compare again.").into());}
            if !changes.is_empty(){
                track::write_checked(stage,&changes,&o,Some(&expected),|tf,tag|track::finish_fields(stage,&changes,&o,tf,tag))?;
            }
            if let Some(data)=cover {track::set_covers(stage,std::slice::from_ref(data),&o)?;}
            if !changes.is_empty(){
                let check=track::read_track(stage);
                for (&f,v) in &changes {
                    // Shown for review: exactly that value. Typed: the format may write it its own way, but not drop it.
                    let kept=if approved.is_some() {crate::review::equivalent(f,check.get(f),v)} else {crate::review::kept(f,check.get(f),v)};
                    if !kept{
                        return Err(trf("Cannot preserve the proposed value for {}", &[&crate::i18n::tr_any(f.label())]));
                    }
                }
            }
            if approved.is_some(){
                if let Some(image)=cover{
                    if track::read_cover(stage).is_none_or(|(data,_)|data!=*image){return Err(tr("Artwork verification failed").into());}
                }
            }
            Ok(())
        });
        if result.is_ok(){self.refresh_track(i);}
        if result.is_ok() && !expected.is_empty(){
            let after=expected.keys().map(|f|(*f,self.tracks[i].get(*f).to_owned())).collect();
            self.remember_tag_undo(path.clone(),expected,after);
        } else if result.is_err() && cover.is_none() {
            self.safety.retries.insert(self.safety.last_key.clone(),crate::safety::Retry{
                path:path.clone(),id:original_id,fields:changes,expected,
            });
        }
        result.map_err(|e| format!("{}: {}", path.display(),e))
    }

    fn remember_tag_undo(&mut self,path:PathBuf,restore:Values,expected:Values){
        self.history.record(self.batch_key(),Item{id:file_id(&path).ok(),path,change:Change::Tags{expected,restore}},vec![]);
    }

    fn record_renames(&mut self,items:Vec<Item>,mut dirs:Vec<PathBuf>){
        let key=rand::random();
        for item in items {self.history.record(key,item,std::mem::take(&mut dirs));}
    }

    /// Capture changes in display order before handing file I/O to the worker.
    pub fn bulk_edit(&mut self, files: &[usize], mut f: impl FnMut(&Track, usize) -> BTreeMap<Field, String>) {
        let edits: Vec<_> = files.iter().enumerate().filter_map(|(n, &i)| {
            let t = &self.tracks[i];
            let changes=f(t,n);
            (!changes.is_empty()).then_some((i,changes))
        }).collect();
        self.file_job = Some(Box::new(move |app| app.prepare_review(edits,Default::default(),vec![])));
    }

    pub fn notify(&mut self, msg: impl Into<String>, is_err: bool) {
        self.toast = Some(Toast {
            message: msg.into(),
            is_err,
            since: std::time::Instant::now(),
        });
    }

    pub fn progress_init(&self, title: impl Into<String>, subtitle: impl Into<String>, total: usize) {
        if let Some(progress) = &self.file_progress {
            let mut p = progress.lock().unwrap();
            p.title = title.into();
            p.subtitle = subtitle.into();
            p.total = total;
            p.saved=0;p.failed=0;p.skipped=0;p.current.clear();
        }
    }

    pub fn progress_cancelled(&self) -> bool {
        self.file_progress
            .as_ref()
            .is_some_and(|p| p.lock().unwrap().cancel.load(std::sync::atomic::Ordering::Relaxed))
    }

    pub fn progress_file(&self, name: String) {
        if let Some(progress) = &self.file_progress {
            progress.lock().unwrap().current = name;
        }
    }

    pub fn progress_result(&self, result: Option<bool>) {
        if let Some(progress) = &self.file_progress {
            let mut progress = progress.lock().unwrap();
            match result {
                Some(true) => progress.saved += 1,
                Some(false) => progress.failed += 1,
                None => progress.skipped += 1,
            }
            progress.current.clear();
        }
    }

    // ---------- renaming ----------

    pub fn style<'a>(&'a self, case: Option<CaseMode>, rules: &'a text::CaseRules, spaces: bool) -> RenameStyle<'a> {
        RenameStyle { case, rules, spaces_to_underscores: spaces, replacements: &self.s.word_replacements }
    }

    /// The new full path for each selected file (None when it can't be renamed).
    pub fn rename_plan(&self, files: &[usize], mask: &str, case: Option<CaseMode>, spaces: bool) -> Vec<RenameStep> {
        let vars = text::rename_variables();
        let rules = self.s.case_rules();
        let st = self.style(case, &rules, spaces);
        let width = files.len().to_string().len();
        let raw: Vec<_> = files.iter().enumerate().map(|(n, &i)| {
                let t = &self.tracks[i];
                if !text::has_needed_data(mask, t) {
                    return (i, None, None);
                }
                let ctx = MaskContext { track: t, file_number: n + 1, number_width: width, remove_disc_leading_zero: self.s.remove_disc_leading_zero };
                let name = text::styled_name(&text::expand_mask(mask, &ctx, &vars), &st);
                if name.trim().is_empty() || !text::mask_has_value(mask, &ctx, &vars) {
                    return (i, None, None);
                }
                let (mut p, name) = mask_root(mask, &name).unwrap_or_else(|| (t.folder(), &name));
                let bad = text::illegal_char(name);
                for part in name.split('\\') {
                    if part == ".." {
                        p.pop();
                    } else if !part.is_empty() {
                        p.push(part);
                    }
                }
                let ext = t.ext();
                let file = format!("{}.{}", p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(), ext);
                p.set_file_name(file);
                (i, Some(p), bad)
            })
            .collect();
        let key = |p: &Path| p.to_string_lossy().to_lowercase();
        let mut counts = HashMap::new();
        for (_, p, _) in &raw {
            if let Some(p) = p { *counts.entry(key(p)).or_insert(0) += 1; }
        }
        let mut reserved: HashSet<_> = counts.keys().cloned().collect();
        // Files that get another name themselves: their present name is free for another one.
        let source = |file: usize| key(&self.tracks[file].path);
        let mut leaving: HashSet<String> = raw.iter()
            .filter(|(i, p, bad)| bad.is_none() && p.as_ref().is_some_and(|p| counts[&key(p)] == 1 && *p != self.tracks[*i].path))
            .map(|r| source(r.0))
            .collect();
        let wants: HashMap<String, usize> = raw.iter().enumerate().filter_map(|(k, r)| Some((key(r.1.as_ref()?), k))).collect();
        let mut resolve = |k: usize, leaving: &HashSet<String>| {
            let (file, requested, bad) = &raw[k];
            let file = *file;
            match requested.as_deref() {
                None => Ok(None),
                Some(_) if bad.is_some() => Err(trf("Windows does not allow the character {} in a name.", &[&bad.unwrap_or_default()])),
                Some(p) if counts[&key(p)] > 1 => Err(tr("Two or more selected files would get this name.").to_owned()),
                Some(p) => self.unique_target(p, &self.tracks[file].path, &reserved, leaving)
                    .ok_or_else(|| tr("A file with this name already exists; it will be skipped.").to_owned())
                    .and_then(|dest| {
                        if self.s.long_name_warning && dest.to_string_lossy().chars().count() > 259 {
                            Err(tr("the new name is longer than 259 characters").to_owned())
                        } else {
                            reserved.insert(key(&dest));
                            Ok(Some(dest))
                        }
                    })
            }
        };
        let mut targets: Vec<_> = (0..raw.len()).map(|k| resolve(k, &leaving)).collect();
        // One that stays after all keeps its name: look again at the file that wanted it.
        let mut stuck: Vec<usize> = (0..raw.len()).filter(|&k| leaving.contains(&source(raw[k].0)) && !matches!(targets[k], Ok(Some(_)))).collect();
        while let Some(k) = stuck.pop() {
            let name = source(raw[k].0);
            leaving.remove(&name);
            if let Some(&j) = wants.get(&name).filter(|&&j| j != k && targets[j].is_ok()) {
                targets[j] = resolve(j, &leaving);
                if targets[j].is_err() {
                    stuck.push(j);
                }
            }
        }
        raw.into_iter().zip(targets).map(|((file, requested, _), target)| RenameStep { file, requested, target }).collect()
    }

    fn unique_target(&self, target: &Path, source: &Path, reserved: &HashSet<String>, leaving: &HashSet<String>) -> Option<PathBuf> {
        if !target.exists() || paths_equal(target, source) || leaving.contains(&target.to_string_lossy().to_lowercase()) {
            return Some(target.to_path_buf());
        }
        if self.s.dont_rename_if_exists {
            return None;
        }
        Self::free_name(target, reserved)
    }

    /// "name (1).ext", "name (2).ext"… : the first one not in use.
    fn free_name(target: &Path, reserved: &HashSet<String>) -> Option<PathBuf> {
        let stem = target.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let ext = target.extension().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        for n in 1..10000 {
            let c = target.with_file_name(format!("{stem} ({n}).{ext}"));
            if !c.exists() && !reserved.contains(&c.to_string_lossy().to_lowercase()) {
                return Some(c);
            }
        }
        None
    }

    pub fn do_rename(&mut self, plan: Vec<RenameStep>) {
        let mut undo = vec![];
        let mut fails = vec![];
        let mut dirs = vec![];
        let mut skipped = 0;
        self.progress_init(
            trf("Renaming {} file(s)…", &[&plan.len()]),
            self.folder.to_string_lossy().to_string(),
            plan.len(),
        );
        // Files that trade names: one waits under a temporary name while the others move.
        let mut parked: Option<PathBuf> = None;
        for (k, part) in rename_order(&self.tracks, &plan) {
            let step = plan[k].clone();
            if part == Part::Park {
                let src = self.tracks[step.file].path.clone();
                let temp = src.with_file_name(format!("{}{:016x}.{}", file_ops::TEMP_PREFIX, rand::random::<u64>(), self.tracks[step.file].ext()));
                let previous = file_id(&src).ok();
                // A cancelled or failed ring simply doesn't start; its files then report the taken name.
                if !self.progress_cancelled() && self.logged("rename",&src,Some(&temp),||file_ops::rename_new(&src,&temp)).is_ok() {
                    self.follow_file(&src, &temp, previous);
                    undo.push(Item{path:temp.clone(),change:Change::Rename(src.clone()),id:file_id(&temp).ok()});
                    self.tracks[step.file].path = temp;
                    parked = Some(src);
                }
                continue;
            }
            if self.progress_cancelled() && parked.is_none() {
                self.note_event("rename",&self.tracks[step.file].path.clone(),"cancelled","");
                self.progress_result(None);
                continue;
            }
            let i = step.file;
            let name = self.tracks[i].file_name();
            self.progress_file(name);
            let target = match step.target {
                Ok(Some(p)) => p,
                Ok(None) => {
                    self.note_event("rename",&self.tracks[i].path.clone(),"skipped","");
                    skipped += 1;
                    self.progress_result(None);
                    continue;
                }
                Err(e) => {
                    self.note_event("rename",&self.tracks[i].path.clone(),"error",&e);
                    fails.push(format!("{}: {e}", self.tracks[i].path.display()));
                    self.progress_result(Some(false));
                    continue;
                }
            };
            let src = self.tracks[i].path.clone();
            if src == target {
                self.note_event("rename",&src,"skipped","");
                self.progress_result(None);
                continue;
            }

            if self.s.long_name_warning && target.to_string_lossy().chars().count() > 259 {
                self.note_event("rename",&src,"error",tr("the new name is longer than 259 characters"));
                fails.push(format!("{}: {}", target.display(), tr("the new name is longer than 259 characters")));
                self.progress_result(Some(false));
                continue;
            }
            if let Some(d) = target.parent() {
                if let Err(e) = crate::file_ops::create_parents(d, &mut dirs) {
                    self.note_event("rename",&src,"error",&e.to_string());
                    fails.push(format!("{}: {e}", d.display()));
                    self.progress_result(Some(false));
                    continue;
                }
            }
            let previous = file_id(&src).ok();
            // The mask may name another drive, so this can be a real move.
            let result=self.logged("rename",&src,Some(&target),||file_ops::move_new(&src,&target));
            match result {
                Ok(()) => {
                    let id = file_id(&target).ok();
                    self.follow_file(&src, &target, previous);
                    undo.push(Item{path:target.clone(),change:Change::Rename(src.clone()),id});
                    self.tracks[i].path = target;
                    self.progress_result(Some(true));
                }
                Err(e) => {
                    let shown = parked.as_ref().filter(|_| part == Part::Unpark).unwrap_or(&src);
                    fails.push(format!("{}: {}", shown.display(), e));
                    self.progress_result(Some(false));
                }
            }
            if part == Part::Unpark {
                let Some(first) = parked.take() else { continue };
                if self.tracks[i].path != src {
                    continue;
                }
                // Its new name stayed taken: give the old one back, or one like it.
                let back = if first.exists() { Self::free_name(&first, &HashSet::new()) } else { Some(first.clone()) };
                let moved = back.filter(|b| self.logged("rename",&src,Some(b),||file_ops::rename_new(&src,b)).is_ok());
                match moved {
                    Some(b) => {
                        self.follow_file(&src, &b, previous);
                        if b == first {
                            undo.retain(|u| u.path != src);
                        } else {
                            fails.push(format!("{} → {}", first.display(), b.display()));
                            undo.push(Item{path:b.clone(),change:Change::Rename(src),id:file_id(&b).ok()});
                        }
                        self.tracks[i].path = b;
                    }
                    None => fails.push(format!("{} → {}", first.display(), src.display())),
                }
            }
        }
        let n = undo.iter().filter(|u| !matches!(&u.change, Change::Rename(p) if file_ops::is_temp(p))).count();
        // A failed move can leave freshly created parents empty.
        dirs.reverse();
        dirs.retain(|d| std::fs::remove_dir(d).is_err());
        dirs.reverse();
        if !undo.is_empty() {
            self.record_renames(undo,dirs);
        }
        self.rows_dirty = true;
        let msg = trf("{} file(s) renamed{}", &[&n, &if skipped > 0 { trf(", {} skipped (no tag data)", &[&skipped]) } else { String::new() }]);
        self.status = msg.clone();
        self.notify(msg, !fails.is_empty());
        if !fails.is_empty() {
            self.dlg.message = Some(trf("Some files were not renamed:\n{}", &[&fails.join("\n")]));
        }
    }

    /// Rename the folders holding these files using the folder mask (tag data of the first file).
    pub fn rename_folders(&mut self, files: &[usize], mask: &str, case: Option<CaseMode>, spaces: bool) -> Vec<String> {
        let mut folders: Vec<PathBuf> = vec![];
        for &i in files {
            let f = self.tracks[i].folder();
            if !folders.contains(&f) {
                folders.push(f);
            }
        }
        // Deepest first so renaming a parent doesn't break a child's path.
        folders.sort_by_key(|f| std::cmp::Reverse(f.components().count()));
        let vars = text::rename_variables();
        let rules = self.s.case_rules();
        let mut errors = vec![];
        let undo_key = rand::random();
        for folder in folders {
            let Some(&first) = files.iter().find(|&&i| self.tracks[i].folder() == folder) else { continue };
            let t = &self.tracks[first];
            if !text::has_needed_data(mask, t) {
                errors.push(trf("{}: files have no tag data", &[&folder.display()]));
                continue;
            }
            let ctx = MaskContext { track: t, file_number: 1, number_width: 2, remove_disc_leading_zero: self.s.remove_disc_leading_zero };
            if !text::mask_has_value(mask, &ctx, &vars) {
                errors.push(trf("{}: files have no tag data", &[&folder.display()]));
                continue;
            }
            let st = self.style(case, &rules, spaces);
            let name = text::styled_name(&text::expand_mask(mask, &ctx, &vars), &st).replace('\\', " ");
            let name = text::sanitize_component(&name);
            if name.is_empty() {
                continue;
            }
            let target = folder.with_file_name(&name);
            if target == folder {
                continue;
            }
            if target.exists() && !target.to_string_lossy().eq_ignore_ascii_case(&folder.to_string_lossy()) {
                errors.push(trf("{}: a folder named \"{}\" already exists", &[&folder.display(), &name]));
                continue;
            }
            let result=self.logged("rename",&folder,Some(&target),||file_ops::rename_new(&folder,&target));
            match result {
                Ok(()) => self.renamed_folder(&folder, &target, undo_key),
                Err(e) => errors.push(format!("{}: {}", folder.display(), e)),
            }
        }
        self.refresh_tree();
        self.rows_dirty = true;
        errors
    }

    /// After a folder got a new name: everything follows it, and it can be undone.
    /// Folders renamed by one command share `key`.
    pub fn renamed_folder(&mut self, old: &Path, new: &Path, key: u128) {
        self.follow_folder(old, new);
        self.history.record(key, Item { path: new.to_owned(), id: file_id(new).ok(), change: Change::Folder(old.to_owned()) }, vec![]);
    }

    pub(crate) fn follow_folder(&mut self, old: &Path, new: &Path) {
        self.history.folder(old,new);
        self.rows_dirty = true;
        let follow = |p: &mut PathBuf| {
            if let Some(q) = crate::nav::rebase(p, old, new) {
                *p = q;
            }
        };
        self.tracks.iter_mut().for_each(|t| follow(&mut t.path));
        self.nav.back.iter_mut().chain(&mut self.nav.forward).chain(&mut self.playlist).chain(&mut self.loaded).for_each(follow);
        follow(&mut self.folder);
        follow(&mut self.player.path);
        self.address = self.place().to_string_lossy().to_string();
        self.s.last_folder = self.folder.to_string_lossy().to_string();
        self.collapsed = std::mem::take(&mut self.collapsed).into_iter().map(|mut c| { follow(&mut c); c }).collect();
        self.file_cover.key.clear();
        self.folder_cover.key.clear();
        self.refresh_tree();
        let folder = self.folder.clone();
        self.expand_tree_to(&folder);
    }

    pub fn run_action(&mut self, idx: usize) {
        if let Some(a)=self.s.actions.get(idx).cloned(){self.preview_action(a,self.selection_or_focus(),true);}
    }

    pub fn run_action_on(&mut self, idx: usize, files: Vec<usize>, allow_folder: bool) {
        let Some(a) = self.s.actions.get(idx).cloned() else { return };
        if files.is_empty() {
            self.status = tr("Select files first").into();
            return;
        }
        if !a.steps.is_empty(){self.preview_action(a,files,allow_folder);return;}
        if a.use_file_mask && !a.file_mask.is_empty() {
            let mask = a.file_mask.replace('\\', " ");
            let case = if self.s.rename_case { Some(self.s.rename_case_mode) } else { None };
            let plan = self.rename_plan(&files, &mask, case, a.spaces_to_underscores);
            self.do_rename(plan);
        }
        if allow_folder && a.use_folder_mask && !a.folder_mask.is_empty() {
            let mask = a.folder_mask.replace('\\', " ");
            let errs = self.rename_folders(&files, &mask, None, a.spaces_to_underscores);
            if !errs.is_empty() {
                self.dlg.message = Some(errs.join("\n"));
            }
        }
        self.status = trf("Action \"{}\" done", &[&a.name]);
    }

    pub fn rename_one(&mut self, i: usize, new_stem: &str) -> Result<(), String> {
        let t = &self.tracks[i];
        let clean = text::sanitize_component(new_stem);
        if clean.is_empty() {
            return Err(tr("The name is empty").into());
        }
        let target = t.folder().join(format!("{}.{}", clean, t.ext()));
        let src = t.path.clone();
        if target.exists() && !paths_equal(&target, &src) {
            return Err(tr("A file with this name already exists").into());
        }
        let result=self.logged("rename",&src,Some(&target),||file_ops::rename_new(&src,&target));
        result.map_err(|e|e.to_string())?;
        let id = file_id(&target).ok();
        self.follow_file(&src,&target,id);
        self.record_renames(vec![Item{path:target.clone(),change:Change::Rename(src),id}],vec![]);
        self.tracks[i].path = target;
        self.rows_dirty = true;
        Ok(())
    }

    // ---------- tools ----------

    pub fn group_counts(&self, files: &[usize]) -> HashMap<PathBuf, usize> {
        let mut m = HashMap::new();
        for &i in files {
            *m.entry(self.tracks[i].folder()).or_insert(0) += 1;
        }
        m
    }

    pub fn format_tracks(&mut self, fmt: text::TrackFormat) {
        let files = self.selection_or_focus();
        let counts = self.group_counts(&files);
        self.bulk_edit(&files, |t, _| {
            let mut m = BTreeMap::new();
            if !t.get(Field::Track).is_empty() {
                m.insert(Field::Track, text::format_track(t.get(Field::Track), fmt, counts[&t.folder()]));
            }
            m
        });
    }

    pub fn auto_fill(&mut self, field: Field) {
        let files = self.selection_or_focus();
        let mut per_folder: HashMap<PathBuf, usize> = HashMap::new();
        let zero = !self.s.no_leading_zero_autofill;
        let numbers: Vec<String> = files
            .iter()
            .map(|&i| {
                let c = per_folder.entry(self.tracks[i].folder()).or_insert(0);
                *c += 1;
                if zero && field == Field::Track {
                    format!("{:02}", c)
                } else {
                    c.to_string()
                }
            })
            .collect();
        self.bulk_edit(&files, |_, n| BTreeMap::from([(field, numbers[n].clone())]));
    }

    pub fn transform_field(&mut self, field: Field, f: impl Fn(&str) -> String) {
        let files = self.selection_or_focus();
        self.bulk_edit(&files, |t, _| BTreeMap::from([(field, f(t.get(field)))]));
    }

    pub fn trim_all(&mut self, both: bool) {
        let files = self.selection_or_focus();
        self.bulk_edit(&files, |t, _| {
            t.fields.iter().map(|(k, v)| (*k, if both { v.trim().to_string() } else { v.trim_end().to_string() })).collect()
        });
    }

    pub fn swap_fields(&mut self, a: Field, b: Field) {
        let files = self.selection_or_focus();
        self.bulk_edit(&files, |t, _| BTreeMap::from([(a, t.get(b).to_string()), (b, t.get(a).to_string())]));
    }

    pub fn copy_field(&mut self, from: Field, to: Field) {
        let files = self.selection_or_focus();
        self.bulk_edit(&files, |t, _| BTreeMap::from([(to, t.get(from).to_string())]));
    }

    pub fn change_extension(&mut self, from: &[&str], to: &str) {
        let files = self.selection_or_focus();
        let mut undo = vec![];
        let mut fails = vec![];
        for i in files {
            let p = self.tracks[i].path.clone();
            let e = self.tracks[i].ext().to_lowercase();
            if from.contains(&e.as_str()) {
                let target = p.with_extension(to);
                let result=self.logged("rename",&p,Some(&target),||if target.exists() {
                    Err(tr("A file with this name already exists").to_owned())
                } else {
                    file_ops::rename_new(&p,&target).map_err(|e|e.to_string())
                });
                match result {
                    Ok(()) => {
                        let id = file_id(&target).ok();
                        self.follow_file(&p, &target, id);
                        undo.push(Item{path:target.clone(),change:Change::Rename(p),id});
                        self.tracks[i].path = target;
                    }
                    Err(e) => fails.push(format!("{}: {e}", target.display())),
                }
            }
        }
        let n = undo.len();
        if n > 0 {
            self.record_renames(undo,vec![]);
        }
        self.rows_dirty = true;
        self.status = trf("Extension changed in {} file(s)", &[&n]);
        if !fails.is_empty() {
            self.dlg.message = Some(trf("Some files were not renamed:\n{}", &[&fails.join("\n")]));
        }
    }

    pub fn folder_image(&self, folder: &Path) -> Option<PathBuf> {
        Self::find_folder_image(folder,self.s.show_any_folder_image)
    }
    pub(crate) fn find_folder_image(folder:&Path,any:bool)->Option<PathBuf>{
        for n in ["folder.jpg", "folder.png", "Folder.jpg", "cover.jpg"] {
            let p = folder.join(n);
            if p.is_file() {
                if n == "cover.jpg" && !any {
                    continue;
                }
                return Some(p);
            }
        }
        if any {
            let mut imgs: Vec<PathBuf> = std::fs::read_dir(folder)
                .ok()?
                .filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| {
                    p.extension()
                        .and_then(|e| e.to_str())
                        .map(|e| ["jpg", "jpeg", "bmp", "png", "gif"].contains(&e.to_lowercase().as_str()))
                        .unwrap_or(false)
                })
                .collect();
            imgs.sort();
            return imgs.into_iter().next();
        }
        None
    }

    pub fn add_folder_cover_to_files(&mut self) {
        let files = self.selection_or_focus();
        if files.is_empty() { return; }
        self.file_job = Some(Box::new(move |app| {
            let o = app.s.save_opts();
            let mut n = 0;
            let mut missing = 0;
            app.progress_init(
                trf("Adding folder cover art to {} file(s)…", &[&files.len()]),
                app.folder.to_string_lossy().to_string(),
                files.len(),
            );
            for &i in &files {
                if app.cancel_item(i,"cover") { continue; }
                let Some(t) = app.tracks.get(i) else { app.progress_result(None); continue; };
                app.progress_file(t.file_name());
                let folder = t.folder();
                let Some(img) = app.folder_image(&folder).or_else(|| {
                    let p = folder.join("folder.png");
                    p.is_file().then_some(p)
                }) else {
                    missing += 1;
                    app.note_event("cover",&app.tracks[i].path.clone(),"skipped","");
                    app.progress_result(None);
                    continue;
                };
                if let Ok(mut data) = std::fs::read(&img) {
                    if app.s.resize_cover_on_add {
                        if let Some(r) = track::resize_image(&data, app.s.cover_max_dim, app.s.cover_jpeg_quality, app.s.cover_convert_jpeg) {
                            data = r;
                        }
                    }
                    let p = app.tracks[i].path.clone();
                    let ok = app.guarded_edit(&p,"cover",|stage|track::set_covers(stage, &[data], &o)).is_ok();
                    if ok { n += 1; }
                    app.progress_result(Some(ok));
                    app.refresh_track(i);
                } else {
                    app.progress_result(Some(false));
                }
            }
            let msg = trf("Folder cover art added to {} file(s){}", &[&n, &if missing > 0 { trf(", {} without folder.jpg", &[&missing]) } else { String::new() }]);
            app.status = msg.clone();
            app.notify(msg, false);
        }));
    }

    /// Save a cover as the folder's image. An image already there goes to the Recycle Bin.
    pub fn save_folder_cover(&mut self, folder: &Path, ext: &str, data: &[u8]) -> Result<(), String> {
        let target = folder.join(if ext == "png" { "folder.png" } else { "folder.jpg" });
        self.logged("cover",&target,None,||file_ops::replace_file(&target, data, |old| trash::delete(old).map_err(|e| e.to_string())))
    }

    pub fn extract_folder_cover(&mut self) {
        let mut fails = vec![];
        let files = self.selection_or_focus();
        let mut done: HashSet<PathBuf> = HashSet::new();
        for &i in &files {
            let folder = self.tracks[i].folder();
            if done.contains(&folder) {
                continue;
            }
            if let Some((data, ext)) = track::read_cover(&self.tracks[i].path) {
                match self.save_folder_cover(&folder, &ext, &data) {
                    Ok(()) => { done.insert(folder); }
                    Err(e) => fails.push(format!("{}: {e}", folder.display())),
                }
            }
        }
        if !fails.is_empty() {
            self.dlg.message = Some(fails.join("\n"));
        }
        self.folder_cover.key.clear();
        self.status = trf("Folder cover art saved in {} folder(s)", &[&done.len()]);
    }

    pub fn delete_folder_covers(&mut self) {
        let files = self.selection_or_focus();
        let mut n = 0;
        let folders: HashSet<PathBuf> = files.iter().map(|&i| self.tracks[i].folder()).collect();
        for f in folders {
            for name in ["folder.jpg", "folder.png"] {
                let p = f.join(name);
                if p.is_file() && self.logged("delete",&p,None,||trash::delete(&p)).is_ok() {
                    n += 1;
                }
            }
        }
        self.folder_cover.key.clear();
        self.status = trf("{} folder cover image(s) moved to the Recycle Bin", &[&n]);
    }

    pub fn resize_file_covers(&mut self, max: u32, q: u8, jpeg: bool) {
        let files = self.selection_or_focus();
        if files.is_empty() { return; }
        self.file_job = Some(Box::new(move |app| {
            let o = app.s.save_opts();
            let mut n = 0;
            app.progress_init(
                trf("Resizing cover art in {} file(s)…", &[&files.len()]),
                app.folder.to_string_lossy().to_string(),
                files.len(),
            );
            for &i in &files {
                if app.cancel_item(i,"cover") { continue; }
                let Some(t) = app.tracks.get(i) else { app.progress_result(None); continue; };
                app.progress_file(t.file_name());
                let p = t.path.clone();
                let covers = track::read_all_covers(&p);
                if covers.is_empty() {
                    app.note_event("cover",&p,"skipped","");
                    app.progress_result(None);
                    continue;
                }
                let mut changed = false;
                let new: Vec<Vec<u8>> = covers
                    .into_iter()
                    .map(|(d, _, _)| match track::resize_image(&d, max, q, jpeg) {
                        Some(r) => {
                            changed = true;
                            r
                        }
                        None => d,
                    })
                    .collect();
                if !changed {
                    app.note_event("cover",&p,"skipped","");
                    app.progress_result(None);
                } else {
                    let ok = app.guarded_edit(&p,"cover",|stage|track::set_covers(stage, &new, &o)).is_ok();
                    if ok {
                        n += 1;
                        app.refresh_track(i);
                    }
                    app.progress_result(Some(ok));
                }
            }
            let msg = trf("Cover art resized in {} file(s)", &[&n]);
            app.status = msg.clone();
            app.notify(msg, false);
        }));
    }

    pub fn resize_folder_covers(&mut self, max: u32, q: u8, jpeg: bool) {
        let files = self.selection_or_focus();
        let folders: HashSet<PathBuf> = files.iter().map(|&i| self.tracks[i].folder()).collect();
        let mut n = 0;
        for f in folders {
            if let Some(img) = self.folder_image(&f) {
                if let Ok(d) = std::fs::read(&img) {
                    if let Some(r) = track::resize_image(&d, max, q, jpeg) {
                        let target = if jpeg { img.with_extension("jpg") } else { img.clone() };
                        if self.logged("cover",&img,Some(&target),||std::fs::write(&target, r)).is_ok() {
                            n += 1;
                        }
                    }
                }
            }
        }
        self.folder_cover.key.clear();
        self.status = trf("{} folder image(s) resized", &[&n]);
    }

    pub fn delete_files(&mut self) {
        let files = self.selection_or_focus();
        let mut removed = BTreeSet::new();
        let mut errs = vec![];
        self.progress_init(tr("Delete"),"",files.len());
        for &i in &files {
            if self.cancel_item(i,"delete"){continue;}
            let path=self.tracks[i].path.clone();
            self.progress_file(self.tracks[i].file_name());
            let result=self.logged("delete",&path,None,||trash::delete(&path));
            self.progress_result(Some(result.is_ok()));
            match result {
                Ok(()) => {
                    self.history.future.clear();
                    removed.insert(i);
                }
                Err(e) => errs.push(format!("{}: {}", self.tracks[i].path.display(), e)),
            }
        }
        self.remove_tracks(&removed);
        self.status = trf("{} file(s) moved to the Recycle Bin", &[&removed.len()]);
        if !errs.is_empty() {
            self.dlg.message = Some(errs.join("\n"));
        }
    }

    pub fn remove_tracks(&mut self, removed: &BTreeSet<usize>) {
        if removed.is_empty() {
            return;
        }
        self.close_index_dialogs();
        let mut map = HashMap::new();
        let mut kept = vec![];
        for (i, t) in std::mem::take(&mut self.tracks).into_iter().enumerate() {
            if !removed.contains(&i) {
                map.insert(i, kept.len());
                kept.push(t);
            }
        }
        self.tracks = kept;
        let remap = |s: &BTreeSet<usize>| s.iter().filter_map(|i| map.get(i).copied()).collect::<BTreeSet<_>>();
        self.highlighted = remap(&self.highlighted);
        self.hidden = self.hidden.iter().filter_map(|i| map.get(i).copied()).collect();
        self.focus = self.focus.and_then(|f| map.get(&f).copied());
        self.anchor = self.anchor.and_then(|f| map.get(&f).copied());
        self.manual_order = self.manual_order.as_ref().map(|o| o.iter().filter_map(|i| map.get(i).copied()).collect());
        self.rows_dirty = true;
    }

    pub fn copy_move_files(&mut self, dest: &Path, mv: bool) {
        let files = self.selection_or_focus();
        let mut n = 0;
        let mut moved = BTreeSet::new();
        let mut errs = vec![];
        let op=if mv {"move"}else{"copy"};
        self.progress_init(if mv {tr("Move")}else{tr("Copy")}, dest.display().to_string(), files.len());
        for &i in &files {
            if self.cancel_item(i,op){continue;}
            self.progress_file(self.tracks[i].file_name());
            let src = self.tracks[i].path.clone();
            let target = dest.join(src.file_name().unwrap_or_default());
            if target.exists() {
                self.progress_result(Some(false));
                self.note_event(op,&src,"error",&trf("{}: already exists", &[&target.display()]));
                errs.push(trf("{}: already exists", &[&target.display()]));
                continue;
            }
            let previous = if mv { file_id(&src).ok() } else { None };
            let r=self.logged(op,&src,Some(&target),||if mv {
                file_ops::move_new(&src, &target)
            } else {
                file_ops::copy_new(&src, &target)
            });
            self.progress_result(Some(r.is_ok()));
            match r {
                Ok(()) => {
                    n += 1;
                    if mv {
                        self.history.future.clear();
                        self.follow_file(&src, &target, previous);
                        self.rows_dirty = true;
                        moved.insert(i);
                    }
                }
                Err(e) => errs.push(format!("{}: {}", src.display(), e)),
            }
        }
        if mv {
            if self.s.search_subfolders && dest.starts_with(&self.folder) {
                for &i in &moved {
                    let name = self.tracks[i].path.file_name().unwrap_or_default().to_owned();
                    self.tracks[i].path = dest.join(name);
                }
            } else {
                self.remove_tracks(&moved);
            }
        }
        self.refresh_tree();
        self.status = if mv { trf("Moved {} file(s)", &[&n]) } else { trf("Copied {} file(s)", &[&n]) };
        if !errs.is_empty() {
            self.dlg.message = Some(errs.join("\n"));
        }
    }

    // ---------- playing and playlists ----------

    pub fn play(&mut self, files: Vec<usize>) {
        if files.is_empty() {
            return;
        }
        let target = if files.len() == 1 {
            self.tracks[files[0]].path.clone()
        } else {
            let p = std::env::temp_dir().join("t&rtemp.m3u");
            let tr: Vec<&Track> = files.iter().map(|&i| &self.tracks[i]).collect();
            let o = crate::playlist::PlaylistOpts { extinf: true, extinf_mask: self.s.extinf_mask.clone(), full_path: true, utf8: true };
            if let Err(e) = crate::playlist::write(&tr, &p, &o) {
                self.status = e;
                return;
            }
            p
        };
        self.play_path(&target);
    }
    pub(crate) fn play_path(&mut self,target:&Path) {
        let r = if self.s.music_player.trim().is_empty() {
            open::that_detached(&target).map_err(|e| e.to_string())
        } else {
            std::process::Command::new(self.s.music_player.trim()).arg(&target).spawn().map(|_| ()).map_err(|e| e.to_string())
        };
        if let Err(e) = r {
            self.dlg.message = Some(trf("Could not start the music player: {}", &[&e]));
        }
    }

    pub fn playlist_opts(&self) -> crate::playlist::PlaylistOpts {
        crate::playlist::PlaylistOpts {
            extinf: self.s.extinf,
            extinf_mask: self.s.extinf_mask.clone(),
            full_path: self.s.full_path_in_playlist,
            utf8: self.s.utf8_playlists,
        }
    }

    pub fn save_playlist_dialog(&mut self, all: bool) {
        let files = if all { self.display_files() } else { self.selection() };
        if files.is_empty() {
            self.status = tr("No files to save").into();
            return;
        }
        let ext = crate::playlist::extension(self.s.utf8_playlists);
        let Some(p) = rfd::FileDialog::new()
            .set_directory(&self.folder)
            .set_file_name(format!("{}.{}", self.s.default_playlist_name, ext))
            .add_filter("Playlist", &[ext])
            .save_file()
        else {
            return;
        };
        let tr: Vec<&Track> = files.iter().map(|&i| &self.tracks[i]).collect();
        match crate::playlist::write(&tr, &p, &self.playlist_opts()) {
            Ok(()) => self.status = trf("Playlist saved: {}", &[&p.display()]),
            Err(e) => self.dlg.message = Some(e),
        }
    }

    pub fn quick_playlist(&mut self, all: bool) {
        let files = if all { self.display_files() } else { self.selection() };
        if files.is_empty() {
            self.status = tr("No files to save").into();
            return;
        }
        let first = self.focus.filter(|f| files.contains(f)).unwrap_or(files[0]);
        let t = &self.tracks[first];
        let mask = if all { self.s.quick_all_name.clone() } else { self.s.quick_selected_name.clone() };
        let name = quick_name(&mask, t, &self.s);
        let base = if self.s.playlist_folder.trim().is_empty() { t.folder() } else { PathBuf::from(self.s.playlist_folder.trim()) };
        let mut p = base;
        for part in name.split('\\').filter(|s| !s.is_empty()) {
            p.push(part);
        }
        let ext = crate::playlist::extension(self.s.utf8_playlists);
        let file = format!("{}.{}", p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "list".into()), ext);
        p.set_file_name(file);
        let tr: Vec<&Track> = files.iter().map(|&i| &self.tracks[i]).collect();
        match crate::playlist::write(&tr, &p, &self.playlist_opts()) {
            Ok(()) => {
                self.status = trf("Playlist saved: {}", &[&p.display()]);
                if self.s.show_playlist_message {
                    self.dlg.message = Some(trf("Play list saved:\n{}", &[&p.display()]));
                }
            }
            Err(e) => self.dlg.message = Some(e),
        }
    }

    // ---------- clipboard ----------

    pub fn copy_tag(&mut self) {
        if let Some(t) = self.focused().cloned() {
            self.tag_clip = Some(t.fields.clone());
            self.status = trf("Tag copied from {}", &[&t.file_name()]);
        }
    }

    pub fn paste_tag(&mut self, to_selected: bool, skip: &BTreeSet<Field>) {
        let Some(clip) = self.tag_clip.clone() else { return };
        let files = if to_selected { self.selection() } else { self.focus.into_iter().collect() };
        let clip: BTreeMap<Field, String> = clip.into_iter().filter(|(k, _)| !skip.contains(k)).collect();
        self.bulk_edit(&files, |t, _| {
            let mut m: BTreeMap<Field, String> = t.fields.keys().filter(|k| !skip.contains(k)).map(|k| (*k, String::new())).collect();
            m.extend(clip.clone());
            m
        });
    }
}

pub fn expand_quick_mask(mask:&str,t:&Track)->String{
    text::expand_with(mask, &["%aa", "%f", "%1", "%2", "%3", "%4"], |v| {
        let folder = t.folder();
        text::sanitize_component(&match v {
            "%aa" => t.get(Field::AlbumArtist).into(),
            "%f" => folder.file_name().unwrap_or_default().to_string_lossy(),
            "%1" => t.get(Field::Artist).into(),
            "%2" => t.get(Field::Album).into(),
            "%3" => t.get(Field::Year).into(),
            _ => t.get(Field::Genre).into(),
        })
    })
}
pub fn quick_name(mask: &str, t: &Track, s: &Settings) -> String {
    let mut out=expand_quick_mask(mask,t);
    if s.quick_case {
        out = text::apply_case(&out, s.quick_case_mode, &s.case_rules());
    }
    if s.quick_spaces_to_underscores {
        out = out.replace(' ', "_");
    }
    if out.trim().is_empty() {
        s.default_playlist_name.clone()
    } else {
        out
    }
}

/// A mask starting with a drive (`D:\Music\…`) or a network share (`\\nas\music\…`) names a
/// full path: that root, and the rest of the expanded name. The mask itself decides, because
/// empty tag values can also leave leading backslashes.
fn mask_root<'a>(mask: &str, name: &'a str) -> Option<(PathBuf, &'a str)> {
    if !cfg!(windows) {
        return None;
    }
    let mask = mask.trim_start().replace('/', "\\");
    let drive = |s: &str| s.as_bytes().first().is_some_and(|b| b.is_ascii_alphabetic()) && s.get(1..3) == Some(":\\");
    if drive(&mask) && drive(name) {
        return Some((PathBuf::from(&name[..3]), &name[3..]));
    }
    if !mask.starts_with("\\\\") {
        return None;
    }
    let mut parts = name.strip_prefix("\\\\")?.splitn(3, '\\');
    let (server, share, rest) = (parts.next()?, parts.next()?, parts.next()?);
    (!server.is_empty() && !share.is_empty()).then(|| (PathBuf::from(format!("\\\\{server}\\{share}\\")), rest))
}

pub fn paths_equal(a: &Path, b: &Path) -> bool {
    a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
}

fn is_hidden(p: &Path) -> bool {
    let n = p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    if n.starts_with('.') || n.starts_with('$') || n == "System Volume Information" {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if let Ok(md) = std::fs::metadata(p) {
            return md.file_attributes() & 0x2 != 0;
        }
    }
    false
}

pub(crate) fn collect_files(dir: &Path, recursive: bool, out: &mut Vec<PathBuf>, cancel: &std::sync::atomic::AtomicBool, report: &mut dyn FnMut(usize, &Path)) {
    if cancel.load(std::sync::atomic::Ordering::Relaxed) { return; }
    report(out.len(), dir);
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut subdirs = vec![];
    for e in rd.flatten() {
        if cancel.load(std::sync::atomic::Ordering::Relaxed) { return; }
        let p = e.path();
        match e.file_type() {
            Ok(ft) if ft.is_dir() => {
                if recursive && !is_hidden(&p) {
                    subdirs.push(p);
                }
            }
            Ok(_) => {
                if track::is_music_file(&p) {
                    out.push(p);
                }
            }
            Err(_) => {}
        }
    }
    for d in subdirs {
        collect_files(&d, true, out, cancel, report);
    }
}

pub fn drives() -> Vec<PathBuf> {
    #[cfg(windows)]
    {
        (b'A'..=b'Z').map(|c| PathBuf::from(format!("{}:\\", c as char))).filter(|p| p.exists()).collect()
    }
    #[cfg(not(windows))]
    {
        vec![PathBuf::from("/")]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_app() -> App {
        App::new(None, Some(std::env::temp_dir().join("tagrename_test_unused.png")))
    }

    #[test]
    fn tag_undo_groups_one_action() {
        let mut app = sample_app();
        app.frame_no = 5;
        app.remember_tag_undo("a.mp3".into(), BTreeMap::new(), BTreeMap::new());
        app.remember_tag_undo("b.mp3".into(), BTreeMap::new(), BTreeMap::new());
        app.frame_no = 6;
        app.remember_tag_undo("c.mp3".into(), BTreeMap::new(), BTreeMap::new());
        assert_eq!(app.history.past.len(), 2, "same frame = one undo step");
        assert_eq!(app.history.past[0].items.len(), 2);
    }

    #[test]
    fn undo_takes_the_newest_action() {
        let mut app = sample_app();
        app.frame_no = 1;
        app.remember_tag_undo("missing.mp3".into(), BTreeMap::new(), BTreeMap::new());
        // A renaming after the tag edit is undone first.
        app.record_renames(vec![Item{path:"nowhere/x.mp3".into(),change:Change::Rename("nowhere/y.mp3".into()),id:None}],vec![]);
        app.undo_last();
        assert_eq!(app.history.past.len(), 2, "both failed rename and prior edit remain");
        assert!(matches!(app.history.past.pop().unwrap().items[0].change,Change::Rename(_)));
        app.undo_last();
        assert_eq!(app.history.past.len(), 1, "failed writes remain retryable");
    }

    #[test]
    fn display_order_follows_sorting() {
        let mut app = sample_app();
        app.rebuild_rows();
        app.sort_col = Some("Title".into());
        app.sort_asc = true;
        app.rows_dirty = true;
        let order = app.display_files();
        let titles: Vec<String> = order.iter().map(|&i| app.tracks[i].get(Field::Title).to_lowercase()).collect();
        let mut sorted = titles.clone();
        sorted.sort();
        assert_eq!(titles, sorted);
        app.rebuild_rows();
        assert_eq!(app.display_files(), order, "cached copy is the same");
    }
}
