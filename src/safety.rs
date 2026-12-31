//! Versioned backup manifests and an independent per-file operation journal.
use crate::{
    app::App,
    file_ops::{self, file_id, FileId},
    history::Values,
    i18n::tr,
    settings::{self, Settings},
};
use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

pub fn now() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}
pub fn digest(path: &Path) -> io::Result<String> {
    let mut hash = blake3::Hasher::new();
    io::copy(&mut fs::File::open(path)?, &mut hash)?;
    Ok(hash.finalize().to_hex().to_string())
}
pub fn root(s: &Settings, backup: bool) -> PathBuf {
    let base = if s.backup_dir.trim().is_empty() {
        settings::path().with_file_name("Safety")
    } else {
        PathBuf::from(&s.backup_dir)
    };
    base.join(if backup { "backups-v1" } else { "journal-v1" })
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Record {
    pub version: u8,
    pub stamp: u64,
    pub batch: String,
    pub key: String,
    pub path: PathBuf,
    pub action: String,
    pub state: String,
    pub error: String,
    #[serde(default)]
    pub destination: Option<PathBuf>,
    pub bytes: u64,
    pub hash: String,
}
impl Record {
    fn write(&self, dir: &Path) -> io::Result<()> {
        fs::create_dir_all(dir)?;
        let tmp = tempfile::NamedTempFile::new_in(dir)?;
        serde_json::to_writer(tmp.as_file(), self)?;
        tmp.as_file().sync_all()?;
        tmp.persist(dir.join(format!("{}.json", self.key)))?;
        Ok(())
    }
    pub fn data(&self, dir: &Path) -> PathBuf {
        dir.join(format!("{}.bin", self.key))
    }
    pub fn checked_copy(&self, dir: &Path) -> Result<tempfile::TempPath, String> {
        let ext = self.path.extension().and_then(|e| e.to_str()).unwrap_or("");
        if !crate::track::MUSIC_EXTENSIONS
            .iter()
            .any(|e| e.eq_ignore_ascii_case(ext))
        {
            return Err(tr("Unsupported backup format").into());
        }
        let tmp = tempfile::Builder::new()
            .suffix(&format!(".{ext}"))
            .tempfile()
            .map_err(err)?
            .into_temp_path();
        fs::copy(self.data(dir), &tmp).map_err(err)?;
        if digest(&tmp).map_err(err)? != self.hash {
            return Err(tr("Backup integrity check failed").into());
        }
        Ok(tmp)
    }
}

fn err(e: io::Error) -> String {
    e.to_string()
}
pub fn records(dir: &Path) -> io::Result<Vec<Record>> {
    let mut rows = vec![];
    if !dir.try_exists()? {
        return Ok(rows);
    }
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let p = entry.path();
        if p.extension().is_none_or(|e| e != "json") || !entry.file_type()?.is_file() {
            continue;
        }
        let Ok(r) = serde_json::from_reader::<_, Record>(fs::File::open(&p)?) else {
            continue;
        };
        if r.version == 1
            && r.key.len() == 32
            && r.key.bytes().all(|c| c.is_ascii_hexdigit())
            && p.file_stem() == Some(r.key.as_ref())
        {
            rows.push(r);
        }
    }
    rows.sort_by_key(|r| std::cmp::Reverse(r.stamp));
    Ok(rows)
}

pub struct Retry {
    pub path: PathBuf,
    pub id: Option<FileId>,
    pub fields: Values,
    pub expected: Values,
}

pub struct Safety {
    pub session: u64,
    pub active: Option<u128>,
    pub dialog: Option<crate::ui_safety::Browser>,
    pub retries: std::collections::HashMap<String, Retry>,
    pub last_key: String,
    usage: Option<(PathBuf, u64)>,
    pub warning: Option<String>,
}
impl Default for Safety {
    fn default() -> Self {
        Self {
            session: rand::random(),
            active: None,
            dialog: None,
            retries: Default::default(),
            last_key: String::new(),
            usage: None,
            warning: None,
        }
    }
}

impl App {
    pub fn batch_key(&self) -> u128 {
        self.safety
            .active
            .unwrap_or((self.safety.session as u128) << 64 | self.frame_no as u128)
    }
    pub fn batch_name(&self) -> String {
        format!("{:032x}", self.batch_key())
    }
    pub(crate) fn record(&self, op: &str, path: &Path) -> Record {
        Record {
            version: 1,
            stamp: now() as u64,
            batch: self.batch_name(),
            key: format!("{:032x}", rand::random::<u128>()),
            path: path.to_owned(),
            action: op.into(),
            state: "running".into(),
            error: String::new(),
            destination: None,
            bytes: 0,
            hash: String::new(),
        }
    }
    fn journal(&mut self, r: &Record) {
        if self.screenshot.is_some() {
            return;
        }
        if let Err(e) = r.write(&root(&self.s, false)) {
            self.safety.warning = Some(format!("{}: {e}", tr("Operation log")));
        }
    }
    pub fn cancel_item(&mut self, i: usize, op: &str) -> bool {
        if !self.progress_cancelled() {
            return false;
        }
        if let Some(t) = self.tracks.get(i) {
            self.note_event(op, &t.path.clone(), "cancelled", "");
        }
        self.progress_result(None);
        true
    }
    pub fn note_event(&mut self, op: &str, path: &Path, state: &str, error: &str) {
        let mut r = self.record(op, path);
        r.state = state.into();
        r.error = error.into();
        self.journal(&r);
    }
    pub fn logged<T, E: ToString>(
        &mut self,
        op: &str,
        src: &Path,
        dest: Option<&Path>,
        run: impl FnOnce() -> Result<T, E>,
    ) -> Result<T, E> {
        let mut r = self.record(op, src);
        r.destination = dest.map(Path::to_owned);
        self.journal(&r);
        let result = run();
        match &result {
            Ok(_) => r.state = "ok".into(),
            Err(e) => {
                r.state = "error".into();
                r.error = e.to_string();
            }
        }
        self.journal(&r);
        result
    }
    pub fn note_result<T, E: ToString>(&mut self, op: &str, path: &Path, result: &Result<T, E>) {
        match result {
            Ok(_) => self.note_event(op, path, "ok", ""),
            Err(e) => self.note_event(op, path, "error", &e.to_string()),
        }
    }
    pub fn reset_usage(&mut self) {
        self.safety.usage = None;
    }
    fn snapshot(&mut self, r: &mut Record) -> Result<(), String> {
        if !self.s.backup_enabled || self.screenshot.is_some() {
            return Ok(());
        }
        let dir = root(&self.s, true);
        fs::create_dir_all(&dir).map_err(err)?;
        let len = fs::metadata(&r.path).map_err(err)?.len();
        let limit = u64::from(self.s.backup_mb) * 1024 * 1024;
        if self.safety.usage.as_ref().is_none_or(|(d, _)| d != &dir) {
            let size = records(&dir)
                .map_err(err)?
                .iter()
                .map(|x| x.bytes)
                .fold(0u64, u64::saturating_add);
            self.safety.usage = Some((dir.clone(), size));
        }
        let used = &mut self.safety.usage.as_mut().unwrap().1;
        if used.saturating_add(len) > limit {
            return Err(tr("Backup limit reached. Review backups before saving.").into());
        }
        let mut tmp = tempfile::NamedTempFile::new_in(&dir).map_err(err)?;
        let mut input = fs::File::open(&r.path).map_err(err)?;
        let mut hash = blake3::Hasher::new();
        let mut buf = vec![0; 128 * 1024];
        use io::{Read, Write};
        loop {
            let n = input.read(&mut buf).map_err(err)?;
            if n == 0 {
                break;
            }
            hash.update(&buf[..n]);
            tmp.write_all(&buf[..n]).map_err(err)?;
        }
        tmp.as_file().sync_all().map_err(err)?;
        r.hash = hash.finalize().to_hex().to_string();
        r.bytes = len;
        if tmp.as_file().metadata().map_err(err)?.len() != len
            || digest(tmp.path()).map_err(err)? != r.hash
        {
            return Err(tr("Backup integrity check failed").into());
        }
        let data = r.data(&dir);
        tmp.persist_noclobber(&data).map_err(|e| e.to_string())?;
        let mut manifest = r.clone();
        manifest.state = "saved".into();
        if let Err(e) = manifest.write(&dir) {
            let _ = fs::remove_file(data);
            return Err(e.to_string());
        }
        *used += len;
        Ok(())
    }

    pub fn guarded_edit(
        &mut self,
        path: &Path,
        op: &str,
        write: impl FnOnce(&Path) -> Result<(), String>,
    ) -> Result<(), String> {
        let mut r = self.record(op, path);
        self.safety.last_key = r.key.clone();
        self.journal(&r);
        let previous = file_id(path).ok();
        let result = self.snapshot(&mut r).and_then(|_| {
            file_ops::edit_copy(path, self.s.dont_change_timestamp, |stage| {
                file_ops::verify(path, previous)?;
                if !r.hash.is_empty() && digest(stage).map_err(err)? != r.hash {
                    return Err(tr("File changed during backup").into());
                }
                write(stage)
            })
        });
        match &result {
            Ok(()) => {
                r.state = "ok".into();
                self.follow_file(path, path, previous);
                if !matches!(op, "undo" | "redo") {
                    self.history.future.clear();
                }
            }
            Err(e) => {
                r.state = if op == "sync" && e == tr("No matching tag") {
                    "skipped"
                } else {
                    "error"
                }
                .into();
                r.error = e.clone();
                if r.state == "error" && matches!(op, "cover" | "remove" | "sync") {
                    self.safety.warning = Some(format!("{}: {e}", path.display()));
                }
            }
        }
        self.journal(&r);
        result
    }
    pub fn follow_file(&mut self, from: &Path, to: &Path, id: Option<FileId>) {
        self.history.follow(from, to, id);
        if self.player.path == from {
            self.player.path = to.to_owned();
        }
    }
}
