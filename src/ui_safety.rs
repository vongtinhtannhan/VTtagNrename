use crate::{
    app::App,
    fields::{Field, ALL},
    file_ops,
    history::Values,
    i18n::{tr, tr_any, trf},
    safety::{self, digest, records, root, Record},
    settings::Settings,
    theme, track,
};
use eframe::egui::{self, Ui};
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    time::{Duration, UNIX_EPOCH},
};

pub fn settings_ui(ui: &mut Ui, s: &mut Settings) {
    ui.heading(tr("Backups"));
    ui.checkbox(
        &mut s.backup_enabled,
        tr("Back up each audio file before writing"),
    );
    ui.label(tr("A backup needs the full file size. If the backup fails or the limit is reached, saving stops for that file."));
    ui.label(tr("Storage folder for backups and logs"));
    ui.horizontal(|ui| {
        if ui.button(tr("Browse...")).clicked() {
            if let Some(p) = rfd::FileDialog::new().pick_folder() {
                s.backup_dir = p.display().to_string();
            }
        }
        if ui.button(tr("Restore Defaults")).clicked() {
            s.backup_dir.clear();
        }
    });
    ui.label(root(s, true).parent().unwrap().display().to_string());
    ui.horizontal(|ui| {
        ui.label(tr("Backup limit (MiB)"));
        ui.add(egui::DragValue::new(&mut s.backup_mb).range(1..=1000000));
    });
    ui.horizontal(|ui| {
        ui.label(tr("Mark for cleanup after (days)"));
        ui.add(egui::DragValue::new(&mut s.backup_days).range(1..=3650));
    });
    ui.label(tr(
        "Cleanup requires confirmation. Changing folders does not move earlier copies.",
    ));
    ui.label(tr("Ctrl+Z covers tag fields and file renaming. For embedded artwork or removed tags, use Restore backups."));
}

fn date(r: &Record) -> String {
    crate::ui_list::fmt_time(UNIX_EPOCH.checked_add(Duration::from_millis(r.stamp)))
}
fn action(r: &Record) -> &'static str {
    match r.action.as_str() {
        "tags" => tr("Tags"),
        "cover" => tr("Cover Art"),
        "remove" => tr("Remove Tags"),
        "sync" => tr("Synchronize tags"),
        "undo" => tr("Undo"),
        "redo" => tr("Redo"),
        "restore" => tr("Restore backups"),
        "move" => tr("Move"),
        "copy" => tr("Copy"),
        "delete" => tr("Delete"),
        "rename" => tr("Rename"),
        _ => tr("Other"),
    }
}
fn state(r: &Record) -> &'static str {
    match r.state.as_str() {
        "saved" => tr("Backup"),
        "ok" => tr("Success"),
        "error" => tr("Failed"),
        "skipped" => tr("Skipped"),
        "cancelled" => tr("Cancelled"),
        _ => tr("Interrupted or still running"),
    }
}
fn csv(rows: &[&Record]) -> String {
    let mut out = String::from("\u{feff}Local time,Batch,Action,Status,Path,Destination,Error\r\n");
    for r in rows {
        let cells = [
            date(r),
            r.batch.clone(),
            r.action.clone(),
            r.state.clone(),
            r.path.display().to_string(),
            r.destination
                .as_deref()
                .unwrap_or(Path::new(""))
                .display()
                .to_string(),
            r.error.clone(),
        ];
        out.push_str(
            &cells
                .into_iter()
                .map(|mut s| {
                    if s.trim_start().starts_with(['=', '+', '-', '@']) {
                        s.insert(0, '\'');
                    }
                    format!("\"{}\"", s.replace('"', "\"\""))
                })
                .collect::<Vec<_>>()
                .join(","),
        );
        out.push_str("\r\n");
    }
    out
}
pub struct Review {
    pub target: PathBuf,
    pub record: Record,
    pub current_hash: String,
    pub old: Values,
    pub current: Values,
    pub fields: BTreeSet<Field>,
    pub covers: bool,
    counts: (usize, usize),
    pub entire: bool,
    confirmed: bool,
}
impl Review {
    pub fn load(dir: &Path, r: Record, target: PathBuf) -> Result<Self, String> {
        let before = digest(&target).map_err(|e| e.to_string())?;
        let tmp = r.checked_copy(dir)?;
        let old = track::read_track(&tmp);
        let current = track::read_track(&target);
        if !old.readable || !current.readable || old.file_type != current.file_type {
            return Err(tr("Select a readable file of the same audio format.").into());
        }
        let counts = (
            track::read_all_covers(&target).len(),
            track::read_all_covers(&tmp).len(),
        );
        if before != digest(&target).map_err(|e| e.to_string())? {
            return Err(tr("File changed since review. Compare again.").into());
        }
        Ok(Self {
            current_hash: before,
            record: r,
            target,
            old: old.fields,
            current: current.fields,
            fields: Default::default(),
            counts,
            covers: false,
            entire: false,
            confirmed: false,
        })
    }
    fn ui(&mut self, ui: &mut Ui, enabled: bool) -> bool {
        ui.label(format!(
            "{}  →  {}",
            self.record.path.display(),
            self.target.display()
        ));
        ui.label(tr(
            "Select fields to restore. An empty backup value clears the field.",
        ));
        egui::ScrollArea::vertical()
            .id_salt("restore_fields")
            .max_height(220.0)
            .show(ui, |ui| {
                egui::Grid::new("diff")
                    .striped(true)
                    .max_col_width(230.0)
                    .show(ui, |ui| {
                        ui.strong(tr("Field"));
                        ui.strong(tr("Current"));
                        ui.strong(tr("Backup"));
                        ui.end_row();
                        let custom: BTreeSet<Field> = self.current.keys().chain(self.old.keys()).copied().filter(|f| f.is_custom()).collect();
                        for f in ALL.iter().copied().chain(custom) {
                            let a = self.current.get(&f).map(String::as_str).unwrap_or("");
                            let b = self.old.get(&f).map(String::as_str).unwrap_or("");
                            if a == b {
                                continue;
                            }
                            let mut check = self.fields.contains(&f);
                            if ui
                                .add_enabled(
                                    !self.entire,
                                    egui::Checkbox::new(&mut check, tr_any(f.label())),
                                )
                                .changed()
                            {
                                if check {
                                    self.fields.insert(f);
                                } else {
                                    self.fields.remove(&f);
                                }
                            }
                            for value in [a, b] {
                                ui.add(egui::Label::new(value).truncate())
                                    .on_hover_text(value);
                            }
                            ui.end_row();
                        }
                    });
            });
        ui.add_enabled(
            !self.entire,
            egui::Checkbox::new(
                &mut self.covers,
                trf(
                    "Replace embedded images ({} → {})",
                    &[&self.counts.0, &self.counts.1],
                ),
            ),
        );
        ui.add_enabled(
            enabled,
            egui::Checkbox::new(
                &mut self.entire,
                tr("Replace the entire file including audio (requires backups)"),
            ),
        );
        ui.checkbox(
            &mut self.confirmed,
            tr("I checked the destination and the selected changes."),
        );
        let ready = self.confirmed && (self.entire || self.covers || !self.fields.is_empty());
        let button = if self.entire {
            theme::danger(ui, tr("Replace entire file"))
        } else {
            theme::primary(ui, tr("Restore selected data"))
        };
        ui.add_enabled(ready, button).clicked()
    }
}
#[derive(Default)]
pub struct Browser {
    backup: bool,
    rows: Vec<Record>,
    filter: String,
    errors: bool,
    selected: Option<String>,
    review: Option<Review>,
    cleanup: bool,
}
impl Browser {
    /// Leave the comparison page. False when the list is shown.
    pub fn back(&mut self) -> bool {
        self.review.take().is_some()
    }
}
impl App {
    pub fn open_safety(&mut self, backup: bool) {
        if self.screenshot.is_some() {
            let rows: Vec<_> = self
                .tracks
                .iter()
                .enumerate()
                .map(|(i, t)| {
                    let mut r = self.record("tags", &t.path);
                    r.state = if backup {
                        "saved"
                    } else {
                        match i {
                            2 => "error",
                            7 => "skipped",
                            _ => "ok",
                        }
                    }
                    .into();
                    r.bytes = t.size;
                    r
                })
                .collect();
            self.safety.dialog = Some(Browser {
                backup,
                selected: rows.first().map(|r| r.key.clone()),
                rows,
                ..Default::default()
            });
            return;
        }
        self.file_job = Some(Box::new(move |app| match records(&root(&app.s, backup)) {
            Ok(rows) => {
                app.safety.dialog = Some(Browser {
                    backup,
                    rows,
                    ..Default::default()
                })
            }
            Err(e) => app.dlg.message = Some(e.to_string()),
        }));
    }

    pub fn apply_review(&mut self, review: Review) -> Result<(), String> {
        let tmp = review.record.checked_copy(&root(&self.s, true))?;
        let opts = self.s.save_opts();
        let changes: Values = review
            .fields
            .iter()
            .map(|f| (*f, review.old.get(f).cloned().unwrap_or_default()))
            .collect();
        let p = &review.target;
        if review.entire && !self.s.backup_enabled {
            return Err(tr("Enable backups before replacing audio.").into());
        }
        self.guarded_edit(p, "restore", |stage| {
            if digest(stage).map_err(|e| e.to_string())? != review.current_hash {
                return Err(tr("File changed since review. Compare again.").into());
            }
            if review.entire {
                fs::copy(&tmp, stage).map_err(|e| e.to_string())?;
            } else {
                if !changes.is_empty() {
                    track::write_fields(stage, &changes, &opts)?;
                }
                if review.covers {
                    let images: Vec<_> = track::read_all_covers(&tmp)
                        .into_iter()
                        .map(|i| i.0)
                        .collect();
                    track::set_covers(stage, &images, &opts)?;
                }
            }
            Ok(())
        })?;
        if review.entire {
            self.history.forget(p);
        }
        if let Some(i) = self.tracks.iter().position(|t| t.path == *p) {
            self.refresh_track(i);
        }
        self.status = tr("Restore completed").into();
        Ok(())
    }

    pub fn retry_tags(&mut self, key: &str) -> Result<(), String> {
        let retry = self
            .safety
            .retries
            .get(key)
            .ok_or(tr("No retry data in this session"))?;
        file_ops::verify(&retry.path, retry.id)?;
        let i = self
            .tracks
            .iter()
            .position(|t| t.path == retry.path)
            .ok_or(tr("No retry data in this session"))?;
        let current = track::read_track(&retry.path);
        if !current.readable || retry.expected.iter().any(|(f, v)| current.get(*f) != v) {
            return Err(tr("File changed since review. Compare again.").into());
        }
        let changes = retry.fields.clone();
        self.safety.retries.remove(key);
        self.refresh_track(i);
        self.save_approved(i, changes,None,None)
    }

    pub fn safety_window(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.safety.dialog.take() else {
            return;
        };
        let mut open = true;
        let mut close = false;
        let backup = d.backup;
        let dir = root(&self.s, backup);
        let title = if backup {
            tr("Restore backups")
        } else {
            tr("Operation log")
        };
        egui::Window::new(title)
            .open(&mut open)
            .default_size([800., 620.])
            .min_width(540.0)
            .vscroll(true)
            .show(ctx, |ui| {
                if self.dlg.message.is_some() {
                    ui.disable();
                }
                if let Some(rev) = d.review.as_mut() {
                    if ui.button(tr("Back to list")).clicked() {
                        d.review = None;
                        return;
                    }
                    if rev.ui(ui, self.s.backup_enabled) {
                        let review = d.review.take().unwrap();
                        self.file_job = Some(Box::new(move |a| {
                            if let Err(e) = a.apply_review(review) {
                                a.dlg.message = Some(e);
                            }
                        }));
                        close = true;
                    }
                    return;
                }
                let old_filter = (d.filter.clone(), d.errors);
                ui.horizontal_wrapped(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut d.filter)
                            .hint_text(tr("Date, folder, file or batch"))
                            .desired_width(245.0),
                    );
                    if !backup {
                        ui.checkbox(&mut d.errors, tr("Errors only"));
                    }
                    if ui.button(tr("Refresh")).clicked() {
                        self.open_safety(backup);
                        close = true;
                    }
                    if ui.button(tr("Backup settings")).clicked() {
                        self.open_options(9);
                        close = true;
                    }
                });
                if old_filter != (d.filter.clone(), d.errors) {
                    d.cleanup = false;
                }
                let query = d.filter.to_lowercase();
                let rows: Vec<_> = d
                    .rows
                    .iter()
                    .filter(|r| {
                        (!d.errors || r.state == "error")
                            && (query.is_empty()
                                || format!(
                                    "{} {} {} {}",
                                    date(r),
                                    r.path.display(),
                                    r.batch,
                                    action(r)
                                )
                                .to_lowercase()
                                .contains(&query))
                    })
                    .collect();
                let bytes = rows.iter().map(|r| r.bytes).fold(0u64, u64::saturating_add);
                let count = |kind: &str| rows.iter().filter(|r| r.state == kind).count();
                if backup {
                    ui.label(trf(
                        "{} copies · {} MiB shown · {} MiB limit",
                        &[
                            &rows.len(),
                            &format!("{:.1}", bytes as f64 / 1048576.),
                            &self.s.backup_mb,
                        ],
                    ));
                } else {
                    ui.label(trf(
                        "{} successful, {} failed, {} skipped, {} cancelled",
                        &[
                            &count("ok"),
                            &count("error"),
                            &count("skipped"),
                            &count("cancelled"),
                        ],
                    ));
                }
                ui.separator();
                egui::ScrollArea::vertical()
                    .auto_shrink([false, true])
                    .max_height(235.)
                    .show_rows(ui, 28., rows.len(), |ui, range| {
                        for idx in range {
                            let r = rows[idx];
                            let text = format!(
                                "{}   ·   {}   ·   {}   ·   {}",
                                date(r),
                                action(r),
                                state(r),
                                r.path.file_name().unwrap_or_default().to_string_lossy()
                            );
                            if ui
                                .add_sized(
                                    [ui.available_width(), 28.],
                                    egui::Button::selectable(
                                        d.selected.as_ref() == Some(&r.key),
                                        text,
                                    )
                                    .truncate(),
                                )
                                .on_hover_text(r.path.display().to_string())
                                .clicked()
                            {
                                d.selected = Some(r.key.clone());
                            }
                        }
                    });
                ui.separator();
                if rows.is_empty() {
                    ui.label(tr("No matching entries"));
                }
                if let Some(&r) = rows.iter().find(|r| Some(&r.key) == d.selected.as_ref()) {
                    ui.label(r.path.display().to_string());
                    if let Some(dst) = &r.destination {
                        ui.label(format!("→ {}", dst.display()));
                    }
                    ui.horizontal_wrapped(|ui| {
                        ui.label(tr("Batch"));
                        if ui.link(&r.batch).clicked() {
                            d.filter = r.batch.clone();
                            d.cleanup = false;
                        }
                    });
                    if !r.error.is_empty() {
                        ui.colored_label(theme::pal(ui).err, &r.error);
                    }
                    ui.horizontal_wrapped(|ui| {
                        if ui.button(tr("Open Containing Folder")).clicked() {
                            if let Some(parent) = r.destination.as_ref().unwrap_or(&r.path).parent()
                            {
                                if let Err(e) = open::that(parent) {
                                    self.dlg.message = Some(e.to_string());
                                }
                            }
                        }
                        if backup {
                            let mut target = None;
                            if theme::add_primary_enabled(ui, r.path.is_file(), tr("Compare and restore"))
                                .clicked()
                            {
                                target = Some(r.path.clone());
                            }
                            if ui.button(tr("Choose destination file")).clicked() {
                                target = rfd::FileDialog::new().pick_file();
                            }
                            if let Some(p) = target {
                                let rec = r.clone();
                                let folder = dir.clone();
                                self.file_job =
                                    Some(Box::new(move |a| match Review::load(&folder, rec, p) {
                                        Ok(review) => {
                                            if let Some(d) = a.safety.dialog.as_mut() {
                                                d.review = Some(review);
                                            }
                                        }
                                        Err(e) => a.dlg.message = Some(e),
                                    }));
                            }
                        } else if self.safety.retries.contains_key(&r.key)
                            && ui.button(tr("Retry failed tag edit")).clicked()
                        {
                            let key = r.key.clone();
                            self.file_job = Some(Box::new(move |a| {
                                if let Err(e) = a.retry_tags(&key) {
                                    a.dlg.message = Some(e);
                                }
                                if let Ok(rows) = records(&root(&a.s, false)) {
                                    if let Some(d) = a.safety.dialog.as_mut() {
                                        d.rows = rows;
                                    }
                                }
                            }));
                        }
                    });
                }
                ui.separator();
                let cutoff = safety::now().saturating_sub(self.s.backup_days as u128 * 86400000);
                let expired: Vec<_> = rows
                    .iter()
                    .filter(|r| (r.stamp as u128) < cutoff && r.batch != self.batch_name())
                    .map(|r| (*r).clone())
                    .collect();
                ui.horizontal_wrapped(|ui| {
                    if !backup {
                        let keys: Vec<_> = rows
                            .iter()
                            .filter(|r| {
                                r.state == "error" && self.safety.retries.contains_key(&r.key)
                            })
                            .map(|r| r.key.clone())
                            .collect();
                        if !keys.is_empty()
                            && ui
                                .button(trf("Retry {} failed tag edits", &[&keys.len()]))
                                .clicked()
                        {
                            self.file_job = Some(Box::new(move |a| {
                                a.progress_init(tr("Retry failed tag edit"), "", keys.len());
                                let mut errs = vec![];
                                for key in keys {
                                    if a.progress_cancelled() {
                                        break;
                                    }
                                    let result = a.retry_tags(&key);
                                    a.progress_result(Some(result.is_ok()));
                                    if let Err(e) = result {
                                        errs.push(e);
                                    }
                                }
                                if !errs.is_empty() {
                                    a.dlg.message = Some(errs.join("\n"));
                                }
                                if let Ok(rows) = records(&root(&a.s, false)) {
                                    if let Some(d) = a.safety.dialog.as_mut() {
                                        d.rows = rows;
                                    }
                                }
                            }));
                        }
                    }
                    if ui.button(tr("Export CSV")).clicked() {
                        if let Some(path) = rfd::FileDialog::new()
                            .set_file_name("operations.csv")
                            .save_file()
                        {
                            if let Err(e) = fs::write(path, csv(&rows)) {
                                self.dlg.message = Some(e.to_string());
                            }
                        }
                    }
                    if !expired.is_empty() {
                        ui.checkbox(
                            &mut d.cleanup,
                            trf("Delete {} expired entries in this view", &[&expired.len()]),
                        );
                        if d.cleanup && ui.add(theme::danger(ui, tr("Confirm cleanup"))).clicked() {
                            self.file_job = Some(Box::new(move |a| {
                                for r in expired {
                                    let result = (|| -> std::io::Result<()> {
                                        if backup {
                                            fs::remove_file(r.data(&dir))?;
                                        }
                                        fs::remove_file(dir.join(format!("{}.json", r.key)))
                                    })();
                                    if let Err(e) = result {
                                        a.dlg.message = Some(e.to_string());
                                        break;
                                    }
                                }
                                a.reset_usage();
                                if let Ok(rows) = records(&dir) {
                                    a.safety.dialog = Some(Browser {
                                        backup,
                                        rows,
                                        ..Default::default()
                                    });
                                }
                            }));
                            close = true;
                        }
                    }
                });
            });
        if open && !close {
            self.safety.dialog = Some(d);
        }
    }
}
