//! Look of the program: one colour palette for the light and the dark theme, applied to
//! egui's styles, plus helpers for the few places that need a strong colour
//! (main action buttons, destructive buttons, badges, preview/status colours).
//!
//! Rules:
//! - Use `pal(ui)` colours instead of `Color32::from_rgb` in UI code, so both themes work.
//! - The accent is for "what to do next": the main button of a panel, the current mode,
//!   the selection count. Red (`danger`) only for actions that delete or can't be undone.

use eframe::egui::{self, Color32, CornerRadius, Rect, RichText, Shadow, Shape, Stroke, Theme, Ui, Visuals};

#[derive(Clone, Copy, Debug)]
pub struct Pal {
    /// Fill of main buttons and the current mode.
    pub accent: Color32,
    /// Where the gradient of a main button ends; `on_accent` is readable on it too.
    pub accent_end: Color32,
    /// Text on `accent` / `danger` fills.
    pub on_accent: Color32,
    /// Accent used as a text colour on the normal background.
    pub accent_fg: Color32,
    /// Light accent background (selected rows, badges).
    pub accent_soft: Color32,
    /// Mint highlight (active indicators, finished progress). Not for text.
    pub accent_glow: Color32,
    /// Warm counterpoint, for one thing at a time: the playhead of the progress wave. Not for text.
    pub spark: Color32,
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

/// The colours of the app icon: navy and blue, the mint of its sound wave, the orange of its pencil.
pub fn palette(dark: bool) -> Pal {
    if dark {
        Pal {
            accent: rgb(0x2563EB),
            accent_end: rgb(0x0B7A86),
            on_accent: rgb(0xFFFFFF),
            accent_fg: rgb(0x8CBBFF),
            accent_soft: rgb(0x1B3B73),
            accent_glow: rgb(0x1FDDA6),
            spark: rgb(0xFF9F45),
            ok: rgb(0x43DD9B),
            warn: rgb(0xFFC247),
            err: rgb(0xFF7B8E),
            danger: rgb(0xDB2347),
            warn_soft: rgb(0x3B2D12),
            border: rgb(0x2A4066),
            surface: rgb(0x111E35),
            surface_alt: rgb(0x182947),
            muted: rgb(0x9FB3D1),
        }
    } else {
        Pal {
            accent: rgb(0x1557DB),
            accent_end: rgb(0x08737C),
            on_accent: rgb(0xFFFFFF),
            accent_fg: rgb(0x0F48BE),
            accent_soft: rgb(0xD3E4FF),
            accent_glow: rgb(0x0DB98B),
            spark: rgb(0xF0801C),
            ok: rgb(0x0E6B3C),
            warn: rgb(0x944304),
            err: rgb(0xB8123A),
            danger: rgb(0xD42640),
            warn_soft: rgb(0xFFF1CC),
            border: rgb(0xC0D1EA),
            surface: rgb(0xFFFFFF),
            surface_alt: rgb(0xF0F5FD),
            muted: rgb(0x475C7A),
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
        (rgb(0x0A1426), p.surface, rgb(0x081020), p.surface_alt, rgb(0x1B2D4D), rgb(0x243B63), rgb(0x2E4A7A), p.border, rgb(0xF1F6FF))
    } else {
        (rgb(0xE6EEF9), p.surface, rgb(0xFFFFFF), p.surface_alt, rgb(0xFFFFFF), rgb(0xE3EDFD), rgb(0xCDDFFB), p.border, rgb(0x0A1B36))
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
            // egui would otherwise widen new scroll bars bit by bit, pushing everything beside them.
            s.animation_time = 0.0;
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

/// Fonts sizes, colours and the light/dark choice, before the first frame is drawn.
pub fn install(ctx: &egui::Context, s: &crate::settings::Settings) {
    apply(ctx, s.font_size);
    ctx.set_theme(preference(s.theme_name()));
    // Room for `App::draw` to lay new contents out before they are shown.
    ctx.options_mut(|o| o.max_passes = 3.try_into().unwrap());
}

/// Theme setting → egui preference. "system" (default) follows Windows.
pub fn preference(theme: &str) -> egui::ThemePreference {
    match theme {
        "light" => egui::ThemePreference::Light,
        "dark" => egui::ThemePreference::Dark,
        _ => egui::ThemePreference::System,
    }
}

/// A thin light edge along the top of a button or card.
pub fn paint_gloss(ui: &Ui, rect: Rect, radius: u8, strong: bool) {
    let inset = rect.shrink(1.0);
    if inset.width() > 4.0 && inset.height() > 2.0 {
        let alpha = if strong { 70 } else if ui.visuals().dark_mode { 24 } else { 200 };
        let r = radius as f32 * 0.7;
        ui.painter().line_segment(
            [egui::pos2(inset.left() + r, inset.top()), egui::pos2(inset.right() - r, inset.top())],
            Stroke::new(1.0, Color32::from_white_alpha(alpha)),
        );
    }
}

/// A rounded rectangle filled from left to right with `colour(0.0 ..= 1.0)`.
pub fn gradient(rect: Rect, radius: f32, colour: impl Fn(f32) -> Color32) -> Shape {
    let radius = radius.min(rect.height() / 2.0).min(rect.width() / 2.0).max(0.0);
    let mut xs: Vec<f32> = Vec::new();
    for i in 0..=6 {
        // Closer together where the corner is steepest.
        let x = radius * (1.0 - (i as f32 / 6.0 * std::f32::consts::FRAC_PI_2).cos());
        xs.extend([x, rect.width() - x]);
    }
    xs.extend((1..12).map(|i| radius + (rect.width() - 2.0 * radius) * i as f32 / 12.0));
    xs.sort_by(f32::total_cmp);
    let mut mesh = egui::Mesh::default();
    for (i, x) in xs.iter().enumerate() {
        let inside = (radius - x.min(rect.width() - x)).max(0.0);
        let half = rect.height() / 2.0 - radius + (radius * radius - inside * inside).max(0.0).sqrt();
        let c = colour((x / rect.width().max(1.0)).clamp(0.0, 1.0));
        mesh.colored_vertex(egui::pos2(rect.left() + x, rect.center().y - half), c);
        mesh.colored_vertex(egui::pos2(rect.left() + x, rect.center().y + half), c);
        // The same points a little outside and transparent, for a smooth edge.
        let out = if inside > 0.0 {
            let side = if *x < rect.width() / 2.0 { -1.0 } else { 1.0 };
            egui::vec2(side * inside, -(radius * radius - inside * inside).max(0.0).sqrt()) / radius
        } else {
            egui::vec2(0.0, -1.0)
        };
        mesh.colored_vertex(egui::pos2(rect.left() + x, rect.center().y - half) + out * 0.8, Color32::TRANSPARENT);
        mesh.colored_vertex(egui::pos2(rect.left() + x, rect.center().y + half) + egui::vec2(out.x, -out.y) * 0.8, Color32::TRANSPARENT);
        if i > 0 {
            let (a, b) = (4 * (i as u32 - 1), 4 * i as u32);
            for (p, q) in [(0, 1), (0, 2), (1, 3)] {
                mesh.add_triangle(a + p, a + q, b + p);
                mesh.add_triangle(a + q, b + q, b + p);
            }
        }
    }
    // The straight left and right sides.
    for k in [0, 4 * (xs.len() as u32 - 1)] {
        mesh.add_triangle(k, k + 1, k + 2);
        mesh.add_triangle(k + 1, k + 3, k + 2);
    }
    Shape::mesh(mesh)
}

/// A soft round light that fades out to nothing.
pub fn glow(center: egui::Pos2, radius: f32, c: Color32) -> Shape {
    const RINGS: [(f32, f32); 5] = [(0.25, 0.86), (0.45, 0.58), (0.65, 0.28), (0.85, 0.07), (1.0, 0.0)];
    const STEPS: u32 = 40;
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(center, c);
    for (r, a) in RINGS {
        for s in 0..STEPS {
            let v = egui::Vec2::angled(s as f32 / STEPS as f32 * std::f32::consts::TAU);
            mesh.colored_vertex(center + v * radius * r, c.gamma_multiply(a));
        }
    }
    for s in 0..STEPS {
        let n = (s + 1) % STEPS;
        mesh.add_triangle(0, 1 + s, 1 + n);
        for ring in 1..RINGS.len() as u32 {
            let (a, b) = (1 + (ring - 1) * STEPS, 1 + ring * STEPS);
            mesh.add_triangle(a + s, b + s, b + n);
            mesh.add_triangle(a + s, b + n, a + n);
        }
    }
    Shape::mesh(mesh)
}

/// Add `button` (drawn without a fill of its own) on the blue-to-teal gradient.
fn on_gradient(ui: &mut Ui, button: egui::Button<'static>) -> egui::Response {
    let p = pal(ui);
    let behind = ui.painter().add(Shape::Noop);
    let r = ui.add(button.fill(Color32::TRANSPARENT).stroke(Stroke::NONE));
    // Darker, not lighter, so that the white text stays readable.
    let shade = if r.is_pointer_button_down_on() { 0.24 } else if r.hovered() { 0.12 } else { 0.0 };
    ui.painter().set(behind, gradient(r.rect.shrink(0.4), 6.0, |t| mix(mix(p.accent, p.accent_end, t), Color32::BLACK, shade)));
    paint_gloss(ui, r.rect, 6, true);
    if r.hovered() {
        ui.painter().rect_stroke(r.rect, 6, Stroke::new(1.0, p.accent_glow), egui::StrokeKind::Outside);
    }
    r
}

/// The main action of a panel (subdued when disabled). Prefer `add_primary`, which draws the gradient.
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

/// The main button of a panel or dialog, on the gradient.
pub fn add_primary(ui: &mut Ui, text: impl Into<String>) -> egui::Response {
    add_primary_sized(ui, text, egui::vec2(0.0, 28.0))
}

pub fn add_primary_sized(ui: &mut Ui, text: impl Into<String>, min: egui::Vec2) -> egui::Response {
    let button = primary(ui, text).min_size(min);
    if ui.is_enabled() { on_gradient(ui, button) } else { ui.add(button) }
}

pub fn add_primary_enabled(ui: &mut Ui, enabled: bool, text: impl Into<String>) -> egui::Response {
    ui.add_enabled_ui(enabled, |ui| add_primary(ui, text)).inner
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

/// Add a segmented pill button, on the gradient when active.
pub fn add_pill(ui: &mut Ui, selected: bool, text: impl Into<String>) -> egui::Response {
    let button = pill_button(ui, selected, text);
    if selected && ui.is_enabled() { on_gradient(ui, button) } else { ui.add(button) }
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
            .color(p.accent_fg),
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
            for i in 0..=10 {
                let c = mix(p.accent, p.accent_end, i as f32 / 10.0);
                assert!(contrast(p.on_accent, c) >= 4.5, "gradient button text at {i}/10 dark={dark}");
            }
            assert!(contrast(p.on_accent, p.danger) >= 4.5, "danger text dark={dark}");
            for (name, c) in [("accent_fg", p.accent_fg), ("ok", p.ok), ("warn", p.warn), ("err", p.err), ("muted", p.muted), ("text", v.widgets.noninteractive.fg_stroke.color)] {
                assert!(contrast(c, v.panel_fill) >= 4.5, "{name} on panel dark={dark}");
                assert!(contrast(c, p.surface) >= 4.5, "{name} on a card dark={dark}");
            }
        }
    }
}
