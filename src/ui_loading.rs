//! Progress card and completion toast for reading, saving, renaming, batch tag work and web lookups.
//!
//! The progress bar is a sound wave that lights up from left to right, with an orange playhead.
//! The card keeps one height and place whatever it shows, and only fades in: nothing slides.

use crate::app::{App, FileProgress};
use crate::i18n::{tr, trf};
use crate::theme;
use eframe::egui::{self, Color32, Context, CornerRadius, Margin, Pos2, Rect, RichText, Shadow, Stroke, Vec2};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

const SHOW_AFTER: Duration = Duration::from_millis(250);
const FADE_IN: Duration = Duration::from_millis(180);
const FRAME: Duration = Duration::from_millis(16);
const TOAST_TOTAL: Duration = Duration::from_millis(2800);
const TOAST_FADE: Duration = Duration::from_millis(400);

#[derive(Clone, Copy)]
struct CardStats {
    saved: usize,
    skipped: usize,
    failed: usize,
}

struct ProgressCardSpec<'a> {
    title: &'a str,
    subtitle: &'a str,
    lines: &'a [String],
    active_file: &'a str,
    total: usize,
    done: usize,
    stats: Option<CardStats>,
    elapsed: Duration,
    eta: Option<Duration>,
    cancelling: bool,
    stop_label: &'a str,
}

pub fn file_progress_popup(ctx: &Context, progress: &FileProgress, elapsed: Duration) {
    ctx.request_repaint_after(FRAME);
    if elapsed < SHOW_AFTER {
        return;
    }
    let done = progress.saved + progress.failed + progress.skipped;
    let fallback = tr("Processing files…");
    let title = if progress.title.is_empty() { &fallback } else { progress.title.as_str() };
    let eta = (done > 0 && done < progress.total)
        .then(|| elapsed.mul_f64((progress.total - done) as f64 / done as f64));
    let cancelling = progress.cancel.load(Ordering::Relaxed);
    let stop_label = if cancelling { tr("Stopping…") } else { tr("Stop") };

    let spec = ProgressCardSpec {
        title,
        subtitle: &progress.subtitle,
        lines: &[],
        active_file: &progress.current,
        total: progress.total,
        done,
        stats: Some(CardStats {
            saved: progress.saved,
            skipped: progress.skipped,
            failed: progress.failed,
        }),
        elapsed,
        eta,
        cancelling,
        stop_label,
    };

    if render_progress_card(ctx, ctx.content_rect(), "file_progress_popup_scrim", "file_progress_popup", &spec) {
        progress.cancel.store(true, Ordering::Relaxed);
    }
}

fn mmss(d: Duration) -> String {
    let s = d.as_secs();
    format!("{}:{:02}", s / 60, s % 60)
}

/// The light of the wave at `t` (0 left … 1 right): the blue and mint of the app icon.
fn wave_colour(p: &theme::Pal, t: f32) -> Color32 {
    theme::mix(p.accent, p.accent_glow, t.clamp(0.0, 1.0).powf(0.8))
}

/// How loud the made-up song is at bar `i`, 0.2 … 1.0: phrases that swell and fade, with a beat.
fn loudness(i: usize) -> f32 {
    let x = i as f32;
    let phrase = (x * 0.17).sin().abs() * 0.55 + (x * 0.071 + 0.9).sin().abs() * 0.45;
    let beat = [1.0, 0.58, 0.8, 0.46, 0.92, 0.66][i % 6];
    0.2 + 0.8 * phrase * beat
}

/// Progress as a sound wave: `done` (0 … 1) of it is lit and the bars dance around the playhead.
/// Without a known total, a swell of light travels through it.
pub fn wave(ui: &mut egui::Ui, size: Vec2, done: Option<f32>) {
    let p = theme::pal(ui);
    let dark = ui.visuals().dark_mode;
    let time = ui.input(|i| i.time);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let painter = ui.painter();
    let large = rect.height() > 30.0;
    let (bar, gap) = if large { (4.0, 3.0) } else { (2.0, 2.0) };
    let count = ((rect.width() + gap) / (bar + gap)).floor().max(1.0) as usize;
    let left = rect.center().x - (count as f32 * (bar + gap) - gap) / 2.0;
    let unlit = theme::mix(p.surface_alt, p.accent, if dark { 0.22 } else { 0.18 });

    let head = done.map(|d| left + (count as f32 * (bar + gap) - gap) * d.clamp(0.0, 1.0));
    if let Some(x) = head.filter(|_| large) {
        let at = Pos2::new(x, rect.center().y);
        painter.add(theme::glow(at, rect.height() * 1.25, p.accent_glow.gamma_multiply(if dark { 0.26 } else { 0.22 })));
        painter.add(theme::glow(at, rect.height() * 0.6, p.spark.gamma_multiply(if dark { 0.34 } else { 0.26 })));
    }
    for i in 0..count {
        let x = left + i as f32 * (bar + gap);
        let t = (i as f32 + 0.5) / count as f32;
        let dance = ((time * 9.0 + i as f64 * 1.9).sin() * 0.5 + 0.5) as f32;
        let (lit, near) = match head {
            Some(h) => (((h - x) / bar).clamp(0.0, 1.0), (-((x + bar / 2.0 - h) / (6.0 * (bar + gap))).powi(2)).exp()),
            None => {
                let at = (time * 0.5).fract() as f32 * 1.6 - 0.3;
                let near = (-((t - at) / 0.13).powi(2)).exp();
                (near, near)
            }
        };
        let breath = 0.94 + 0.06 * (time * 2.4 + i as f64 * 0.45).sin() as f32;
        let calm = loudness(i) * (0.62 + 0.38 * lit) * breath;
        let height = calm + (0.3 + 0.7 * dance - calm) * near * 0.75;
        let h = (rect.height() * height).max(bar);
        let colour = theme::mix(unlit, wave_colour(&p, t), lit);
        painter.rect_filled(Rect::from_center_size(Pos2::new(x + bar / 2.0, rect.center().y), Vec2::new(bar, h)), bar / 2.0, colour);
    }
    if let Some(x) = head {
        let w = if large { 3.0 } else { 2.0 };
        painter.rect_filled(Rect::from_center_size(Pos2::new(x, rect.center().y), Vec2::new(w, rect.height())), w / 2.0, p.spark);
    }
}

/// Dim what is behind the card, with two slow lights in it.
fn paint_backdrop(painter: &egui::Painter, area: Rect, v: &egui::Visuals, fade: f32, time: f64) {
    let dark = v.dark_mode;
    let p = theme::palette(dark);
    let scrim = v.panel_fill.gamma_multiply(if dark { 0.84 } else { 0.74 });
    painter.rect_filled(area, 0.0, scrim.gamma_multiply(fade));
    let r = area.width().min(area.height());
    let drift = |speed: f64, phase: f64| ((time * speed + phase).sin()) as f32;
    let strength = if dark { 0.34 } else { 0.24 } * fade;
    let blue = area.center() + Vec2::new(-r * (0.34 + 0.05 * drift(0.5, 0.0)), -r * (0.16 + 0.04 * drift(0.37, 1.0)));
    let mint = area.center() + Vec2::new(r * (0.36 + 0.05 * drift(0.43, 2.0)), r * (0.18 + 0.04 * drift(0.31, 4.0)));
    painter.add(theme::glow(blue, r * 0.62, p.accent.gamma_multiply(strength)));
    painter.add(theme::glow(mint, r * 0.55, p.accent_glow.gamma_multiply(strength * 0.7)));
}

/// A row that keeps its height whatever is in it, filled from the right.
fn row(ui: &mut egui::Ui, height: f32, add: impl FnOnce(&mut egui::Ui)) {
    let size = Vec2::new(ui.available_width(), height);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::right_to_left(egui::Align::Center)));
    add(&mut inner);
}

/// The rest of a `row`, from the left.
fn rest(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), add);
}

fn render_progress_card(ctx: &Context, area: Rect, scrim_id: &'static str, card_id: &'static str, spec: &ProgressCardSpec<'_>) -> bool {
    let mut stop_clicked = false;
    let time = ctx.input(|i| i.time);
    let fade = (spec.elapsed.saturating_sub(SHOW_AFTER).as_secs_f32() / FADE_IN.as_secs_f32()).clamp(0.0, 1.0);
    // Glide between counts. Until the total is known, stay at the start.
    let part = if spec.total > 0 { (spec.done as f32 / spec.total as f32).clamp(0.0, 1.0) } else { 0.0 };
    let glide = ctx.animate_value_with_time(egui::Id::unique((card_id, "part")), part, if spec.total > 0 { 0.3 } else { 0.0 });

    egui::Area::new(egui::Id::unique(scrim_id)).order(egui::Order::Foreground).fixed_pos(area.min).interactable(true).show(ctx, |ui| {
        let painter = ui.painter().with_clip_rect(area);
        paint_backdrop(&painter, area, ui.visuals(), fade, time);
        ui.allocate_exact_size(area.size(), egui::Sense::click());
    });

    let card_w = 480.0_f32.min((area.width() - 72.0).max(220.0));
    egui::Area::new(egui::Id::unique(card_id))
        .order(egui::Order::Foreground)
        .pivot(egui::Align2::CENTER_CENTER)
        .fixed_pos(area.center())
        .interactable(true)
        .show(ctx, |ui| {
            ui.multiply_opacity(fade);
            let p = theme::pal(ui);
            let dark = ui.visuals().dark_mode;
            let shadow = Shadow {
                offset: [0, 14],
                blur: 44,
                spread: 0,
                color: if dark { Color32::from_black_alpha(190) } else { p.accent.gamma_multiply(0.15) },
            };
            egui::Frame::new()
                .fill(p.surface)
                .stroke(Stroke::new(1.0, theme::mix(p.border, p.accent, 0.4)))
                .corner_radius(CornerRadius::same(14))
                .shadow(shadow)
                .inner_margin(Margin::symmetric(24, 20))
                .show(ui, |ui| {
                    ui.set_width(card_w);
                    let line = ui.text_style_height(&egui::TextStyle::Body);

                    // What is going on, and how far it is in figures large enough to read from afar.
                    row(ui, line * 2.6, |ui| {
                        let figure = if spec.total > 0 { format!("{}%", (part * 100.0).floor() as u32) } else { mmss(spec.elapsed) };
                        ui.label(RichText::new(figure).strong().size(line * 1.9).color(p.accent_fg));
                        ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                            ui.add(egui::Label::new(RichText::new(spec.title).strong().size(line * 1.05)).truncate());
                            ui.add(egui::Label::new(RichText::new(spec.subtitle).small().color(p.muted)).truncate()).on_hover_text(spec.subtitle);
                        });
                    });
                    ui.add_space(12.0);
                    wave(ui, Vec2::new(card_w, 76.0), (spec.total > 0).then_some(glide));
                    ui.add_space(12.0);

                    row(ui, line * 1.3, |ui| {
                        ui.label(RichText::new(trf("Elapsed: {}", &[&mmss(spec.elapsed)])).small().color(p.muted));
                        if let Some(eta) = spec.eta {
                            ui.label(RichText::new(trf("ETA: {}", &[&mmss(eta)])).small().strong().color(p.accent_fg));
                        }
                        rest(ui, |ui| {
                            if spec.total > 0 {
                                ui.label(RichText::new(format!("{} / {}", spec.done, spec.total)).strong());
                                let secs = spec.elapsed.as_secs_f64();
                                if spec.done > 0 && secs >= 0.35 {
                                    let rate = format!("{:.1}", spec.done as f64 / secs);
                                    ui.label(RichText::new(trf("{} files/s", &[&rate])).small().color(p.muted));
                                }
                            } else if let Some(l) = spec.lines.first() {
                                ui.add(egui::Label::new(RichText::new(l).strong()).truncate());
                            }
                        });
                    });
                    ui.add_space(4.0);
                    row(ui, line * 1.3, |ui| {
                        rest(ui, |ui| {
                            ui.add(egui::Label::new(RichText::new(spec.active_file).color(p.muted)).truncate()).on_hover_text(spec.active_file);
                        });
                    });
                    ui.add_space(10.0);

                    row(ui, 30.0, |ui| {
                        if ui.add_enabled(!spec.cancelling, egui::Button::new(spec.stop_label)).clicked() {
                            stop_clicked = true;
                        }
                        let Some(s) = spec.stats.filter(|_| spec.total > 0) else { return };
                        rest(ui, |ui| {
                            let tint = |c: Color32| theme::mix(p.surface_alt, c, if dark { 0.20 } else { 0.14 });
                            let saved = if spec.title == tr("Analyzing audio") { tr("Analyzed") } else { tr("Saved") };
                            theme::badge(ui, format!("✓ {saved}: {}", s.saved), tint(p.ok), p.ok);
                            if s.skipped > 0 || spec.cancelling {
                                theme::badge(ui, format!("• {}: {}", tr("Skipped"), s.skipped), p.warn_soft, p.warn);
                            }
                            if s.failed > 0 {
                                theme::badge(ui, format!("✕ {}: {}", tr("Failed"), s.failed), tint(p.err), p.err);
                            }
                        });
                    });
                });
        });
    stop_clicked
}

/// What the in-app overlay card shows.
struct Card {
    title: String,
    subtitle: String,
    lines: Vec<String>,
    active_file: String,
    total: usize,
    done: usize,
    since: Instant,
    eta: Option<Duration>,
    stop: &'static str,
}

/// Everything on screen now, to keep showing it while a worker thread owns the `App`.
pub fn snapshot(ctx: &Context) -> Vec<egui::epaint::ClippedShape> {
    let back = egui::LayerId::background();
    let mut layers = vec![back];
    layers.extend(ctx.memory(|m| m.layer_ids().filter(|l| *l != back).collect::<Vec<_>>()));
    ctx.graphics(|g| layers.iter().filter_map(|l| g.get(*l)).flat_map(|l| l.all_entries().cloned()).collect())
}

pub fn show_snapshot(ctx: &Context, shapes: &[egui::epaint::ClippedShape]) {
    let painter = ctx.layer_painter(egui::LayerId::background());
    for s in shapes {
        painter.with_clip_rect(s.clip_rect).add(s.shape.clone());
    }
}

/// Progress for a check picture (`--mode saving --screenshot`).
pub fn saving_sample() -> FileProgress {
    FileProgress {
        title: trf("Saving tags to {} file(s)…", &[&24]),
        subtitle: "Open Skies".into(),
        total: 24,
        saved: 14,
        skipped: 1,
        current: "16 Aurora Field - Northern Lights.flac".into(),
        ..Default::default()
    }
}

impl App {
    /// A folder being read, for a check picture (`--mode loading --screenshot`).
    pub fn loading_sample(&mut self) {
        let (tx, rx) = std::sync::mpsc::channel();
        std::mem::forget(tx); // The channel must stay open.
        self.loading = Some(rx);
        self.load_started = Some(Instant::now() - Duration::from_secs(6));
        (self.load_found, self.load_done) = (1240, 806);
        self.load_current = "07 Aurora Field - Paper Boats.flac".into();
    }

    fn loading_card(&mut self) -> Option<Card> {
        if self.loading.is_some() {
            let since = self.load_started.unwrap_or_else(Instant::now);
            let subtitle = self.folder.to_string_lossy().to_string();
            let mut lines = Vec::new();
            let (title, active_file, total, done, eta) = if self.load_found == 0 {
                lines.push(trf("{} music file(s) found so far", &[&self.load_scanned]));
                let active = if self.load_scan_dir.is_empty() {
                    String::new()
                } else {
                    trf("Searching: {}", &[&self.load_scan_dir])
                };
                (tr("Looking for music files…").to_string(), active, 0, 0, None)
            } else {
                let f = self.load_done as f32 / self.load_found.max(1) as f32;
                let active = if self.load_current.is_empty() {
                    String::new()
                } else {
                    trf("Reading: {}", &[&self.load_current])
                };
                let elapsed = since.elapsed();
                let eta = (self.load_done > 0 && f > 0.02).then(|| elapsed.mul_f32((1.0 - f) / f));
                (tr("Reading tags…").to_string(), active, self.load_found, self.load_done, eta)
            };
            return Some(Card {
                title,
                subtitle,
                lines,
                active_file,
                total,
                done,
                since,
                eta,
                stop: "load",
            });
        }

        let web_busy = self.dlg.web.as_ref().filter(|d| d.job.is_some()).map(|d| d.busy.clone());
        match web_busy {
            Some(busy) => {
                let since = *self.web_job_since.get_or_insert_with(Instant::now);
                let title = if busy.is_empty() { tr("Loading…").to_string() } else { busy };
                Some(Card {
                    title,
                    subtitle: tr("MusicBrainz / Cover Art Archive (internet)").to_string(),
                    lines: Vec::new(),
                    active_file: String::new(),
                    total: 0,
                    done: 0,
                    since,
                    eta: None,
                    stop: "web",
                })
            }
            None => {
                self.web_job_since = None;
                None
            }
        }
    }

    pub fn loading_overlay(&mut self, ctx: &Context) {
        let Some(card) = self.loading_card() else { return };
        let elapsed = card.since.elapsed();
        ctx.request_repaint_after(FRAME);
        if elapsed < SHOW_AFTER {
            return;
        }
        // The whole middle panel, with the margin around the list.
        let area = self.central_rect.map_or_else(|| ctx.content_rect(), |r| r.expand(8.0));
        let stop_label = if card.stop == "load" {
            tr("Stop (keep the files read so far)")
        } else {
            tr("Cancel")
        };
        let spec = ProgressCardSpec {
            title: &card.title,
            subtitle: &card.subtitle,
            lines: &card.lines,
            active_file: &card.active_file,
            total: card.total,
            done: card.done,
            stats: None,
            elapsed,
            eta: card.eta,
            cancelling: false,
            stop_label,
        };
        if render_progress_card(ctx, area, "loading_card_scrim", "loading_card", &spec) {
            if card.stop == "load" {
                self.cancel_loading();
            } else if let Some(d) = self.dlg.web.as_mut() {
                d.cancel=Default::default();d.job = None; // ignore background response
                d.busy.clear();
                self.web_job_since = None;
            }
        }
    }

    pub fn toast_overlay(&mut self, ctx: &Context) {
        let Some(t) = self.toast.as_ref() else { return };
        let age = t.since.elapsed();
        if age >= TOAST_TOTAL {
            self.toast = None;
            return;
        }
        let fade_start = TOAST_TOTAL.saturating_sub(TOAST_FADE);
        let alpha = if age > fade_start {
            1.0 - ((age - fade_start).as_secs_f32() / TOAST_FADE.as_secs_f32()).clamp(0.0, 1.0)
        } else {
            (age.as_secs_f32() / 0.18).clamp(0.0, 1.0)
        };
        let enter_t = (age.as_secs_f32() / 0.22).clamp(0.0, 1.0);
        let pulse_ring = if age.as_secs_f32() < 0.65 {
            1.0 - (age.as_secs_f32() / 0.65)
        } else {
            0.0
        };
        ctx.request_repaint_after(Duration::from_millis(if enter_t < 1.0 || pulse_ring > 0.0 || age > fade_start { 24 } else { 150 }));

        let area = self.central_rect.unwrap_or_else(|| ctx.content_rect());
        let pos = Pos2::new(area.center().x, area.max.y - 20.0);
        let msg = t.message.clone();
        let is_err = t.is_err;

        egui::Area::new(egui::Id::unique("toast_overlay"))
            .order(egui::Order::Foreground)
            .pivot(egui::Align2::CENTER_BOTTOM)
            .fixed_pos(pos)
            .interactable(false)
            .show(ctx, |ui| {
                let p = theme::pal(ui);
                let dark = ui.visuals().dark_mode;
                let accent = if is_err { p.err } else { p.ok };
                let shadow = Shadow {
                    offset: [0, 6],
                    blur: 18,
                    spread: 1,
                    color: if dark {
                        Color32::from_black_alpha(140)
                    } else {
                        accent.gamma_multiply(0.22)
                    }
                    .gamma_multiply(alpha),
                };
                egui::Frame::new()
                    .fill(p.surface.gamma_multiply(alpha))
                    .stroke(Stroke::new(1.5, accent.gamma_multiply(0.70 * alpha)))
                    .corner_radius(CornerRadius::same(22))
                    .shadow(shadow)
                    .inner_margin(Margin::symmetric(16, 9))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let icon = if is_err { "!" } else { "✓" };
                            let badge = theme::badge(
                                ui,
                                icon,
                                theme::mix(p.surface_alt, accent, if dark { 0.28 } else { 0.20 }).gamma_multiply(alpha),
                                accent.gamma_multiply(alpha),
                            );
                            if pulse_ring > 0.0 {
                                ui.painter().circle_stroke(
                                    badge.rect.center(),
                                    11.0 + (1.0 - pulse_ring) * 14.0,
                                    Stroke::new(2.0, accent.gamma_multiply(pulse_ring * 0.55)),
                                );
                            }
                            ui.label(
                                RichText::new(&msg)
                                    .strong()
                                    .color(ui.visuals().strong_text_color().gamma_multiply(alpha)),
                            );
                        });
                    });
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{atomic::AtomicBool, Arc};

    fn run_frame(ctx: &Context, dark: bool, mut f: impl FnMut(&Context)) {
        ctx.set_visuals(theme::visuals(dark));
        let mut out = ctx.run_ui(Default::default(), |ui| f(ui.ctx()));
        out.textures_delta.clear();
    }

    #[test]
    fn renders_file_progress_popup_light_and_dark() {
        let ctx = Context::default();
        let progress = FileProgress {
            title: "Saving tags to 10 file(s)…".into(),
            subtitle: "Album Name".into(),
            total: 10,
            saved: 5,
            failed: 1,
            skipped: 1,
            current: "07 Song With Long Title.flac".into(),
            cancel: Arc::new(AtomicBool::new(false)),
        };
        for dark in [false, true] {
            run_frame(&ctx, dark, |ctx| {
                file_progress_popup(ctx, &progress, Duration::from_secs(2));
            });
        }
        assert!(!progress.cancel.load(Ordering::Relaxed));

        let indeterminate = FileProgress {
            total: 0,
            saved: 0,
            failed: 0,
            skipped: 0,
            ..progress
        };
        for dark in [false, true] {
            run_frame(&ctx, dark, |ctx| {
                file_progress_popup(ctx, &indeterminate, Duration::from_millis(120));
            });
        }
    }

    #[test]
    fn renders_loading_and_toast_overlays_light_and_dark() {
        let ctx = Context::default();
        let mut app = App::new(None, None);
        app.notify("Saved tag · song.flac", false);
        for dark in [false, true] {
            run_frame(&ctx, dark, |ctx| {
                app.toast_overlay(ctx);
            });
        }
        assert!(app.toast.is_some());

        // Also test loading_overlay during simulated web busy state > 250ms.
        let mut web_app = App::new(None, None);
        web_app.loading = None;
        web_app.web_job_since = Some(Instant::now() - Duration::from_secs(1));
        run_frame(&ctx, false, |ctx| {
            web_app.loading_overlay(ctx);
        });

        // Expired toast clears itself.
        if let Some(t) = app.toast.as_mut() {
            t.since = Instant::now() - Duration::from_secs(5);
        }
        run_frame(&ctx, false, |ctx| {
            app.toast_overlay(ctx);
        });
        assert!(app.toast.is_none());
    }
}
