//! Thème sombre violet : couleurs, tailles, police Inter et icônes Phosphor.
//!
//! C'est la seule source des styles de l'interface : les vues n'écrivent pas
//! de couleur ni de taille en dur, elles passent par les constantes d'ici.

use egui::{Color32, CornerRadius, FontData, FontDefinitions, FontFamily, RichText, Stroke};

pub use egui_phosphor::regular as icon;

// ---------------------------------------------------------------------------
// Couleurs

/// Fond de la fenêtre, derrière les panneaux.
pub const BG: Color32 = Color32::from_rgb(7, 6, 11);
/// Panneaux (barre latérale, menus, lecteur).
pub const PANEL: Color32 = Color32::from_rgb(18, 16, 26);
/// Surface au-dessus d'un panneau (champ de saisie, carte).
pub const SURFACE: Color32 = Color32::from_rgb(30, 27, 41);
/// Survol d'un élément.
pub const HOVER: Color32 = Color32::from_rgb(28, 25, 39);
/// Élément sélectionné (entrée de navigation, titre en cours).
pub const SELECTED: Color32 = Color32::from_rgb(34, 30, 49);
/// Bordures fines et séparateurs.
pub const BORDER: Color32 = Color32::from_rgb(58, 51, 80);
/// Rail des curseurs.
pub const TRACK: Color32 = Color32::from_rgb(58, 53, 80);
/// Pochette absente.
pub const PLACEHOLDER: Color32 = Color32::from_rgb(42, 37, 58);
/// Zone centrale, sous le dégradé violet du haut.
pub const CONTENT: Color32 = Color32::from_rgb(20, 17, 29);
/// Haut teinté de la zone centrale.
pub const TINT: Color32 = Color32::from_rgb(42, 31, 74);
/// Lecteur flottant et menu posé dessus.
pub const FLOATING: Color32 = Color32::from_rgb(35, 30, 49);

/// Texte principal.
pub const TEXT: Color32 = Color32::from_rgb(244, 242, 248);
/// Texte secondaire (artiste, durée, légendes).
pub const MUTED: Color32 = Color32::from_rgb(171, 165, 189);
/// Icônes au repos.
pub const ICON: Color32 = Color32::from_rgb(201, 196, 214);

/// Couleur d'accent (violet).
pub const ACCENT: Color32 = Color32::from_rgb(165, 139, 255);
/// Texte posé sur l'accent.
pub const ON_ACCENT: Color32 = Color32::from_rgb(11, 10, 16);
/// Messages d'erreur.
pub const DANGER: Color32 = Color32::from_rgb(255, 128, 140);
/// Succès (yt-dlp trouvé, notification réussie).
pub const SUCCESS: Color32 = Color32::from_rgb(110, 224, 176);
/// Séparateurs à l'intérieur des cartes, plus discrets que [`BORDER`].
pub const LINE: Color32 = Color32::from_rgb(42, 37, 57);
/// Fond des champs de saisie posés sur une carte.
pub const FIELD: Color32 = Color32::from_rgb(14, 12, 21);
/// Blocs de chargement (forme du contenu à venir).
pub const SKELETON: Color32 = Color32::from_rgb(42, 37, 57);

// ---------------------------------------------------------------------------
// Rayons et espacements

pub const RADIUS_S: u8 = 8;
pub const RADIUS_M: u8 = 10;
pub const RADIUS_L: u8 = 12;
pub const RADIUS_XL: u8 = 16;
/// Lecteur flottant.
pub const RADIUS_PILL: u8 = 20;

/// Marge autour des panneaux et entre eux.
pub const GAP: f32 = 8.0;

// ---------------------------------------------------------------------------
// Texte

/// Tailles de texte, de la plus petite à la plus grande.
pub mod size {
    pub const CAPTION: f32 = 12.5;
    pub const SMALL: f32 = 13.0;
    pub const BODY: f32 = 14.0;
    pub const BODY_L: f32 = 14.5;
    pub const LABEL: f32 = 15.0;
    pub const SUBTITLE: f32 = 18.0;
    pub const TITLE: f32 = 22.0;
    pub const HEADING: f32 = 32.0;
    /// Icônes.
    pub const ICON: f32 = 20.0;
}

/// Graisses de la police variable Inter (axe `wght`).
pub mod weight {
    pub const REGULAR: f32 = 400.0;
    pub const MEDIUM: f32 = 500.0;
    pub const SEMIBOLD: f32 = 600.0;
    pub const BOLD: f32 = 700.0;
    pub const EXTRABOLD: f32 = 800.0;
}

/// Famille des icônes.
pub const ICON_FAMILY: &str = "phosphor";
/// Famille des icônes pleines (cœur aimé, lecture).
pub const ICON_FILL_FAMILY: &str = "phosphor-fill";

/// Texte à une taille et une graisse données.
pub fn text(s: impl Into<String>, size: f32, weight: f32) -> RichText {
    RichText::new(s).size(size).variation("wght", weight)
}

/// Icône (Phosphor « regular »).
///
/// Les icônes ont leur propre famille de police : Inter a aussi des glyphes
/// dans la zone privée d'Unicode et les afficherait à la place. On ne mélange
/// donc jamais icône et texte dans une même chaîne : pour un bouton, passer un
/// couple `(theme::ic(…), "texte")`.
pub fn ic(icon: &str, size: f32) -> RichText {
    RichText::new(icon).size(size).family(FontFamily::Name(ICON_FAMILY.into()))
}

// ---------------------------------------------------------------------------

pub fn apply(ctx: &egui::Context) {
    ctx.set_fonts(fonts());
    // L'application n'a qu'un thème sombre. Sans ce choix, egui suit le système et
    // reprend ses propres couleurs claires quand celui-ci est en thème clair.
    ctx.set_theme(egui::Theme::Dark);

    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG;
    visuals.window_fill = PANEL;
    visuals.window_stroke = Stroke::new(1.0, BORDER);
    visuals.window_corner_radius = CornerRadius::same(RADIUS_L);
    visuals.menu_corner_radius = CornerRadius::same(RADIUS_L);
    visuals.extreme_bg_color = SURFACE;
    visuals.faint_bg_color = HOVER;
    visuals.selection.bg_fill = ACCENT.gamma_multiply(0.45);
    visuals.selection.stroke = Stroke::new(1.0, ACCENT);
    visuals.hyperlink_color = ACCENT;
    visuals.error_fg_color = DANGER;
    visuals.warn_fg_color = ACCENT;

    let radius = CornerRadius::same(RADIUS_S);
    for w in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        w.corner_radius = radius;
        w.fg_stroke.color = TEXT;
    }
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
    visuals.widgets.inactive.weak_bg_fill = SURFACE;
    visuals.widgets.inactive.bg_fill = TRACK;
    visuals.widgets.hovered.weak_bg_fill = SELECTED;
    visuals.widgets.hovered.bg_fill = ACCENT;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, BORDER);
    visuals.widgets.active.weak_bg_fill = SELECTED;
    visuals.widgets.active.bg_fill = ACCENT;
    visuals.widgets.open.weak_bg_fill = SELECTED;
    visuals.slider_trailing_fill = true;
    ctx.set_visuals(visuals);

    ctx.all_styles_mut(|style| {
        use egui::{FontId, TextStyle};
        style.text_styles = [
            (TextStyle::Small, FontId::proportional(size::CAPTION)),
            (TextStyle::Body, FontId::proportional(size::BODY)),
            (TextStyle::Button, FontId::proportional(size::BODY)),
            (TextStyle::Heading, FontId::proportional(size::TITLE)),
            (TextStyle::Monospace, FontId::monospace(size::SMALL)),
        ]
        .into();
        // Les libellés ne doivent pas capturer les clics des lignes de titres.
        style.interaction.selectable_labels = false;
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(12.0, 6.0);
        style.spacing.slider_rail_height = 4.0;
        style.spacing.menu_margin = egui::Margin::same(6);
    });
}

/// Inter en police principale, Phosphor pour les icônes, les polices d'egui
/// en secours (caractères absents d'Inter dans les titres). Les autres écritures
/// (japonais, arabe…) viennent du système : `system_fonts` dans `Cargo.toml`.
fn fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "inter".into(),
        FontData::from_static(include_bytes!("../../assets/fonts/InterVariable.ttf")).into(),
    );
    if let Some(keys) = fonts.families.get_mut(&FontFamily::Proportional) {
        keys.insert(0, "inter".into());
    }
    for (name, variant) in
        [(ICON_FAMILY, egui_phosphor::Variant::Regular), (ICON_FILL_FAMILY, egui_phosphor::Variant::Fill)]
    {
        // Décalage vertical repris d'egui-phosphor pour centrer les icônes.
        let tweak = egui::FontTweak { y_offset_factor: 0.1, ..Default::default() };
        fonts.font_data.insert(name.into(), FontData::from_static(variant.font_bytes()).tweak(tweak).into());
        fonts.families.insert(FontFamily::Name(name.into()), vec![name.into()]);
    }
    fonts
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Inter, les icônes et les symboles utilisés par l'interface sont bien
    /// présents dans les polices chargées.
    #[test]
    fn glyphs() {
        let ctx = egui::Context::default();
        apply(&ctx);
        let mut out = ctx.run_ui(Default::default(), |_| {});
        out.textures_delta.clear();
        let icons = [icon::PLAY, icon::PAUSE, icon::HEART, icon::DOTS_THREE, icon::HOUSE, icon::MUSIC_NOTES];
        ctx.fonts_mut(|f| {
            let text = egui::FontId::proportional(14.0);
            for c in "éàçœ«»…•·’".chars() {
                assert!(f.has_glyph(&text, c), "glyphe absent : {c:?}");
            }
            for family in [ICON_FAMILY, ICON_FILL_FAMILY] {
                let font = egui::FontId::new(14.0, FontFamily::Name(family.into()));
                for c in icons.iter().flat_map(|s| s.chars()) {
                    assert!(f.has_glyph(&font, c), "icône absente ({family}) : {c:?}");
                }
            }
        });
    }

    /// L'interface garde ses couleurs quand le système est en thème clair.
    #[test]
    fn colors_ignore_light_system_theme() {
        let ctx = egui::Context::default();
        apply(&ctx);
        let expected = ctx.global_style().visuals.clone();

        let input = egui::RawInput { system_theme: Some(egui::Theme::Light), ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| {
            assert_eq!(ui.visuals().strong_text_color(), TEXT);
            assert_eq!(ui.visuals().window_stroke.color, BORDER);
        });
        out.textures_delta.clear();
        assert_eq!(ctx.global_style().visuals, expected);
    }

    /// Contraste minimal (WCAG AA, 4,5:1) du texte sur les fonds.
    #[test]
    fn contrast() {
        fn lum(c: Color32) -> f32 {
            let ch = |v: u8| {
                let v = f32::from(v) / 255.0;
                if v <= 0.040_45 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
            };
            0.2126 * ch(c.r()) + 0.7152 * ch(c.g()) + 0.0722 * ch(c.b())
        }
        fn ratio(a: Color32, b: Color32) -> f32 {
            let (x, y) = (lum(a), lum(b));
            (x.max(y) + 0.05) / (x.min(y) + 0.05)
        }
        for (fg, bg) in [
            (MUTED, PANEL),
            (MUTED, SELECTED),
            (MUTED, SURFACE),
            (TEXT, SELECTED),
            (MUTED, CONTENT),
            (MUTED, TINT),
            (MUTED, FLOATING),
            (ACCENT, PANEL),
            (ON_ACCENT, ACCENT),
            (DANGER, PANEL),
        ] {
            assert!(ratio(fg, bg) >= 4.5, "contraste {:.2} trop faible", ratio(fg, bg));
        }
    }
}
