//! Immutable source snapshot and selectable final values for batch tag writes.
use crate::{
    app::App,
    fields::Field,
    file_ops::FileId,
    history::Values,
    i18n::{tr, tr_any, trf},
    theme, track,
};
use eframe::egui::{self, Ui};
use std::{
    collections::{BTreeSet, HashSet},
    path::{Path, PathBuf},
    time::SystemTime,
};

// Some containers store track/disc numbers as integers and strip leading zeroes.
pub fn equivalent(f: Field, actual: &str, wanted: &str) -> bool {
    if actual == wanted {
        return true;
    }
    if !matches!(
        f,
        Field::Track | Field::Disc | Field::SeasonNr | Field::EpisodeNr
    ) {
        return false;
    }
    let numbers = |v: &str| {
        v.split('/')
            .map(|n| n.trim().parse::<u32>().ok())
            .collect::<Option<Vec<_>>>()
    };
    numbers(actual).is_some_and(|a| Some(a) == numbers(wanted))
}

/// Whether a typed value is in the file, if perhaps in another spelling ("17" as a genre number).
pub fn kept(f: Field, actual: &str, wanted: &str) -> bool {
    let nothing = |v: &str| v.split('/').all(|n| n.trim().is_empty() || n.trim().parse::<u32>() == Ok(0));
    if nothing(wanted) || nothing(actual) {
        return nothing(wanted) && nothing(actual);
    }
    match f {
        Field::SeasonNr | Field::EpisodeNr | Field::VideoKind => actual.trim().parse::<u32>().ok() == wanted.trim().parse().ok(),
        _ => !actual.contains('?') || wanted.contains('?'),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Version(pub FileId, u64, SystemTime);
pub fn version(p: &Path) -> Option<Version> {
    let file=std::fs::File::open(p).ok()?;
    version_from_file(&file,&file.metadata().ok()?)
}
pub fn version_from_file(file:&std::fs::File,m:&std::fs::Metadata)->Option<Version>{
    Some(Version(crate::file_ops::id_from_file(file,m).ok()?, m.len(), m.modified().ok()?))
}
#[derive(Default)]
pub struct Album {
    pub source:String,
    pub original: Option<Vec<u8>>,
    pub embedded: Option<Vec<u8>>,
    pub action: Option<usize>,
    pub total: usize,
}
pub struct Row {
    pub i: usize,
    pub path: PathBuf,
    pub version: Option<Version>,
    pub values: Values,
    pub on: bool,
    pub omitted: BTreeSet<Field>,
    auto: BTreeSet<Field>,
    pub cover: bool,
}
pub struct Plan {
    pub rows: Vec<Row>,
    pub warnings: Vec<String>,
    rev: u64,
    selection: Vec<usize>,
    settings: String,
    pub album: Album,
    pub inspector: bool,
    pub move_dir: Option<i32>,
    pub import: Option<crate::dialogs::ExportDlg>,
    changed_only: bool,
    filter: String,
    art: Option<(
        usize,
        Option<egui::TextureHandle>,
        Option<egui::TextureHandle>,
    )>,
}

impl Plan {
    fn valid(&self, app: &App) -> bool {
        !app.rows_dirty
            && self.rev == app.data_rev
            && self.selection == app.selection_or_focus()
            && self.settings == app.review_settings()
            && self
                .rows
                .iter()
                .all(|r| app.tracks.get(r.i).is_some_and(|t| t.path == r.path))
    }
    fn diff(&self, app: &App) -> Vec<(usize, Option<Field>)> {
        let query = self.filter.to_lowercase();
        let mut out = vec![];
        for (pos, row) in self.rows.iter().enumerate() {
            let t = &app.tracks[row.i];
            let hit =
                query.is_empty() || row.path.to_string_lossy().to_lowercase().contains(&query);
            for (&f, v) in &row.values {
                if (!self.changed_only || t.get(f) != v)
                    && (hit || tr_any(f.label()).to_lowercase().contains(&query))
                {
                    out.push((pos, Some(f)));
                }
            }
            if hit && self.album.embedded.is_some() {
                out.push((pos, None));
            }
        }
        out
    }
    fn selected(&self, app: &App, r: &Row) -> bool {
        r.on && (r.cover
            || r.values
                .iter()
                .any(|(f, v)| !r.omitted.contains(f) && app.tracks[r.i].get(*f) != v))
    }
    fn draw(&mut self, app: &App, ui: &mut Ui, cancel: &mut bool) -> bool {
        if !self.valid(app) {
            ui.colored_label(
                theme::pal(ui).err,
                tr("The list or settings changed. Close and preview again."),
            );
            return false;
        }
        if !self.album.source.is_empty(){ui.label(&self.album.source);}
        let rows = self.diff(app);
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.filter)
                    .hint_text(tr("File or field"))
                    .desired_width(190.),
            );
            ui.checkbox(&mut self.changed_only, tr("Changes only"));
            if ui.button(tr("Select All")).clicked() {
                for r in &mut self.rows {
                    r.on = true;
                }
            }
            if ui.button(tr("Select None")).clicked() {
                for r in &mut self.rows {
                    r.on = false;
                }
            }
            ui.menu_button(tr("Fields for all files"), |ui| {
                let fields: BTreeSet<_> = self
                    .rows
                    .iter()
                    .flat_map(|r| r.values.keys().copied())
                    .collect();
                for f in fields {
                    let mut enabled = self.rows.iter().all(|r| !r.omitted.contains(&f));
                    if ui.checkbox(&mut enabled, tr_any(f.label())).changed() {
                        for r in &mut self.rows {
                            if enabled {
                                r.omitted.remove(&f);
                            } else {
                                r.omitted.insert(f);
                            }
                        }
                    }
                }
                if self.album.embedded.is_some() {
                    let mut cover = self.rows.iter().all(|r| r.cover);
                    if ui.checkbox(&mut cover, tr("Cover Art")).changed() {
                        for r in &mut self.rows {
                            r.cover = cover;
                        }
                    }
                }
            });
        });
        if !self.warnings.is_empty() {
            ui.collapsing(trf("{} warnings", &[&self.warnings.len()]), |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("warnings")
                    .max_height(80.)
                    .show(ui, |ui| {
                        for msg in &self.warnings {
                            ui.label(msg);
                        }
                    });
            });
        }
        if rows.is_empty() {
            ui.label(if self.filter.is_empty() {
                tr("No changes")
            } else {
                tr("No matching entries")
            });
        }
        let mut art = None;
        let width = (ui.available_width() - ui.spacing().item_spacing.x * 5. - 12.).max(600.);
        egui_extras::TableBuilder::new(ui)
            .id_salt("stage_diff")
            .striped(true)
            .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
            .column(egui_extras::Column::exact(width * 0.28))
            .column(egui_extras::Column::exact(width * 0.16))
            .column(egui_extras::Column::exact(width * 0.21))
            .column(egui_extras::Column::exact(width * 0.21))
            .column(egui_extras::Column::exact(width * 0.14))
            .max_scroll_height(345.)
            .header(26., |mut h| {
                for name in [
                    tr("File"),
                    tr("Field"),
                    tr("Current"),
                    tr("Proposed"),
                    tr("Warning"),
                ] {
                    h.col(|ui| {
                        ui.strong(name);
                    });
                }
            })
            .body(|body| {
                body.rows(28., rows.len(), |mut line| {
                    let (pos, field) = rows[line.index()];
                    let r = &mut self.rows[pos];
                    let t = &app.tracks[r.i];
                    line.col(|ui| {
                        ui.checkbox(&mut r.on, t.file_name())
                            .on_hover_text(r.path.display().to_string());
                    });
                    if let Some(f) = field {
                        let old = t.get(f);
                        let new = &r.values[&f];
                        let mut enabled = !r.omitted.contains(&f);
                        line.col(|ui| {
                            if ui
                                .add_enabled(
                                    r.on && old != new,
                                    egui::Checkbox::new(&mut enabled, tr_any(f.label())),
                                )
                                .changed()
                            {
                                if enabled {
                                    r.omitted.remove(&f);
                                } else {
                                    r.omitted.insert(f);
                                }
                            }
                        });
                        for v in [old, new.as_str()] {
                            line.col(|ui| {
                                ui.add(egui::Label::new(v).truncate()).on_hover_text(v);
                            });
                        }
                        line.col(|ui| {
                            if !r.on || !enabled || old == new {
                                ui.weak(tr("Skipped"));
                            } else if new.is_empty() {
                                ui.colored_label(theme::pal(ui).warn, tr("Clear field"));
                            } else if r.auto.contains(&f) {
                                ui.label(tr("Save rule"));
                            }
                        });
                    } else {
                        line.col(|ui| {
                            ui.checkbox(&mut r.cover, tr("Cover Art"));
                        });
                        line.col(|ui| {
                            ui.label(t.cover.count.to_string());
                        });
                        line.col(|ui| {
                            if ui.link(tr("Compare images")).clicked() {
                                art = Some(pos);
                            }
                        });
                        line.col(|ui| {
                            ui.label(if r.on && r.cover {
                                tr("Replace images")
                            } else {
                                tr("Skipped")
                            });
                        });
                    }
                })
            });
        if let Some(pos) = art {
            let old = track::read_cover(&self.rows[pos].path).and_then(|(data, _)| {
                crate::dialogs::texture_from_bytes(ui.ctx(), "old_cover", &data)
            });
            let new =
                self.album.embedded.as_ref().and_then(|data| {
                    crate::dialogs::texture_from_bytes(ui.ctx(), "new_cover", data)
                });
            self.art = Some((pos, old, new));
        }
        if let Some((pos, a, b)) = &self.art {
            ui.horizontal(|ui| {
                for (name, tex) in [(tr("Current"), a), (tr("Proposed"), b)] {
                    ui.label(name);
                    if let Some(tex) = tex {
                        ui.add(egui::Image::new(tex).max_size(egui::vec2(96., 96.)));
                    } else {
                        ui.label("—");
                    }
                }
                ui.label(app.tracks[self.rows[*pos].i].file_name());
            });
        }
        if let Some(action) = self.album.action.and_then(|i| app.s.actions.get(i)) {
            ui.label(trf("After saving: {}", &[&action.name]));
        }
        if self.album.original.is_some() {
            ui.label(tr("Approving artwork also saves a folder image."));
        }
        let n = self.rows.iter().filter(|r| self.selected(app, r)).count();
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            let clicked = theme::add_primary_enabled(ui, n > 0, trf("Apply to {} files", &[&n]))
                .clicked();
            *cancel = ui.button(tr("Cancel")).clicked();
            if !self.filter.is_empty() {
                ui.label(tr("Filtering does not change the selection."));
            }
            if app.s.backup_enabled {
                let bytes = self
                    .rows
                    .iter()
                    .filter(|r| self.selected(app, r))
                    .map(|r| app.tracks[r.i].size)
                    .sum::<u64>();
                ui.weak(trf(
                    "Estimated backup size: {} MiB",
                    &[&format!("{:.1}", bytes as f64 / 1048576.)],
                ));
            }
            clicked
        })
        .inner
    }
}

impl App {
    fn review_settings(&self) -> String {
        let s = &self.s;
        format!(
            "{:?}",
            (
                s.save_opts(),
                &s.actions,
                &s.cover_file_name,
                (s.backup_enabled, &s.backup_dir, s.backup_mb),
                (
                    s.cover_max_dim,
                    s.cover_jpeg_quality,
                    s.cover_convert_jpeg,
                    s.resize_cover_on_add
                ),
                (
                    s.web_action_after,
                    s.web_track_xx_xx,
                    s.web_copy_artist_to_album_artist
                ),
                (s.multi_case, s.multi_case_mode),
                (
                    &s.parse_mask,
                    s.parse_case,
                    s.parse_case_mode,
                    s.parse_underscores
                ),
                (
                    s.rename_case,
                    s.rename_case_mode,
                    s.long_name_warning,
                    s.dont_rename_if_exists,
                    s.remove_disc_leading_zero
                ),
                (
                    &s.word_replacements,
                    &s.capitalize_symbols,
                    &s.keep_case_words
                )
            )
        )
    }
    pub fn prepare_review(
        &mut self,
        edits: Vec<(usize, Values)>,
        album: Album,
        mut warnings: Vec<String>,
    ) {
        if self.rows_dirty {
            self.rebuild_rows();
        }
        if self.loading.is_some() {
            self.dlg.message = Some(tr("Wait for the folder to finish loading.").into());
            return;
        }
        let mut seen = HashSet::new();
        let mut rows = vec![];
        let opts = self.s.save_opts();
        self.progress_init(tr("Review changes"), "", edits.len());
        for (i, mut values) in edits {
            if self.progress_cancelled() {
                return;
            }
            let Some(t) = self.tracks.get(i) else {
                continue;
            };
            if !seen.insert(i) {
                warnings.push(trf("Repeated row skipped: {}", &[&t.path.display()]));
                continue;
            }
            if self.screenshot.is_none() || t.path.exists() {
                let source=std::fs::File::open(&t.path).ok().and_then(|f| {
                    let meta=f.metadata().ok()?;
                    Some((version_from_file(&f,&meta),meta.permissions().readonly()))
                });
                if t.version.is_none() || source.as_ref().and_then(|s|s.0.as_ref())!=t.version.as_ref(){
                    warnings.push(format!("{} · {}",t.path.display(),tr("File changed since review. Compare again.")));
                } else if !t.readable || source.is_some_and(|s|s.1) {
                    warnings.push(format!(
                        "{} · {}",
                        t.path.display(),
                        tr("Unreadable or read-only file")
                    ));
                }
            }
            let raw = values.clone();
            track::apply_save_rules(&mut values, t, &opts);
            for f in [Field::Compilation, Field::Podcast, Field::Rating] {
                if let Some(v) = values.get_mut(&f) {
                    if v == "0" || v.eq_ignore_ascii_case("false") {
                        v.clear();
                    } else if f.is_flag() && v.eq_ignore_ascii_case("true") {
                        *v = "1".into();
                    }
                }
            }
            if t.file_type != "MP4" {
                values.retain(|f, v| {
                    if f.mp4_only() && v != t.get(*f) {
                        warnings.push(trf(
                            "Unsupported field in {}: {}",
                            &[&t.file_name(), &tr_any(f.label())],
                        ));
                        false
                    } else {
                        true
                    }
                });
            }
            let auto = values
                .iter()
                .filter_map(|(f, v)| (raw.get(f) != Some(v)).then_some(*f))
                .collect();
            let cover = album.embedded.is_some();
            rows.push(Row {
                i,
                path: t.path.clone(),
                version: t.version.clone(),
                values,
                auto,
                cover,
                on: true,
                omitted: Default::default(),
            });
            self.progress_result(None);
        }
        if rows.is_empty() {
            self.dlg.message = Some(if warnings.is_empty() {
                tr("No changes").into()
            } else {
                warnings.join("\n")
            });
            return;
        }
        self.review = Some(Plan {
            rows,
            warnings,
            rev: self.data_rev,
            selection: self.selection_or_focus(),
            settings: self.review_settings(),
            album,
            inspector: false,
            move_dir: None,
            import: None,
            changed_only: true,
            filter: String::new(),
            art: None,
        });
    }
    pub fn review_window(&mut self, ctx: &egui::Context) {
        let Some(mut plan) = self.review.take() else {
            return;
        };
        let mut open = true;
        let mut go = false;
        let mut cancel = false;
        egui::Window::new(tr("Review changes"))
            .default_size([990., 605.])
            .min_width(710.)
            .open(&mut open)
            .vscroll(true)
            .show(ctx, |ui| {
                if self.dlg.message.is_some() {
                    ui.disable();
                }
                go = plan.draw(self, ui, &mut cancel);
            });
        if go {
            self.file_job = Some(Box::new(move |app| app.apply_plan(plan)));
        } else if open && !cancel {
            self.review = Some(plan);
        } else if let Some(d) = plan.import {
            self.dlg.export = Some(d);
        }
    }
    pub fn apply_plan(&mut self, mut plan: Plan) {
        if !plan.valid(self) {
            self.dlg.message =
                Some(tr("The list or settings changed. Close and preview again.").into());
            return;
        }
        let mut saved = vec![];
        let mut errors = vec![];
        let mut art_file = None;
        self.progress_init(tr("Review changes"), "", plan.rows.len());
        for r in &plan.rows {
            if self.cancel_item(r.i, "tags") {
                continue;
            }
            if !plan.selected(self, r) {
                self.note_event("tags", &r.path, "skipped", "");
                self.progress_result(None);
                continue;
            }
            self.progress_file(self.tracks[r.i].file_name());
            let mut changes = r.values.clone();
            changes.retain(|f, v| !r.omitted.contains(f) && self.tracks[r.i].get(*f) != v);
            let cover = plan.album.embedded.as_ref().filter(|_| r.cover);
            let result = if r.version.is_none() || version(&r.path) != r.version {
                let msg = tr("File changed since review. Compare again.");
                self.note_event("tags", &r.path, "error", msg);
                Err(format!("{}: {msg}", r.path.display()))
            } else {
                self.save_approved(r.i, changes, cover, r.version.as_ref())
            };
            self.progress_result(Some(result.is_ok()));
            match result {
                Ok(()) => {
                    saved.push(r.i);
                    if plan.inspector {self.insp.accept_write(r.i,self.tracks[r.i].version.clone());}
                    if cover.is_some() {
                        art_file.get_or_insert(r.i);
                    }
                }
                Err(e) => errors.push(e),
            }
        }
        if !self.progress_cancelled() {
            self.finish_album(&plan.album, &saved, art_file, &mut errors);
        }
        if plan.inspector && !saved.is_empty() && errors.is_empty() && !self.progress_cancelled() {
            self.inspector_discard();
            if let Some(dir) = plan.move_dir {
                self.move_focus(dir);
            }
        }
        if let Some(mut lib) = self.library.take() {
            lib.refresh(self, &saved);
            self.library = Some(lib);
        }
        self.status = trf("{} successful, {} failed", &[&saved.len(), &errors.len()]);
        self.notify(self.status.clone(), !errors.is_empty());
        if let Some(mut d) = plan.import.take() {
            if !d.close_when_done || !errors.is_empty() {
                d.result = self.status.clone();
                self.dlg.export = Some(d);
            }
        }
        if !errors.is_empty() {
            self.dlg.message = Some(errors.join("\n"));
        }
    }
}
