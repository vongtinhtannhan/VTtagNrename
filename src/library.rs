//! Read-only library analysis. Only the explicit move and reviewed repair actions write.
use crate::{
    app::App,
    commands::fold,
    fields::Field,
    file_ops,
    i18n::{tr, tr_any, trf},
    review::{version, Version},
    safety, theme,
    track::{self, Track},
};
use eframe::egui::{self, Ui};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Issue {
    Unreadable,
    Missing(Field),
    Cover,
    Repeated(u32),
    Gap(u32, u32),
    Exact,
    Possible,
}
impl Issue {
    fn label(&self) -> String {
        match self {
            Self::Unreadable => tr("Unreadable file").into(),
            Self::Missing(f) => trf("Missing {}", &[&tr_any(f.label())]),
            Self::Cover => tr("Missing embedded artwork").into(),
            Self::Repeated(n) => trf("Repeated track {}", &[n]),
            Self::Gap(a, b) if a == b => trf("Missing track {}", &[a]),
            Self::Gap(a, b) => trf("Missing tracks {}–{}", &[a, b]),
            Self::Exact => tr("Byte-identical files").into(),
            Self::Possible => tr("Possible matches").into(),
        }
    }
    fn duplicate(&self) -> bool {
        matches!(self, Self::Exact | Self::Possible)
    }
}
struct Group {
    issue: Issue,
    album: String,
    ids: Vec<usize>,
}
#[derive(Default)]
struct Entry {
    track: Track,
    stamp: Option<Version>,
    linked: bool,
}
#[derive(Default)]
pub struct Library {
    duplicates: bool,
    scope: u8,
    preset: u8,
    required: BTreeSet<Field>,
    cover: bool,
    tolerance: u64,
    entries: Vec<Entry>,
    groups: Vec<Group>,
    scanned: bool,
    group: usize,
    keep: Option<usize>,
    moving: BTreeSet<usize>,
    replacement: String,
    filter: String,
    errors: Vec<String>,
    destination: Option<PathBuf>,
}

fn norm(s: &str) -> String {
    fold(s).split_whitespace().collect::<Vec<_>>().join(" ")
}
fn identical(a: &Path, b: &Path, cancel: impl Fn() -> bool) -> io::Result<bool> {
    let (mut x, mut y) = (fs::File::open(a)?, fs::File::open(b)?);
    let (mut p, mut q) = (vec![0; 65536], vec![0; 65536]);
    loop {
        if cancel() {
            return Ok(false);
        }
        let n = x.read(&mut p)?;
        if n == 0 {
            return Ok(y.read(&mut q)? == 0);
        }
        y.read_exact(&mut q[..n])?;
        if p[..n] != q[..n] {
            return Ok(false);
        }
    }
}

impl Library {
    pub fn new(duplicates: bool) -> Self {
        let mut lib = Self {
            duplicates,
            tolerance: 2,
            scope: 1,
            ..Default::default()
        };
        lib.profile(0);
        lib
    }
    fn profile(&mut self, p: u8) {
        use Field::*;
        self.preset = p;
        self.required = match p {
            1 => vec![Title, Artist],
            2 => vec![Title, ShowTitle, EpisodeNr],
            _ => vec![Title, Artist, Album, Year, Track],
        }
        .into_iter()
        .collect();
        self.cover = p != 2;
    }
    fn reset_group(&mut self) {
        self.moving.clear();
        self.keep = None;
        self.replacement.clear();
        self.destination = None;
        if let Some(g) = self.groups.get(self.group) {
            if let Issue::Missing(f) = g.issue {
                let t = &self.entries[g.ids[0]].track;
                self.replacement = match f {
                    Field::Album => t
                        .folder()
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned(),
                    Field::Artist if t.get(Field::Compilation) != "1" => {
                        t.get(Field::AlbumArtist).into()
                    }
                    Field::Title if g.ids.len() == 1 => t.stem(),
                    _ => String::new(),
                };
            }
        }
    }
    fn scan(&mut self, app: &App) {
        let mut paths = vec![];
        self.errors.clear();
        self.entries.clear();
        self.groups.clear();
        self.scanned = false;
        if self.scope == 0 {
            paths = app
                .selection()
                .iter()
                .filter_map(|&i| app.tracks.get(i).map(|t| t.path.clone()))
                .collect();
        } else {
            if let Err(e) = fs::read_dir(&app.folder) {
                self.errors.push(format!("{}: {e}", app.folder.display()));
                self.scanned = true;
                return;
            }
            let cancel = app
                .file_progress
                .as_ref()
                .map(|p| p.lock().unwrap().cancel.clone())
                .unwrap_or_default();
            crate::app::collect_files(
                &app.folder,
                self.scope == 2,
                &mut paths,
                &cancel,
                &mut |_, dir| app.progress_file(dir.display().to_string()),
            );
            paths.sort();
        }
        app.progress_init(
            tr("Checking library"),
            app.folder.display().to_string(),
            paths.len(),
        );
        for p in paths {
            if app.progress_cancelled() {
                return;
            }
            app.progress_file(p.display().to_string());
            let stamp = version(&p);
            let mut track = track::read_track(&p);
            if stamp != version(&p) {
                track.readable = false;
                track.error = Some(tr("File changed since review. Compare again.").into());
            }
            app.progress_result(Some(track.readable));
            self.entries.push(Entry {
                track,
                stamp,
                ..Default::default()
            });
        }
        if self.duplicates {
            self.find_duplicates(app);
        } else {
            self.quality();
        }
        self.scanned = !app.progress_cancelled();
        self.group = 0;
        self.reset_group();
    }
    fn quality(&mut self) {
        self.groups.clear();
        let mut issues = BTreeMap::<(Issue, String), Vec<usize>>::new();
        let mut albums = BTreeMap::<(String, String, u32), Vec<usize>>::new();
        for (i, e) in self.entries.iter().enumerate() {
            let t = &e.track;
            let title = t.get(Field::Album).trim();
            let artist = t.get(Field::AlbumArtist).trim();
            let key = if artist.is_empty() {
                t.folder().display().to_string()
            } else {
                artist.to_lowercase()
            };
            let label = if title.is_empty() {
                t.folder().display().to_string()
            } else {
                format!("{title} · {key}")
            };
            if !t.readable {
                issues
                    .entry((Issue::Unreadable, label))
                    .or_default()
                    .push(i);
                continue;
            }
            for &f in &self.required {
                if t.get(f).trim().is_empty()
                    || f == Field::Track && t.track_number().unwrap_or(0) == 0
                {
                    issues
                        .entry((Issue::Missing(f), label.clone()))
                        .or_default()
                        .push(i);
                }
            }
            if self.cover && t.cover.count == 0 {
                issues.entry((Issue::Cover, label)).or_default().push(i);
            }
            if self.preset == 0 && !title.is_empty() && self.required.contains(&Field::Track) {
                let disc = t
                    .get(Field::Disc)
                    .split('/')
                    .next()
                    .and_then(|s| s.trim().parse().ok())
                    .unwrap_or(1);
                albums
                    .entry((title.to_lowercase(), key, disc))
                    .or_default()
                    .push(i);
            }
        }
        self.groups = issues
            .into_iter()
            .map(|((issue, album), ids)| Group { issue, album, ids })
            .collect();
        for ((_, artist, disc), ids) in albums {
            let album = format!(
                "{} · {} · {}",
                self.entries[ids[0]].track.get(Field::Album),
                artist,
                trf("Disc {}", &[&disc])
            );
            let mut by_no = BTreeMap::<u32, Vec<usize>>::new();
            let mut total = 0u32;
            for &i in &ids {
                let t = &self.entries[i].track;
                if let Some(n) = t.track_number().filter(|n| *n > 0) {
                    by_no.entry(n).or_default().push(i);
                }
                if let Some((_, n)) = t.get(Field::Track).split_once('/') {
                    total = total.max(n.trim().parse().unwrap_or(0));
                }
            }
            let mut last = 0u32;
            for (n, members) in by_no {
                if n > last.saturating_add(1) {
                    self.groups.push(Group {
                        issue: Issue::Gap(last + 1, n - 1),
                        album: album.clone(),
                        ids: vec![members[0]],
                    });
                }
                if members.len() > 1 {
                    self.groups.push(Group {
                        issue: Issue::Repeated(n),
                        album: album.clone(),
                        ids: members,
                    });
                }
                last = n;
            }
            if total > last {
                self.groups.push(Group {
                    issue: Issue::Gap(last + 1, total),
                    album,
                    ids,
                });
            }
        }
        self.group = 0;
        self.reset_group();
    }
    pub fn refresh(&mut self, app: &App, updated: &[usize]) {
        let changed: HashMap<_, _> = updated
            .iter()
            .map(|&i| (&app.tracks[i].path, &app.tracks[i]))
            .collect();
        for e in &mut self.entries {
            if let Some(t) = changed.get(&e.track.path) {
                e.track = (*t).clone();
                e.stamp = version(&t.path);
            }
        }
        self.quality();
    }
    fn find_duplicates(&mut self, app: &App) {
        self.groups.clear();
        let mut sizes = BTreeMap::<u64, Vec<usize>>::new();
        let mut hints = BTreeMap::<(String, String), Vec<usize>>::new();
        for (i, e) in self.entries.iter().enumerate() {
            let t = &e.track;
            if e.stamp.is_some() && t.size > 0 {
                sizes.entry(t.size).or_default().push(i);
            }
            if !t.readable {
                self.errors.push(format!(
                    "{} · {}",
                    t.path.display(),
                    t.error.as_deref().unwrap_or(tr("Unreadable file"))
                ));
                continue;
            }
            let key = (norm(t.get(Field::Artist)), norm(t.get(Field::Title)));
            if !key.0.is_empty() && !key.1.is_empty() {
                hints.entry(key).or_default().push(i);
            }
        }
        let mut hashes = BTreeMap::<String, Vec<usize>>::new();
        let candidates: Vec<_> = sizes
            .into_values()
            .filter(|v| v.len() > 1)
            .flatten()
            .collect();
        app.progress_init(tr("Comparing file contents"), "", candidates.len());
        for i in candidates {
            if app.progress_cancelled() {
                return;
            }
            let e = &mut self.entries[i];
            let p = &e.track.path;
            app.progress_file(p.display().to_string());
            match safety::digest(p) {
                Ok(hash) if version(p) == e.stamp => {
                    hashes.entry(hash).or_default().push(i);
                    app.progress_result(Some(true));
                }
                other => {
                    self.errors.push(format!(
                        "{}: {}",
                        p.display(),
                        other
                            .err()
                            .map(|e| e.to_string())
                            .unwrap_or_else(
                                || tr("File changed since review. Compare again.").into()
                            )
                    ));
                    app.progress_result(Some(false));
                }
            }
        }
        let mut exact = HashMap::new();
        for ids in hashes.into_values().filter(|v| v.len() > 1) {
            let first = ids[0];
            let mut same = vec![first];
            for &i in &ids[1..] {
                if app.progress_cancelled() {
                    return;
                }
                let a = &self.entries[first];
                let b = &self.entries[i];
                match identical(&a.track.path, &b.track.path, || app.progress_cancelled()) {
                    Ok(true)
                        if version(&a.track.path) == a.stamp
                            && version(&b.track.path) == b.stamp =>
                    {
                        same.push(i)
                    }
                    Err(err) => self
                        .errors
                        .push(format!("{}: {err}", b.track.path.display())),
                    _ => {}
                }
            }
            if same.len() > 1 {
                let mut seen = HashMap::new();
                for &i in &same {
                    exact.insert(i, first);
                    if let Some(id) = self.entries[i].stamp.as_ref().map(|s| s.0) {
                        if let Some(other) = seen.insert(id, i) {
                            self.entries[i].linked = true;
                            self.entries[other].linked = true;
                        }
                    }
                }
                self.groups.push(Group {
                    issue: Issue::Exact,
                    album: self.entries[first].track.file_name(),
                    ids: same,
                });
            }
        }
        for (_, mut ids) in hints {
            ids.sort_by_key(|&i| self.entries[i].track.seconds);
            let mut end = 0;
            for start in 0..ids.len() {
                let first = ids[start];
                let t = &self.entries[first].track;
                let prev = end;
                while end < ids.len()
                    && self.entries[ids[end]].track.seconds - t.seconds <= self.tolerance
                {
                    end += 1;
                }
                if end == prev {
                    continue;
                }
                let part = &ids[start..end];
                if part.len() > 1
                    && part.iter().any(|i| {
                        exact.get(i).copied().unwrap_or(*i)
                            != exact.get(&first).copied().unwrap_or(first)
                    })
                {
                    self.groups.push(Group {
                        issue: Issue::Possible,
                        album: format!("{} · {}", t.get(Field::Artist), t.get(Field::Title)),
                        ids: part.to_vec(),
                    });
                }
            }
        }
    }
    fn export(&self, p: &Path) -> Result<(), String> {
        let mut bytes = vec![0xef, 0xbb, 0xbf];
        let mut w = csv::Writer::from_writer(&mut bytes);
        let err = |e: csv::Error| e.to_string();
        w.write_record(["Issue", "Album", "Path", "Details"])
            .map_err(err)?;
        let safe = |v: String| {
            if v.trim_start().starts_with(['=', '+', '-', '@']) {
                format!("'{v}")
            } else {
                v
            }
        };
        for g in &self.groups {
            for &i in &g.ids {
                let t = &self.entries[i].track;
                w.write_record([
                    g.issue.label(),
                    safe(g.album.clone()),
                    safe(t.path.display().to_string()),
                    safe(t.error.clone().unwrap_or_default()),
                ])
                .map_err(err)?;
            }
        }
        for error in &self.errors {
            w.write_record([
                tr("Warning").to_owned(),
                String::new(),
                String::new(),
                safe(error.clone()),
            ])
            .map_err(err)?;
        }
        drop(w);
        fs::write(p, bytes).map_err(|e| e.to_string())
    }
    fn attach(&self, app: &mut App, ids: &[usize]) -> Vec<usize> {
        let mut index: HashMap<_, _> = app
            .tracks
            .iter()
            .enumerate()
            .map(|(i, t)| (t.path.clone(), i))
            .collect();
        ids.iter()
            .map(|&n| {
                let t = &self.entries[n].track;
                *index.entry(t.path.clone()).or_insert_with(|| {
                    app.tracks.push(t.clone());
                    app.rows_dirty = true;
                    app.tracks.len() - 1
                })
            })
            .collect()
    }
    fn relocate(&self, app: &mut App, dest: &Path) -> Result<(), String> {
        let group = &self.groups[self.group];
        let keep = self
            .keep
            .filter(|k| group.ids.contains(k))
            .ok_or(tr("Choose a file to keep"))?;
        let keeper = &self.entries[keep];
        let mut removed = BTreeSet::new();
        let mut errors = vec![];
        let mut moved = 0usize;
        app.progress_init(tr("Move"), dest.display().to_string(), self.moving.len());
        for &i in &self.moving {
            if app.progress_cancelled() {
                break;
            }
            if i == keep || !group.ids.contains(&i) || self.entries[i].linked {
                continue;
            }
            let e = &self.entries[i];
            let src = &e.track.path;
            let target = dest.join(src.file_name().unwrap());
            app.progress_file(e.track.file_name());
            let stop = app
                .file_progress
                .as_ref()
                .map(|p| p.lock().unwrap().cancel.clone());
            let result = app.logged("move", src, Some(&target), || {
                if e.stamp.is_none()
                    || keeper.stamp.is_none()
                    || version(src) != e.stamp
                    || version(&keeper.track.path) != keeper.stamp
                    || fs::symlink_metadata(src)
                        .map_err(|e| e.to_string())?
                        .is_symlink()
                {
                    return Err(tr("File changed since review. Compare again.").to_string());
                }
                if fs::symlink_metadata(&keeper.track.path)
                    .map_err(|e| e.to_string())?
                    .is_symlink()
                {
                    return Err(tr("Choose a regular file to keep.").to_string());
                }
                if group.issue == Issue::Exact
                    && !identical(&keeper.track.path, src, || {
                        stop.as_ref()
                            .is_some_and(|c| c.load(std::sync::atomic::Ordering::Relaxed))
                    })
                    .map_err(|e| e.to_string())?
                {
                    return Err(tr("File changed since review. Compare again.").to_string());
                }
                if version(src) != e.stamp || version(&keeper.track.path) != keeper.stamp {
                    return Err(tr("File changed since review. Compare again.").to_string());
                }
                file_ops::move_new(src, &target).map_err(|e| e.to_string())
            });
            app.progress_result(Some(result.is_ok()));
            match result {
                Ok(()) => {
                    moved += 1;
                    app.history.future.clear();
                    app.follow_file(src, &target, e.stamp.as_ref().map(|s| s.0));
                    if let Some(idx) = app.tracks.iter().position(|t| t.path == *src) {
                        if app.s.search_subfolders && dest.starts_with(&app.folder) {
                            app.tracks[idx].path = target;
                            app.rows_dirty = true;
                        } else {
                            removed.insert(idx);
                        }
                    }
                }
                Err(err) => errors.push(format!("{}: {err}", src.display())),
            }
        }
        app.remove_tracks(&removed);
        app.refresh_tree();
        app.status = trf("Moved {} file(s)", &[&moved]);
        app.notify(&app.status.clone(), !errors.is_empty());
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors.join("\n"))
        }
    }
}

enum Action {
    Scan,
    Select,
    Fix(Field),
    Move(PathBuf),
}
impl Library {
    fn controls(&mut self, ui: &mut Ui) -> bool {
        let old = (
            self.scope,
            self.preset,
            self.required.clone(),
            self.cover,
            self.tolerance,
        );
        let mut start = false;
        ui.horizontal_wrapped(|ui| {
            ui.strong(tr("Scope"));
            for (n, label) in [
                tr("Selection"),
                tr("Current folder"),
                tr("Include subfolders"),
            ]
            .into_iter()
            .enumerate()
            {
                ui.selectable_value(&mut self.scope, n as u8, label);
            }
            if theme::add_primary(ui, tr("Scan")).clicked() {
                start = true;
            }
        });
        if self.duplicates {
            ui.horizontal_wrapped(|ui|{
                ui.label(tr("Duration tolerance (seconds)"));ui.add(egui::DragValue::new(&mut self.tolerance).range(0..=60));
                ui.weak(tr("Suggestions use artist, title and duration. Only byte comparisons confirm identical files."));
            });
        } else {
            ui.horizontal_wrapped(|ui| {
                for (i, name) in [tr("Album"), tr("Single"), tr("Podcast")]
                    .into_iter()
                    .enumerate()
                {
                    if ui.selectable_label(self.preset == i as u8, name).clicked() {
                        self.profile(i as u8);
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                for f in [
                    Field::Title,
                    Field::Artist,
                    Field::Album,
                    Field::Year,
                    Field::Track,
                    Field::AlbumArtist,
                    Field::Genre,
                    Field::ShowTitle,
                    Field::EpisodeNr,
                ] {
                    let mut yes = self.required.contains(&f);
                    if ui.checkbox(&mut yes, tr_any(f.label())).changed() {
                        if yes {
                            self.required.insert(f);
                        } else {
                            self.required.remove(&f);
                        }
                    }
                }
                ui.checkbox(&mut self.cover, tr("Cover Art"));
            });
        }
        if old
            != (
                self.scope,
                self.preset,
                self.required.clone(),
                self.cover,
                self.tolerance,
            )
        {
            self.scanned = false;
            self.destination = None;
        }
        start
    }
    fn draw(&mut self, app: &mut App, ui: &mut Ui) -> Option<Action> {
        if let Some(dir) = self.destination.clone() {
            ui.heading(tr("Confirm move"));
            ui.label(trf(
                "Move {} files to {}? Ctrl+Z cannot undo this.",
                &[&self.moving.len(), &dir.display()],
            ));
            if let Some(i) = self.keep {
                ui.label(trf("Keep: {}", &[&self.entries[i].track.path.display()]));
            }
            egui::ScrollArea::vertical()
                .max_height(300.)
                .show(ui, |ui| {
                    for &i in &self.moving {
                        ui.label(self.entries[i].track.path.display().to_string());
                    }
                });
            if ui.add(theme::danger(ui, tr("Confirm move"))).clicked() {
                return Some(Action::Move(dir));
            }
            if ui.button(tr("Cancel")).clicked() {
                self.destination = None;
            }
            return None;
        }
        if self.controls(ui) {
            return Some(Action::Scan);
        }
        ui.separator();
        if !self.scanned {
            ui.label(tr("Choose the scope and scan. Files will not be modified."));
            return None;
        }
        ui.horizontal_wrapped(|ui| {
            ui.strong(trf(
                "{} files · {} groups",
                &[&self.entries.len(), &self.groups.len()],
            ));
            ui.add(
                egui::TextEdit::singleline(&mut self.filter)
                    .hint_text(tr("Filter groups"))
                    .desired_width(175.),
            );
            if ui.button(tr("Export CSV")).clicked() {
                if let Some(p) = rfd::FileDialog::new()
                    .set_file_name("library.csv")
                    .save_file()
                {
                    if let Err(e) = self.export(&p) {
                        app.dlg.message = Some(e);
                    }
                }
            }
        });
        if !self.errors.is_empty() {
            ui.collapsing(trf("{} warnings", &[&self.errors.len()]), |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("errors")
                    .max_height(100.)
                    .show(ui, |ui| {
                        for err in &self.errors {
                            ui.label(err);
                        }
                    });
            });
        }
        let query = fold(&self.filter);
        let shown: Vec<_> = self
            .groups
            .iter()
            .enumerate()
            .filter(|(_, g)| {
                query.is_empty()
                    || fold(&format!("{} {}", g.issue.label(), g.album)).contains(&query)
            })
            .map(|(i, _)| i)
            .collect();
        if shown.is_empty() {
            ui.label(tr("No matching entries"));
            return None;
        }
        if !shown.contains(&self.group) {
            self.group = shown[0];
            self.reset_group();
        }
        let mut result = None;
        ui.columns(2, |cols| {
            egui::ScrollArea::vertical()
                .id_salt("groups")
                .max_height(340.)
                .show_rows(&mut cols[0], 29., shown.len(), |ui, range| {
                    for pos in range {
                        let i = shown[pos];
                        let g = &self.groups[i];
                        let name = format!("{}  ({}) · {}", g.issue.label(), g.ids.len(), g.album);
                        if ui
                            .add_sized(
                                [ui.available_width(), 29.],
                                egui::Button::selectable(i == self.group, &name).truncate(),
                            )
                            .on_hover_text(name)
                            .clicked()
                        {
                            self.group = i;
                            self.reset_group();
                            let ids = self.attach(app, &self.groups[i].ids);
                            app.select_library_files(&ids);
                        }
                    }
                });
            let g = &self.groups[self.group];
            let ui = &mut cols[1];
            ui.strong(g.issue.label());
            ui.label(&g.album);
            if matches!(g.issue, Issue::Gap(..)) {
                ui.weak(tr("Check the sequence. No track will be created."));
            }
            egui::ScrollArea::vertical()
                .id_salt(("members", self.group))
                .max_height(280.)
                .show_rows(ui, 85., g.ids.len(), |ui, range| {
                    for pos in range {
                        let i = g.ids[pos];
                        let e = &self.entries[i];
                        let t = &e.track;
                        ui.push_id(i, |ui| {
                            ui.add(egui::Label::new(t.path.display().to_string()).truncate())
                                .on_hover_text(t.path.display().to_string());
                            if let Some(err) = &t.error {
                                ui.colored_label(theme::pal(ui).err, err);
                            } else {
                                let count = [
                                    Field::Title,
                                    Field::Artist,
                                    Field::Album,
                                    Field::Year,
                                    Field::Track,
                                ]
                                .iter()
                                .filter(|&&f| !t.get(f).is_empty())
                                .count();
                                ui.small(format!(
                                    "{} · {} kbps · {} · {}",
                                    t.file_type,
                                    t.bitrate,
                                    t.play_time(),
                                    trf("{}/5 tags · {} images", &[&count, &t.cover.count])
                                ));
                            }
                            ui.horizontal_wrapped(|ui| {
                                if ui.small_button(tr("Play")).clicked() {
                                    app.play_path(&t.path);
                                }
                                if g.issue.duplicate() {
                                    if ui.radio(self.keep == Some(i), tr("Keep")).clicked() {
                                        self.keep = Some(i);
                                        self.moving.remove(&i);
                                    }
                                    let mut mv = self.moving.contains(&i);
                                    if ui
                                        .add_enabled(
                                            self.keep != Some(i) && !e.linked,
                                            egui::Checkbox::new(&mut mv, tr("Move")),
                                        )
                                        .changed()
                                    {
                                        if mv {
                                            self.moving.insert(i);
                                        } else {
                                            self.moving.remove(&i);
                                        }
                                    }
                                    if e.linked {
                                        ui.colored_label(theme::pal(ui).warn, tr("Hard link"));
                                    }
                                }
                            });
                            ui.separator();
                        });
                    }
                });
        });
        ui.separator();
        let g = &self.groups[self.group];
        ui.horizontal_wrapped(|ui| {
            if ui.button(tr("Select in file list")).clicked() {
                result = Some(Action::Select);
            }
            if let Issue::Missing(f) = g.issue {
                ui.label(tr_any(f.label()));
                ui.text_edit_singleline(&mut self.replacement);
                if ui
                    .add_enabled(
                        !self.replacement.trim().is_empty(),
                        theme::primary(ui, tr("Review changes")),
                    )
                    .clicked()
                {
                    result = Some(Action::Fix(f));
                }
            }
            if g.issue.duplicate() {
                if ui
                    .add_enabled(
                        self.keep.is_some() && !self.moving.is_empty(),
                        theme::primary(ui, tr("Move selected copies")),
                    )
                    .clicked()
                {
                    self.destination = rfd::FileDialog::new().pick_folder();
                }
                ui.weak(tr("Choose a file to keep"));
            }
        });
        result
    }
}
impl App {
    pub fn stage_two_sample(&mut self, mode: &str) {
        if mode == "review" {
            let edits = self
                .tracks
                .iter()
                .take(4)
                .enumerate()
                .map(|(i, t)| {
                    (
                        i,
                        BTreeMap::from([
                            (Field::Album, format!("{} (Deluxe)", t.get(Field::Album))),
                            (Field::Year, "2026".into()),
                            (Field::Genre, String::new()),
                        ]),
                    )
                })
                .collect();
            self.prepare_review(edits, Default::default(), vec![]);
        } else if matches!(mode, "library" | "duplicates") {
            let mut lib = Library::new(mode == "duplicates");
            lib.entries = self
                .tracks
                .iter()
                .cloned()
                .map(|track| Entry {
                    track,
                    ..Default::default()
                })
                .collect();
            if lib.duplicates && lib.entries.len() >= 2 {
                let mut copy = lib.entries[0].track.clone();
                copy.path = copy.folder().join("Archive").join("Northern Lights.flac");
                copy.file_type = "FLAC".into();
                copy.bitrate = 948;
                lib.entries.insert(
                    1,
                    Entry {
                        track: copy,
                        ..Default::default()
                    },
                );
                lib.groups.push(Group {
                    issue: Issue::Possible,
                    album: "Aurora Field · Northern Lights".into(),
                    ids: vec![0, 1],
                });
            } else {
                lib.quality();
            }
            lib.scanned = true;
            self.library = Some(lib);
        }
    }
    pub fn open_library(&mut self, duplicates: bool) {
        if self.loading.is_some() {
            return;
        }
        if self.inspector_has_edits() {
            self.dlg.message = Some(tr("Save or discard pending edits before scanning.").into());
            return;
        }
        self.library = Some(Library::new(duplicates));
    }
    fn select_library_files(&mut self, ids: &[usize]) {
        self.show_all();
        self.s.mode_filter = 0;
        self.highlighted = ids.iter().copied().collect();
        self.focus = ids.first().copied();
        self.anchor = self.focus;
        for &i in ids {
            self.collapsed.remove(&self.tracks[i].folder());
        }
        self.scroll_to_focus = true;
        self.rows_dirty = true;
    }
    pub fn library_window(&mut self, ctx: &egui::Context) {
        let Some(mut lib) = self.library.take() else {
            return;
        };
        let mut open = true;
        let mut action = None;
        egui::Window::new(if lib.duplicates {
            tr("Find duplicates")
        } else {
            tr("Check library")
        })
        .open(&mut open)
        .default_size([970., 620.])
        .min_width(700.)
        .vscroll(true)
        .show(ctx, |ui| {
            if self.dlg.message.is_some() {
                ui.disable();
            }
            action = lib.draw(self, ui);
        });
        if !open {
            return;
        }
        match action {
            Some(Action::Scan) => {
                self.file_job = Some(Box::new(move |app| {
                    lib.scan(app);
                    app.library = Some(lib);
                }))
            }
            Some(Action::Select) => {
                let ids = lib.attach(self, &lib.groups[lib.group].ids);
                self.select_library_files(&ids);
            }
            Some(Action::Fix(f)) => {
                let group = &lib.groups[lib.group];
                let ids = lib.attach(self, &group.ids);
                self.select_library_files(&ids);
                self.file_job = Some(Box::new(move |app| {
                    let mut edits = vec![];
                    let mut warnings = vec![];
                    for (idx, &n) in ids.iter().zip(&lib.groups[lib.group].ids) {
                        let e = &lib.entries[n];
                        if e.stamp.is_none() || version(&e.track.path) != e.stamp {
                            warnings.push(format!(
                                "{}: {}",
                                e.track.file_name(),
                                tr("File changed since review. Compare again.")
                            ));
                            continue;
                        }
                        app.tracks[*idx] = e.track.clone();
                        edits.push((
                            *idx,
                            BTreeMap::from([(f, lib.replacement.trim().to_owned())]),
                        ));
                    }
                    app.prepare_review(edits, Default::default(), warnings);
                    app.library = Some(lib);
                }));
            }
            Some(Action::Move(dest)) => {
                self.file_job = Some(Box::new(move |app| {
                    if let Err(err) = lib.relocate(app, &dest) {
                        app.dlg.message = Some(err);
                    }
                    lib.destination = None;
                    lib.entries.clear();
                    lib.groups.clear();
                    lib.scanned = false;
                    app.status
                        .push_str(&format!(" · {}", tr("Scan again to refresh matches.")));
                    app.library = Some(lib);
                }))
            }
            None => self.library = Some(lib),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn app(root: &Path) -> App {
        let mut a = App::new(None, Some("unused.png".into()));
        a.s = Default::default();
        a.tracks.clear();
        a.focus = None;
        a.highlighted.clear();
        a.folder = root.into();
        a.rows_dirty = true;
        a
    }
    fn sample(path: &Path) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, include_bytes!("../tests/fixtures/silence.mp3")).unwrap();
    }
    fn entry(artist: &str, title: &str, no: &str, disc: &str) -> Entry {
        let mut t = Track {
            readable: true,
            seconds: 200,
            path: format!("mix/{title}.mp3").into(),
            ..Default::default()
        };
        for (f, v) in [
            (Field::Title, title),
            (Field::Artist, artist),
            (Field::Track, no),
            (Field::Disc, disc),
            (Field::Album, "Tuyển tập"),
            (Field::Compilation, "1"),
        ] {
            t.set(f, v.to_string());
        }
        Entry {
            track: t,
            ..Default::default()
        }
    }
    #[test]
    fn album_disc_numbers_and_profiles() {
        let mut lib = Library::new(false);
        lib.entries = vec![
            entry("A", "one", "01/3", "1/2"),
            entry("B", "three", "3/3", "1/2"),
            entry("C", "first", "1", "2/2"),
            Entry::default(),
        ];
        lib.quality();
        assert_eq!(
            lib.groups
                .iter()
                .filter(|g| g.issue == Issue::Gap(2, 2))
                .count(),
            1
        );
        assert!(!lib
            .groups
            .iter()
            .any(|g| matches!(g.issue, Issue::Repeated(_))));
        assert_eq!(lib.groups.iter().filter(|g| g.ids.contains(&3)).count(), 1);
        lib.entries.push(entry("D", "again", "01", "2"));
        lib.quality();
        assert_eq!(
            lib.groups
                .iter()
                .find(|g| g.issue == Issue::Repeated(1))
                .unwrap()
                .ids,
            vec![2, 4]
        );
        lib.profile(2);
        lib.quality();
        assert!(lib
            .groups
            .iter()
            .any(|g| g.issue == Issue::Missing(Field::EpisodeNr)));
        assert!(!lib.groups.iter().any(|g| matches!(g.issue, Issue::Gap(..))));
        lib.profile(1);
        lib.cover = false;
        lib.quality();
        assert_eq!(lib.groups.len(), 1);
    }
    #[test]
    fn exact_hardlinks_and_no_clobber() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let p = root.join("a.mp3");
        let copy = root.join("b.mp3");
        sample(&p);
        sample(&copy);
        fs::hard_link(&p, root.join("c.mp3")).unwrap();
        let mut different = fs::read(&copy).unwrap();
        different[0] ^= 1;
        fs::write(root.join("other.mp3"), different).unwrap();
        let mut a = app(root);
        let mut lib = Library::new(true);
        lib.scan(&a);
        assert_eq!(lib.groups[0].issue, Issue::Exact);
        assert_eq!(lib.groups[0].ids, vec![0, 1, 2]);
        assert!(lib.entries[0].linked && lib.entries[2].linked && !lib.entries[1].linked);
        let dest = root.join("quarantine");
        fs::create_dir(&dest).unwrap();
        let taken = dest.join("b.mp3");
        fs::write(&taken, b"keep").unwrap();
        lib.moving.insert(1);
        assert!(lib.relocate(&mut a, &dest).is_err());
        lib.keep = Some(0);
        assert!(lib.relocate(&mut a, &dest).is_err());
        assert_eq!(fs::read(&taken).unwrap(), b"keep");
        assert!(copy.exists());
        fs::remove_file(&taken).unwrap();
        lib.relocate(&mut a, &dest).unwrap();
        assert!(p.exists() && !copy.exists());
        assert_eq!(fs::read(&p).unwrap(), fs::read(&taken).unwrap());
    }
    #[test]
    fn hint_never_claims_identical_audio() {
        let tmp = tempfile::tempdir().unwrap();
        let mut lib = Library::new(true);
        lib.entries = vec![
            entry("Ca sĩ", "Bài hát", "1", "1"),
            entry("CA SI", "Bai  Hat", "1", "1"),
            entry("Ca sĩ", "Bài hát (Live)", "1", "1"),
            entry("Ca sĩ", "Bài hát Remix", "1", "1"),
            entry("Other", "Bài hát", "1", "1"),
        ];
        lib.entries[1].track.file_type = "FLAC".into();
        lib.entries[1].track.seconds += 2;
        lib.find_duplicates(&app(tmp.path()));
        assert_eq!(lib.groups.len(), 1);
        assert_eq!(lib.groups[0].issue, Issue::Possible);
        assert_eq!(lib.groups[0].ids, vec![0, 1]);
        lib.tolerance = 1;
        lib.find_duplicates(&app(tmp.path()));
        assert!(lib.groups.is_empty());
    }
    #[test]
    fn scope_scan_export_and_repair() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let p = root.join("Nhạc.mp3");
        sample(&p);
        sample(&root.join("sub/song.mp3"));
        let before = fs::read(&p).unwrap();
        let mut a = app(root);
        let mut lib = Library::new(false);
        lib.required = BTreeSet::from([Field::ShowTitle]);
        lib.cover = false;
        lib.scan(&a);
        assert_eq!(lib.entries.len(), 1);
        lib.scope = 2;
        lib.scan(&a);
        assert_eq!(lib.entries.len(), 2);
        let report = root.join("audit.csv");
        lib.export(&report).unwrap();
        let data = fs::read_to_string(report).unwrap();
        assert!(data.starts_with('\u{feff}') && data.contains("Nhạc.mp3"));
        assert_eq!(fs::read(&p).unwrap(), before);
        let idx = lib.attach(&mut a, &[0])[0];
        a.select_library_files(&[idx]);
        a.rebuild_rows();
        lib.scope = 0;
        lib.scan(&a);
        assert_eq!(lib.entries.len(), 1);
        lib.required = BTreeSet::from([Field::Year]);
        lib.entries[0].track.set(Field::Year, String::new());
        lib.quality();
        a.library = Some(lib);
        a.prepare_review(
            vec![(idx, BTreeMap::from([(Field::Year, "2025".into())]))],
            Default::default(),
            vec![],
        );
        let plan = a.review.take().unwrap();
        a.apply_plan(plan);
        assert_eq!(track::read_track(&p).get(Field::Year), "2025");
        assert!(a.library.unwrap().groups.is_empty());
    }
}
