//! Look of the program: one colour palette for the light and the dark theme, applied to
//! egui's styles, plus helpers for the few places that need a strong colour
//! (main action buttons, destructive buttons, badges, preview/status colours).
//!
//! Rules:
//! - Use `pal(ui)` colours instead of `Color32::from_rgb` in UI code, so both themes work.
//! - The accent is for "what to do next": the main button of a panel, the current mode,
//!   the selection count. Red (`danger`) only for actions that delete or can't be undone.

use eframe::egui::{self, Color32, CornerRadius, Rect, RichText, Shadow, Stroke, Theme, Ui, Visuals};

#[derive(Clone, Copy, Debug)]
pub struct Pal {
    /// Fill of main buttons and the current mode.
    pub accent: Color32,
    /// Text on `accent` / `danger` fills.
    pub on_accent: Color32,
    /// Accent used as a text colour on the normal background.
    pub accent_fg: Color32,
    /// Light accent background (selected rows, badges).
    pub accent_soft: Color32,
    /// Luminous secondary highlight (active indicators, specular accents).
    pub accent_glow: Color32,
    pub ok: Color32,
    pub warn: Color32,
    pub err: Color32,
    pub danger: Color32,
    /// Warm background of a warning box.
    pub warn_soft: Color32,
    /// Subtle border for inputs, cards, and dividers.
    pub border: Color32,
    /// Elevated surface fill (cards, tables, dialogs).
    pub surface: Color32,
    /// Subtle recessed/alternating surface (headers, segmented tracks, stripes).
    pub surface_alt: Color32,
    /// Muted secondary text.
    pub muted: Color32,
}

pub fn palette(dark: bool) -> Pal {
    if dark {
        Pal {
            accent: Color32::from_rgb(0x43, 0x55, 0xF5),
            on_accent: Color32::WHITE,
            accent_fg: Color32::from_rgb(0x93, 0xA8, 0xFF),
            accent_soft: Color32::from_rgb(0x1E, 0x2B, 0x5C),
            accent_glow: Color32::from_rgb(0x38, 0xBD, 0xF8),
            ok: Color32::from_rgb(0x34, 0xD3, 0x99),
            warn: Color32::from_rgb(0xFB, 0xBF, 0x24),
            err: Color32::from_rgb(0xFB, 0x71, 0x85),
            danger: Color32::from_rgb(0xE1, 0x1D, 0x48),
            warn_soft: Color32::from_rgb(0x3A, 0x2D, 0x14),
            border: Color32::from_rgb(0x32, 0x3C, 0x54),
            surface: Color32::from_rgb(0x17, 0x1C, 0x28),
            surface_alt: Color32::from_rgb(0x1F, 0x26, 0x36),
            muted: Color32::from_rgb(0x9C, 0xAC, 0xC4),
        }
    } else {
        Pal {
            accent: Color32::from_rgb(0x43, 0x53, 0xFF),
            on_accent: Color32::WHITE,
            accent_fg: Color32::from_rgb(0x2D, 0x3A, 0xD4),
            accent_soft: Color32::from_rgb(0xDC, 0xE3, 0xFF),
            accent_glow: Color32::from_rgb(0x0E, 0xA5, 0xE9),
            ok: Color32::from_rgb(0x11, 0x6B, 0x33),
            warn: Color32::from_rgb(0x9A, 0x43, 0x04),
            err: Color32::from_rgb(0xBE, 0x12, 0x3C),
            danger: Color32::from_rgb(0xDC, 0x26, 0x26),
            warn_soft: Color32::from_rgb(0xFE, 0xF3, 0xC7),
            border: Color32::from_rgb(0xC9, 0xD3, 0xE6),
            surface: Color32::WHITE,
            surface_alt: Color32::from_rgb(0xF3, 0xF6, 0xFC),
            muted: Color32::from_rgb(0x4E, 0x5D, 0x73),
        }
    }
}

/// The palette of the theme `ui` is drawn with.
pub fn pal(ui: &Ui) -> Pal {
    palette(ui.visuals().dark_mode)
}

fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

pub fn visuals(dark: bool) -> Visuals {
    let p = palette(dark);
    let mut v = if dark { Visuals::dark() } else { Visuals::light() };
    // (panel, window, text box, stripes, button, button hover, button pressed, border, text)
    let (panel, window, field, stripe, button, hover, pressed, border, text) = if dark {
        (rgb(0x0E1118), p.surface, rgb(0x0B0E14), p.surface_alt, rgb(0x232A3C), rgb(0x2E3750), rgb(0x3B4768), p.border, rgb(0xF4F7FC))
    } else {
        (rgb(0xECF0F7), p.surface, rgb(0xFFFFFF), p.surface_alt, rgb(0xFFFFFF), rgb(0xE9EEFC), rgb(0xD8E1FB), p.border, rgb(0x0F172A))
    };
    v.panel_fill = panel;
    v.window_fill = window;
    v.extreme_bg_color = field;
    v.faint_bg_color = stripe;
    v.code_bg_color = stripe;
    v.window_stroke = Stroke::new(1.0, border);
    v.window_corner_radius = CornerRadius::same(10);
    v.menu_corner_radius = CornerRadius::same(8);
    v.window_shadow = Shadow { offset: [0, 8], blur: 24, spread: 0, color: Color32::from_black_alpha(if dark { 145 } else { 34 }) };
    v.popup_shadow = Shadow { offset: [0, 4], blur: 16, spread: 0, color: Color32::from_black_alpha(if dark { 120 } else { 26 }) };
    v.selection.bg_fill = p.accent_soft;
    v.selection.stroke = Stroke::new(1.0, if dark { p.accent_glow } else { p.accent });
    v.hyperlink_color = p.accent_fg;
    v.warn_fg_color = p.warn;
    v.error_fg_color = p.err;
    let r = CornerRadius::same(6);
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = window;
    w.noninteractive.weak_bg_fill = window;
    w.noninteractive.bg_stroke = Stroke::new(1.0, border);
    w.noninteractive.fg_stroke = Stroke::new(1.0, text);
    w.noninteractive.corner_radius = r;
    for (wv, fill) in [(&mut w.inactive, button), (&mut w.hovered, hover), (&mut w.active, pressed), (&mut w.open, hover)] {
        wv.weak_bg_fill = fill;
        wv.bg_fill = fill;
        wv.corner_radius = r;
    }
    w.inactive.fg_stroke = Stroke::new(1.0, text);
    w.inactive.bg_stroke = Stroke::new(1.0, border);
    w.hovered.bg_stroke = Stroke::new(1.0, if dark { p.accent_glow } else { p.accent });
    w.hovered.fg_stroke = Stroke::new(1.5, text);
    w.active.bg_stroke = Stroke::new(1.5, p.accent);
    w.open.bg_stroke = Stroke::new(1.0, if dark { p.accent_glow } else { p.accent });
    v
}

/// Set both themes' looks and sizes. The light/dark choice itself is `set_theme`.
pub fn apply(ctx: &egui::Context, font_size: f32) {
    for theme in [Theme::Light, Theme::Dark] {
        ctx.style_mut_of(theme, |s| {
            s.visuals = visuals(theme == Theme::Dark);
            for (ts, f) in s.text_styles.iter_mut() {
                f.size = match ts {
                    egui::TextStyle::Heading => font_size + 5.0,
                    egui::TextStyle::Small => (font_size - 2.0).max(10.0),
                    _ => font_size,
                };
            }
            s.spacing.item_spacing = egui::vec2(8.0, 6.0);
            s.spacing.button_padding = egui::vec2(10.0, 5.0);
            s.spacing.interact_size.y = 28.0;
            s.spacing.menu_margin = egui::Margin::same(6);
            s.spacing.window_margin = egui::Margin::same(12);
            s.spacing.scroll = egui::style::ScrollStyle {
                floating: false,
                bar_width: 8.0,
                handle_min_length: 24.0,
                bar_inner_margin: 2.0,
                bar_outer_margin: 2.0,
                ..egui::style::ScrollStyle::solid()
            };
        });
    }
}

/// Theme setting → egui preference. "system" (default) follows Windows.
pub fn preference(theme: &str) -> egui::ThemePreference {
    match theme {
        "light" => egui::ThemePreference::Light,
        "dark" => egui::ThemePreference::Dark,
        _ => egui::ThemePreference::System,
    }
}

/// Paint a crisp glossy sheen (top highlight + soft upper-half glaze) onto a pill/button rect.
pub fn paint_gloss(ui: &Ui, rect: Rect, radius: u8, strong: bool) {
    let top_rect = Rect::from_min_max(rect.min, egui::pos2(rect.max.x, rect.center().y));
    let sheen_alpha = if strong { 26 } else { 14 };
    ui.painter().rect_filled(
        top_rect,
        CornerRadius { nw: radius, ne: radius, sw: 0, se: 0 },
        Color32::from_white_alpha(sheen_alpha),
    );
    let inset = rect.shrink(1.0);
    if inset.width() > 4.0 && inset.height() > 2.0 {
        let edge_alpha = if strong { 95 } else if ui.visuals().dark_mode { 24 } else { 200 };
        ui.painter().line_segment(
            [egui::pos2(inset.left() + radius as f32 * 0.4, inset.top()), egui::pos2(inset.right() - radius as f32 * 0.4, inset.top())],
            Stroke::new(1.0, Color32::from_white_alpha(edge_alpha)),
        );
    }
}

/// The main action of a panel: vibrant accent fill, white bold text (subdued when disabled).
pub fn primary(ui: &Ui, text: impl Into<String>) -> egui::Button<'static> {
    let p = pal(ui);
    if ui.is_enabled() {
        egui::Button::new(RichText::new(text.into()).strong().color(p.on_accent))
            .fill(p.accent)
            .stroke(Stroke::new(1.0, mix(p.accent, p.accent_glow, 0.35)))
            .min_size(egui::vec2(0.0, 28.0))
    } else {
        egui::Button::new(RichText::new(text.into()).strong().color(p.muted))
            .fill(p.surface_alt)
            .stroke(Stroke::new(1.0, p.border))
            .min_size(egui::vec2(0.0, 28.0))
    }
}

/// Add a glossy primary button and paint its specular highlight when enabled.
pub fn add_primary(ui: &mut Ui, text: impl Into<String>) -> egui::Response {
    let enabled = ui.is_enabled();
    let r = ui.add(primary(ui, text));
    if enabled {
        paint_gloss(ui, r.rect, 6, true);
    }
    r
}

/// An action that deletes something or can't be undone.
pub fn danger(ui: &Ui, text: impl Into<String>) -> egui::Button<'static> {
    let p = pal(ui);
    if ui.is_enabled() {
        egui::Button::new(RichText::new(text.into()).strong().color(p.on_accent))
            .fill(p.danger)
            .stroke(Stroke::new(1.0, p.danger))
            .min_size(egui::vec2(0.0, 28.0))
    } else {
        egui::Button::new(RichText::new(text.into()).strong().color(p.muted))
            .fill(p.surface_alt)
            .stroke(Stroke::new(1.0, p.border))
            .min_size(egui::vec2(0.0, 28.0))
    }
}

/// Quiet borderless button for secondary utility actions (e.g. Select All / Clear).
pub fn ghost_button(ui: &Ui, text: impl Into<String>) -> egui::Button<'static> {
    let p = pal(ui);
    egui::Button::new(RichText::new(text.into()).color(p.muted))
        .frame(false)
        .min_size(egui::vec2(0.0, 24.0))
}

/// Compact pill button for tabs, chips, or segmented toggles.
pub fn pill_button(ui: &Ui, selected: bool, text: impl Into<String>) -> egui::Button<'static> {
    let p = pal(ui);
    if selected {
        egui::Button::new(RichText::new(text.into()).strong().color(p.on_accent))
            .fill(p.accent)
            .stroke(Stroke::new(1.0, mix(p.accent, p.accent_glow, 0.35)))
            .corner_radius(CornerRadius::same(6))
            .min_size(egui::vec2(0.0, 26.0))
    } else {
        egui::Button::new(RichText::new(text.into()).color(p.muted))
            .frame(false)
            .corner_radius(CornerRadius::same(6))
            .min_size(egui::vec2(0.0, 26.0))
    }
}

/// Add a segmented pill button with glossy sheen when active.
pub fn add_pill(ui: &mut Ui, selected: bool, text: impl Into<String>) -> egui::Response {
    let r = ui.add(pill_button(ui, selected, text));
    if selected {
        paint_gloss(ui, r.rect, 6, true);
    }
    r
}

/// A small rounded label on a coloured background (counts, states).
pub fn badge(ui: &mut Ui, text: impl Into<String>, fill: Color32, fg: Color32) -> egui::Response {
    let r = egui::Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0, mix(fill, fg, 0.28)))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin::symmetric(9, 3))
        .show(ui, |ui| ui.label(RichText::new(text.into()).small().color(fg).strong()))
        .response;
    r
}

/// Panel title in the luminous accent colour.
pub fn panel_title(ui: &mut Ui, text: &str) {
    let p = pal(ui);
    ui.label(
        RichText::new(text)
            .strong()
            .size(ui.style().text_styles[&egui::TextStyle::Body].size + 1.5)
            .color(if ui.visuals().dark_mode { mix(p.accent_fg, p.accent_glow, 0.35) } else { p.accent_fg }),
    );
}

/// Elevated glossy card container for grouped inspector fields or panels.
pub fn card<R>(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    let p = pal(ui);
    let dark = ui.visuals().dark_mode;
    let resp = egui::Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(8))
        .shadow(Shadow { offset: [0, 2], blur: 8, spread: 0, color: Color32::from_black_alpha(if dark { 70 } else { 16 }) })
        .inner_margin(egui::Margin::same(10))
        .show(ui, add_contents);
    let top = resp.response.rect.shrink(1.0);
    if top.width() > 12.0 {
        ui.painter().line_segment(
            [egui::pos2(top.left() + 6.0, top.top()), egui::pos2(top.right() - 6.0, top.top())],
            Stroke::new(1.0, Color32::from_white_alpha(if dark { 20 } else { 220 })),
        );
    }
    resp
}

/// Recessed pill track for segmented controls (mode bar, inspector tabs).
pub fn segmented_frame<R>(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    let p = pal(ui);
    egui::Frame::new()
        .fill(p.surface_alt)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(egui::Margin::same(3))
        .show(ui, add_contents)
}

/// Elevated glossy surface container for tables or scrollable lists.
pub fn surface_frame<R>(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    let p = pal(ui);
    let dark = ui.visuals().dark_mode;
    egui::Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(8))
        .shadow(Shadow { offset: [0, 2], blur: 10, spread: 0, color: Color32::from_black_alpha(if dark { 60 } else { 14 }) })
        .inner_margin(egui::Margin::same(1))
        .show(ui, add_contents)
}

/// Mix two colours (`t` = share of `b`), used to tint rows in the dark theme.
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// WCAG contrast ratio, to keep text on the accent readable in both themes.
    fn contrast(a: Color32, b: Color32) -> f32 {
        let l = |c: Color32| {
            let f = |x: u8| {
                let x = x as f32 / 255.0;
                if x <= 0.03928 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) }
            };
            0.2126 * f(c.r()) + 0.7152 * f(c.g()) + 0.0722 * f(c.b())
        };
        let (x, y) = (l(a), l(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    #[test]
    fn readable_colours() {
        for dark in [false, true] {
            let p = palette(dark);
            let v = visuals(dark);
            assert!(contrast(p.on_accent, p.accent) >= 4.5, "button text dark={dark}");
            assert!(contrast(p.on_accent, p.danger) >= 4.5, "danger text dark={dark}");
            for (name, c) in [("accent_fg", p.accent_fg), ("ok", p.ok), ("warn", p.warn), ("err", p.err)] {
                assert!(contrast(c, v.panel_fill) >= 4.5, "{name} on panel dark={dark}");
            }
        }
    }
}
