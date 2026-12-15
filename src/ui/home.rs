//! Accueil : « Reprendre », raccourcis et écoutes récentes ; tuile et
//! ouverture partagées avec les cartes.

use super::pages::{galley, page_title, scroll};
use super::theme::{self, icon, size, weight};
use super::{PlayerView, kit, widgets};
use crate::api::{Collection, Track};
use crate::app::{Action, App, View, liked_playlist};
use crate::player::Command;
use egui::{Align2, Color32, CornerRadius, FontId, Rect, Sense, Ui, Vec2, pos2, vec2};

pub fn draw(app: &App, head: &mut Ui, ui: &mut Ui, pv: &PlayerView, actions: &mut Vec<Action>) {
    page_title(head, greeting(chrono::Timelike::hour(&chrono::Local::now())));
    scroll(ui, app.visit, |ui| {
        ui.add_space(8.0);
        // En pause seulement : pendant la lecture, le lecteur dit déjà tout.
        if let Some(track) = pv.current.as_ref().filter(|_| !pv.playing) {
            resume(ui, pv, track, actions);
            ui.add_space(12.0);
        }
        tiles(app, ui, pv, actions);
        let recent = app.history.items();
        if recent.is_empty() {
            let text = "Les albums, artistes et playlists que tu ouvres apparaîtront ici.";
            let go = Some((icon::MAGNIFYING_GLASS, "Rechercher"));
            if kit::empty_state(ui, icon::MUSIC_NOTES, "Rien d'écouté pour l'instant", text, go) {
                actions.push(Action::Navigate(View::Search));
            }
        } else {
            kit::section(ui, "Écoutés récemment", None);
            kit::cards(ui, recent, usize::MAX, actions);
        }
    });
}

/// « Reprendre » : une ligne au lieu d'une grande carte.
fn resume(ui: &mut Ui, pv: &PlayerView, track: &Track, actions: &mut Vec<Action>) {
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 72.0), Sense::click());
    kit::named(&r, "Reprendre la lecture");
    let t = kit::hover_t(ui, &r);
    ui.painter().rect_filled(rect, theme::RADIUS_L, tile_fill(t));
    let c = Rect::from_min_size(rect.min + Vec2::splat(8.0), Vec2::splat(56.0));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(c));
    super::rounded_cover(&mut child, track.thumbnail.as_deref(), 56.0, f32::from(theme::RADIUS_S));
    let x = c.right() + 14.0;
    let w = rect.right() - x - 72.0;
    let left = pv.duration.unwrap_or_default().saturating_sub(pv.position).as_secs();
    let from = pv.source.as_deref().map(|s| format!(" · {s}")).unwrap_or_default();
    let p = ui.painter();
    let title = format!("Reprendre « {} »", track.title);
    let g = kit::line(p, &title, size::LABEL, weight::SEMIBOLD, theme::TEXT, w);
    let detail = format!("Encore {}{from}", crate::api::format_duration(left));
    let s = kit::line(p, &detail, size::SMALL, weight::REGULAR, theme::MUTED, w);
    let y = rect.center().y - (g.size().y + s.size().y + 2.0) / 2.0;
    let gh = g.size().y;
    p.galley(pos2(x, y), g, theme::TEXT);
    p.galley(pos2(x, y + gh + 2.0), s, theme::MUTED);
    let c = rect.right_center() - vec2(38.0, 0.0);
    p.circle_filled(c, 22.0, kit::mix(theme::ACCENT, Color32::WHITE, 0.15 * t));
    kit::glyph(p, c + vec2(1.0, 0.0), icon::PLAY, 19.0, theme::ON_ACCENT, true);
    kit::focus_ring(ui, &r, rect.shrink(1.0), theme::RADIUS_L);
    if r.clicked() {
        actions.push(Action::Player(Command::Toggle));
    }
}

/// Raccourcis : titres aimés puis playlists, les récentes d'abord. Un clic
/// ouvre, ▶ lance tout de suite.
fn tiles(app: &App, ui: &mut Ui, pv: &PlayerView, actions: &mut Vec<Action>) {
    let mut items = vec![Collection::Playlist(liked_playlist())];
    let recent = app.history.items().iter().filter(|c| matches!(c, Collection::Playlist(_))).cloned();
    for c in recent.chain(app.library.iter().cloned().map(Collection::Playlist)) {
        if !items.iter().any(|x| x.same_as(&c)) {
            items.push(c);
        }
    }
    let width = ui.available_width();
    let cols = if width >= 560.0 { 3 } else { 2 };
    items.truncate(cols * 2);
    let gap = 10.0;
    let w = ((width - gap * (cols as f32 - 1.0)) / cols as f32).floor();
    let rows = items.len().div_ceil(cols) as f32;
    let (all, _) = ui.allocate_exact_size(vec2(width, rows * 56.0 + (rows - 1.0) * gap), Sense::hover());
    for (i, c) in items.iter().enumerate() {
        let min = all.min + vec2((i % cols) as f32 * (w + gap), (i / cols) as f32 * (56.0 + gap));
        let rect = Rect::from_min_size(min, vec2(w, 56.0));
        let id = ui.scope_id().with(("tile", i));
        let r = ui.interact(rect, id, Sense::click());
        kit::named(&r, c.title());
        let hot = ui.rect_contains_pointer(rect) || r.has_focus();
        let t = ui.ctx().animate_bool_with_time(id.with("h"), hot, 0.12);
        ui.painter().rect_filled(rect, theme::RADIUS_M, tile_fill(t));
        let m = theme::RADIUS_M;
        let left = egui::CornerRadius { nw: m, sw: m, ne: 0, se: 0 };
        kit::cover_of(ui, Rect::from_min_size(rect.min, Vec2::splat(56.0)), c, left);
        let on = pv.source.as_deref() == Some(c.title());
        let color = if on { theme::ACCENT } else { theme::TEXT };
        let tw = w - 56.0 - 24.0 - 44.0 * t;
        let g = galley(ui, c.title(), size::BODY, weight::SEMIBOLD, tw, 2, color);
        let cut = g.elided;
        ui.painter().galley(pos2(rect.left() + 68.0, rect.center().y - g.size().y / 2.0), g, color);
        kit::focus_ring(ui, &r, rect.shrink(1.0), theme::RADIUS_M);
        if t > 0.0 {
            let play = Rect::from_center_size(rect.right_center() - vec2(30.0, 0.0), Vec2::splat(36.0));
            if kit::play_over(ui, id.with("play"), play, t, &format!("Lire {}", c.title())) {
                actions.push(Action::PlayCollection(c.clone()));
                continue;
            }
        }
        let r = if cut { r.on_hover_text(c.title()) } else { r };
        if r.clicked() {
            actions.push(open_action(c.clone()));
        }
    }
}

/// Salutation selon l'heure locale.
fn greeting(hour: u32) -> &'static str {
    match hour {
        5..=11 => "Bonjour",
        12..=17 => "Bon après-midi",
        _ => "Bonsoir",
    }
}

/// Fond clair et translucide des cartes de l'accueil.
fn tile_fill(t: f32) -> Color32 {
    widgets::mix(Color32::from_white_alpha(12), Color32::from_white_alpha(22), t)
}

/// Carré violet avec un cœur : la playlist « Titres aimés ».
pub fn liked_tile(ui: &mut Ui, side: f32, radius: impl Into<CornerRadius>) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(side), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, radius, theme::ACCENT);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        theme::icon::HEART,
        FontId::new(side * 0.42, egui::FontFamily::Name(theme::ICON_FILL_FAMILY.into())),
        theme::ON_ACCENT,
    );
}

pub fn open_action(c: Collection) -> Action {
    match c {
        Collection::Playlist(p) => Action::OpenPlaylist(p),
        Collection::Album(a) => Action::OpenAlbum(a),
        Collection::Artist(a) => Action::OpenArtist(a),
    }
}

#[cfg(test)]
mod tests {
    use super::greeting;

    #[test]
    fn greeting_follows_the_hour() {
        assert_eq!(greeting(4), "Bonsoir");
        assert_eq!(greeting(5), "Bonjour");
        assert_eq!(greeting(11), "Bonjour");
        assert_eq!(greeting(12), "Bon après-midi");
        assert_eq!(greeting(17), "Bon après-midi");
        assert_eq!(greeting(18), "Bonsoir");
        assert_eq!(greeting(23), "Bonsoir");
    }
}
