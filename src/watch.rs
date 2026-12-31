//! Periodic snapshots also cover missed events and network drives.
use crate::{
    app::{collect_files, App},
    i18n::tr,
    review::version,
    track::{self, Track},
};
use eframe::egui::Context;
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    time::{Duration, Instant},
};

#[derive(Default)]
pub struct Watch {
    due: Option<Instant>,
    cancel: Option<Arc<AtomicBool>>,
    snapshot: Option<(u64, Arc<Vec<(PathBuf, Option<crate::review::Version>)>>)>,
    pending: Option<(
        PathBuf,
        bool,
        u64,
        mpsc::Receiver<Result<Vec<Entry>, String>>,
    )>,
}
impl Drop for Watch {
    fn drop(&mut self) {
        if let Some(flag) = &self.cancel {
            flag.store(true, Ordering::Relaxed);
        }
    }
}
enum Entry {
    Keep(usize),
    Read(Box<Track>),
}

impl App {
    pub fn poll_watch(&mut self, ctx: &Context) {
        if !self.s.watch_folder
            || self.folder.as_os_str().is_empty()
            || self.playlist.is_some()
            || self.screenshot.is_some()
            || self.loading.is_some()
        {
            self.watch = Watch::default();
            return;
        }
        let delay = Duration::from_secs(2);
        if self.any_dialog()
            || (self.s.mode == crate::ui_modes::Mode::Album && self.dlg.web.is_some())
            || self.file_job.is_some()
        {
            ctx.request_repaint_after(delay);
            return;
        }
        if let Some((folder, recursive, rev, rx)) = &self.watch.pending {
            ctx.request_repaint_after(Duration::from_millis(250));
            if *folder != self.folder
                || *recursive != self.s.search_subfolders
                || *rev != self.data_rev
                || self.rows_dirty
            {
                if let Some(flag) = &self.watch.cancel {
                    flag.store(true, Ordering::Relaxed);
                }
                self.watch.pending = None;
                return;
            }
            let result = rx.try_recv();
            if matches!(result, Err(mpsc::TryRecvError::Empty)) {
                return;
            }
            self.watch.pending = None;
            self.watch.due = Some(Instant::now() + delay);
            match result {
                Ok(Ok(rows))
                    if rows.len() != self.tracks.len()
                        || rows.iter().any(|r| matches!(r, Entry::Read(_))) =>
                {
                    if !self.insp.dirty.is_empty() {
                        self.status =
                            tr("Folder changed. Save or discard pending edits to refresh.").into();
                        return;
                    }
                    self.merge_snapshot(rows);
                }
                Ok(Err(e)) => self.status = e,
                _ => {}
            }
            return;
        }
        if let Some(due) = self.watch.due {
            if due > Instant::now() {
                ctx.request_repaint_after(due.saturating_duration_since(Instant::now()));
                return;
            }
        }
        let dir = self.folder.clone();
        let recursive = self.s.search_subfolders;
        // Reuse paths on unchanged polls. The worker borrows keys from this snapshot.
        let old = match &self.watch.snapshot {
            Some((rev, rows)) if *rev == self.data_rev && !self.rows_dirty => rows.clone(),
            _ => {
                let rows = Arc::new(
                    self.tracks
                        .iter()
                        .map(|t| (t.path.clone(), t.version.clone()))
                        .collect::<Vec<_>>(),
                );
                self.watch.snapshot = Some((self.data_rev, rows.clone()));
                rows
            }
        };
        let (tx, rx) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        self.watch.cancel = Some(cancel.clone());
        self.watch.pending = Some((dir.clone(), recursive, self.data_rev, rx));
        ctx.request_repaint_after(Duration::from_millis(250));
        std::thread::spawn(move || {
            let old: HashMap<_, _> = old
                .iter()
                .enumerate()
                .map(|(i, (p, v))| (p.as_path(), (i, v)))
                .collect();
            if let Err(e) = std::fs::read_dir(&dir) {
                let _ = tx.send(Err(e.to_string()));
                return;
            }
            let mut files = vec![];
            collect_files(&dir, recursive, &mut files, &cancel, &mut |_, _| {});
            if cancel.load(Ordering::Relaxed) {
                return;
            }
            files.sort_by_cached_key(|p| p.to_string_lossy().to_lowercase());
            let rows = files
                .into_iter()
                .take_while(|_| !cancel.load(Ordering::Relaxed))
                .filter(|p| {
                    !p.file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .starts_with(".tagrename-")
                })
                .map(|p| {
                    if let Some((i, v)) = old.get(p.as_path()) {
                        if v.is_some() && version(&p).as_ref() == v.as_ref() {
                            return Entry::Keep(*i);
                        }
                    }
                    Entry::Read(Box::new(track::read_track(&p)))
                })
                .collect();
            let _ = tx.send(Ok(rows));
        });
    }
    fn merge_snapshot(&mut self, rows: Vec<Entry>) {
        self.close_index_dialogs();
        let mut ids = HashMap::new();
        for (i, t) in self.tracks.iter().enumerate() {
            if let Some(v) = &t.version {
                ids.entry(v.0).and_modify(|x| *x = None).or_insert(Some(i));
            }
        }
        let mut map = HashMap::new();
        let mut tracks = Vec::new();
        for row in rows {
            let (old, t) = match row {
                Entry::Keep(i) => (Some(i), std::mem::take(&mut self.tracks[i])),
                Entry::Read(t) => (
                    t.version
                        .as_ref()
                        .and_then(|v| ids.get(&v.0).copied().flatten()),
                    *t,
                ),
            };
            if let Some(i) = old {
                let from = self.tracks[i].path.clone();
                if !from.as_os_str().is_empty() && from != t.path {
                    self.follow_file(&from, &t.path, t.version.as_ref().map(|v| v.0));
                }
                map.insert(i, tracks.len());
            }
            tracks.push(t)
        }
        self.highlighted = self
            .highlighted
            .iter()
            .filter_map(|i| map.get(i).copied())
            .collect();
        self.hidden = self
            .hidden
            .iter()
            .filter_map(|i| map.get(i).copied())
            .collect();
        self.focus = self.focus.and_then(|i| map.get(&i).copied());
        self.anchor = self.anchor.and_then(|i| map.get(&i).copied());
        if let Some(order) = self.manual_order.take() {
            let mut updated: Vec<_> = order.iter().filter_map(|i| map.get(i).copied()).collect();
            let existing: std::collections::HashSet<_> = updated.iter().copied().collect();
            updated.extend((0..tracks.len()).filter(|i| !existing.contains(i)));
            self.manual_order = Some(updated);
        }
        self.file_cover.key.clear();
        self.folder_cover.key.clear();
        self.tracks = tracks;
        self.rows_dirty = true;
        self.refresh_tree();
        self.status = tr("Folder refreshed").into();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::regression::{app_for, fixture};
    #[test]
    fn external_changes_preserve_selection_and_drafts() {
        let tmp = tempfile::tempdir().unwrap();
        let src = fixture(tmp.path(), "a", "mp3");
        let mut app = app_for(std::slice::from_ref(&src));
        app.folder = tmp.path().into();
        app.s.watch_folder = true;
        let sample = app.screenshot.take();
        app.highlighted.insert(0);
        app.focus = Some(0);
        let dest = tmp.path().join("z.mp3");
        std::fs::rename(&src, &dest).unwrap();
        fixture(tmp.path(), "b", "mp3");
        let scan = |app: &mut App| {
            app.watch.due = None;
            let ctx = Context::default();
            app.poll_watch(&ctx);
            for _ in 0..200 {
                if app.watch.pending.is_none() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(10));
                app.poll_watch(&ctx)
            }
            panic!("watch timeout");
        };
        app.insp.dirty.insert(crate::fields::Field::Title);
        scan(&mut app);
        assert_eq!(app.tracks.len(), 1);
        assert!(!app.insp.dirty.is_empty());
        app.insp.clear();
        scan(&mut app);
        assert_eq!(app.focus, Some(1));
        assert!(app.highlighted.contains(&1));
        assert_eq!(app.tracks[1].path, dest);
        app.screenshot = sample;
        for i in 0..2 {
            app.save_changes(
                i,
                std::collections::BTreeMap::from([(
                    crate::fields::Field::Title,
                    format!("Nhạc {i}"),
                )]),
            )
            .unwrap();
        }
        app.screenshot = None;
        fixture(tmp.path(), ".tagrename-temp", "mp3");
        app.rebuild_rows();
        scan(&mut app);
        assert!(!app.rows_dirty);
        std::fs::remove_file(dest).unwrap();
        scan(&mut app);
        assert_eq!(app.tracks.len(), 1);
        assert!(app.highlighted.is_empty());
        assert_eq!(app.focus, None);
    }
}
