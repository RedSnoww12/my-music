//! Recherche : champ et suggestions dans le bandeau du haut, recherches
//! récentes, puis résultats par type.

use super::kit::{self, Btn, Rows};
use super::pages::scroll;
use super::theme::{self, icon, size, weight};
use super::{PlayerView, widgets};
use crate::api::{Collection, SearchResults, Track};
use crate::app::{Action, App};
use crate::search::SearchFilter;
use egui::{Color32, Rect, Sense, Ui, Vec2, pos2, vec2};

pub fn draw(app: &mut App, head: &mut Ui, ui: &mut Ui, pv: &PlayerView, actions: &mut Vec<Action>) {
    search_field(app, head, actions);
    let visit = app.visit;
    if let Some(err) = app.search.error.clone() {
        let retry = Some((icon::ARROW_CLOCKWISE, "Réessayer"));
        if kit::empty_state(ui, icon::WARNING, "Recherche impossible", &err, retry) {
            actions.push(Action::Reload);
        }
        return;
    }
    if app.search.loading {
        ui.add_space(12.0);
        widgets::skeleton_rows(ui, 8);
        return;
    }
    let Some(results) = &app.search.results else {
        recent_searches(app, ui, actions);
        return;
    };
    let tabs = search_tabs(results);
    if tabs.len() == 1 {
        let text = format!(
            "Rien pour « {} ». Vérifie l'orthographe ou essaie d'autres mots.",
            app.search.last_query
        );
        kit::empty_state(ui, icon::MAGNIFYING_GLASS, "Aucun résultat", &text, None);
        return;
    }
    let mut filter = app.search.filter;
    if !tabs.iter().any(|(f, _)| *f == filter) {
        filter = SearchFilter::All;
    }
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        for (f, label) in &tabs {
            if widgets::chip(ui, label, *f == filter).clicked() {
                filter = *f;
            }
        }
    });
    ui.add_space(4.0);
    let all = filter == SearchFilter::All;
    let rows = Rows { number: false, ..Rows::new(app, pv) };
    let albums: Vec<_> = results.albums.iter().cloned().map(Collection::Album).collect();
    let artists: Vec<_> = results.artists.iter().cloned().map(Collection::Artist).collect();
    let playlists: Vec<_> = results.playlists.iter().cloned().map(Collection::Playlist).collect();
    let mut open = None;
    scroll(ui, visit, |ui| {
        // Les titres d'abord : c'est ce qu'on cherche le plus souvent.
        let mut songs = |ui: &mut Ui, f, title: &str, tracks: &[Track], n: usize| {
            if tracks.is_empty() || !(all || filter == f) {
                return;
            }
            let more = (all && tracks.len() > n).then_some("Tout afficher");
            if kit::section(ui, title, more) {
                open = Some(f);
            }
            let order: Vec<_> = (0..tracks.len().min(if all { n } else { usize::MAX })).collect();
            if let Some(i) = rows.show(ui, title, tracks, &order, actions) {
                actions.push(Action::PlayList(vec![tracks[i].clone()], 0));
            }
        };
        songs(ui, SearchFilter::Songs, "Titres", &results.songs, 4);
        for (f, title, items) in [
            (SearchFilter::Artists, "Artistes", &artists),
            (SearchFilter::Albums, "Albums", &albums),
            (SearchFilter::Playlists, "Playlists", &playlists),
        ] {
            if items.is_empty() || !(all || filter == f) {
                continue;
            }
            let fits = kit::columns(ui.available_width()).0;
            let more = (all && items.len() > fits).then_some("Tout afficher");
            if kit::section(ui, title, more) {
                open = Some(f);
            }
            kit::cards(ui, items, if all { 1 } else { usize::MAX }, actions);
        }
        let mut videos = |ui: &mut Ui| {
            let tracks = &results.videos;
            if tracks.is_empty() || !(all || filter == SearchFilter::Videos) {
                return;
            }
            kit::section(ui, "Vidéos", None);
            let order: Vec<_> = (0..tracks.len()).collect();
            if let Some(i) = rows.show(ui, "videos", tracks, &order, actions) {
                actions.push(Action::PlayList(vec![tracks[i].clone()], 0));
            }
        };
        videos(ui);
    });
    app.search.filter = open.unwrap_or(filter);
}

/// Champ sombre, du ton des panneaux, dans le bandeau du haut.
fn search_field(app: &mut App, ui: &mut Ui, actions: &mut Vec<Action>) {
    let id = egui::Id::unique("search");
    let width = ui.available_width().min(560.0);
    let (rect, _) = ui.allocate_exact_size(vec2(width, 42.0), Sense::hover());
    let focused = ui.memory(|m| m.has_focus(id));
    let line = if focused { theme::ACCENT } else { theme::BORDER };
    ui.painter().rect(rect, 21, theme::FIELD, egui::Stroke::new(1.5, line), egui::StrokeKind::Inside);
    kit::glyph(
        ui.painter(),
        rect.left_center() + vec2(22.0, 0.0),
        icon::MAGNIFYING_GLASS,
        18.0,
        theme::MUTED,
        false,
    );

    let popup = app.search.suggest_open && !app.search.suggestions.is_empty();
    if focused && popup {
        let (up, down) = ui.input_mut(|i| {
            let none = egui::Modifiers::NONE;
            (i.consume_key(none, egui::Key::ArrowUp), i.consume_key(none, egui::Key::ArrowDown))
        });
        if up || down {
            let s = &mut app.search;
            s.selected = step_selection(s.selected, s.suggestions.len(), down);
        }
    }
    let hint = theme::text("Titres, artistes, albums…", size::LABEL, weight::REGULAR);
    let edit = egui::TextEdit::singleline(&mut app.search.query)
        .id(id)
        .frame(egui::Frame::NONE)
        .hint_text(hint.color(theme::MUTED))
        .text_color(theme::TEXT)
        .font(egui::FontId::proportional(size::LABEL))
        .align(egui::Align2::LEFT_CENTER);
    let inner = Rect::from_min_max(rect.min + vec2(42.0, 2.0), rect.max - vec2(44.0, 2.0));
    let edit = ui.put(inner, edit);
    // Une fenêtre au-dessus de la page garde le curseur.
    let covered = app.playlist_dialog.is_some();
    let s = &mut app.search;
    if std::mem::take(&mut s.focus_search)
        || (!covered && s.results.is_none() && s.query.is_empty() && !focused)
    {
        edit.request_focus();
    }
    let (enter, escape) = ui.input(|i| (i.key_pressed(egui::Key::Enter), i.key_pressed(egui::Key::Escape)));
    if edit.changed() {
        s.typed_at = Some(std::time::Instant::now());
        s.suggest_open = true;
        s.selected = None;
    }
    if edit.lost_focus() && enter {
        if let Some(text) = s.selected.filter(|_| popup).and_then(|i| s.suggestions.get(i)) {
            s.query = text.clone();
        }
        actions.push(Action::Search(s.query.clone()));
    }
    let mut clear = edit.lost_focus() && escape && !popup;
    if edit.lost_focus() && escape && popup {
        s.suggest_open = false;
        edit.request_focus();
    }
    if !s.query.is_empty() {
        let c = Rect::from_center_size(rect.right_center() - vec2(22.0, 0.0), Vec2::splat(32.0));
        let r = ui.interact(c, id.with("clear"), Sense::click());
        clear |= kit::icon_btn_at(ui, c, r, icon::X, "Effacer", Btn { d: 32.0, ..Btn::default() }).clicked();
    }
    if clear {
        s.clear();
        edit.request_focus();
    }
    if let Some(at) = s.typed_at {
        let wait = SUGGEST_DELAY.saturating_sub(at.elapsed());
        if wait.is_zero() {
            s.typed_at = None;
            if !s.query.trim().is_empty() {
                actions.push(Action::Suggest(s.query.trim().to_owned()));
            }
        } else {
            ui.ctx().request_repaint_after(wait);
        }
    }
    if !(s.suggest_open && !s.query.trim().is_empty() && !s.suggestions.is_empty()) {
        return;
    }
    let mut picked = None;
    let list = egui::Area::new(id.with("list"))
        .order(egui::Order::Foreground)
        .fixed_pos(rect.left_bottom() + vec2(0.0, 6.0))
        .show(ui.ctx(), |ui| {
            egui::Frame::new()
                .fill(theme::FLOATING)
                .corner_radius(theme::RADIUS_L)
                .stroke(egui::Stroke::new(1.0, theme::BORDER))
                .inner_margin(6)
                .show(ui, |ui| {
                    ui.set_width(rect.width() - 12.0);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for (i, text) in s.suggestions.iter().enumerate() {
                        if suggestion_row(ui, text, s.selected == Some(i)).clicked() {
                            picked = Some(text.clone());
                        }
                    }
                });
        });
    if let Some(text) = picked {
        s.query = text.clone();
        actions.push(Action::Search(text));
    } else if let Some(pos) =
        ui.input(|i| i.pointer.any_pressed().then(|| i.pointer.interact_pos()).flatten())
        && !list.response.rect.contains(pos)
        && !rect.contains(pos)
    {
        s.suggest_open = false;
    }
}

fn recent_searches(app: &mut App, ui: &mut Ui, actions: &mut Vec<Action>) {
    if app.search.history.items().is_empty() {
        let text = "Cherche un titre, un artiste, un album ou une playlist.";
        kit::empty_state(ui, icon::MAGNIFYING_GLASS, "Que veux-tu écouter ?", text, None);
        return;
    }
    ui.set_max_width(620.0_f32.min(ui.available_width() - 14.0));
    if kit::section(ui, "Recherches récentes", Some("Tout effacer")) {
        actions.push(Action::ClearSearches);
    }
    ui.spacing_mut().item_spacing.y = 0.0;
    for q in app.search.history.items().to_vec() {
        let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::click());
        kit::named(&r, &q);
        let t = kit::hover_t(ui, &r);
        ui.painter().rect_filled(rect, theme::RADIUS_S, kit::mix(Color32::TRANSPARENT, theme::HOVER, t));
        let c = rect.left_center() + vec2(18.0, 0.0);
        kit::glyph(ui.painter(), c, icon::CLOCK_COUNTER_CLOCKWISE, 18.0, theme::MUTED, false);
        let g = kit::line(ui.painter(), &q, size::BODY_L, weight::REGULAR, theme::TEXT, rect.width() - 90.0);
        ui.painter().galley(pos2(rect.left() + 40.0, rect.center().y - g.size().y / 2.0), g, theme::TEXT);
        kit::focus_ring(ui, &r, rect.shrink(2.0), theme::RADIUS_S);
        let x = Rect::from_center_size(rect.right_center() - vec2(22.0, 0.0), Vec2::splat(32.0));
        let xr = ui.interact(x, r.id.with("x"), Sense::click());
        let o = Btn { d: 32.0, ..Btn::default() };
        if kit::icon_btn_at(ui, x, xr, icon::X, "Retirer de l'historique", o).clicked() {
            actions.push(Action::ForgetSearch(q));
        } else if r.clicked() {
            app.search.query = q.clone();
            actions.push(Action::Search(q));
        }
    }
}

/// Ligne d'une suggestion : loupe et texte, fond violet si choisie au clavier.
fn suggestion_row(ui: &mut Ui, text: &str, selected: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), egui::Sense::click());
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    kit::named_choice(&response, egui::Role::Button, text, selected);
    kit::focus_ring(ui, &response, rect.shrink(2.0), theme::RADIUS_S);
    if ui.is_rect_visible(rect) {
        let t = widgets::hover_t(ui, &response);
        let painter = ui.painter();
        let fill = if selected { theme::TINT } else { widgets::mix(Color32::TRANSPARENT, theme::HOVER, t) };
        painter.rect_filled(rect, theme::RADIUS_S, fill);
        painter.text(
            egui::pos2(rect.left() + 20.0, rect.center().y),
            egui::Align2::CENTER_CENTER,
            theme::icon::MAGNIFYING_GLASS,
            egui::FontId::new(16.0, egui::FontFamily::Name(theme::ICON_FAMILY.into())),
            if selected { theme::ACCENT } else { theme::MUTED },
        );
        let x = rect.left() + 40.0;
        let galley = widgets::line(
            painter,
            text,
            theme::size::BODY_L,
            theme::weight::MEDIUM,
            theme::TEXT,
            rect.right() - x - 12.0,
        );
        painter.galley(egui::pos2(x, rect.center().y - galley.size().y / 2.0), galley, theme::TEXT);
    }
    response
}

/// Suggestion suivante (`down`) ou précédente parmi `len`. Dépasser la
/// première ou la dernière revient au texte tapé (`None`).
fn step_selection(selected: Option<usize>, len: usize, down: bool) -> Option<usize> {
    if len == 0 {
        return None;
    }
    match (selected, down) {
        (None, true) => Some(0),
        (None, false) => Some(len - 1),
        (Some(i), true) => (i + 1 < len).then_some(i + 1),
        (Some(i), false) => i.checked_sub(1),
    }
}

/// Pause dans la frappe avant de demander des suggestions.
const SUGGEST_DELAY: std::time::Duration = std::time::Duration::from_millis(200);

/// Puces proposées pour des résultats : « Tout », puis chaque type présent.
/// Une seule puce (« Tout ») : aucun résultat.
fn search_tabs(r: &SearchResults) -> Vec<(SearchFilter, &'static str)> {
    let mut tabs = vec![(SearchFilter::All, "Tout")];
    for (f, label, any) in [
        (SearchFilter::Songs, "Titres", !r.songs.is_empty()),
        (SearchFilter::Artists, "Artistes", !r.artists.is_empty()),
        (SearchFilter::Albums, "Albums", !r.albums.is_empty()),
        (SearchFilter::Playlists, "Playlists", !r.playlists.is_empty()),
        (SearchFilter::Videos, "Vidéos", !r.videos.is_empty()),
    ] {
        if any {
            tabs.push((f, label));
        }
    }
    tabs
}

#[cfg(test)]
mod tests {
    use super::{SearchFilter, search_tabs, step_selection};
    use crate::api::{PlaylistInfo, SearchResults, Track};

    #[test]
    fn arrows_walk_through_suggestions() {
        assert_eq!(step_selection(None, 3, true), Some(0));
        assert_eq!(step_selection(Some(0), 3, true), Some(1));
        assert_eq!(step_selection(Some(2), 3, true), None);
        assert_eq!(step_selection(None, 3, false), Some(2));
        assert_eq!(step_selection(Some(0), 3, false), None);
        assert_eq!(step_selection(None, 0, true), None);
    }

    #[test]
    fn search_tabs_only_offer_found_types() {
        let mut r = SearchResults::default();
        assert_eq!(search_tabs(&r), vec![(SearchFilter::All, "Tout")]);
        let s = String::new;
        r.songs.push(Track {
            video_id: s(),
            title: s(),
            artist: s(),
            album: None,
            duration: None,
            thumbnail: None,
            artist_id: None,
            album_id: None,
            entry_id: None,
        });
        r.playlists.push(PlaylistInfo { id: s(), title: s(), subtitle: s(), thumbnail: None });
        let tabs: Vec<_> = search_tabs(&r).into_iter().map(|(f, _)| f).collect();
        assert_eq!(tabs, vec![SearchFilter::All, SearchFilter::Songs, SearchFilter::Playlists]);
    }
}
