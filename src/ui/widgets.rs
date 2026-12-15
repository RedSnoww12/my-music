//! Composants réutilisables dessinés à la main : boutons, interrupteur,
//! curseur, carte. Les survols sont animés (fondu court) ; egui ne redessine
//! que pendant l'animation, donc rien ne tourne au repos.

use super::theme::{self, size, weight};
use egui::{
    Align2, Color32, CornerRadius, FontId, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2,
};

/// Durée des fondus de survol, en secondes.
const FADE: f32 = 0.12;

/// Progression (0 → 1) du survol de `response`, animée.
pub fn hover_t(ui: &Ui, response: &Response) -> f32 {
    ui.ctx().animate_bool_with_time(response.id.with("hover"), response.hovered(), FADE)
}

/// Mélange de deux couleurs (`t` = 0 → `a`, 1 → `b`).
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let ch = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    // Color32 est prémultiplié : on mélange tel quel (fondu correct depuis le
    // transparent) et on reconstruit sans multiplier une seconde fois.
    Color32::from_rgba_premultiplied(ch(a.r(), b.r()), ch(a.g(), b.g()), ch(a.b(), b.b()), ch(a.a(), b.a()))
}

// ---------------------------------------------------------------------------
// Boutons

/// Style d'un bouton à texte.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Pilule violette : l'action principale de l'écran.
    Primary,
    /// Sans fond, fond léger au survol.
    Ghost,
    /// Contour fin, fond léger au survol.
    Outline,
    /// Contour rouge : action à conséquence (se déconnecter).
    Danger,
}

/// Bouton pilule avec une icône facultative. Grisé si `enabled` est faux.
pub fn button(ui: &mut Ui, kind: Kind, icon: Option<&str>, label: &str, enabled: bool) -> Response {
    button_sized(ui, kind, icon, label, enabled, None)
}

/// [`button`] de largeur `width` (contenu centré), ou ajusté au texte si `None`.
pub fn button_sized(
    ui: &mut Ui,
    kind: Kind,
    icon: Option<&str>,
    label: &str,
    enabled: bool,
    width: Option<f32>,
) -> Response {
    let height = 40.0;
    let font = FontId::proportional(size::BODY);
    let text_color = match kind {
        Kind::Primary => theme::ON_ACCENT,
        Kind::Danger => theme::DANGER,
        _ => theme::TEXT,
    };
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font, text_color);
    let icon_w = if icon.is_some() { size::ICON - 2.0 + 8.0 } else { 0.0 };
    let content_w = galley.size().x + icon_w;
    let width = width.unwrap_or(content_w + 36.0).max(content_w + 36.0);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), sense);
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let t = if enabled { hover_t(ui, &response) } else { 0.0 };
    let radius = CornerRadius::same((height / 2.0) as u8);
    let painter = ui.painter();
    match kind {
        Kind::Primary => {
            let fill = mix(theme::ACCENT, Color32::WHITE, 0.18 * t);
            painter.rect_filled(rect, radius, fill);
        }
        Kind::Ghost => {
            painter.rect_filled(rect, radius, mix(Color32::TRANSPARENT, theme::HOVER, t));
        }
        Kind::Outline | Kind::Danger => {
            let line = if kind == Kind::Danger { theme::DANGER.gamma_multiply(0.5) } else { theme::BORDER };
            painter.rect_filled(rect, radius, mix(Color32::TRANSPARENT, theme::HOVER, t));
            painter.rect_stroke(rect.shrink(0.5), radius, Stroke::new(1.0, line), StrokeKind::Inside);
        }
    }
    let mut x = rect.center().x - content_w / 2.0;
    if let Some(icon) = icon {
        let family = if kind == Kind::Primary { theme::ICON_FILL_FAMILY } else { theme::ICON_FAMILY };
        painter.text(
            pos2(x, rect.center().y),
            Align2::LEFT_CENTER,
            icon,
            FontId::new(size::ICON - 2.0, egui::FontFamily::Name(family.into())),
            text_color,
        );
        x += icon_w;
    }
    let pos = pos2(x, rect.center().y - galley.size().y / 2.0);
    painter.galley(pos, galley, text_color);
    if !enabled {
        painter.rect_filled(rect, radius, theme::BG.gamma_multiply(0.55));
    }
    response
}

/// Bouton rond avec une seule icône (44 px, fond au survol).
/// `active` colore l'icône en violet (aléatoire activé…), `filled` utilise
/// la variante pleine de l'icône.
pub fn icon_button(ui: &mut Ui, icon: &str, active: bool, filled: bool, tip: &str) -> Response {
    icon_button_sized(ui, icon, active, filled, tip, 44.0)
}

/// [`icon_button`] de taille `diameter`.
pub fn icon_button_sized(
    ui: &mut Ui,
    icon: &str,
    active: bool,
    filled: bool,
    tip: &str,
    diameter: f32,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(diameter), Sense::click());
    if ui.is_rect_visible(rect) {
        let t = hover_t(ui, &response);
        let painter = ui.painter();
        painter.circle_filled(rect.center(), diameter / 2.0, mix(Color32::TRANSPARENT, theme::SELECTED, t));
        let color = if active { theme::ACCENT } else { mix(theme::ICON, Color32::WHITE, t) };
        let family = if filled { theme::ICON_FILL_FAMILY } else { theme::ICON_FAMILY };
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            icon,
            FontId::new(size::ICON, egui::FontFamily::Name(family.into())),
            color,
        );
    }
    response.on_hover_text(tip)
}

/// Bouton rond plein (lecture) : fond `fill`, icône `color`.
pub fn round_button(
    ui: &mut Ui,
    icon: &str,
    fill: Color32,
    color: Color32,
    diameter: f32,
    tip: &str,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(diameter), Sense::click());
    if ui.is_rect_visible(rect) {
        let t = hover_t(ui, &response);
        let painter = ui.painter();
        let r = diameter / 2.0 * (1.0 + 0.04 * t);
        painter.circle_filled(rect.center(), r, mix(fill, Color32::WHITE, 0.15 * t));
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            icon,
            FontId::new(diameter * 0.42, egui::FontFamily::Name(theme::ICON_FILL_FAMILY.into())),
            color,
        );
    }
    response.on_hover_text(tip)
}

// ---------------------------------------------------------------------------
// Navigation

/// Entrée de la barre latérale : icône facultative et libellé alignés à
/// gauche, fond violet sombre si `selected`.
pub fn nav_item(ui: &mut Ui, icon: Option<&str>, label: &str, selected: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let t = hover_t(ui, &response);
        let fill = if selected { theme::SELECTED } else { mix(Color32::TRANSPARENT, theme::HOVER, t) };
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::same(theme::RADIUS_M), fill);
        let color = if selected { theme::TEXT } else { mix(theme::MUTED, theme::TEXT, t) };
        let mut x = rect.left() + 14.0;
        if let Some(icon) = icon {
            painter.text(
                pos2(x, rect.center().y),
                Align2::LEFT_CENTER,
                icon,
                FontId::new(size::ICON, egui::FontFamily::Name(theme::ICON_FAMILY.into())),
                if selected { theme::ACCENT } else { color },
            );
            x += size::ICON + 14.0;
        }
        let galley = line(painter, label, size::LABEL, weight::MEDIUM, color, rect.right() - x - 10.0);
        painter.galley(pos2(x, rect.center().y - galley.size().y / 2.0), galley, color);
    }
    response
}

/// Texte sur une seule ligne, coupé avec « … » au-delà de `max_width`,
/// pour le dessiner soi-même avec `painter.galley`.
pub fn line(
    painter: &egui::Painter,
    text: &str,
    size: f32,
    wght: f32,
    color: Color32,
    max_width: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut job =
        egui::text::LayoutJob::simple_singleline(text.to_owned(), FontId::proportional(size), color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(max_width.max(0.0));
    for s in &mut job.sections {
        s.format.coords = egui::epaint::text::VariationCoords::new([("wght", wght)]);
    }
    painter.layout_job(job)
}

// ---------------------------------------------------------------------------
// Interrupteur

/// Interrupteur on / off. Renvoie la réponse ; `value` est inversé au clic.
pub fn toggle(ui: &mut Ui, value: &mut bool) -> Response {
    let (rect, mut response) = ui.allocate_exact_size(vec2(36.0, 20.0), Sense::click());
    if response.clicked() {
        *value = !*value;
        response.mark_changed();
    }
    if ui.is_rect_visible(rect) {
        let t = ui.ctx().animate_bool_with_time(response.id, *value, FADE);
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::same(10), mix(theme::TRACK, theme::ACCENT, t));
        let x = egui::lerp(rect.left() + 10.0..=rect.right() - 10.0, t);
        painter.circle_filled(pos2(x, rect.center().y), 8.0, mix(theme::MUTED, theme::ON_ACCENT, t));
    }
    response
}

// ---------------------------------------------------------------------------
// Curseur

/// Fraction (0 → 1) correspondant à l'abscisse `x` sur le rail `rail`.
pub fn fraction_at(rail: Rect, x: f32) -> f32 {
    if rail.width() <= 0.0 {
        return 0.0;
    }
    ((x - rail.left()) / rail.width()).clamp(0.0, 1.0)
}

/// Résultat d'un [`slider`].
pub struct SliderOutput {
    /// Valeur affichée pendant le glisser (à garder pour ne pas « sauter »).
    pub dragging: Option<f32>,
    /// Valeur choisie : glisser terminé ou simple clic.
    pub committed: Option<f32>,
}

/// Curseur fin (progression, volume) : `value` entre 0 et 1.
/// La poignée n'apparaît qu'au survol ou pendant le glisser.
pub fn slider(ui: &mut Ui, value: f32, width: f32, fill: Color32, enabled: bool) -> SliderOutput {
    let height = 16.0;
    let sense = if enabled { Sense::click_and_drag() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), sense);
    let rail = Rect::from_center_size(rect.center(), vec2(width - 12.0, 4.0));
    let pointer = response.interact_pointer_pos().map(|p| fraction_at(rail, p.x));
    let dragging = if response.dragged() { pointer } else { None };
    let committed = if response.drag_stopped() || response.clicked() { pointer } else { None };
    if ui.is_rect_visible(rect) {
        let shown = dragging.unwrap_or(value).clamp(0.0, 1.0);
        let active = response.hovered() || response.dragged();
        let t = ui.ctx().animate_bool_with_time(response.id.with("thumb"), active && enabled, FADE);
        let painter = ui.painter();
        painter.rect_filled(rail, CornerRadius::same(2), theme::TRACK);
        let mut done = rail;
        done.set_right(egui::lerp(rail.left()..=rail.right(), shown));
        painter.rect_filled(done, CornerRadius::same(2), mix(fill, theme::ACCENT, t));
        if t > 0.0 {
            painter.circle_filled(pos2(done.right(), rail.center().y), 6.0 * t, Color32::WHITE);
        }
    }
    SliderOutput { dragging, committed }
}

// ---------------------------------------------------------------------------
// Carte

/// Résultat d'une [`card`].
pub struct CardOutput {
    /// Clic sur la carte : ouvrir.
    pub open: bool,
    /// Clic sur le bouton ▶ qui apparaît au survol : lire.
    pub play: bool,
}

/// Largeur des cartes de pochettes.
pub const CARD_W: f32 = 168.0;

/// Carte : pochette, titre, sous-titre. `round` : pochette ronde (artiste),
/// texte centré. Un bouton ▶ apparaît au survol si `playable`.
pub fn card(
    ui: &mut Ui,
    title: &str,
    subtitle: &str,
    thumb: Option<&str>,
    round: bool,
    playable: bool,
) -> CardOutput {
    let pad = 10.0;
    let (rect, response) =
        ui.allocate_exact_size(vec2(CARD_W + 2.0 * pad, CARD_W + 2.0 * pad + 46.0), Sense::click());
    let mut out = CardOutput { open: false, play: false };
    if !ui.is_rect_visible(rect) {
        return out;
    }
    let t = hover_t(ui, &response);
    ui.painter().rect_filled(
        rect,
        CornerRadius::same(theme::RADIUS_L),
        mix(Color32::TRANSPARENT, theme::HOVER, t),
    );
    let inner = rect.shrink(pad);
    let cover_rect = Rect::from_min_size(inner.min, Vec2::splat(CARD_W));
    let radius = if round { CARD_W / 2.0 } else { f32::from(theme::RADIUS_M) };
    let mut child =
        ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::top_down(if round {
            egui::Align::Center
        } else {
            egui::Align::Min
        })));
    let big = thumb.map(|u| crate::api::resize_google_thumb(u, 300));
    super::rounded_cover(&mut child, big.as_deref(), CARD_W, radius);
    child.add_space(4.0);
    child.add(egui::Label::new(theme::text(title, size::BODY_L, weight::SEMIBOLD)).truncate());
    child.add(
        egui::Label::new(theme::text(subtitle, size::SMALL, weight::REGULAR).color(theme::MUTED)).truncate(),
    );

    let mut play_clicked = false;
    if playable && t > 0.0 {
        let d = 44.0;
        let offset = 6.0 * (1.0 - t);
        let center = cover_rect.right_bottom() - vec2(d / 2.0 + 8.0, d / 2.0 + 8.0 - offset);
        let play_rect = Rect::from_center_size(center, Vec2::splat(d));
        let play = ui.interact(play_rect, response.id.with("play"), Sense::click());
        let painter = ui.painter();
        painter.circle_filled(center + vec2(0.0, 3.0), d / 2.0, Color32::from_black_alpha((60.0 * t) as u8));
        painter.circle_filled(center, d / 2.0, theme::ACCENT.gamma_multiply(t));
        painter.text(
            center,
            Align2::CENTER_CENTER,
            theme::icon::PLAY,
            FontId::new(18.0, egui::FontFamily::Name(theme::ICON_FILL_FAMILY.into())),
            theme::ON_ACCENT.gamma_multiply(t),
        );
        play_clicked = play.clicked();
    }
    out.play = play_clicked;
    out.open = response.clicked() && !play_clicked;
    out
}

// ---------------------------------------------------------------------------
// Puces, touches, états vides et blocs de chargement

/// Puce cliquable (filtre, onglet) : violette si `selected`.
pub fn chip(ui: &mut Ui, label: &str, selected: bool) -> Response {
    let color = if selected { theme::ON_ACCENT } else { theme::TEXT };
    let galley = line(ui.painter(), label, size::BODY, weight::SEMIBOLD, color, 400.0);
    let (rect, response) = ui.allocate_exact_size(vec2(galley.size().x + 32.0, 36.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let t = hover_t(ui, &response);
        let fill = if selected {
            mix(theme::ACCENT, Color32::WHITE, 0.15 * t)
        } else {
            mix(Color32::from_white_alpha(20), Color32::from_white_alpha(36), t)
        };
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::same(18), fill);
        let pos = rect.center() - galley.size() / 2.0;
        painter.galley(pos, galley, color);
    }
    response
}

/// Pastille d'information non cliquable (« 24 suivis ») : texte violet sur
/// fond violet sombre.
pub fn pill(ui: &mut Ui, label: &str) -> Response {
    let galley = line(ui.painter(), label, size::SMALL, weight::SEMIBOLD, theme::ACCENT, 400.0);
    let (rect, response) = ui.allocate_exact_size(vec2(galley.size().x + 24.0, 28.0), Sense::hover());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::same(14), theme::SELECTED);
        painter.galley(rect.center() - galley.size() / 2.0, galley, theme::ACCENT);
    }
    response
}

/// Touche de clavier dessinée (« Ctrl », « Espace »…).
pub fn keycap(ui: &mut Ui, key: &str) -> Response {
    let galley = line(ui.painter(), key, size::CAPTION, weight::SEMIBOLD, theme::TEXT, 200.0);
    let w = (galley.size().x + 16.0).max(26.0);
    let (rect, response) = ui.allocate_exact_size(vec2(w, 24.0), Sense::hover());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let radius = CornerRadius::same(6);
        // Bord bas plus épais, comme une vraie touche.
        painter.rect_filled(rect, radius, theme::BORDER);
        painter.rect_filled(
            Rect::from_min_max(rect.min + vec2(1.0, 1.0), rect.max - vec2(1.0, 2.0)),
            radius,
            theme::SELECTED,
        );
        painter.galley(rect.center() - galley.size() / 2.0 - vec2(0.0, 0.5), galley, theme::TEXT);
    }
    response
}

/// État vide centré : icône dans un rond violet, titre, texte et un bouton
/// facultatif `(icône, libellé)`. Renvoie `true` si on a cliqué le bouton.
pub fn empty_state(ui: &mut Ui, icon: &str, title: &str, text: &str, action: Option<(&str, &str)>) -> bool {
    let width = ui.available_width();
    let text_w = width.min(360.0);
    let painter = ui.painter();
    let title_g = line(painter, title, size::TITLE - 2.0, weight::BOLD, theme::TEXT, width);
    let mut job = egui::text::LayoutJob::single_section(
        text.to_owned(),
        egui::TextFormat::simple(FontId::proportional(size::BODY), theme::MUTED),
    );
    job.wrap.max_width = text_w;
    job.halign = egui::Align::Center;
    let text_g = painter.layout_job(job);
    let (circle, button_h) = (72.0, if action.is_some() { 40.0 + 16.0 } else { 0.0 });
    let height = 48.0 + circle + 18.0 + title_g.size().y + 6.0 + text_g.size().y + button_h + 24.0;
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let cx = rect.center().x;
    let mut y = rect.top() + 48.0;
    let painter = ui.painter();
    painter.circle_filled(pos2(cx, y + circle / 2.0), circle / 2.0, theme::ACCENT.gamma_multiply(0.16));
    painter.text(
        pos2(cx, y + circle / 2.0),
        Align2::CENTER_CENTER,
        icon,
        FontId::new(32.0, egui::FontFamily::Name(theme::ICON_FAMILY.into())),
        theme::ACCENT,
    );
    y += circle + 18.0;
    let title_h = title_g.size().y;
    painter.galley(pos2(cx - title_g.size().x / 2.0, y), title_g, theme::TEXT);
    y += title_h + 6.0;
    // Le texte est centré dans sa boîte de largeur `text_w`.
    let text_h = text_g.size().y;
    painter.galley(pos2(cx, y), text_g, theme::MUTED);
    y += text_h + 16.0;
    let Some((icon, label)) = action else { return false };
    let mut clicked = false;
    let area = Rect::from_min_max(pos2(rect.left(), y), pos2(rect.right(), y + 40.0));
    ui.scope_builder(
        egui::UiBuilder::new().max_rect(area).layout(egui::Layout::top_down(egui::Align::Center)),
        |ui| {
            clicked = button(ui, Kind::Primary, Some(icon), label, true).clicked();
        },
    );
    clicked
}

/// Largeurs des barres des blocs de chargement, pour varier les lignes.
const SKELETON_WIDTHS: [f32; 5] = [0.62, 0.45, 0.7, 0.52, 0.38];

/// `count` lignes de titres en cours de chargement (formes grises fixes,
/// sans animation : rien ne tourne pendant l'attente).
pub fn skeleton_rows(ui: &mut Ui, count: usize) {
    for i in 0..count {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), super::ROW_HEIGHT), Sense::hover());
        if !ui.is_rect_visible(rect) {
            continue;
        }
        let painter = ui.painter();
        let left = rect.left() + 44.0;
        let cover = Rect::from_min_size(pos2(left, rect.center().y - 21.0), Vec2::splat(42.0));
        painter.rect_filled(cover, CornerRadius::same(6), theme::HOVER);
        let text_w = (rect.right() - cover.right() - 200.0).clamp(60.0, 420.0);
        let w = SKELETON_WIDTHS[i % SKELETON_WIDTHS.len()];
        let x = cover.right() + 12.0;
        let bar = |y: f32, w: f32, h: f32, c: Color32| {
            painter.rect_filled(
                Rect::from_min_size(pos2(x, y), vec2(w, h)),
                CornerRadius::same((h / 2.0) as u8),
                c,
            );
        };
        bar(rect.center().y - 12.0, text_w * w, 11.0, theme::SKELETON);
        bar(rect.center().y + 4.0, text_w * w * 0.6, 9.0, theme::HOVER);
        let dur = Rect::from_min_size(pos2(rect.right() - 70.0, rect.center().y - 4.5), vec2(34.0, 9.0));
        painter.rect_filled(dur, CornerRadius::same(4), theme::HOVER);
    }
}

/// `count` cartes en cours de chargement, de la taille des [`card`].
pub fn skeleton_cards(ui: &mut Ui, count: usize, round: bool) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
        for i in 0..count {
            let pad = 10.0;
            let (rect, _) =
                ui.allocate_exact_size(vec2(CARD_W + 2.0 * pad, CARD_W + 2.0 * pad + 46.0), Sense::hover());
            if !ui.is_rect_visible(rect) {
                continue;
            }
            let painter = ui.painter();
            let cover = Rect::from_min_size(rect.min + vec2(pad, pad), Vec2::splat(CARD_W));
            let radius = if round { CARD_W / 2.0 } else { f32::from(theme::RADIUS_M) };
            painter.rect_filled(cover, CornerRadius::same(radius as u8), theme::HOVER);
            let w = CARD_W * SKELETON_WIDTHS[i % SKELETON_WIDTHS.len()];
            let x = if round { cover.center().x - w / 2.0 } else { cover.left() };
            let y = cover.bottom() + 12.0;
            painter.rect_filled(
                Rect::from_min_size(pos2(x, y), vec2(w, 11.0)),
                CornerRadius::same(5),
                theme::SKELETON,
            );
            let w2 = w * 0.6;
            let x2 = if round { cover.center().x - w2 / 2.0 } else { cover.left() };
            painter.rect_filled(
                Rect::from_min_size(pos2(x2, y + 19.0), vec2(w2, 9.0)),
                CornerRadius::same(4),
                theme::HOVER,
            );
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fraction_follows_the_rail() {
        let rail = Rect::from_min_size(pos2(100.0, 0.0), vec2(200.0, 4.0));
        assert_eq!(fraction_at(rail, 100.0), 0.0);
        assert_eq!(fraction_at(rail, 200.0), 0.5);
        assert_eq!(fraction_at(rail, 300.0), 1.0);
        // En dehors du rail : borné.
        assert_eq!(fraction_at(rail, 50.0), 0.0);
        assert_eq!(fraction_at(rail, 400.0), 1.0);
        // Rail vide : pas de division par zéro.
        assert_eq!(fraction_at(Rect::from_min_size(pos2(0.0, 0.0), vec2(0.0, 4.0)), 10.0), 0.0);
    }

    #[test]
    fn mix_goes_from_a_to_b() {
        let (a, b) = (Color32::from_rgb(0, 0, 0), Color32::from_rgb(200, 100, 50));
        assert_eq!(mix(a, b, 0.0), a);
        assert_eq!(mix(a, b, 1.0), b);
        assert_eq!(mix(a, b, 0.5), Color32::from_rgb(100, 50, 25));
        assert_eq!(mix(a, b, 3.0), b);
        // Couleurs translucides : gardées telles quelles aux extrémités.
        let (w1, w2) = (Color32::from_white_alpha(22), Color32::from_white_alpha(34));
        assert_eq!(mix(w1, w2, 0.0), w1);
        assert_eq!(mix(w1, w2, 1.0), w2);
        assert_eq!(mix(Color32::TRANSPARENT, w2, 0.5), Color32::from_white_alpha(17));
    }
}
