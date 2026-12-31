//! Reversible file actions. A successful replay produces its inverse.
use crate::{
    app::App,
    fields::Field,
    file_ops::{self, file_id, FileId},
    i18n::{tr, trf},
    track,
};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

pub type Values = BTreeMap<Field, String>;

pub enum Change {
    Tags { expected: Values, restore: Values },
    Rename(PathBuf),
    /// A folder; everything inside moves with it.
    Folder(PathBuf),
}

pub struct Item {
    pub path: PathBuf,
    pub id: Option<FileId>,
    pub change: Change,
}

#[derive(Default)]
pub struct Batch {
    pub key: u128,
    pub items: Vec<Item>,
    dirs: Vec<PathBuf>,
    index: std::collections::HashMap<PathBuf, Vec<usize>>,
}
impl Batch {
    fn push(&mut self, item: Item) {
        self.index
            .entry(item.path.clone())
            .or_default()
            .push(self.items.len());
        self.items.push(item);
    }
    /// Files, not steps: trading names takes one more step through a temporary name.
    fn count(&self) -> usize {
        self.items.iter().filter(|i| !matches!(&i.change, Change::Rename(p) if file_ops::is_temp(p))).count()
    }
    /// A folder was renamed: follow it.
    fn folder(&mut self, old: &Path, new: &Path) {
        let update = |p: &mut PathBuf| {
            if let Some(q) = crate::nav::rebase(p, old, new) {
                *p = q;
            }
        };
        self.dirs.iter_mut().for_each(update);
        for item in &mut self.items {
            update(&mut item.path);
            match &mut item.change {
                // The other name of the folder itself is a name to go back to, not a place inside it.
                Change::Rename(other) | Change::Folder(other) if other != old => update(other),
                _ => {}
            }
        }
        self.reindex();
    }
    fn reindex(&mut self) {
        self.index.clear();
        for (i, item) in self.items.iter().enumerate() {
            self.index.entry(item.path.clone()).or_default().push(i);
        }
    }
}

#[derive(Default)]
pub struct History {
    pub past: Vec<Batch>,
    pub future: Vec<Batch>,
}

impl History {
    pub fn record(&mut self, key: u128, item: Item, dirs: Vec<PathBuf>) {
        self.future.clear();
        let tags = matches!(item.change, Change::Tags { .. });
        if self.past.last().is_none_or(|g| {
            g.key != key || matches!(g.items[0].change, Change::Tags { .. }) != tags
        }) {
            self.past.push(Batch {
                key,
                ..Default::default()
            });
            if self.past.len() > 30 {
                self.past.remove(0);
            }
        }
        let last = self.past.last_mut().unwrap();
        last.push(item);
        last.dirs.extend(dirs);
    }
    pub fn follow(&mut self, from: &Path, to: &Path, previous: Option<FileId>) {
        if previous.is_none() {
            return;
        }
        let mut current = None;
        for b in self.past.iter_mut().chain(&mut self.future) {
            let Some(indices) = b.index.remove(from) else {
                continue;
            };
            let current = *current.get_or_insert_with(|| file_id(to).ok());
            for i in indices {
                let item = &mut b.items[i];
                if item.id == previous && item.path == from {
                    item.id = current;
                    if from != to {
                        item.path = to.to_owned();
                    }
                }
                b.index.entry(item.path.clone()).or_default().push(i);
            }
        }
    }
    pub fn forget(&mut self, path: &Path) {
        for stack in [&mut self.past, &mut self.future] {
            for batch in stack.iter_mut() {
                if batch.index.contains_key(path) {
                    batch.items.retain(|item| item.path != path);
                    batch.reindex();
                }
            }
            stack.retain(|b| !b.items.is_empty());
        }
    }
    pub fn folder(&mut self, old: &Path, new: &Path) {
        for b in self.past.iter_mut().chain(&mut self.future) {
            b.folder(old, new);
        }
    }
}

impl App {
    pub fn can_undo(&self) -> bool {
        !self.history.past.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.history.future.is_empty()
    }
    pub fn undo_label(&self, redo: bool) -> String {
        let stack = if redo {
            &self.history.future
        } else {
            &self.history.past
        };
        let label = if redo { tr("Redo") } else { tr("Undo") };
        let Some(last) = stack.last() else {
            return label.into();
        };
        let kind = match last.items[0].change {
            Change::Rename(_) => tr("Rename"),
            Change::Folder(_) => tr("Rename Folder"),
            Change::Tags { .. } => tr("Tags"),
        };
        format!("{label} · {kind} ({})", last.count())
    }
    pub fn queue_history(&mut self, redo: bool) {
        if redo && self.can_redo() || !redo && self.can_undo() {
            self.file_job = Some(Box::new(move |app| {
                if redo {
                    app.redo_last()
                } else {
                    app.undo_last()
                }
            }));
        }
    }
    pub fn undo_last(&mut self) {
        self.replay(false)
    }
    pub fn redo_last(&mut self) {
        self.replay(true)
    }

    fn replay(&mut self, redo: bool) {
        let title = self.undo_label(redo);
        let stack = if redo {
            &mut self.history.future
        } else {
            &mut self.history.past
        };
        let Some(mut batch) = stack.pop() else { return };
        let mut inverse = Batch {
            key: batch.key,
            ..Default::default()
        };
        let mut failures = Vec::new();
        let mut errors = vec![];
        self.progress_init(title.clone(), "", batch.items.len());
        // A file waits under a temporary name: finish its ring before stopping.
        let mut parked = false;
        while let Some(mut item) = batch.items.pop() {
            if self.progress_cancelled() && !parked {
                self.note_event(
                    if redo { "redo" } else { "undo" },
                    &item.path,
                    "cancelled",
                    "",
                );
                self.progress_result(None);
                failures.push(item);
                continue;
            }
            self.progress_file(item.path.display().to_string());
            let old = item.path.clone();
            let old_id = item.id;
            let result = self.play_one(&mut item, &mut inverse.dirs, redo);
            self.progress_result(Some(result.is_ok()));
            match result {
                Ok(()) => {
                    parked = matches!(item.change, Change::Rename(_)) && (file_ops::is_temp(&item.path) || parked && !file_ops::is_temp(&old));
                    if matches!(item.change, Change::Folder(_)) {
                        batch.folder(&old, &item.path);
                        inverse.folder(&old, &item.path);
                        self.follow_folder(&old, &item.path);
                    }
                    // Multiple writes to the same track can belong to one command.
                    let indices = batch.index.remove(&old).unwrap_or_default();
                    for i in indices {
                        let Some(other) = batch.items.get_mut(i) else {
                            continue;
                        };
                        if other.id == old_id && other.path == old {
                            other.path = item.path.clone();
                            other.id = item.id;
                        }
                        batch.index.entry(other.path.clone()).or_default().push(i);
                    }
                    inverse.push(item);
                }
                Err(e) => {
                    errors.push(format!("{}: {e}", old.display()));
                    failures.push(item);
                }
            }
        }
        for dir in batch.dirs.iter().rev() {
            let _ = std::fs::remove_dir(dir);
        }
        let n = inverse.count();
        let (src, dst) = if redo {
            (&mut self.history.future, &mut self.history.past)
        } else {
            (&mut self.history.past, &mut self.history.future)
        };
        if !failures.is_empty() {
            failures.reverse();
            batch.items = failures;
            batch.reindex();
            batch.dirs.retain(|d| d.is_dir());
            src.push(batch);
        }
        if !inverse.items.is_empty() {
            if let Some(last) = dst.last_mut().filter(|b| b.key == inverse.key) {
                for item in inverse.items {
                    last.push(item);
                }
                last.dirs.extend(inverse.dirs);
            } else {
                dst.push(inverse);
                if dst.len() > 30 {
                    dst.remove(0);
                }
            }
        }
        self.rows_dirty = true;
        self.status = format!(
            "{title} · {}",
            trf("{} successful, {} failed", &[&n, &errors.len()])
        );
        if !errors.is_empty() {
            self.dlg.message = Some(errors.join("\n"));
        }
    }

    fn play_one(
        &mut self,
        item: &mut Item,
        dirs: &mut Vec<PathBuf>,
        redo: bool,
    ) -> Result<(), String> {
        let op = if redo { "redo" } else { "undo" };
        let path = &item.path;
        let id = item.id;
        match &mut item.change {
            Change::Tags { expected, restore } => {
                let opts = self.s.save_opts();
                self.guarded_edit(path, op, |stage| {
                    file_ops::verify(path, id)?;
                    let current = track::read_track(stage);
                    if !current.readable || expected.iter().any(|(f, v)| current.get(*f) != v) {
                        return Err(tr("Tags changed outside the application. Skipped.").into());
                    }
                    track::write_fields(stage, restore, &opts)
                })?;
                let saved = track::read_track(path);
                let next = restore
                    .keys()
                    .map(|f| (*f, saved.get(*f).to_owned()))
                    .collect();
                *restore = std::mem::replace(expected, next);
                item.id = file_id(path).ok();
                if let Some(i) = self.tracks.iter().position(|t| t.path == *path) {
                    self.refresh_track(i);
                }
            }
            Change::Folder(target) => {
                let result = file_ops::verify(path, id).and_then(|_| file_ops::rename_new(path, target).map_err(|e| e.to_string()));
                self.note_result(op, path, &result);
                result?;
                item.id = file_id(target).ok();
                std::mem::swap(&mut item.path, target);
            }
            Change::Rename(target) => {
                let mut created = vec![];
                let result = (|| {
                    file_ops::verify(path, id)?;
                    if let Some(dir) = target.parent() {
                        file_ops::create_parents(dir, &mut created).map_err(|e| e.to_string())?;
                    }
                    file_ops::move_new(path, target).map_err(|e| e.to_string())
                })();
                self.note_result(op, path, &result);
                if let Err(e) = result {
                    for d in created.iter().rev() {
                        let _ = std::fs::remove_dir(d);
                    }
                    return Err(e);
                }
                dirs.extend(created);
                self.follow_file(path, target, id);
                if let Some(t) = self.tracks.iter_mut().find(|t| t.path == *path) {
                    t.path = target.clone();
                }
                item.id = file_id(target).ok();
                std::mem::swap(&mut item.path, target);
            }
        }
        Ok(())
    }
}
