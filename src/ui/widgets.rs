//! Composants réutilisables dessinés à la main : boutons, interrupteur,
//! curseur, carte. Les survols sont animés (fondu court) ; egui ne redessine
//! que pendant l'animation, donc rien ne tourne au repos.

use super::kit;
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

/// Couleur plus claire (`factor` > 1) ou plus sombre, opaque.
pub fn brighten(c: Color32, factor: f32) -> Color32 {
    let ch = |v: u8| (f32::from(v) * factor).min(255.0) as u8;
    Color32::from_rgb(ch(c.r()), ch(c.g()), ch(c.b()))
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
    kit::named(&response, label);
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
    kit::focus_ring(ui, &response, rect, radius);
    response
}

/// Bouton rond de taille `diameter` avec une seule icône (fond au survol).
/// `active` colore l'icône en violet, `filled` utilise sa variante pleine.
pub fn icon_button_sized(
    ui: &mut Ui,
    icon: &str,
    active: bool,
    filled: bool,
    tip: &str,
    diameter: f32,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(diameter), Sense::click());
    kit::named(&response, tip);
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
        kit::focus_ring(ui, &response, rect.shrink(1.0), (diameter / 2.0) as u8);
    }
    response.on_hover_text(tip)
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
/// Sans focus : c'est la ligne qui le porte qui le reçoit, avec son nom.
pub fn toggle(ui: &mut Ui, value: &mut bool) -> Response {
    let (rect, mut response) = ui.allocate_exact_size(vec2(36.0, 20.0), Sense::CLICK);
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
/// La poignée n'apparaît qu'au survol, pendant le glisser ou avec le focus ;
/// les flèches haut et bas déplacent alors la valeur de 5 %.
pub fn slider(ui: &mut Ui, name: &str, value: f32, width: f32, fill: Color32, enabled: bool) -> SliderOutput {
    let height = 16.0;
    let sense = if enabled { Sense::click_and_drag() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), sense);
    let rail = Rect::from_center_size(rect.center(), vec2(width - 12.0, 4.0));
    let pointer = response.interact_pointer_pos().map(|p| fraction_at(rail, p.x));
    let dragging = if response.dragged() { pointer } else { None };
    let committed = if response.drag_stopped() || response.clicked() { pointer } else { None };
    let committed = committed.or_else(|| slider_keys(ui, &response, value).filter(|_| enabled));
    response.widget_info(|| egui::WidgetInfo::slider(enabled, f64::from((value * 100.0).round()), name));
    if ui.is_rect_visible(rect) {
        let shown = dragging.unwrap_or(value).clamp(0.0, 1.0);
        let active = response.hovered() || response.dragged() || response.has_focus();
        let t = ui.ctx().animate_bool_with_time(response.id.with("thumb"), active && enabled, FADE);
        let painter = ui.painter();
        painter.rect_filled(rail, CornerRadius::same(2), theme::TRACK);
        let mut done = rail;
        done.set_right(egui::lerp(rail.left()..=rail.right(), shown));
        painter.rect_filled(done, CornerRadius::same(2), mix(fill, theme::ACCENT, t));
        if t > 0.0 {
            painter.circle_filled(pos2(done.right(), rail.center().y), 6.0 * t, Color32::WHITE);
        }
        kit::focus_ring(ui, &response, rect, 8);
    }
    SliderOutput { dragging, committed }
}

/// Pas d'un curseur au clavier.
const SLIDER_STEP: f32 = 0.05;

/// Nouvelle valeur demandée au clavier ou par un lecteur d'écran.
fn slider_keys(ui: &Ui, r: &Response, value: f32) -> Option<f32> {
    use egui::accesskit::Action;
    ui.ctx().accesskit_node_builder(r.id, |node| {
        node.add_action(Action::Increment);
        node.add_action(Action::Decrement);
    });
    // Lu avant `ui.input` : egui se bloque si on l'interroge pendant.
    let focused = r.has_focus();
    if focused {
        // Les flèches ne changent pas d'élément : gauche et droite restent aux
        // raccourcis de lecture.
        let filter =
            egui::EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() };
        ui.memory_mut(|m| m.set_focus_lock_filter(r.id, filter));
    }
    let steps = ui.input(|i| {
        let key = |k| if focused { i.num_presses(k) as f32 } else { 0.0 };
        let asked = |a| i.num_accesskit_action_requests(r.id, a) as f32;
        key(egui::Key::ArrowUp) - key(egui::Key::ArrowDown) + asked(Action::Increment)
            - asked(Action::Decrement)
    });
    (steps != 0.0).then(|| (value + steps * SLIDER_STEP).clamp(0.0, 1.0))
}

// ---------------------------------------------------------------------------
// Puces, touches, états vides et blocs de chargement

/// Puce cliquable (filtre, onglet) : violette si `selected`.
pub fn chip(ui: &mut Ui, label: &str, selected: bool) -> Response {
    let color = if selected { theme::ON_ACCENT } else { theme::TEXT };
    let galley = line(ui.painter(), label, size::BODY, weight::SEMIBOLD, color, 400.0);
    let (rect, response) = ui.allocate_exact_size(vec2(galley.size().x + 32.0, 36.0), Sense::click());
    kit::named_choice(&response, egui::Role::Button, label, selected);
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
        kit::focus_ring(ui, &response, rect, 18);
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

/// Barre de progression fine, aux couleurs du lecteur.
pub fn progress_bar(ui: &mut Ui, fraction: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 4.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(2), theme::TRACK);
    let mut done = rect;
    done.set_right(egui::lerp(rect.left()..=rect.right(), fraction.clamp(0.0, 1.0)));
    ui.painter().rect_filled(done, CornerRadius::same(2), theme::ACCENT);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn focused_slider_follows_the_up_and_down_arrows() {
        let ctx = egui::Context::default();
        let press = |key| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        let frame = |events| {
            let mut committed = None;
            let mut out = ctx.run_ui(egui::RawInput { events, ..Default::default() }, |ui| {
                committed = slider(ui, "Volume", 0.5, 92.0, theme::TEXT, true).committed;
            });
            out.textures_delta.clear();
            committed
        };
        frame(vec![]);
        assert_eq!(frame(vec![press(egui::Key::ArrowUp)]), None, "sans focus");
        // Tab donne le focus au curseur, et les flèches ne le lui reprennent pas.
        frame(vec![press(egui::Key::Tab)]);
        frame(vec![]);
        frame(vec![]);
        assert_eq!(frame(vec![press(egui::Key::ArrowUp)]), Some(0.55));
        assert_eq!(frame(vec![press(egui::Key::ArrowDown)]), Some(0.45));
    }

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
