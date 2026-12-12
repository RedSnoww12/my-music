//! Thème sombre inspiré des lecteurs de musique, accent rouge.

use egui::{Color32, CornerRadius, Stroke};

pub const ACCENT: Color32 = Color32::from_rgb(230, 33, 23);
pub const BG: Color32 = Color32::from_rgb(15, 15, 15);
pub const PANEL: Color32 = Color32::from_rgb(24, 24, 24);
pub const HOVER: Color32 = Color32::from_rgb(40, 40, 40);
pub const MUTED: Color32 = Color32::from_rgb(170, 170, 170);
pub const PLACEHOLDER: Color32 = Color32::from_rgb(55, 55, 55);

pub fn apply(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG;
    visuals.window_fill = PANEL;
    visuals.extreme_bg_color = Color32::from_rgb(32, 32, 32);
    visuals.selection.bg_fill = ACCENT.gamma_multiply(0.6);
    visuals.selection.stroke = Stroke::new(1.0, Color32::WHITE);
    visuals.hyperlink_color = ACCENT;
    let radius = CornerRadius::same(6);
    visuals.widgets.noninteractive.corner_radius = radius;
    visuals.widgets.inactive.corner_radius = radius;
    visuals.widgets.hovered.corner_radius = radius;
    visuals.widgets.active.corner_radius = radius;
    visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(38, 38, 38);
    visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(55, 55, 55);
    visuals.slider_trailing_fill = true;
    ctx.set_visuals(visuals);
    ctx.all_styles_mut(|style| {
        // Les libellés ne doivent pas capturer les clics des lignes de titres.
        style.interaction.selectable_labels = false;
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(10.0, 5.0);
        style.spacing.slider_rail_height = 4.0;
    });
}

#[cfg(test)]
mod tests {
    /// Liste les symboles absents des polices intégrées :
    /// `cargo test glyphs -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn glyphs() {
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(Default::default(), |_| {});
        out.textures_delta.clear();
        let candidates = "▶⏵⏸⏹⏮⏭⏯🔀🔁🔂🔊🔇🔈📻♥♡❤➕⚙🔍📚☰⏳⌛📂🗁>⟳🔃🔄♪🎵🎶📃🗑✖⏏⮪⮫";
        ctx.fonts_mut(|f| {
            let font = egui::FontId::proportional(14.0);
            for c in candidates.chars() {
                println!("{c} {}", if f.has_glyph(&font, c) { "ok" } else { "ABSENT" });
            }
        });
    }
}
