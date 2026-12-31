//! The album lookup window (MusicBrainz search or freedb-style lookup by track lengths).

use crate::app::App;
use crate::dialogs::{texture_from_bytes, WebDlg, WebMsg, WEB_FIELDS};
use crate::fields::Field;
use crate::i18n::{tr, trf};
use crate::provider::{self, Catalog, Provider, Query};
use crate::track;
use crate::web;
use eframe::egui::{self, Context, RichText, Ui};
use std::collections::BTreeMap;
use std::sync::mpsc::channel;

impl WebDlg {
    pub fn paired(&self, i: usize, k: usize) -> Option<usize> {
        if self.pairs.is_empty() {
            Some(k)
        } else {
            self.pairs.get(&i).copied().flatten()
        }
    }
    fn start(&mut self, busy: &str, work: impl FnOnce() -> WebMsg + Send + 'static) {
        let (tx, rx) = channel();
        provider::spawn(&mut self.cancel, move || {
            let _ = tx.send(work());
        });
        self.job = Some(rx);
        self.error.clear();
        self.busy = busy.into();
    }
    fn search(&mut self, q: Query) {
        self.clear_release();
        self.results.clear();
        self.sel = None;
        self.start(tr("Searching..."), move || {
            WebMsg::Results(Catalog.search(q))
        });
    }
    fn request_picture(&mut self) {
        if let (Some(a), Some(pic)) = (&self.detail, self.pictures.get(self.picture)) {
            let id = a.id.clone();
            let image = pic.id.clone();
            self.cover = None;
            self.cover_tex = None;
            self.write_cover = false;
            self.start(tr("Loading cover art..."), move || {
                WebMsg::Cover(id.clone(), provider::picture(&id, &image))
            });
        }
    }

    pub(crate) fn clear_release(&mut self) {
        self.pair_rev = self.pair_rev.wrapping_add(1);
        self.pairs.clear();
        self.pictures.clear();
        self.picture = 0;
        self.detail = None;
        self.cover = None;
        self.cover_tex = None;
        self.write_cover = false;
    }
}

impl App {
    pub fn open_web(&mut self, by_lengths: bool, files: Vec<usize>, folder_of_focus: bool) {
        if files.is_empty() {
            self.dlg.message = Some(tr("Select the files of one album first.").into());
            return;
        }
        let t = &self.tracks[files[0]];
        let mut d = WebDlg {
            consent: false,
            pending_lengths: by_lengths,
            pair_rev: 0,
            pairs: Default::default(),
            pictures: vec![],
            picture: 0,
            save_folder: true,
            cancel: Default::default(),
            folder_scope: folder_of_focus.then(|| t.folder()),
            artist: t.get(Field::Artist).to_string(),
            album: t.get(Field::Album).to_string(),
            year: t.get(Field::Year).to_string(),
            files,
            results: vec![],
            sel: None,
            detail: None,
            job: None,
            busy: String::new(),
            error: String::new(),
            write: WEB_FIELDS.iter().copied().collect(),
            write_cover: false,
            cover: None,
            cover_tex: None,
            action_after: self.s.web_action_after,
        };
        if self.s.reset_web_checks {
            d.write.clear();
        }
        self.dlg.web = Some(d);
    }

    pub fn sync_album_files(&mut self) {
        if self.s.mode != crate::ui_modes::Mode::Album {
            return;
        }
        let Some(d) = &self.dlg.web else { return };
        let files = if let Some(folder) = &d.folder_scope {
            self.display_files()
                .into_iter()
                .filter(|&i| self.tracks[i].folder() == *folder)
                .collect()
        } else {
            self.selection_or_focus()
        };
        self.dlg.web.as_mut().unwrap().files = files;
    }

    /// Receive results of the background web job, if any.
    fn web_poll(&mut self, ctx: &Context, d: &mut WebDlg) {
        let Some(rx) = &d.job else { return };
        match rx.try_recv() {
            Ok(m) => {
                d.job = None;
                d.busy.clear();
                match m {
                    WebMsg::Pictures(Ok(list)) => {
                        d.pictures = list;
                        d.picture = 0;
                        d.request_picture();
                    }
                    WebMsg::Pictures(Err(e)) => d.error = e,
                    WebMsg::Results(Ok(r)) => {
                        d.error = if r.is_empty() {
                            tr("No albums found.").into()
                        } else {
                            String::new()
                        };
                        d.results = r;
                        d.sel = if d.results.is_empty() { None } else { Some(0) };
                    }
                    WebMsg::Detail(Ok(a)) => {
                        d.clear_release();
                        d.pairs = provider::pair(&d.files, &self.tracks, &a);
                        d.detail = Some(a);
                    }
                    WebMsg::Cover(id, Ok(c)) if d.detail.as_ref().is_some_and(|a| a.id == id) => {
                        d.cover_tex = texture_from_bytes(ctx, "web_cover", &c);
                        d.cover = Some(c);
                        d.write_cover = true;
                    }
                    WebMsg::Cover(_, Ok(_)) => (),
                    WebMsg::Results(Err(e)) | WebMsg::Detail(Err(e)) | WebMsg::Cover(_, Err(e)) => {
                        d.error = e
                    }
                }
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                d.job = None;
                d.busy.clear();
                d.error = tr("File operation interrupted").into();
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(100))
            }
        }
    }

    /// The "Album lookup" mode panel (MusicBrainz). The files are the current selection
    /// in list order; the table's "Album track" column shows which track each file gets.
    pub fn album_panel(&mut self, ui: &mut Ui, ctx: &Context) {
        let apply = std::mem::take(&mut self.apply_requested);
        if self.dlg.web.is_none() {
            ui.label(RichText::new(tr("Select the files of one album, then start here.")).weak());
            let files = self.selection_or_focus();
            ui.add_space(6.0);
            if ui
                .add_enabled(
                    !files.is_empty(),
                    egui::Button::new(trf("Start with {} selected file(s)", &[&files.len()])),
                )
                .clicked()
            {
                self.open_web(false, files, false);
            }
            return;
        }
        let Some(mut d) = self.dlg.web.take() else {
            return;
        };

        self.web_poll(ctx, &mut d);
        if !d.consent {
            ui.label(tr("MusicBrainz receives search terms, track lengths or recording IDs. Cover Art Archive receives release and image IDs. Browser searches send terms to your configured site."));
            ui.label(tr("AcoustID only receives a fingerprint and duration when you choose Identify. No audio is uploaded."));
            if !crate::theme::add_primary(ui, tr("Allow online lookup for this panel")).clicked() {
                self.dlg.web = Some(d);
                return;
            }
            d.consent = true;
            if d.pending_lengths {
                d.pending_lengths = false;
                d.search(Query::Lengths(
                    d.files.iter().map(|&i| self.tracks[i].seconds).collect(),
                ));
            }
        }
        let mut write = false;
        let pal = crate::theme::pal(ui);
        crate::theme::card(ui, |ui| {
            egui::Grid::new("web_q")
                .num_columns(2)
                .spacing([8.0, 6.0])
                .show(ui, |ui| {
                    ui.label(RichText::new(tr("Artist:")).color(pal.muted));
                    ui.add(
                        egui::TextEdit::singleline(&mut d.artist)
                            .desired_width(f32::INFINITY)
                            .min_size(egui::vec2(0.0, 26.0)),
                    );
                    ui.end_row();
                    ui.label(RichText::new(tr("Album:")).color(pal.muted));
                    ui.add(
                        egui::TextEdit::singleline(&mut d.album)
                            .desired_width(f32::INFINITY)
                            .min_size(egui::vec2(0.0, 26.0)),
                    );
                    ui.end_row();
                    ui.label(RichText::new(tr("Year:")).color(pal.muted));
                    ui.add(
                        egui::TextEdit::singleline(&mut d.year)
                            .desired_width(72.0)
                            .min_size(egui::vec2(0.0, 26.0)),
                    );
                    ui.end_row();
                });
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.add_enabled_ui(d.job.is_none(), |ui| {
                    if crate::theme::add_primary(ui, tr("Search")).clicked() {
                        let (a, b, y) = (d.artist.clone(), d.album.clone(), d.year.clone());
                        d.search(Query::Text(a, b, y));
                    }
                });
                if ui
                    .add_enabled(
                        d.job.is_none() && !d.files.is_empty(),
                        egui::Button::new(tr("By track lengths")).min_size(egui::vec2(0.0, 28.0)),
                    )
                    .on_hover_text(tr(
                        "Find the album from the selected files' play times (like freedb)",
                    ))
                    .clicked()
                {
                    let secs: Vec<u64> = d.files.iter().map(|&i| self.tracks[i].seconds).collect();
                    d.search(Query::Lengths(secs));
                }
                if let Some(&i) = d.files.first() {
                    if ui
                        .add_enabled(
                            d.job.is_none(),
                            egui::Button::new(tr("Identify first file · AcoustID")),
                        )
                        .on_hover_text(self.tracks[i].file_name())
                        .clicked()
                    {
                        let t = &self.tracks[i];
                        d.search(Query::Fingerprint(t.path.clone(), t.seconds));
                    }
                }
                if ui
                    .add(crate::theme::ghost_button(ui, tr("Fill from selection")))
                    .on_hover_text(tr(
                        "Take artist, album and year from the first selected file",
                    ))
                    .clicked()
                {
                    if let Some(&i) = d.files.first() {
                        let t = &self.tracks[i];
                        d.artist = t.get(Field::Artist).to_string();
                        d.album = t.get(Field::Album).to_string();
                        d.year = t.get(Field::Year).to_string();
                    }
                }
            });
        });
        if !d.busy.is_empty() {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                crate::ui_loading::wave(ui, egui::vec2(48.0, 18.0), None);
                ui.label(&d.busy);
            });
        }
        if !d.error.is_empty() {
            ui.add_space(4.0);
            ui.colored_label(pal.err, &d.error);
        }
        ui.add_space(6.0);
        let footer_h = 50.0;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .max_height((ui.available_height() - footer_h).max(80.0))
            .show(ui, |ui| {
                ui.label(
                    RichText::new(tr("Albums found"))
                        .strong()
                        .color(pal.accent_fg),
                );
                ui.add_space(4.0);
                if !d.results.is_empty() {
                    egui::Frame::new()
                        .fill(pal.surface)
                        .stroke(egui::Stroke::new(1.0, pal.border))
                        .corner_radius(6.0)
                        .inner_margin(egui::Margin::same(6))
                        .show(ui, |ui| {
                            egui::ScrollArea::vertical()
                                .id_salt("web_results")
                                .max_height(150.0)
                                .show(ui, |ui| {
                                    for k in 0..d.results.len() {
                                        let r = &d.results[k];
                                        let mut label = format!(
                                            "{} - {} ({}) [{}",
                                            r.artist,
                                            r.title,
                                            r.date,
                                            trf("{} tracks", &[&r.track_count])
                                        );
                                        if !r.format.is_empty() {
                                            label.push_str(&format!(", {}", r.format));
                                        }
                                        if !r.country.is_empty() {
                                            label.push_str(&format!(", {}", r.country));
                                        }
                                        label.push(']');
                                        label.push_str(&format!(
                                            " · {} · {} · {}",
                                            r.origin.description(),
                                            r.label,
                                            r.score
                                        ));
                                        if ui.selectable_label(d.sel == Some(k), label).clicked() {
                                            if d.sel != Some(k) {
                                                d.clear_release();
                                                d.cancel = Default::default();
                                                d.job = None;
                                                d.busy.clear();
                                            }
                                            d.sel = Some(k);
                                        }
                                    }
                                });
                        });
                    ui.add_space(4.0);
                }
                let can_load = d.sel.is_some() && d.job.is_none();
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(
                            can_load,
                            egui::Button::new(RichText::new(tr("Load Album!")).strong()),
                        )
                        .clicked()
                    {
                        let id = d.results[d.sel.unwrap()].id.clone();
                        d.clear_release();
                        d.start(tr("Loading album..."), move || {
                            WebMsg::Detail(Catalog.album(&id))
                        });
                    }
                    if ui
                        .add_enabled(
                            d.job.is_none() && d.detail.is_some(),
                            egui::Button::new(tr("Load Cover Art")),
                        )
                        .clicked()
                    {
                        let id = d.detail.as_ref().unwrap().id.clone();
                        d.start(tr("Loading cover art..."), move || {
                            WebMsg::Pictures(provider::pictures(&id))
                        });
                    }
                    if ui.button(tr("Search for cover art")).clicked() {
                        let url = web::cover_search_url(
                            &self.s.cover_search_url,
                            &d.artist,
                            &d.album,
                            &d.year,
                            "",
                        );
                        ctx.open_url(egui::OpenUrl::new_tab(url));
                    }
                });
                if let Some(a) = &d.detail {
                    ui.add_space(6.0);
                    ui.separator();
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(format!(
                            "{} - {} ({}) {}{}",
                            a.artist,
                            a.title,
                            a.date,
                            trf("{} tracks", &[&a.tracks.len()]),
                            if a.label.is_empty() {
                                String::new()
                            } else {
                                format!(", {}", a.label)
                            }
                        ))
                        .strong(),
                    );
                    let (nf, nt) = (d.files.len(), a.tracks.len());
                    if nf != nt {
                        ui.colored_label(
                            pal.warn,
                            trf(
                                "{} files selected but the album has {} tracks.",
                                &[&nf, &nt],
                            ),
                        );
                    }
                    ui.small(format!("MusicBrainz · {}", a.id));
                    ui.collapsing(tr("Match files to tracks"), |ui| {
                        if ui.button(tr("Match by disc, track and duration")).clicked() {
                            d.pair_rev = d.pair_rev.wrapping_add(1);
                            d.pairs = provider::pair(&d.files, &self.tracks, a);
                        }
                        if ui.button(tr("Use current file order")).clicked() {
                            d.pair_rev = d.pair_rev.wrapping_add(1);
                            d.pairs.clear();
                        }
                        if !d.pairs.is_empty() {
                            for &i in &d.files {
                                let j = d.pairs.entry(i).or_default();
                                let old = *j;
                                ui.label(self.tracks[i].file_name());
                                let label = |r: &web::TrackInfo| {
                                    format!(
                                        "{}.{} · {} ({}:{:02})",
                                        r.disc,
                                        r.number,
                                        r.title,
                                        r.seconds / 60,
                                        r.seconds % 60
                                    )
                                };
                                egui::ComboBox::from_id_salt(("pair", i))
                                    .selected_text(
                                        j.and_then(|k| a.tracks.get(k))
                                            .map(label)
                                            .unwrap_or_else(|| tr("Skip").into()),
                                    )
                                    .show_ui(ui, |ui| {
                                        ui.selectable_value(j, None, tr("Skip"));
                                        for (k, r) in a.tracks.iter().enumerate() {
                                            ui.selectable_value(j, Some(k), label(r));
                                        }
                                    });
                                if old != *j {
                                    d.pair_rev = d.pair_rev.wrapping_add(1);
                                }
                            }
                        }
                    });
                }
                if let Some(pic) = d.pictures.get(d.picture) {
                    ui.label(format!(
                        "Cover Art Archive · {}/{} · {}",
                        d.picture + 1,
                        d.pictures.len(),
                        pic.kind
                    ));
                    ui.add_enabled_ui(d.job.is_none(), |ui| {
                        ui.horizontal(|ui| {
                            if ui
                                .add_enabled(d.picture > 0, egui::Button::new("◀"))
                                .clicked()
                            {
                                d.picture -= 1;
                                d.request_picture();
                            }
                            if ui
                                .add_enabled(
                                    d.picture + 1 < d.pictures.len(),
                                    egui::Button::new("▶"),
                                )
                                .clicked()
                            {
                                d.picture += 1;
                                d.request_picture();
                            }
                        });
                    });
                }
                ui.add_space(6.0);
                ui.separator();
                ui.add_space(4.0);
                ui.label(
                    RichText::new(tr("Write to tags"))
                        .strong()
                        .color(pal.accent_fg),
                );
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    for &f in WEB_FIELDS {
                        let mut on = d.write.contains(&f);
                        if ui.checkbox(&mut on, tr(f.label())).changed() {
                            if on {
                                d.write.insert(f);
                            } else {
                                d.write.remove(&f);
                            }
                        }
                    }
                    ui.add_enabled(
                        d.cover.is_some(),
                        egui::Checkbox::new(&mut d.write_cover, tr("Cover art")),
                    );
                });
                if let Some(bytes) = &d.cover {
                    if let Ok((w, h)) = image::ImageReader::new(std::io::Cursor::new(bytes))
                        .with_guessed_format()
                        .unwrap()
                        .into_dimensions()
                    {
                        ui.label(format!(
                            "{w} × {h} · {} KiB · {:?}",
                            bytes.len().div_ceil(1024),
                            track::mime_for(bytes)
                        ));
                    }
                    ui.add_enabled_ui(d.write_cover, |ui| {
                        ui.checkbox(&mut d.save_folder, tr("Also save next to album"));
                    });
                    if ui
                        .add_enabled(
                            !d.files.is_empty(),
                            egui::Button::new(tr("Save artwork separately...")),
                        )
                        .clicked()
                    {
                        let ext = if bytes.starts_with(b"\x89PNG") {
                            "png"
                        } else {
                            "jpg"
                        };
                        if let Some(path) = rfd::FileDialog::new()
                            .set_directory(self.tracks[d.files[0]].folder())
                            .set_file_name(format!("folder.{ext}"))
                            .save_file()
                        {
                            let dest = path.with_extension(ext);
                            if let Err(e) = crate::file_ops::write_new(&dest, bytes) {
                                d.error = e
                            } else {
                                self.folder_cover.key.clear();
                                self.status = dest.display().to_string();
                            }
                        }
                    }
                }
                if let Some(t) = &d.cover_tex {
                    ui.add_space(4.0);
                    ui.add(
                        egui::Image::new(t)
                            .max_size(egui::vec2(140.0, 140.0))
                            .corner_radius(8.0),
                    );
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(tr("After writing, run action:")).color(pal.muted));
                    let name = d
                        .action_after
                        .and_then(|k| self.s.actions.get(k))
                        .map(|a| a.name.clone())
                        .unwrap_or_else(|| tr("(none)").into());
                    egui::ComboBox::from_id_salt("web_action")
                        .selected_text(name)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut d.action_after, None, tr("(none)"));
                            for (k, a) in self.s.actions.iter().enumerate() {
                                ui.selectable_value(&mut d.action_after, Some(k), &a.name);
                            }
                        });
                });
            });
        ui.add_space(4.0);
        ui.separator();
        ui.add_space(4.0);
        let mut seen = std::collections::HashSet::new();
        let paired: Vec<_> = d
            .files
            .iter()
            .enumerate()
            .filter_map(|(k, &i)| d.paired(i, k))
            .filter(|&j| d.detail.as_ref().is_some_and(|a| j < a.tracks.len()))
            .collect();
        let dup = paired.iter().any(|j| !seen.insert(*j));
        if dup {
            ui.colored_label(pal.err, tr("Each album track can only be paired once."));
        }
        let n = if dup || d.job.is_some() {
            0
        } else {
            paired.len()
        };
        ui.add_enabled_ui(d.detail.is_some() && n > 0, |ui| {
            if crate::theme::add_primary(ui, trf("💾 Write Album to {} File(s)", &[&n]))
                .on_hover_text("Ctrl+Enter")
                .clicked()
            {
                write = true;
            }
        });
        if write || apply {
            if d.detail.is_some() && n > 0 {
                self.s.web_action_after = d.action_after;
                self.file_job = Some(Box::new(move |app| {
                    app.write_web_album(&d);
                    app.dlg.web = Some(d);
                }));
                return;
            }
        }
        self.dlg.web = Some(d);
    }

    pub(crate) fn write_web_album(&mut self, d: &WebDlg) {
        let Some(a) = &d.detail else { return };
        let original_cover = d.cover.as_ref().filter(|_| d.write_cover);
        if let Some(c) = original_cover {
            if let Err(e) = provider::validate(c) {
                self.dlg.message = Some(e);
                return;
            }
        }
        let resized_cover = original_cover
            .filter(|_| self.s.resize_cover_on_add)
            .and_then(|data| {
                track::resize_image(
                    data,
                    self.s.cover_max_dim,
                    self.s.cover_jpeg_quality,
                    self.s.cover_convert_jpeg,
                )
            });
        let mut edits = vec![];
        let total = d.files.len();
        for (k, &i) in d.files.iter().take(total).enumerate() {
            let Some(at) = d.paired(i, k).and_then(|j| a.tracks.get(j)) else {
                continue;
            };
            self.progress_file(self.tracks[i].file_name());
            let mut ch: BTreeMap<Field, String> = BTreeMap::new();
            let mut put = |f: Field, v: String| {
                if d.write.contains(&f) && !v.is_empty() {
                    ch.insert(f, v);
                }
            };
            put(Field::Title, at.title.clone());
            put(Field::Artist, at.artist.clone());
            put(Field::Album, a.title.clone());
            put(Field::Year, a.date.chars().take(4).collect());
            put(
                Field::Track,
                if self.s.web_track_xx_xx {
                    format!("{:02}/{:02}", at.number, at.total)
                } else {
                    format!("{:02}", at.number)
                },
            );
            if at.disc_total > 1 {
                put(Field::Disc, format!("{}/{}", at.disc, at.disc_total));
            }
            put(Field::Genre, a.genre.clone());
            put(Field::Label, a.label.clone());
            put(Field::CatalogNr, a.catalog.clone());
            if a.compilation {
                put(Field::Compilation, "1".into());
                put(Field::AlbumArtist, "Various Artists".into());
            } else if self.s.web_copy_artist_to_album_artist {
                put(Field::AlbumArtist, a.artist.clone());
            }
            edits.push((i, ch));
        }
        let origin = d
            .sel
            .and_then(|k| d.results.get(k))
            .map(|r| r.origin.description())
            .unwrap_or_else(|| "MusicBrainz".into());
        let album = crate::review::Album {
            source: format!(
                "{} · {}{}",
                origin,
                a.id,
                if original_cover.is_some() {
                    " · Cover Art Archive"
                } else {
                    ""
                }
            ),
            original: original_cover.filter(|_| d.save_folder).cloned(),
            embedded: resized_cover.or_else(|| original_cover.cloned()),
            action: d.action_after,
            total: d.files.len(),
        };
        self.prepare_review(edits, album, vec![]);
    }

    pub(crate) fn finish_album(
        &mut self,
        album: &crate::review::Album,
        saved: &[usize],
        art_file: Option<usize>,
        errors: &mut Vec<String>,
    ) {
        if let (Some(c), Some(first)) = (&album.original, art_file) {
            let folder = self.tracks[first].folder();
            let mut name = crate::text::sanitize_component(&crate::app::expand_quick_mask(
                &self.s.cover_file_name,
                &self.tracks[first],
            ));
            if name.trim().is_empty() {
                name = "folder".into();
            }
            if let Err(e) = self.logged("cover", &folder, None, || {
                track::write_folder_picture(&folder, &name, c)
            }) {
                errors.push(format!("{}: {e}", folder.display()));
            }
            self.folder_cover.key.clear();
        }
        if let Some(k) = album.action.filter(|_| !saved.is_empty()) {
            let allow_folder = saved.len() == album.total;
            if !allow_folder && self.s.actions.get(k).is_some_and(|a| a.use_folder_mask) {
                errors.push(tr("Folder action skipped because some files were not written").into());
            }
            self.run_action_on(k, saved.to_vec(), allow_folder);
            if let Some(e) = self.dlg.message.take() {
                errors.push(e);
            }
        }
    }
}
