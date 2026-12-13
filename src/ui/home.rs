//! Accueil : salutation, reprise de la lecture, raccourcis et écoutes
//! récentes (historique local).

use super::theme::{self, icon, size, weight};
use super::{PlayerView, rounded_cover, section_title, widgets};
use crate::api::{Collection, PlaylistInfo, format_duration};
use crate::app::{Action, App, View, liked_playlist};
use crate::player::Command;
use egui::{Align2, Color32, CornerRadius, FontId, Rect, Sense, Ui, Vec2, pos2, vec2};

pub fn draw(app: &App, ui: &mut Ui, pv: &PlayerView, actions: &mut Vec<Action>) {
    egui::ScrollArea::vertical().auto_shrink([false, false]).content_margin(super::scroll_margin()).show(
        ui,
        |ui| {
            ui.add_space(8.0);
            let hour = chrono::Timelike::hour(&chrono::Local::now());
            ui.label(theme::text(greeting(hour), size::HEADING, weight::EXTRABOLD));
            ui.add_space(20.0);

            if pv.current.is_some() {
                resume_card(app, ui, pv, actions);
                ui.add_space(20.0);
            }

            shortcuts(app, ui, actions);
            ui.add_space(28.0);

            section_title(ui, "Écoutés récemment");
            if app.history.items().is_empty() {
                ui.label(
                    theme::text(
                        "Ouvre une playlist, un album ou un artiste : il apparaîtra ici.",
                        size::BODY,
                        weight::REGULAR,
                    )
                    .color(theme::MUTED),
                );
            } else {
                recent_cards(ui, app.history.items(), actions);
            }
        },
    );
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

// ---------------------------------------------------------------------------

/// Grande carte « Reprendre la lecture » : la source (ou le titre), la
/// progression et le bouton lecture.
fn resume_card(app: &App, ui: &mut Ui, pv: &PlayerView, actions: &mut Vec<Action>) {
    let Some(track) = &pv.current else { return };
    let source = app.player.state.lock().map(|s| s.source.clone()).unwrap_or_default();
    let cover_size = 132.0;
    let pad = 16.0;
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, cover_size + 2.0 * pad), Sense::click());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let t = widgets::hover_t(ui, &response);
    ui.painter().rect_filled(rect, CornerRadius::same(theme::RADIUS_XL), tile_fill(t));

    let inner = rect.shrink(pad);
    let mut child = ui.new_child(
        egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    let thumb = source.as_ref().and_then(Collection::thumbnail).or(track.thumbnail.as_deref());
    let big = thumb.map(|u| crate::api::resize_google_thumb(u, 300));
    let round = matches!(source, Some(Collection::Artist(_)));
    let radius = if round { cover_size / 2.0 } else { f32::from(theme::RADIUS_L) };
    if matches!(&source, Some(Collection::Playlist(p)) if p.id == crate::api::LIKED_PLAYLIST_ID) {
        liked_tile(&mut child, cover_size, radius);
    } else {
        rounded_cover(&mut child, big.as_deref(), cover_size, radius);
    }
    child.add_space(20.0);

    // Texte à gauche, bouton lecture à droite.
    let play_d = 56.0;
    let text_w = (child.available_width() - play_d - 24.0).max(80.0);
    let text_rect = Rect::from_min_size(child.cursor().min, vec2(text_w, cover_size));
    let painter = child.painter().clone();
    let caption = if pv.playing { "EN COURS DE LECTURE" } else { "REPRENDRE LA LECTURE" };
    let mut y = text_rect.top() + 8.0;
    let g = widgets::line(&painter, caption, size::CAPTION, weight::BOLD, theme::ACCENT, text_w);
    painter.galley(pos2(text_rect.left(), y), g.clone(), theme::ACCENT);
    y += g.size().y + 6.0;
    let title = source.as_ref().map_or(track.title.as_str(), Collection::title);
    let g = widgets::line(&painter, title, size::TITLE, weight::BOLD, theme::TEXT, text_w);
    painter.galley(pos2(text_rect.left(), y), g.clone(), theme::TEXT);
    y += g.size().y + 4.0;
    let detail =
        if source.is_some() { format!("{} · {}", track.title, track.artist) } else { track.artist.clone() };
    let g = widgets::line(&painter, &detail, size::BODY, weight::REGULAR, theme::MUTED, text_w);
    painter.galley(pos2(text_rect.left(), y), g, theme::MUTED);

    // Progression.
    let bar_y = text_rect.bottom() - 26.0;
    let total = pv.duration.map(|d| d.as_secs_f32()).filter(|d| *d > 0.0);
    let frac = total.map_or(0.0, |d| (pv.position.as_secs_f32() / d).clamp(0.0, 1.0));
    let bar_w = (text_w - 110.0).max(40.0);
    let bar = Rect::from_min_size(pos2(text_rect.left(), bar_y - 2.0), vec2(bar_w, 4.0));
    painter.rect_filled(bar, CornerRadius::same(2), theme::TRACK);
    painter.rect_filled(
        Rect::from_min_size(bar.min, vec2(bar_w * frac, 4.0)),
        CornerRadius::same(2),
        theme::ACCENT,
    );
    let time = match pv.duration {
        Some(d) => format!("{} / {}", format_duration(pv.position.as_secs()), format_duration(d.as_secs())),
        None => format_duration(pv.position.as_secs()),
    };
    painter.text(
        pos2(bar.right() + 12.0, bar_y),
        Align2::LEFT_CENTER,
        time,
        FontId::proportional(size::CAPTION),
        theme::MUTED,
    );

    child.add_space(text_w + 12.0);
    let (ic, tip) = if pv.playing { (icon::PAUSE, "Pause") } else { (icon::PLAY, "Lecture") };
    let play = widgets::round_button(&mut child, ic, theme::ACCENT, theme::ON_ACCENT, play_d, tip);
    if play.clicked() {
        actions.push(Action::Player(Command::Toggle));
    } else if response.clicked()
        && let Some(open) = source.map(open_action)
    {
        actions.push(open);
    }
}

/// Carré violet avec un cœur : la playlist « Titres aimés ».
pub fn liked_tile(ui: &mut Ui, side: f32, radius: impl Into<CornerRadius>) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(side), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, radius, theme::ACCENT);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        icon::HEART,
        FontId::new(side * 0.42, egui::FontFamily::Name(theme::ICON_FILL_FAMILY.into())),
        theme::ON_ACCENT,
    );
}

fn open_action(c: Collection) -> Action {
    match c {
        Collection::Playlist(p) => Action::OpenPlaylist(p),
        Collection::Album(a) => Action::OpenAlbum(a),
        Collection::Artist(a) => Action::OpenArtist(a),
    }
}

// ---------------------------------------------------------------------------

/// Trois raccourcis : les titres aimés et les deux dernières playlists.
fn shortcuts(app: &App, ui: &mut Ui, actions: &mut Vec<Action>) {
    let mut items = vec![liked_playlist()];
    let recent = app.history.items().iter().filter_map(|c| match c {
        Collection::Playlist(p) => Some(p),
        _ => None,
    });
    for p in recent.chain(&app.library) {
        if items.len() == 3 {
            break;
        }
        if !items.iter().any(|x| x.id == p.id) {
            items.push(p.clone());
        }
    }

    let gap = 12.0;
    let count = items.len() as f32;
    let w = ((ui.available_width() - gap * (count - 1.0)) / count).max(120.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for p in items {
            if shortcut(ui, &p, w).clicked() {
                actions.push(if p.id == crate::api::LIKED_PLAYLIST_ID {
                    Action::Navigate(View::Liked)
                } else {
                    Action::OpenPlaylist(p)
                });
            }
        }
    });
}

/// Tuile horizontale : pochette 64 px collée à gauche et titre.
fn shortcut(ui: &mut Ui, p: &PlaylistInfo, width: f32) -> egui::Response {
    let h = 64.0;
    let (rect, response) = ui.allocate_exact_size(vec2(width, h), Sense::click());
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let t = widgets::hover_t(ui, &response);
    let radius = CornerRadius::same(theme::RADIUS_M);
    ui.painter().rect_filled(rect, radius, tile_fill(t));

    // Pochette arrondie à gauche seulement, comme la tuile.
    let cover = Rect::from_min_size(rect.min, Vec2::splat(h));
    let left = CornerRadius { nw: theme::RADIUS_M, sw: theme::RADIUS_M, ne: 0, se: 0 };
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(cover));
    if p.id == crate::api::LIKED_PLAYLIST_ID {
        liked_tile(&mut child, h, left);
    } else {
        let thumb = p.thumbnail.as_deref().map(|u| crate::api::resize_google_thumb(u, 128));
        rounded_cover(&mut child, thumb.as_deref(), h, left);
    }

    let text_x = cover.right() + 14.0;
    let max_w = rect.right() - text_x - 12.0;
    let painter = ui.painter();
    let g = widgets::line(painter, &p.title, size::BODY_L, weight::BOLD, theme::TEXT, max_w);
    painter.galley(pos2(text_x, rect.center().y - g.size().y / 2.0), g, theme::TEXT);
    response.on_hover_text(&p.title)
}

// ---------------------------------------------------------------------------

fn recent_cards(ui: &mut Ui, items: &[Collection], actions: &mut Vec<Action>) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(4.0, 8.0);
        for c in items {
            let round = matches!(c, Collection::Artist(_));
            let kind = match c {
                Collection::Playlist(_) => "Playlist",
                Collection::Album(_) => "Album",
                Collection::Artist(_) => "Artiste",
            };
            let subtitle =
                if c.subtitle().is_empty() || round { kind.to_string() } else { c.subtitle().to_string() };
            let card = widgets::card(ui, c.title(), &subtitle, c.thumbnail(), round, true);
            if card.open {
                actions.push(open_action(c.clone()));
            }
            if card.play {
                actions.push(Action::PlayCollection(c.clone()));
            }
        }
    });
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
