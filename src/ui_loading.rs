//! High-impact kinetic progress overlay & completion toast for file loading, saving,
//! renaming, batch tag operations, and web metadata lookups.
//! Designed to pop vividly in both Light and Dark themes using only `theme::pal(ui)` tokens.

use crate::app::{App, FileProgress};
use crate::i18n::{tr, trf};
use crate::theme;
use eframe::egui::{self, Color32, Context, CornerRadius, Margin, Mesh, Pos2, Rect, RichText, Shadow, Shape, Stroke, Vec2};
use std::f32::consts::TAU;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

const SHOW_AFTER: Duration = Duration::from_millis(250);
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
    ctx.request_repaint_after(Duration::from_millis(24));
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

    if render_progress_card(ctx, ctx.content_rect(), "file_progress_popup_scrim", "file_progress_popup", false, &spec) {
        progress.cancel.store(true, Ordering::Relaxed);
    }
}

fn mmss(d: Duration) -> String {
    let s = d.as_secs();
    format!("{}:{:02}", s / 60, s % 60)
}

fn paint_backdrop(painter: &egui::Painter, area: Rect, p: &theme::Pal, dark: bool, dim_background: bool, time: f64) {
    if dim_background {
        let scrim = if dark {
            Color32::from_black_alpha(155)
        } else {
            theme::mix(p.surface_alt, p.accent_soft, 0.35).gamma_multiply(0.84)
        };
        painter.rect_filled(area, 0.0, scrim);
    } else {
        let base = if dark {
            theme::mix(p.surface, Color32::BLACK, 0.35)
        } else {
            theme::mix(p.surface_alt, p.accent_soft, 0.42)
        };
        painter.rect_filled(area, 0.0, base);
    }

    // Dynamic dual-pole color blooms that give Light Mode rich saturation and Dark Mode neon depth.
    let min_dim = area.width().min(area.height());
    let pulse = (time * 2.2).sin() as f32 * 0.5 + 0.5;
    let drift_x = (time * 0.7).sin() as f32 * min_dim * 0.06;
    let drift_y = (time * 0.55).cos() as f32 * min_dim * 0.04;

    let bloom_a = if dark { 0.14 } else { 0.16 };
    let bloom_b = if dark { 0.11 } else { 0.14 };

    let c1 = area.center() + Vec2::new(-min_dim * 0.18 + drift_x, -min_dim * 0.10 + drift_y);
    let c2 = area.center() + Vec2::new(min_dim * 0.18 - drift_x, min_dim * 0.10 - drift_y);
    painter.circle_filled(c1, min_dim * (0.36 + 0.03 * pulse), p.accent.gamma_multiply(bloom_a));
    painter.circle_filled(c2, min_dim * (0.34 - 0.02 * pulse), p.accent_glow.gamma_multiply(bloom_b));
    painter.circle_filled(area.center(), min_dim * (0.25 + 0.04 * pulse), p.accent_glow.gamma_multiply(if dark { 0.08 } else { 0.11 }));

    // Subtle rising musical light motes around the viewport.
    let colors = [p.accent, p.accent_glow, p.ok];
    for idx in 0..14_usize {
        let fi = idx as f32;
        let col = colors[idx % colors.len()];
        let speed = 0.06 + (idx % 4) as f32 * 0.022;
        let phase = ((time as f32 * speed + fi * 0.173).fract() + 1.0) % 1.0;
        let x_seed = ((fi * 0.618034).fract() - 0.5) * 0.86 + (time as f32 * 0.8 + fi).sin() * 0.025;
        let x = area.center().x + x_seed * area.width();
        let y = area.max.y - phase * area.height();
        let fade = (phase * std::f32::consts::PI).sin().max(0.0);
        let r = 2.4 + (idx % 3) as f32 * 1.4;
        let alpha = fade * if dark { 0.38 } else { 0.34 };
        painter.circle_filled(Pos2::new(x, y), r * 2.4, col.gamma_multiply(alpha * 0.35));
        painter.circle_filled(Pos2::new(x, y), r, col.gamma_multiply(alpha));
    }
}

fn draw_kinetic_emblem(ui: &mut egui::Ui, p: &theme::Pal, dark: bool, time: f64) {
    let size = 54.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    let center = rect.center();
    let painter = ui.painter();

    let pulse = ((time * 4.5).sin() as f32 * 0.5 + 0.5).clamp(0.0, 1.0);
    // Expanding harmonic halo
    painter.circle_filled(
        center,
        26.5 + pulse * 3.5,
        p.accent_glow.gamma_multiply(if dark { 0.16 } else { 0.22 }),
    );
    let badge_bg = if dark {
        p.surface_alt
    } else {
        theme::mix(p.surface_alt, p.accent_soft, 0.78)
    };
    let badge_border = theme::mix(p.border, p.accent, if dark { 0.45 } else { 0.55 });
    painter.circle(center, 20.5, badge_bg, Stroke::new(1.5, badge_border));

    // Outer rotating comet arc
    let arc_pts = 20_usize;
    let start_ang = (time * 3.4) as f32;
    let span = TAU * 0.64;
    let mut tip = center;
    for i in 0..arc_pts {
        let t0 = i as f32 / arc_pts as f32;
        let t1 = (i + 1) as f32 / arc_pts as f32;
        let a0 = start_ang + t0 * span;
        let a1 = start_ang + t1 * span;
        let r = 23.5;
        let p0 = center + Vec2::new(a0.cos(), a0.sin()) * r;
        let p1 = center + Vec2::new(a1.cos(), a1.sin()) * r;
        let c = theme::mix(p.accent, p.accent_glow, t1).gamma_multiply(0.18 + 0.82 * t1);
        painter.line_segment([p0, p1], Stroke::new(3.2, c));
        tip = p1;
    }
    painter.circle_filled(tip, 4.4, p.accent_glow.gamma_multiply(0.45));
    painter.circle_filled(tip, 2.4, Color32::WHITE);

    // Inner counter-rotating accent arc
    let inner_ang = -(time * 2.3) as f32;
    let inner_span = TAU * 0.36;
    for i in 0..10_usize {
        let t0 = i as f32 / 10.0;
        let t1 = (i + 1) as f32 / 10.0;
        let a0 = inner_ang + t0 * inner_span;
        let a1 = inner_ang + t1 * inner_span;
        let r = 17.5;
        let p0 = center + Vec2::new(a0.cos(), a0.sin()) * r;
        let p1 = center + Vec2::new(a1.cos(), a1.sin()) * r;
        painter.line_segment([p0, p1], Stroke::new(2.0, p.ok.gamma_multiply(0.25 + 0.75 * t1)));
    }

    // 5 dancing music spectrum bars at core
    let bar_count = 5;
    let bar_w = 2.6;
    let gap = 1.6;
    let total_w = bar_count as f32 * bar_w + (bar_count - 1) as f32 * gap;
    let x0 = center.x - total_w * 0.5;
    for b in 0..bar_count {
        let wave = ((time * 7.5 + b as f64 * 1.15).sin() * 0.5 + 0.5) as f32;
        let h = 5.0 + wave * 12.0;
        let bx = x0 + b as f32 * (bar_w + gap);
        let bar_rect = Rect::from_min_max(
            Pos2::new(bx, center.y - h * 0.5),
            Pos2::new(bx + bar_w, center.y + h * 0.5),
        );
        let bar_col = theme::mix(p.accent, p.accent_glow, b as f32 / (bar_count - 1) as f32);
        painter.rect_filled(bar_rect, CornerRadius::same(1), bar_col);
    }
}

fn multi_stop_color(t: f32, p: &theme::Pal) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.55 {
        theme::mix(p.accent, p.accent_glow, t / 0.55)
    } else {
        theme::mix(p.accent_glow, p.ok, (t - 0.55) / 0.45)
    }
}

fn paint_capsule_gradient(painter: &egui::Painter, rect: Rect, stops_offset: f32, p: &theme::Pal) {
    if rect.width() < 2.0 || rect.height() < 2.0 {
        return;
    }
    let radius = (rect.height() * 0.5).min(rect.width() * 0.5);
    let cy = rect.center().y;
    let steps = 22_usize;
    let mut mesh = Mesh::default();

    for i in 0..=steps {
        let frac = i as f32 / steps as f32;
        let x = rect.min.x + rect.width() * frac;
        let dx_left = radius - (x - rect.min.x);
        let dx_right = radius - (rect.max.x - x);
        let hh = if dx_left > 0.0 {
            (radius * radius - dx_left * dx_left).max(0.0).sqrt()
        } else if dx_right > 0.0 {
            (radius * radius - dx_right * dx_right).max(0.0).sqrt()
        } else {
            radius
        };

        let base = multi_stop_color((frac + stops_offset).fract().clamp(0.0, 1.0), p);
        let top_col = theme::mix(base, Color32::WHITE, 0.34);
        let bot_col = theme::mix(base, p.accent, 0.15);
        mesh.colored_vertex(Pos2::new(x, cy - hh), top_col);
        mesh.colored_vertex(Pos2::new(x, cy + hh), bot_col);
    }
    for i in 0..steps as u32 {
        let k = i * 2;
        mesh.add_triangle(k, k + 1, k + 2);
        mesh.add_triangle(k + 1, k + 3, k + 2);
    }
    painter.add(Shape::mesh(mesh));
}

fn draw_explosive_progress_bar(ui: &mut egui::Ui, total: usize, done: usize) {
    let p = theme::pal(ui);
    let dark = ui.visuals().dark_mode;
    let desired = Vec2::new(ui.available_width(), 18.0);
    let (rect, _) = ui.allocate_exact_size(desired, egui::Sense::hover());
    let radius = 9_u8;

    let track_fill = if dark {
        p.surface_alt
    } else {
        theme::mix(p.surface_alt, p.accent_soft, 0.45)
    };
    let track_border = theme::mix(p.border, p.accent, if dark { 0.2 } else { 0.35 });
    ui.painter().rect(
        rect,
        CornerRadius::same(radius),
        track_fill,
        Stroke::new(1.0, track_border),
        egui::StrokeKind::Inside,
    );

    let time = ui.ctx().input(|i| i.time);
    let fill_rect = if total > 0 {
        let frac = (done as f32 / total as f32).clamp(0.0, 1.0);
        if frac <= 0.0 {
            return;
        }
        let w = (rect.width() * frac).max(18.0).min(rect.width());
        Rect::from_min_size(rect.min, Vec2::new(w, rect.height()))
    } else {
        let pill_w = (rect.width() * 0.36).max(48.0);
        let travel = (rect.width() - pill_w).max(0.0);
        let phase = (time * 1.25).fract() as f32;
        let eased = 0.5 - 0.5 * (phase * TAU).cos();
        let x = rect.min.x + travel * eased;
        Rect::from_min_size(Pos2::new(x, rect.min.y), Vec2::new(pill_w, rect.height()))
    };

    // Ambient outer glow around active bar — makes Light Mode radiate crisp cyan-blue energy.
    ui.painter().rect_filled(
        fill_rect.expand(3.0),
        CornerRadius::same(12),
        p.accent_glow.gamma_multiply(if dark { 0.22 } else { 0.26 }),
    );
    ui.painter().rect_filled(fill_rect, CornerRadius::same(radius), p.accent);
    paint_capsule_gradient(ui.painter(), fill_rect, (time * 0.18).fract() as f32, &p);

    // Moving glossy energy shimmer sweeping left-to-right across the bar.
    if fill_rect.width() > 36.0 {
        let sweep_w = 54.0_f32.min(fill_rect.width() * 0.45);
        let sweep_phase = (time * 1.15).fract() as f32;
        let start = fill_rect.min.x + (fill_rect.width() + sweep_w) * sweep_phase - sweep_w;
        let c0 = start.max(fill_rect.min.x + 2.0);
        let c1 = (start + sweep_w).min(fill_rect.max.x - 2.0);
        if c1 > c0 + 2.0 {
            let gleam = Rect::from_min_max(Pos2::new(c0, fill_rect.min.y + 2.0), Pos2::new(c1, fill_rect.center().y + 1.0));
            ui.painter().rect_filled(gleam, CornerRadius::same(6), Color32::WHITE.gamma_multiply(0.38));
        }
    }

    // Comet flare orb + orbiting micro-sparks at the active leading tip.
    let tip = Pos2::new((fill_rect.max.x - 6.0).max(fill_rect.min.x + 6.0), fill_rect.center().y);
    let tip_pulse = ((time * 8.0).sin() as f32 * 0.5 + 0.5).clamp(0.0, 1.0);
    ui.painter().circle_filled(tip, 10.0 + tip_pulse * 3.0, p.accent_glow.gamma_multiply(if dark { 0.34 } else { 0.42 }));
    ui.painter().circle_filled(tip, 4.5, Color32::WHITE.gamma_multiply(0.92));

    for s in 0..4_usize {
        let ang = time as f32 * 4.2 + s as f32 * (TAU / 4.0);
        let dist = 9.0 + ((time * 5.0 + s as f64).sin() as f32 * 3.0);
        let sp = tip + Vec2::new(ang.cos() * dist, ang.sin() * dist * 0.65);
        let col = if s % 2 == 0 { p.accent_glow } else { p.ok };
        ui.painter().circle_filled(sp, 1.9, col.gamma_multiply(0.85));
    }
}

fn render_progress_card(
    ctx: &Context,
    area: Rect,
    scrim_id: &'static str,
    card_id: &'static str,
    dim_background: bool,
    spec: &ProgressCardSpec<'_>,
) -> bool {
    let mut stop_clicked = false;
    let time = ctx.input(|i| i.time);

    egui::Area::new(egui::Id::unique(scrim_id))
        .order(egui::Order::Foreground)
        .fixed_pos(area.min)
        .interactable(true)
        .show(ctx, |ui| {
            let p = theme::pal(ui);
            let painter = ui.ctx().layer_painter(ui.layer_id());
            paint_backdrop(&painter, area, &p, ui.visuals().dark_mode, dim_background, time);
            ui.allocate_exact_size(area.size(), egui::Sense::click());
        });

    let card_w = 468.0_f32.min((area.width() - 32.0).max(260.0));
    egui::Area::new(egui::Id::unique(card_id))
        .order(egui::Order::Foreground)
        .pivot(egui::Align2::CENTER_CENTER)
        .fixed_pos(area.center())
        .interactable(true)
        .show(ctx, |ui| {
            let p = theme::pal(ui);
            let dark = ui.visuals().dark_mode;

            let shadow = Shadow {
                offset: [0, 12],
                blur: 32,
                spread: 3,
                color: if dark {
                    Color32::from_black_alpha(175)
                } else {
                    p.accent.gamma_multiply(0.20)
                },
            };
            let border_col = theme::mix(p.border, p.accent, if dark { 0.35 } else { 0.42 });

            let resp = egui::Frame::new()
                .fill(p.surface)
                .stroke(Stroke::new(1.5, border_col))
                .corner_radius(CornerRadius::same(16))
                .shadow(shadow)
                .inner_margin(Margin::same(22))
                .show(ui, |ui| {
                    ui.set_width(card_w);

                    // Top prism gradient ribbon inside header.
                    let ribbon_w = ui.available_width();
                    let (ribbon_rect, _) = ui.allocate_exact_size(Vec2::new(ribbon_w, 4.0), egui::Sense::hover());
                    paint_capsule_gradient(ui.painter(), ribbon_rect, (time * 0.25).fract() as f32, &p);
                    ui.add_space(12.0);

                    // Hero row: kinetic audio ring + title/subtitle + high-contrast percentage badge.
                    ui.horizontal(|ui| {
                        draw_kinetic_emblem(ui, &p, dark, time);
                        ui.add_space(10.0);
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(spec.title)
                                    .strong()
                                    .size(17.5)
                                    .color(p.accent_fg),
                            );
                            if !spec.subtitle.is_empty() {
                                ui.add(
                                    egui::Label::new(RichText::new(spec.subtitle).small().color(p.muted))
                                        .truncate(),
                                )
                                .on_hover_text(spec.subtitle);
                            }
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if spec.total > 0 {
                                let pct = ((spec.done as f32 / spec.total as f32).clamp(0.0, 1.0) * 100.0).round() as u32;
                                egui::Frame::new()
                                    .fill(p.accent)
                                    .corner_radius(CornerRadius::same(10))
                                    .inner_margin(Margin::symmetric(10, 5))
                                    .show(ui, |ui| {
                                        ui.label(RichText::new(format!("{pct}%")).strong().size(15.0).color(p.on_accent));
                                    });
                            } else {
                                theme::badge(ui, mmss(spec.elapsed), p.accent_soft, p.accent_fg);
                            }
                        });
                    });

                    ui.add_space(14.0);
                    draw_explosive_progress_bar(ui, spec.total, spec.done);
                    ui.add_space(10.0);

                    // Count / throughput on left, elapsed / ETA on right.
                    ui.horizontal(|ui| {
                        if spec.total > 0 {
                            ui.label(RichText::new(format!("{} / {}", spec.done, spec.total)).strong());
                            let secs = spec.elapsed.as_secs_f64();
                            if spec.done > 0 && secs >= 0.35 {
                                let rate = format!("{:.1}", spec.done as f64 / secs);
                                theme::badge(ui, trf("{} files/s", &[&rate]), p.accent_soft, p.accent_fg);
                            }
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if let Some(eta) = spec.eta {
                                ui.label(RichText::new(trf("ETA: {}", &[&mmss(eta)])).strong().small().color(p.accent_fg));
                                ui.label(RichText::new("·").small().color(p.muted));
                            }
                            ui.label(RichText::new(trf("Elapsed: {}", &[&mmss(spec.elapsed)])).small().color(p.muted));
                        });
                    });

                    // Recessed active file card with luminous left accent bar.
                    if !spec.active_file.is_empty() || !spec.lines.is_empty() {
                        ui.add_space(10.0);
                        let file_bg = if dark {
                            p.surface_alt
                        } else {
                            theme::mix(p.surface_alt, p.accent_soft, 0.32)
                        };
                        let file_resp = egui::Frame::new()
                            .fill(file_bg)
                            .stroke(Stroke::new(1.0, theme::mix(p.border, p.accent, 0.25)))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin { left: 14, right: 10, top: 8, bottom: 8 })
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                if !spec.active_file.is_empty() {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(spec.active_file)
                                                .monospace()
                                                .strong()
                                                .color(ui.visuals().strong_text_color()),
                                        )
                                        .truncate(),
                                    )
                                    .on_hover_text(spec.active_file);
                                }
                                for l in spec.lines {
                                    ui.add(egui::Label::new(RichText::new(l).small().color(p.muted)).truncate())
                                        .on_hover_text(l);
                                }
                            });
                        let r = file_resp.response.rect;
                        let accent_strip = Rect::from_min_max(
                            Pos2::new(r.min.x + 4.0, r.min.y + 6.0),
                            Pos2::new(r.min.x + 7.5, r.max.y - 6.0),
                        );
                        ui.painter().rect_filled(accent_strip, CornerRadius::same(2), p.accent_glow);
                    }

                    // Crisp high-contrast Saved / Skipped / Failed badges.
                    if let Some(s) = spec.stats.filter(|_| spec.total > 0) {
                        ui.add_space(10.0);
                        ui.horizontal_wrapped(|ui| {
                            theme::badge(
                                ui,
                                format!("✓ {}: {}", if spec.title == tr("Analyzing audio"){tr("Analyzed")}else{tr("Saved")}, s.saved),
                                theme::mix(p.surface_alt, p.ok, if dark { 0.20 } else { 0.16 }),
                                p.ok,
                            );
                            if s.skipped > 0 || spec.cancelling {
                                theme::badge(
                                    ui,
                                    format!("• {}: {}", tr("Skipped"), s.skipped),
                                    p.warn_soft,
                                    p.warn,
                                );
                            }
                            if s.failed > 0 {
                                theme::badge(
                                    ui,
                                    format!("✕ {}: {}", tr("Failed"), s.failed),
                                    theme::mix(p.surface_alt, p.err, if dark { 0.20 } else { 0.16 }),
                                    p.err,
                                );
                            }
                        });
                    }

                    ui.add_space(12.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let btn = egui::Button::new(RichText::new(spec.stop_label).strong())
                            .corner_radius(8)
                            .stroke(Stroke::new(1.0, border_col));
                        if ui.add_enabled(!spec.cancelling, btn).clicked() {
                            stop_clicked = true;
                        }
                    });
                });

            // Soft luminous rim outside the card + top glass sheen
            let outer_glow = resp.response.rect.expand(3.0);
            ui.painter().rect_stroke(
                outer_glow,
                CornerRadius::same(18),
                Stroke::new(2.5, p.accent_glow.gamma_multiply(if dark { 0.22 } else { 0.20 })),
                egui::StrokeKind::Outside,
            );
            theme::paint_gloss(ui, resp.response.rect, 16, true);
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

impl App {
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
        ctx.request_repaint_after(Duration::from_millis(24));
        if elapsed < SHOW_AFTER {
            return;
        }
        let area = self.central_rect.unwrap_or_else(|| ctx.content_rect());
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
        if render_progress_card(ctx, area, "loading_card_scrim", "loading_card", true, &spec) {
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
            1.0
        };
        let enter_t = (age.as_secs_f32() / 0.22).clamp(0.0, 1.0);
        let slide_y = (1.0 - enter_t).powi(2) * 16.0;
        let pulse_ring = if age.as_secs_f32() < 0.65 {
            1.0 - (age.as_secs_f32() / 0.65)
        } else {
            0.0
        };
        ctx.request_repaint_after(Duration::from_millis(if enter_t < 1.0 || pulse_ring > 0.0 || age > fade_start { 24 } else { 150 }));

        let area = self.central_rect.unwrap_or_else(|| ctx.content_rect());
        let pos = Pos2::new(area.center().x, area.max.y - 20.0 + slide_y);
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
                let resp = egui::Frame::new()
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
                if alpha > 0.5 {
                    theme::paint_gloss(ui, resp.response.rect, 22, true);
                }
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
