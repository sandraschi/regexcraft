//! Visual design system for RegexCraft Studio (`eframe` / `egui` 0.37).
//!
//! Cohesive Midnight Indigo (Dark) & Crisp Slate Paper (Light) palettes with
//! WCAG-compliant contrast, match/group highlight colors, KPI cards, and pills.

use eframe::egui::{self, Color32, Margin, RichText, Stroke};

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub canvas_bg: Color32,
    pub sidebar_bg: Color32,
    pub card_bg: Color32,
    pub surface_alt: Color32,
    pub border: Color32,
    pub text: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
    pub accent_bg: Color32,
    pub ok: Color32,
    pub ok_bg: Color32,
    pub warn: Color32,
    pub warn_bg: Color32,
    pub err: Color32,
    pub err_bg: Color32,
    pub match_a_bg: Color32,
    pub match_b_bg: Color32,
    pub match_fg: Color32,
    pub group_colors: [Color32; 6],
}

pub fn palette(dark: bool) -> Palette {
    if dark {
        Palette {
            canvas_bg: Color32::from_rgb(11, 17, 32),
            sidebar_bg: Color32::from_rgb(15, 23, 42),
            card_bg: Color32::from_rgb(20, 30, 51),
            surface_alt: Color32::from_rgb(30, 41, 59),
            border: Color32::from_rgb(51, 65, 85),
            text: Color32::from_rgb(241, 245, 249),
            text_muted: Color32::from_rgb(148, 163, 184),
            accent: Color32::from_rgb(96, 165, 250),
            accent_bg: Color32::from_rgb(30, 58, 138),
            ok: Color32::from_rgb(74, 222, 128),
            ok_bg: Color32::from_rgb(20, 83, 45),
            warn: Color32::from_rgb(251, 191, 36),
            warn_bg: Color32::from_rgb(113, 63, 18),
            err: Color32::from_rgb(248, 113, 113),
            err_bg: Color32::from_rgb(127, 29, 29),
            match_a_bg: Color32::from_rgb(37, 99, 235),
            match_b_bg: Color32::from_rgb(13, 148, 136),
            match_fg: Color32::from_rgb(255, 255, 255),
            group_colors: [
                Color32::from_rgb(96, 165, 250),
                Color32::from_rgb(52, 211, 153),
                Color32::from_rgb(251, 191, 36),
                Color32::from_rgb(244, 114, 182),
                Color32::from_rgb(167, 139, 250),
                Color32::from_rgb(56, 189, 248),
            ],
        }
    } else {
        Palette {
            canvas_bg: Color32::from_rgb(248, 250, 252),
            sidebar_bg: Color32::from_rgb(241, 245, 249),
            card_bg: Color32::from_rgb(255, 255, 255),
            surface_alt: Color32::from_rgb(241, 245, 249),
            border: Color32::from_rgb(203, 213, 225),
            text: Color32::from_rgb(15, 23, 42),
            text_muted: Color32::from_rgb(71, 85, 105),
            accent: Color32::from_rgb(29, 78, 216),
            accent_bg: Color32::from_rgb(219, 234, 254),
            ok: Color32::from_rgb(21, 128, 61),
            ok_bg: Color32::from_rgb(220, 252, 231),
            warn: Color32::from_rgb(161, 98, 7),
            warn_bg: Color32::from_rgb(254, 243, 199),
            err: Color32::from_rgb(185, 28, 28),
            err_bg: Color32::from_rgb(254, 226, 226),
            match_a_bg: Color32::from_rgb(191, 219, 254),
            match_b_bg: Color32::from_rgb(153, 246, 228),
            match_fg: Color32::from_rgb(15, 23, 42),
            group_colors: [
                Color32::from_rgb(29, 78, 216),
                Color32::from_rgb(4, 120, 87),
                Color32::from_rgb(180, 83, 9),
                Color32::from_rgb(190, 24, 93),
                Color32::from_rgb(109, 40, 217),
                Color32::from_rgb(3, 105, 161),
            ],
        }
    }
}

pub fn apply_app_theme(ctx: &egui::Context, dark_mode: bool) {
    let theme = if dark_mode {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    };
    ctx.set_theme(theme);
    let pal = palette(dark_mode);
    let mut style = (*ctx.style_of(theme)).clone();
    style.visuals.override_text_color = Some(pal.text);
    style.visuals.panel_fill = pal.canvas_bg;
    style.visuals.window_fill = pal.card_bg;
    style.visuals.extreme_bg_color = pal.surface_alt;
    style.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, pal.border);
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.button_padding = egui::vec2(10.0, 5.0);
    ctx.set_style_of(theme, style);
}

pub fn card_frame(pal: &Palette) -> egui::Frame {
    egui::Frame::new()
        .fill(pal.card_bg)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(8.0)
        .inner_margin(Margin::same(12))
}

pub fn pill_badge(ui: &mut egui::Ui, text: &str, fg: Color32, bg: Color32) {
    egui::Frame::new()
        .fill(bg)
        .corner_radius(10.0)
        .inner_margin(Margin::symmetric(8, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).color(fg).strong().size(11.5));
        });
}

pub fn kpi_card(ui: &mut egui::Ui, pal: &Palette, label: &str, value: &str, accent: Color32) {
    egui::Frame::new()
        .fill(pal.card_bg)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(8.0)
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_min_width(120.0);
            ui.label(RichText::new(label).color(pal.text_muted).size(11.0));
            ui.label(RichText::new(value).color(accent).strong().size(18.0));
        });
}

pub fn risk_colors(pal: &Palette, risk: &str) -> (Color32, Color32) {
    match risk {
        "high" => (pal.err, pal.err_bg),
        "medium" => (pal.warn, pal.warn_bg),
        _ => (pal.ok, pal.ok_bg),
    }
}
