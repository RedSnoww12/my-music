//! Vues centrales : recherche, bibliothèque, listes de titres, file, réglages.

use super::{PlayerView, ROW_HEIGHT, RowCtx, rounded_cover, section_title, theme, track_row, widgets};
use crate::api::{AlbumInfo, ArtistInfo, PlaylistInfo, SearchResults, Track, resize_google_thumb};
use crate::app::{Action, App, Collection, SearchFilter, View};
use crate::artists::{ArtistLayout, ArtistSort};
use crate::error::Error;
use crate::player::Command;
use egui::{Color32, RichText, Ui, Vec2, vec2};
use widgets::Kind;

pub fn draw(app: &mut App, ui: &mut Ui, pv: &PlayerView, actions: &mut Vec<Action>) {
    match app.view.clone() {
        View::Home => super::home::draw(app, ui, pv, actions),
        View::Search => search(app, ui, pv, actions),
        View::Library => library(app, ui, actions),
        View::Artists => artists(app, ui, actions),
        View::Liked => {
            let header = Header {
                kind: "Playlist",
                title: "Titres aimés",
                subtitle: "Ta playlist « J'aime » de YouTube Music",
                cover: HeaderCover::Liked,
                loading: app.liked.loading,
                error: app.liked.error.as_ref().map(load_error_text),
                stats: true,
                follow: None,
            };
            let mut filter = std::mem::take(&mut app.list_filter);
            let refresh = list_view(app, ui, pv, header, &app.liked.tracks, &mut filter, actions);
            app.list_filter = filter;
            if refresh || refresh_key(ui) {
                app.reload_liked();
            }
        }
        View::Playlist(_) | View::Album(_) => {
            let mut filter = std::mem::take(&mut app.list_filter);
            let list = &app.list;
            let header = Header {
                kind: if matches!(list.view, View::Album(_)) { "Album" } else { "Playlist" },
                title: &list.list.title,
                subtitle: &list.list.subtitle,
                cover: HeaderCover::Square(list_cover(list.list.thumbnail.as_deref(), &list.list.tracks)),
                loading: list.loading,
                error: list.error.as_ref().map(load_error_text),
                stats: true,
                follow: None,
            };
            let refresh = list_view(app, ui, pv, header, &list.list.tracks, &mut filter, actions);
            app.list_filter = filter;
            let list = &app.list;
            if refresh || refresh_key(ui) {
                let (title, subtitle, thumbnail) =
                    (list.list.title.clone(), list.list.subtitle.clone(), list.list.thumbnail.clone());
                actions.push(match &list.view {
                    View::Album(id) => {
                        Action::OpenAlbum(AlbumInfo { id: id.clone(), title, subtitle, thumbnail })
                    }
                    View::Playlist(id) => {
                        Action::OpenPlaylist(PlaylistInfo { id: id.clone(), title, subtitle, thumbnail })
                    }
                    other => Action::Navigate(other.clone()),
                });
            }
        }
        View::Artist(_) => artist(app, ui, pv, actions),
        View::Queue => queue(app, ui, pv, actions),
        View::Settings => super::settings::draw(app, ui, pv, actions),
        View::Login | View::NowPlaying => {}
    }
}

fn row_ctx<'a>(app: &'a App, pv: &'a PlayerView) -> RowCtx<'a> {
    RowCtx {
        library: &app.library,
        liked_ids: &app.liked.ids,
        current_id: pv.current.as_ref().map(|t| t.video_id.as_str()),
        album_column: false,
    }
}

/// F5 : rafraîchir la page (sauf pendant une saisie).
fn refresh_key(ui: &Ui) -> bool {
    !ui.ctx().egui_wants_keyboard_input() && ui.input(|i| i.key_pressed(egui::Key::F5))
}

/// Pochette d'en-tête d'une liste : la sienne, sinon celle du premier titre.
fn list_cover(thumbnail: Option<&str>, tracks: &[Track]) -> Option<String> {
    thumbnail
        .or_else(|| tracks.first().and_then(|t| t.thumbnail.as_deref()))
        .map(|u| resize_google_thumb(u, 300))
}

/// Teinte du haut de la zone centrale : couleur dominante de la pochette de
/// la page ouverte, une fois calculée.
pub fn header_tint(app: &App) -> Option<Color32> {
    let url = match &app.view {
        View::Liked => return super::cover_color::background([165, 139, 255]),
        View::Playlist(_) | View::Album(_) => {
            list_cover(app.list.list.thumbnail.as_deref(), &app.list.list.tracks)
        }
        View::Artist(_) => {
            app.artist.as_ref()?.info.thumbnail.as_deref().map(|u| resize_google_thumb(u, 300))
        }
        _ => None,
    }?;
    app.cover_colors.get(&app.ctx, &app.rt, &url)
}

// ---------------------------------------------------------------------------

fn search(app: &mut App, ui: &mut Ui, pv: &PlayerView, actions: &mut Vec<Action>) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 14.0;
        search_field(app, ui, actions);
        ui.label(
            theme::text(
                "Entrée pour chercher · Échap pour effacer",
                theme::size::SMALL,
                theme::weight::REGULAR,
            )
            .color(theme::MUTED),
        );
    });
    ui.add_space(16.0);
    if let Some(err) = &app.search.error {
        error_line(ui, err);
        ui.add_space(8.0);
    }
    if app.search.loading {
        egui::ScrollArea::vertical().auto_shrink([false, false]).content_margin(super::scroll_margin()).show(
            ui,
            |ui| {
                widgets::skeleton_cards(ui, 5, true);
                ui.add_space(12.0);
                widgets::skeleton_rows(ui, 6);
            },
        );
        return;
    }
    let Some(results) = &app.search.results else {
        if pv.config.search_history && app.search.query.trim().is_empty() && !app.searches.items().is_empty()
        {
            recent_searches(app, ui, actions);
            return;
        }
        widgets::empty_state(
            ui,
            theme::icon::MAGNIFYING_GLASS,
            "Que veux-tu écouter ?",
            "Cherche un titre, un artiste, un album ou une playlist.",
            None,
        );
        return;
    };
    let tabs = search_tabs(results);
    if tabs.len() == 1 {
        widgets::empty_state(
            ui,
            theme::icon::MAGNIFYING_GLASS,
            "Aucun résultat",
            &format!(
                "Rien pour « {} ». Vérifie l'orthographe ou essaie d'autres mots.",
                app.search.last_query
            ),
            None,
        );
        return;
    }
    let mut filter = app.search.filter;
    if !tabs.iter().any(|(f, _)| *f == filter) {
        filter = SearchFilter::All;
    }
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        for (f, label) in &tabs {
            if widgets::chip(ui, label, *f == filter).clicked() {
                filter = *f;
            }
        }
    });
    app.search.filter = filter;
    ui.add_space(10.0);
    let results = app.search.results.as_ref().expect("résultats présents");
    let ctx = row_ctx(app, pv);
    let show = |f: SearchFilter| filter == SearchFilter::All || filter == f;
    egui::ScrollArea::vertical().auto_shrink([false, false]).content_margin(super::scroll_margin()).show(
        ui,
        |ui| {
            if show(SearchFilter::Artists) && !results.artists.is_empty() {
                section_title(ui, "Artistes");
                // Les premiers résultats suffisent : la suite est surtout des chaînes « Topic ».
                let n = if filter == SearchFilter::All { SEARCH_ARTISTS } else { results.artists.len() };
                artist_cards(ui, &results.artists[..results.artists.len().min(n)], actions);
            }
            if show(SearchFilter::Songs) && !results.songs.is_empty() {
                section_title(ui, "Titres");
                for t in &results.songs {
                    // Comme YouTube Music : lancer un titre, puis la radio prend le relais.
                    if track_row(ui, &ctx, t, None, actions, |_, _| {}) {
                        actions.push(Action::PlayList(vec![t.clone()], 0));
                    }
                }
            }
            if show(SearchFilter::Albums) && !results.albums.is_empty() {
                section_title(ui, "Albums");
                album_cards(ui, &results.albums, actions);
            }
            if show(SearchFilter::Playlists) && !results.playlists.is_empty() {
                section_title(ui, "Playlists");
                playlist_cards(ui, &results.playlists, actions);
            }
            if show(SearchFilter::Videos) && !results.videos.is_empty() {
                section_title(ui, "Vidéos");
                for t in &results.videos {
                    if track_row(ui, &ctx, t, None, actions, |_, _| {}) {
                        actions.push(Action::PlayList(vec![t.clone()], 0));
                    }
                }
            }
        },
    );
}

/// Champ de recherche : pilule blanche, loupe, bouton pour effacer.
/// Entrée lance la recherche, Échap l'efface.
fn search_field(app: &mut App, ui: &mut Ui, actions: &mut Vec<Action>) {
    let id = egui::Id::unique("search_field");
    let focused = ui.memory(|m| m.has_focus(id));
    let ink = Color32::from_rgb(74, 68, 98);
    let width = ui.available_width().min(SEARCH_W);
    let s = &mut app.search;
    let popup = s.suggest_open && !s.query.trim().is_empty() && !s.suggestions.is_empty();
    // ↑ / ↓ parcourent les suggestions (pris avant que le champ ne les lise).
    if focused && popup {
        let (up, down) = ui.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp),
                i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown),
            )
        });
        if up || down {
            s.selected = step_selection(s.selected, s.suggestions.len(), down);
        }
    }
    let field = egui::Frame::new()
        .fill(Color32::WHITE)
        .corner_radius(26)
        // Bord toujours présent (transparent sans focus) : le champ ne bouge pas.
        .stroke(egui::Stroke::new(
            3.0,
            if focused { theme::ACCENT.gamma_multiply(0.6) } else { Color32::TRANSPARENT },
        ))
        .inner_margin(egui::Margin { left: 18, right: 6, top: 6, bottom: 6 })
        .show(ui, |ui| {
            ui.set_width(width - 24.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                let (icon_rect, _) = ui.allocate_exact_size(vec2(22.0, 40.0), egui::Sense::hover());
                ui.painter().text(
                    icon_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    theme::icon::MAGNIFYING_GLASS,
                    egui::FontId::new(22.0, egui::FontFamily::Name(theme::ICON_FAMILY.into())),
                    ink,
                );
                ui.visuals_mut().text_cursor.stroke.color = theme::ON_ACCENT;
                // egui peint le texte d'aide avec la couleur « faible » du thème, trop pâle sur blanc.
                ui.visuals_mut().weak_text_color = Some(Color32::from_rgb(98, 92, 118));
                let clear_w = if app.search.query.is_empty() { 0.0 } else { 40.0 };
                let edit = ui.add(
                    egui::TextEdit::singleline(&mut app.search.query)
                        .id(id)
                        .frame(egui::Frame::NONE)
                        .hint_text(
                            theme::text("Titres, artistes, albums, playlists…", 17.0, theme::weight::REGULAR)
                                .color(Color32::from_rgb(98, 92, 118)),
                        )
                        .text_color(theme::ON_ACCENT)
                        .font(egui::FontId::proportional(17.0))
                        .desired_width(ui.available_width() - clear_w - 10.0)
                        .min_size(vec2(0.0, 40.0))
                        .align(egui::Align2::LEFT_CENTER),
                );
                if app.search.results.is_none() && !app.search.loading && app.search.query.is_empty() {
                    edit.request_focus();
                }
                // Ctrl+F : curseur dans le champ, texte déjà saisi sélectionné.
                if std::mem::take(&mut app.search.focus_search) {
                    edit.request_focus();
                    if let Some(mut state) = egui::TextEdit::load_state(ui.ctx(), id) {
                        let end = app.search.query.chars().count();
                        state.cursor.set_char_range(Some(egui::text::CCursorRange::two(
                            egui::text::CCursor::new(0),
                            egui::text::CCursor::new(end),
                        )));
                        state.store(ui.ctx(), id);
                    }
                }
                let (enter, escape) =
                    ui.input(|i| (i.key_pressed(egui::Key::Enter), i.key_pressed(egui::Key::Escape)));
                if edit.changed() {
                    let s = &mut app.search;
                    s.typed_at = Some(std::time::Instant::now());
                    s.suggest_open = true;
                    s.selected = None;
                    if s.query.trim().is_empty() {
                        s.suggestions.clear();
                    }
                }
                if edit.lost_focus() && enter {
                    // Entrée sur une suggestion choisie avec ↑ / ↓ : on cherche celle-ci.
                    let s = &mut app.search;
                    if let Some(text) = s.selected.filter(|_| popup).and_then(|i| s.suggestions.get(i)) {
                        s.query = text.clone();
                    }
                    actions.push(Action::Search(app.search.query.clone()));
                }
                // Échap ferme d'abord les suggestions, puis efface le champ.
                let mut clear = false;
                if edit.lost_focus() && escape {
                    if popup {
                        app.search.suggest_open = false;
                        app.search.selected = None;
                        edit.request_focus();
                    } else {
                        clear = true;
                    }
                }
                if clear_w > 0.0 {
                    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(40.0), egui::Sense::click());
                    let t = widgets::hover_t(ui, &resp);
                    ui.painter().circle_filled(
                        rect.center(),
                        18.0,
                        Color32::from_black_alpha((24.0 * t) as u8),
                    );
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        theme::icon::X,
                        egui::FontId::new(18.0, egui::FontFamily::Name(theme::ICON_FAMILY.into())),
                        ink,
                    );
                    if resp.on_hover_text("Effacer").clicked() {
                        clear = true;
                    }
                }
                if clear {
                    app.search.query.clear();
                    app.search.results = None;
                    app.search.error = None;
                    app.search.last_query.clear();
                    app.search.loading = false;
                    app.search.suggestions.clear();
                    app.search.suggest_open = false;
                    app.search.typed_at = None;
                    edit.request_focus();
                }
            });
        });
    let field = field.response.rect;

    // Suggestions demandées après une pause dans la frappe.
    if let Some(at) = app.search.typed_at {
        let wait = SUGGEST_DELAY.saturating_sub(at.elapsed());
        if wait.is_zero() {
            app.search.typed_at = None;
            let query = app.search.query.trim();
            if !query.is_empty() {
                actions.push(Action::Suggest(query.to_owned()));
            }
        } else {
            ui.ctx().request_repaint_after(wait);
        }
    }

    let s = &mut app.search;
    if !(s.suggest_open && !s.query.trim().is_empty() && !s.suggestions.is_empty()) {
        return;
    }
    let mut picked = None;
    let list = egui::Area::new(id.with("suggestions"))
        .order(egui::Order::Foreground)
        .fixed_pos(field.left_bottom() + vec2(0.0, 6.0))
        .show(ui.ctx(), |ui| {
            egui::Frame::new()
                .fill(theme::FLOATING)
                .corner_radius(theme::RADIUS_L)
                .stroke(egui::Stroke::new(1.0, theme::BORDER))
                .inner_margin(6)
                .show(ui, |ui| {
                    ui.set_width(field.width() - 12.0);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for (i, text) in s.suggestions.iter().enumerate() {
                        if suggestion_row(ui, text, s.selected == Some(i)).clicked() {
                            picked = Some(text.clone());
                        }
                    }
                });
        });
    if let Some(text) = picked {
        s.query = text;
        actions.push(Action::Search(s.query.clone()));
        return;
    }
    // Clic ailleurs que sur le champ ou la liste : on la ferme.
    let pressed = ui.input(|i| i.pointer.any_pressed().then(|| i.pointer.interact_pos()).flatten());
    if let Some(pos) = pressed
        && !list.response.rect.contains(pos)
        && !field.contains(pos)
    {
        s.suggest_open = false;
        s.selected = None;
    }
}

/// Ligne d'une suggestion : loupe et texte, fond violet si choisie au clavier.
fn suggestion_row(ui: &mut Ui, text: &str, selected: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), egui::Sense::click());
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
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

/// Recherches récentes, sous le champ vide : un clic relance la recherche,
/// ✕ l'oublie, « Effacer l'historique » les oublie toutes.
fn recent_searches(app: &mut App, ui: &mut Ui, actions: &mut Vec<Action>) {
    let width = ui.available_width().min(SEARCH_W);
    ui.allocate_ui(vec2(width, ui.available_height()), |ui| {
        ui.horizontal(|ui| {
            ui.label(theme::text("Recherches récentes", theme::size::SUBTITLE, theme::weight::BOLD));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::button(ui, Kind::Ghost, Some(theme::icon::TRASH), "Effacer l'historique", true)
                    .clicked()
                {
                    actions.push(Action::ClearSearches);
                }
            });
        });
        ui.add_space(6.0);
        ui.spacing_mut().item_spacing.y = 2.0;
        for query in app.searches.items() {
            let (rect, response) = ui.allocate_exact_size(vec2(width, 44.0), egui::Sense::click());
            let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
            // Bouton ✕ à droite de la ligne, dessiné par-dessus.
            let x_rect =
                egui::Rect::from_center_size(rect.right_center() - vec2(24.0, 0.0), Vec2::splat(34.0));
            let forget = ui.put(x_rect, |ui: &mut Ui| {
                widgets::icon_button_sized(ui, theme::icon::X, false, false, "Retirer de l'historique", 34.0)
            });
            if forget.clicked() {
                actions.push(Action::ForgetSearch(query.clone()));
            } else if response.clicked() {
                app.search.query = query.clone();
                actions.push(Action::Search(query.clone()));
            }
            if !ui.is_rect_visible(rect) {
                continue;
            }
            let t = widgets::hover_t(ui, &response);
            let painter = ui.painter();
            painter.rect_filled(rect, theme::RADIUS_M, widgets::mix(Color32::TRANSPARENT, theme::HOVER, t));
            painter.text(
                egui::pos2(rect.left() + 22.0, rect.center().y),
                egui::Align2::CENTER_CENTER,
                theme::icon::CLOCK_COUNTER_CLOCKWISE,
                egui::FontId::new(18.0, egui::FontFamily::Name(theme::ICON_FAMILY.into())),
                theme::MUTED,
            );
            let x = rect.left() + 46.0;
            let galley = widgets::line(
                painter,
                query,
                theme::size::BODY_L,
                theme::weight::MEDIUM,
                theme::TEXT,
                x_rect.left() - x - 8.0,
            );
            painter.galley(egui::pos2(x, rect.center().y - galley.size().y / 2.0), galley, theme::TEXT);
        }
    });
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

/// Largeur maximale du champ de recherche.
const SEARCH_W: f32 = 560.0;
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

/// Message d'erreur avec une icône d'alerte.
pub fn error_line(ui: &mut Ui, err: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.label(theme::ic(theme::icon::WARNING, 18.0).color(theme::DANGER));
        ui.label(RichText::new(err).color(theme::DANGER));
    });
}

/// Titre d'une page (Bibliothèque, File d'attente, Réglages).
pub fn page_title(ui: &mut Ui, text: &str) {
    ui.label(theme::text(text, theme::size::HEADING, theme::weight::EXTRABOLD));
}

fn library(app: &mut App, ui: &mut Ui, actions: &mut Vec<Action>) {
    let count = match app.library.len() {
        0 => None,
        1 => Some("1 playlist".to_owned()),
        n => Some(format!("{n} playlists")),
    };
    page_header(ui, "Bibliothèque", count.as_deref(), actions);
    ui.add_space(14.0);
    egui::ScrollArea::vertical().auto_shrink([false, false]).content_margin(super::scroll_margin()).show(
        ui,
        |ui| {
            if app.library.is_empty() && app.library_loading {
                widgets::skeleton_cards(ui, 10, false);
            } else if app.library.is_empty() {
                widgets::empty_state(
                    ui,
                    theme::icon::PLAYLIST,
                    "Aucune playlist",
                    "Les playlists de ton compte YouTube Music apparaîtront ici.",
                    None,
                );
            } else {
                playlist_cards(ui, &app.library, actions);
            }
        },
    );
}

/// En-tête des pages Bibliothèque et Artistes : titre, pastille de compte,
/// et « Actualiser » à droite (aussi par F5).
fn page_header(ui: &mut Ui, title: &str, count: Option<&str>, actions: &mut Vec<Action>) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        page_title(ui, title);
        if let Some(count) = count {
            ui.add_space(10.0);
            widgets::pill(ui, count);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if widgets::icon_button(ui, theme::icon::ARROW_CLOCKWISE, false, false, "Actualiser (F5)")
                .clicked()
            {
                actions.push(Action::ReloadLibrary);
            }
        });
    });
    if refresh_key(ui) {
        actions.push(Action::ReloadLibrary);
    }
}

/// Hauteur des contrôles de la barre d'outils (recherche, tri, affichage).
const TOOLBAR_H: f32 = 36.0;
/// Largeur maximale du champ de recherche de l'onglet Artistes.
const ARTIST_SEARCH_W: f32 = 240.0;

/// Onglet Artistes : artistes suivis, avec recherche, tri et affichage en
/// grille ou en liste.
fn artists(app: &mut App, ui: &mut Ui, actions: &mut Vec<Action>) {
    let total = app.library_artists.len();
    let searching = !app.list_filter.trim().is_empty();
    let count = if total == 0 {
        None
    } else if searching {
        let shown = crate::artists::arrange(
            &app.library_artists,
            &app.list_filter,
            ArtistSort::Added,
            &Default::default(),
        )
        .len();
        Some(format!("{shown} sur {total}"))
    } else if total == 1 {
        Some("1 suivi".to_owned())
    } else {
        Some(format!("{total} suivis"))
    };
    page_header(ui, "Artistes", count.as_deref(), actions);
    ui.add_space(14.0);

    // Barre d'outils : la recherche à gauche ; le tri et l'affichage à droite.
    // Le champ prend la place qui reste et rétrécit en premier.
    let (mut sort, mut layout) = (app.artists.sort(), app.artists.layout());
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let current = layout;
            let view_button = |ui: &mut Ui, ic, this, tip| {
                widgets::icon_button_sized(ui, ic, current == this, false, tip, TOOLBAR_H).clicked()
            };
            if view_button(ui, theme::icon::ROWS, ArtistLayout::List, "Afficher en liste") {
                layout = ArtistLayout::List;
            }
            if view_button(ui, theme::icon::SQUARES_FOUR, ArtistLayout::Grid, "Afficher en grille") {
                layout = ArtistLayout::Grid;
            }
            ui.add_space(4.0);
            if let Some(s) = sort_button(ui, sort) {
                sort = s;
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                let width = (ui.available_width() - 16.0).clamp(120.0, ARTIST_SEARCH_W);
                search_pill(ui, &mut app.list_filter, "Rechercher un artiste", width);
            });
        });
    });
    app.artists.set_sort(sort);
    app.artists.set_layout(layout);
    ui.add_space(16.0);

    let mut clear = false;
    egui::ScrollArea::vertical().auto_shrink([false, false]).content_margin(super::scroll_margin()).show(
        ui,
        |ui| {
            if total == 0 {
                if app.artists_loading {
                    match layout {
                        ArtistLayout::Grid => widgets::skeleton_cards(ui, 10, true),
                        ArtistLayout::List => widgets::skeleton_rows(ui, 8),
                    }
                } else if widgets::empty_state(
                    ui,
                    theme::icon::MICROPHONE_STAGE,
                    "Aucun artiste",
                    "Les artistes que tu suis apparaîtront ici. Ouvre la page d'un artiste et choisis « Suivre ».",
                    Some((theme::icon::MAGNIFYING_GLASS, "Rechercher un artiste")),
                ) {
                    actions.push(Action::FocusSearch);
                }
                return;
            }
            let played = app.artists.played();
            let list = crate::artists::arrange(&app.library_artists, &app.list_filter, sort, played);
            if list.is_empty() {
                let text = format!("Aucun artiste suivi ne correspond à « {} ».", app.list_filter.trim());
                clear = widgets::empty_state(
                    ui,
                    theme::icon::MICROPHONE_STAGE,
                    "Aucun artiste trouvé",
                    &text,
                    Some((theme::icon::X, "Effacer la recherche")),
                );
                return;
            }
            let now = crate::artists::now();
            let ago = |a: &ArtistInfo| played.get(&a.id).map(|&t| crate::artists::ago(t, now));
            match layout {
                ArtistLayout::Grid => {
                    // Sous le nom : la dernière écoute en tri « Écoutés récemment »,
                    // les abonnés sinon (ou pour un artiste jamais écouté).
                    let items: Vec<_> = list
                        .iter()
                        .map(|a| {
                            let sub = ago(a).filter(|_| sort == ArtistSort::Recent);
                            (*a, sub.unwrap_or_else(|| subscribers_label(&a.subtitle)))
                        })
                        .collect();
                    artist_cards_with(ui, &items, actions);
                }
                ArtistLayout::List => {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    for a in &list {
                        let last = ago(a).map(|t| format!("Écouté {t}"));
                        artist_row(ui, a, last.as_deref(), actions);
                    }
                }
            }
        },
    );
    if clear {
        app.list_filter.clear();
    }
}

/// Bouton « trier » en pilule (icône, tri actif, flèche) et son menu.
/// Renvoie le tri choisi dans le menu.
fn sort_button(ui: &mut Ui, current: ArtistSort) -> Option<ArtistSort> {
    use theme::{size, weight};
    let icon_font = || egui::FontId::new(16.0, egui::FontFamily::Name(theme::ICON_FAMILY.into()));
    let galley =
        widgets::line(ui.painter(), current.label(), size::BODY, weight::SEMIBOLD, theme::TEXT, 400.0);
    // Marges de 14 px, icônes de 16 px séparées du texte par 8 px.
    let width = 14.0 + 16.0 + 8.0 + galley.size().x + 8.0 + 16.0 + 14.0;
    let (rect, response) = ui.allocate_exact_size(vec2(width, TOOLBAR_H), egui::Sense::click());
    let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&response));
    if ui.is_rect_visible(rect) {
        let t = widgets::hover_t(ui, &response).max(if open { 1.0 } else { 0.0 });
        let painter = ui.painter();
        let fill = widgets::mix(Color32::from_white_alpha(16), Color32::from_white_alpha(30), t);
        painter.rect_filled(rect, egui::CornerRadius::same((TOOLBAR_H / 2.0) as u8), fill);
        let y = rect.center().y;
        let left = rect.left() + 14.0;
        painter.text(
            egui::pos2(left, y),
            egui::Align2::LEFT_CENTER,
            theme::icon::ARROWS_DOWN_UP,
            icon_font(),
            theme::MUTED,
        );
        let text_x = left + 16.0 + 8.0;
        painter.galley(egui::pos2(text_x, y - galley.size().y / 2.0), galley, theme::TEXT);
        let caret = if open { theme::icon::CARET_UP } else { theme::icon::CARET_DOWN };
        painter.text(
            egui::pos2(rect.right() - 14.0, y),
            egui::Align2::RIGHT_CENTER,
            caret,
            icon_font(),
            theme::MUTED,
        );
    }
    let response =
        response.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Trier les artistes");

    let mut picked = None;
    egui::Popup::menu(&response)
        .align(egui::RectAlign::BOTTOM_END)
        .gap(6.0)
        .width(232.0)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .frame(
            egui::Frame::new()
                .fill(theme::FLOATING)
                .corner_radius(theme::RADIUS_L)
                .stroke(egui::Stroke::new(1.0, theme::BORDER))
                .inner_margin(6),
        )
        .show(|ui| {
            ui.set_width(220.0);
            ui.spacing_mut().item_spacing.y = 2.0;
            for sort in ArtistSort::ALL {
                if sort_option(ui, sort.label(), sort == current).clicked() {
                    picked = Some(sort);
                    ui.close();
                }
            }
        });
    picked
}

/// Ligne du menu de tri : coche violette devant le tri actif.
fn sort_option(ui: &mut Ui, label: &str, selected: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), egui::Sense::click());
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    if ui.is_rect_visible(rect) {
        let t = widgets::hover_t(ui, &response);
        let painter = ui.painter();
        painter.rect_filled(rect, theme::RADIUS_S, widgets::mix(Color32::TRANSPARENT, theme::HOVER, t));
        if selected {
            painter.text(
                egui::pos2(rect.left() + 20.0, rect.center().y),
                egui::Align2::CENTER_CENTER,
                theme::icon::CHECK,
                egui::FontId::new(16.0, egui::FontFamily::Name(theme::ICON_FAMILY.into())),
                theme::ACCENT,
            );
        }
        let x = rect.left() + 40.0;
        let color = if selected { theme::ACCENT } else { theme::TEXT };
        let galley = widgets::line(
            painter,
            label,
            theme::size::BODY_L,
            theme::weight::MEDIUM,
            color,
            rect.right() - x - 12.0,
        );
        painter.galley(egui::pos2(x, rect.center().y - galley.size().y / 2.0), galley, color);
    }
    response
}

/// Champ de recherche en pilule de la hauteur de la barre d'outils : loupe,
/// saisie, croix pour vider. Ctrl+F y place le curseur, Échap le vide.
fn search_pill(ui: &mut Ui, text: &mut String, hint: &str, width: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, TOOLBAR_H), egui::Sense::hover());
    ui.painter().rect_filled(
        rect,
        egui::CornerRadius::same((TOOLBAR_H / 2.0) as u8),
        Color32::from_white_alpha(16),
    );
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(vec2(14.0, 0.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    child.spacing_mut().item_spacing.x = 8.0;
    child.label(theme::ic(theme::icon::MAGNIFYING_GLASS, 16.0).color(theme::MUTED));
    // Place gardée pour la croix, même cachée : le texte ne saute pas.
    let clear_w = 16.0;
    let edit = child.add(
        egui::TextEdit::singleline(text)
            .hint_text(hint)
            .frame(egui::Frame::NONE)
            .desired_width(child.available_width() - clear_w - 8.0),
    );
    filter_keys(ui, &edit, text);
    let clear = child.add_visible(
        !text.is_empty(),
        egui::Button::new(theme::ic(theme::icon::X, 14.0).color(theme::MUTED)).frame(false),
    );
    if clear.on_hover_text("Effacer").clicked() {
        text.clear();
    }
}

/// Ctrl+F place le curseur dans le champ `edit` ; Échap le vide.
fn filter_keys(ui: &Ui, edit: &egui::Response, text: &mut String) {
    if ui.input(|i| i.modifiers.command && i.key_pressed(egui::Key::F)) {
        edit.request_focus();
    }
    if edit.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        text.clear();
        edit.surrender_focus();
    }
}

/// Ligne d'artiste (affichage en liste) : photo ronde, nom, abonnés,
/// dernière écoute à droite ; ▶ au survol. Un clic ouvre la page.
fn artist_row(ui: &mut Ui, a: &ArtistInfo, last: Option<&str>, actions: &mut Vec<Action>) {
    use theme::{size, weight};
    const PAD: f32 = 8.0;
    const PHOTO: f32 = 40.0;
    const PLAY: f32 = 36.0;
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, ROW_HEIGHT), egui::Sense::click());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let hovered = ui.rect_contains_pointer(rect);
    let t = ui.ctx().animate_bool_with_time(response.id.with("hover"), hovered, 0.12);
    ui.painter().rect_filled(rect, theme::RADIUS_M, widgets::mix(Color32::TRANSPARENT, theme::SELECTED, t));

    let photo = egui::Rect::from_min_size(
        egui::pos2(rect.left() + PAD, rect.center().y - PHOTO / 2.0),
        Vec2::splat(PHOTO),
    );
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(photo));
    let thumb = a.thumbnail.as_deref().map(|u| resize_google_thumb(u, 120));
    rounded_cover(&mut child, thumb.as_deref(), PHOTO, PHOTO / 2.0);

    // À droite : ▶ (au survol), précédé de la dernière écoute si la place le permet.
    let play_center = egui::pos2(rect.right() - PAD - PLAY / 2.0, rect.center().y);
    let right_w = if width >= 560.0 { 190.0 } else { 0.0 };
    let text_x = photo.right() + 12.0;
    let name_w = rect.right() - PAD - PLAY - 12.0 - right_w - text_x;
    let painter = ui.painter();
    let name = widgets::line(painter, &a.name, size::BODY_L, weight::SEMIBOLD, theme::TEXT, name_w);
    let subs = widgets::line(
        painter,
        &subscribers_label(&a.subtitle),
        size::SMALL,
        weight::REGULAR,
        theme::MUTED,
        name_w,
    );
    let gap = 2.0;
    let y = rect.center().y - (name.size().y + gap + subs.size().y) / 2.0;
    let name_h = name.size().y;
    painter.galley(egui::pos2(text_x, y), name, theme::TEXT);
    painter.galley(egui::pos2(text_x, y + name_h + gap), subs, theme::MUTED);
    if right_w > 0.0 {
        let last = last.unwrap_or("Pas encore écouté");
        let g = widgets::line(painter, last, size::SMALL, weight::REGULAR, theme::MUTED, right_w);
        let x = play_center.x - PLAY / 2.0 - 12.0 - g.size().x;
        painter.galley(egui::pos2(x, rect.center().y - g.size().y / 2.0), g, theme::MUTED);
    }

    let mut play_clicked = false;
    if t > 0.0 {
        let play_rect = egui::Rect::from_center_size(play_center, Vec2::splat(PLAY));
        let play = ui.interact(play_rect, response.id.with("play"), egui::Sense::click());
        let painter = ui.painter();
        let fill =
            if play.hovered() { widgets::mix(theme::ACCENT, Color32::WHITE, 0.15) } else { theme::ACCENT };
        painter.circle_filled(play_center, PLAY / 2.0, fill.gamma_multiply(t));
        painter.text(
            play_center,
            egui::Align2::CENTER_CENTER,
            theme::icon::PLAY,
            egui::FontId::new(16.0, egui::FontFamily::Name(theme::ICON_FILL_FAMILY.into())),
            theme::ON_ACCENT.gamma_multiply(t),
        );
        play_clicked = play.on_hover_text("Lire").clicked();
    }
    if play_clicked {
        actions.push(Action::PlayCollection(Collection::Artist(a.clone())));
    } else if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
        actions.push(Action::OpenArtist(a.clone()));
    }
}

/// Nombre d'artistes affichés dans la recherche.
const SEARCH_ARTISTS: usize = 6;

/// Nombre de titres affichés avant « Afficher tout » sur la page d'un artiste.
const TOP_TRACKS: usize = 10;

fn artist(app: &mut App, ui: &mut Ui, pv: &PlayerView, actions: &mut Vec<Action>) {
    let Some(state) = &app.artist else { return };
    let subtitle = subscribers_label(&state.info.subtitle);
    let header = Header {
        kind: "Artiste",
        title: &state.info.name,
        subtitle: &subtitle,
        cover: HeaderCover::Round(state.info.thumbnail.as_deref().map(|u| resize_google_thumb(u, 300))),
        loading: state.loading,
        error: state.error.as_deref(),
        stats: false,
        // Bouton affiché une fois l'état d'abonnement connu (page chargée).
        follow: (!state.page.channel_id.is_empty()).then_some(state.page.subscribed),
    };
    let page = &state.page;
    let tracks = &page.tracks;

    let ctx = RowCtx { album_column: true, ..row_ctx(app, pv) };
    let mut toggle_all = false;
    let mut refresh = false;
    egui::ScrollArea::vertical().auto_shrink([false, false]).content_margin(super::scroll_margin()).show(
        ui,
        |ui| {
            refresh = list_header(ui, header, tracks, None, actions);
            if !tracks.is_empty() {
                section_title(ui, "Populaires");
                let shown = if state.show_all { tracks.len() } else { tracks.len().min(TOP_TRACKS) };
                for (i, t) in tracks.iter().enumerate().take(shown) {
                    if track_row(ui, &ctx, t, Some(i + 1), actions, |_, _| {}) {
                        actions.push(Action::PlayList(tracks.to_vec(), i));
                    }
                }
                if tracks.len() > TOP_TRACKS {
                    let label = if state.show_all {
                        "Afficher moins".to_string()
                    } else {
                        format!("Afficher les {} titres", tracks.len())
                    };
                    toggle_all = widgets::button(ui, Kind::Ghost, None, &label, true).clicked();
                }
            }
            if !page.albums.is_empty() {
                section_title(ui, "Albums");
                album_cards(ui, &page.albums, actions);
            }
            if !page.singles.is_empty() {
                section_title(ui, "Singles et EP");
                album_cards(ui, &page.singles, actions);
            }
            let empty = tracks.is_empty() && page.albums.is_empty() && page.singles.is_empty();
            if empty && state.loading {
                widgets::skeleton_rows(ui, 6);
                widgets::skeleton_cards(ui, 5, false);
            } else if empty && state.error.is_none() {
                widgets::empty_state(
                    ui,
                    theme::icon::MICROPHONE_STAGE,
                    "Rien à afficher",
                    "YouTube Music ne propose ni titre ni album pour cet artiste.",
                    None,
                );
            }
        },
    );
    if refresh || refresh_key(ui) {
        actions.push(Action::OpenArtist(state.info.clone()));
    }
    if toggle_all && let Some(state) = &mut app.artist {
        state.show_all = !state.show_all;
    }
}

/// « 7.24M » → « 7.24M abonnés » ; un texte déjà complet est gardé tel quel.
fn subscribers_label(s: &str) -> String {
    let s = s.trim();
    let is_count = |c: char| c.is_ascii_digit() || ".,KMBkmb \u{a0}\u{202f}".contains(c);
    if s.is_empty() {
        "Artiste".to_string()
    } else if s.chars().all(is_count) {
        format!("{s} abonnés")
    } else {
        s.to_string()
    }
}

// ---------------------------------------------------------------------------

/// Cartes rondes et centrées, comme sur YouTube Music.
fn artist_cards(ui: &mut Ui, artists: &[ArtistInfo], actions: &mut Vec<Action>) {
    let items: Vec<_> = artists.iter().map(|a| (a, subscribers_label(&a.subtitle))).collect();
    artist_cards_with(ui, &items, actions);
}

/// [`artist_cards`] avec un sous-titre choisi pour chaque artiste.
fn artist_cards_with(ui: &mut Ui, artists: &[(&ArtistInfo, String)], actions: &mut Vec<Action>) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(4.0, 8.0);
        for (a, subtitle) in artists {
            let a = *a;
            let card = widgets::card(ui, &a.name, subtitle, a.thumbnail.as_deref(), true, true);
            if card.open {
                actions.push(Action::OpenArtist(a.clone()));
            }
            if card.play {
                actions.push(Action::PlayCollection(Collection::Artist(a.clone())));
            }
        }
    });
}

fn album_cards(ui: &mut Ui, albums: &[AlbumInfo], actions: &mut Vec<Action>) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(4.0, 8.0);
        for a in albums {
            let card = widgets::card(ui, &a.title, &a.subtitle, a.thumbnail.as_deref(), false, true);
            if card.open {
                actions.push(Action::OpenAlbum(a.clone()));
            }
            if card.play {
                actions.push(Action::PlayCollection(Collection::Album(a.clone())));
            }
        }
    });
}

fn playlist_cards(ui: &mut Ui, playlists: &[PlaylistInfo], actions: &mut Vec<Action>) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(4.0, 8.0);
        for p in playlists {
            let card = widgets::card(ui, &p.title, &p.subtitle, p.thumbnail.as_deref(), false, true);
            if card.open {
                actions.push(Action::OpenPlaylist(p.clone()));
            }
            if card.play {
                actions.push(Action::PlayCollection(Collection::Playlist(p.clone())));
            }
        }
    });
}

// ---------------------------------------------------------------------------

/// Image de l'en-tête d'une page.
enum HeaderCover {
    /// Pochette carrée (playlist, album).
    Square(Option<String>),
    /// Photo ronde (artiste).
    Round(Option<String>),
    /// Carré violet au cœur (titres aimés).
    Liked,
}

struct Header<'a> {
    /// « Playlist », « Album », « Artiste ».
    kind: &'a str,
    title: &'a str,
    subtitle: &'a str,
    cover: HeaderCover,
    loading: bool,
    error: Option<&'a str>,
    /// Nombre de titres et durée totale dans les infos (pas pour un artiste).
    stats: bool,
    /// Bouton « Suivre » / « Abonné » (page d'artiste) : `Some(abonné)`.
    follow: Option<bool>,
}

/// Côté de l'image d'en-tête.
const HEADER_COVER: f32 = 200.0;

/// Largeur du champ « Filtrer ».
const FILTER_W: f32 = 250.0;

/// Vue d'une liste de titres (playlist, album, titres aimés) : en-tête,
/// colonnes, titres filtrés par `filter`. Tout défile ensemble.
/// Renvoie `true` si l'utilisateur a demandé à rafraîchir.
fn list_view(
    app: &App,
    ui: &mut Ui,
    pv: &PlayerView,
    mut header: Header,
    tracks: &[Track],
    filter: &mut String,
    actions: &mut Vec<Action>,
) -> bool {
    let ctx = RowCtx { album_column: true, ..row_ctx(app, pv) };
    let mut refresh = false;
    egui::ScrollArea::vertical().auto_shrink([false, false]).content_margin(super::scroll_margin()).show(
        ui,
        |ui| {
            let loading = header.loading;
            // L'erreur s'affiche à la place des titres, pas dans l'en-tête.
            let error = header.error.take();
            refresh = list_header(ui, header, tracks, Some(filter), actions);
            let shown = filtered(tracks, filter);
            let placeholder = list_placeholder(tracks.len(), shown.len(), loading, error);
            if !matches!(placeholder, Some(Placeholder::Failed(_))) {
                super::column_header(ui, ctx.album_column);
            }
            for &i in &shown {
                if track_row(ui, &ctx, &tracks[i], Some(i + 1), actions, |_, _| {}) {
                    actions.push(Action::PlayList(tracks.to_vec(), i));
                }
            }
            match placeholder {
                None => {}
                Some(Placeholder::Loading) => widgets::skeleton_rows(ui, 8),
                Some(Placeholder::Failed(err)) => {
                    let retry = (theme::icon::ARROW_CLOCKWISE, "Réessayer");
                    let title = "Impossible de charger les titres";
                    refresh |= widgets::empty_state(ui, theme::icon::WARNING, title, err, Some(retry));
                }
                Some(Placeholder::Empty) => {
                    widgets::empty_state(
                        ui,
                        theme::icon::MUSIC_NOTES,
                        "Cette liste est vide",
                        "Aucun titre pour l'instant.",
                        None,
                    );
                }
                Some(Placeholder::NoMatch) => {
                    let text = format!("Aucun titre ne correspond à « {} ».", filter.trim());
                    widgets::empty_state(
                        ui,
                        theme::icon::MAGNIFYING_GLASS,
                        "Aucun titre trouvé",
                        &text,
                        None,
                    );
                }
            }
        },
    );
    refresh
}

/// Explication courte d'un chargement raté ; le détail technique va dans le journal.
fn load_error_text(e: &Error) -> &'static str {
    match e {
        Error::SessionExpired(_) => "Ta session a expiré : reconnecte-toi.",
        Error::Other(_) => "YouTube Music n'a pas répondu. Vérifie ta connexion, puis réessaie.",
    }
}

/// Ce qu'on affiche quand une liste n'a aucun titre à montrer.
#[derive(Debug, PartialEq, Eq)]
enum Placeholder<'a> {
    Loading,
    /// Le chargement a échoué : message de l'erreur.
    Failed(&'a str),
    Empty,
    /// Des titres existent, mais aucun ne correspond au filtre.
    NoMatch,
}

/// Choisit l'état à afficher pour `total` titres, dont `shown` visibles après
/// filtrage. `None` s'il y a des titres à montrer : ils passent avant l'erreur
/// d'un rafraîchissement raté.
fn list_placeholder(
    total: usize,
    shown: usize,
    loading: bool,
    error: Option<&str>,
) -> Option<Placeholder<'_>> {
    if shown > 0 {
        None
    } else if loading {
        Some(Placeholder::Loading)
    } else if total > 0 {
        Some(Placeholder::NoMatch)
    } else {
        Some(error.map_or(Placeholder::Empty, Placeholder::Failed))
    }
}

/// Indices des titres qui contiennent `filter` (titre, artiste ou album,
/// sans tenir compte de la casse). Filtre vide : tous les titres.
fn filtered(tracks: &[Track], filter: &str) -> Vec<usize> {
    let needle = filter.trim().to_lowercase();
    if needle.is_empty() {
        return (0..tracks.len()).collect();
    }
    let matches = |s: &str| s.to_lowercase().contains(&needle);
    (0..tracks.len())
        .filter(|&i| {
            let t = &tracks[i];
            matches(&t.title) || matches(&t.artist) || t.album.as_deref().is_some_and(matches)
        })
        .collect()
}

/// Ligne d'infos sous le titre : sous-titre de YouTube Music (sans son
/// propre décompte, souvent en anglais), nombre de titres, durée totale.
fn meta_line(subtitle: &str, tracks: &[Track]) -> String {
    let is_count = |part: &str| {
        let lower = part.to_lowercase();
        part.chars().next().is_some_and(|c| c.is_ascii_digit())
            && ["track", "song", "titre", "morceau", "chanson"].iter().any(|w| lower.contains(w))
    };
    let mut parts: Vec<String> = subtitle
        .split(['•', '·'])
        .map(str::trim)
        .filter(|p| !p.is_empty() && !is_count(p))
        .map(str::to_owned)
        .collect();
    match tracks.len() {
        0 => {}
        1 => parts.push("1 titre".into()),
        n => parts.push(format!("{n} titres")),
    }
    parts.extend(total_duration(tracks));
    parts.join(" · ")
}

/// Durée totale lisible : « 42 min », « 1 h 05 min ». `None` si inconnue.
fn total_duration(tracks: &[Track]) -> Option<String> {
    let secs: u64 = tracks.iter().filter_map(|t| t.duration).sum();
    if secs == 0 {
        return None;
    }
    let mins = secs.div_ceil(60);
    Some(if mins >= 60 { format!("{} h {:02} min", mins / 60, mins % 60) } else { format!("{mins} min") })
}

/// En-tête d'une page : grande image, type, titre, infos, puis boutons
/// (lecture, aléatoire, file, « ⋯ ») et, pour les listes, le champ « Filtrer ».
/// Renvoie `true` si l'utilisateur a demandé à rafraîchir.
fn list_header(
    ui: &mut Ui,
    header: Header,
    tracks: &[Track],
    filter: Option<&mut String>,
    actions: &mut Vec<Action>,
) -> bool {
    let mut refresh = false;
    ui.horizontal(|ui| {
        let radius = theme::RADIUS_L;
        match &header.cover {
            HeaderCover::Square(url) => {
                rounded_cover(ui, url.as_deref(), HEADER_COVER, radius);
            }
            HeaderCover::Round(url) => {
                rounded_cover(ui, url.as_deref(), HEADER_COVER, HEADER_COVER / 2.0);
            }
            HeaderCover::Liked => super::home::liked_tile(ui, HEADER_COVER, radius),
        }
        ui.add_space(12.0);
        // Texte aligné en bas de l'image (ordre inversé : on part du bas).
        let width = ui.available_width();
        ui.allocate_ui_with_layout(
            vec2(width, HEADER_COVER),
            egui::Layout::bottom_up(egui::Align::Min),
            |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                let meta = meta_line(header.subtitle, if header.stats { tracks } else { &[] });
                ui.add(
                    egui::Label::new(
                        theme::text(meta, theme::size::BODY, theme::weight::MEDIUM).color(theme::MUTED),
                    )
                    .truncate(),
                );
                ui.add_space(4.0);
                let size = title_size(ui, header.title, width);
                ui.add(
                    egui::Label::new(theme::text(header.title, size, theme::weight::EXTRABOLD)).truncate(),
                );
                ui.label(
                    theme::text(header.kind, theme::size::SMALL, theme::weight::SEMIBOLD).color(theme::TEXT),
                );
            },
        );
    });
    if let Some(err) = header.error {
        ui.add_space(8.0);
        ui.colored_label(theme::DANGER, err);
    }
    ui.add_space(20.0);

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let enabled = !tracks.is_empty();
        let tip = if enabled { "Tout lire" } else { "Rien à lire" };
        let play = widgets::round_button(ui, theme::icon::PLAY, theme::ACCENT, theme::ON_ACCENT, 56.0, tip);
        if play.clicked() && enabled {
            actions.push(Action::Player(Command::SetShuffle(false)));
            actions.push(Action::PlayList(tracks.to_vec(), 0));
        }
        ui.add_space(6.0);
        if widgets::icon_button(ui, theme::icon::SHUFFLE, false, false, "Lecture aléatoire").clicked()
            && enabled
        {
            actions.push(Action::PlayShuffled(tracks.to_vec()));
        }
        if let Some(subscribed) = header.follow {
            let (icon, label, tip) = if subscribed {
                (theme::icon::CHECK, "Abonné", "Ne plus suivre")
            } else {
                (theme::icon::USER_PLUS, "Suivre", "Suivre cet artiste")
            };
            if widgets::button(ui, Kind::Outline, Some(icon), label, true).on_hover_text(tip).clicked() {
                actions.push(Action::SetSubscribed(!subscribed));
            }
            ui.add_space(4.0);
        }
        if widgets::icon_button(ui, theme::icon::LIST_PLUS, false, false, "Ajouter à la file").clicked()
            && enabled
        {
            actions.push(Action::Enqueue(tracks.to_vec()));
        }
        let more = widgets::icon_button(ui, theme::icon::DOTS_THREE, false, false, "Plus d'options");
        egui::Popup::menu(&more).show(|ui| {
            if ui
                .button((theme::ic(theme::icon::ARROW_CLOCKWISE, theme::size::BODY), "Rafraîchir (F5)"))
                .clicked()
            {
                refresh = true;
                ui.close();
            }
        });
        if let Some(filter) = filter {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let size = vec2(FILTER_W, 36.0);
                ui.allocate_ui_with_layout(size, egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    filter_field(ui, filter);
                });
            });
        }
    });
    ui.add_space(12.0);
    refresh
}

/// Taille du titre de l'en-tête : grande s'il tient sur la largeur.
fn title_size(ui: &Ui, title: &str, width: f32) -> f32 {
    const BIG: f32 = 44.0;
    let galley =
        widgets::line(ui.painter(), title, BIG, theme::weight::EXTRABOLD, theme::TEXT, f32::INFINITY);
    if galley.size().x <= width { BIG } else { theme::size::HEADING }
}

/// Champ « Filtrer » : loupe, saisie, croix pour vider. Ctrl+F y place le
/// curseur, Échap le vide.
fn filter_field(ui: &mut Ui, filter: &mut String) {
    egui::Frame::new()
        .fill(Color32::from_white_alpha(16))
        .corner_radius(theme::RADIUS_PILL)
        .inner_margin(egui::Margin::symmetric(12, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.label(theme::ic(theme::icon::MAGNIFYING_GLASS, 16.0).color(theme::MUTED));
                let edit = ui.add(
                    egui::TextEdit::singleline(filter)
                        .hint_text("Filtrer")
                        .frame(egui::Frame::NONE)
                        .desired_width(180.0),
                );
                filter_keys(ui, &edit, filter);
                let clear = ui.add_visible(
                    !filter.is_empty(),
                    egui::Button::new(theme::ic(theme::icon::X, 14.0).color(theme::MUTED)).frame(false),
                );
                if clear.on_hover_text("Effacer").clicked() {
                    filter.clear();
                }
            });
        });
}

fn queue(app: &App, ui: &mut Ui, pv: &PlayerView, actions: &mut Vec<Action>) {
    let tracks = &app.queue_cache.1;
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            page_title(ui, "File d'attente");
            let mut parts = Vec::new();
            if let Some(source) = &pv.source {
                parts.push(format!("Lecture depuis {source}"));
            }
            match tracks.len() {
                0 => {}
                1 => parts.push("1 titre".into()),
                n => parts.push(format!("{n} titres")),
            }
            parts.extend(total_duration(tracks));
            if !parts.is_empty() {
                ui.label(
                    theme::text(parts.join(" · "), theme::size::LABEL, theme::weight::REGULAR)
                        .color(theme::MUTED),
                );
            }
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            if widgets::button(ui, Kind::Outline, Some(theme::icon::TRASH), "Vider", !tracks.is_empty())
                .clicked()
            {
                actions.push(Action::Player(Command::ClearQueue));
            }
            if pv.config.radio {
                let label = if pv.radio_loading { "Radio : recherche…" } else { "Radio activée" };
                radio_badge(ui, label);
            }
        });
    });
    ui.add_space(14.0);
    if tracks.is_empty() {
        let search = widgets::empty_state(
            ui,
            theme::icon::QUEUE,
            "La file est vide",
            "Lance un titre depuis la recherche ou une playlist, il apparaîtra ici.",
            Some((theme::icon::MAGNIFYING_GLASS, "Rechercher")),
        );
        if search {
            actions.push(Action::Navigate(View::Search));
        }
        return;
    }
    let ctx = RowCtx {
        library: &app.library,
        liked_ids: &app.liked.ids,
        // Dans la file, on surligne par position (un titre peut apparaître deux fois).
        current_id: None,
        album_column: true,
    };
    let entries = queue_entries(tracks.len(), pv.current_index, pv.radio_loading);
    let row_h = ROW_HEIGHT + ui.spacing().item_spacing.y;
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .content_margin(super::scroll_margin())
        .show_rows(ui, row_h, entries.len(), |ui, range| {
            for entry in &entries[range] {
                match *entry {
                    QueueEntry::Label(text) => queue_label(ui, text),
                    QueueEntry::Radio => widgets::skeleton_rows(ui, 1),
                    QueueEntry::Track(i) => {
                        let is_current = pv.current_index == Some(i);
                        let row_ctx = RowCtx {
                            current_id: if is_current { Some(tracks[i].video_id.as_str()) } else { None },
                            ..ctx
                        };
                        let line = egui::Rect::from_min_size(
                            ui.cursor().min,
                            vec2(ui.available_width(), ROW_HEIGHT),
                        );
                        let row = line.with_min_x(line.left() + HANDLE_W);
                        let len = tracks.len();
                        let menu = |ui: &mut Ui, actions: &mut Vec<Action>| {
                            ui.separator();
                            let up = theme::ic(theme::icon::ARROW_UP, theme::size::BODY);
                            if ui.add_enabled(i > 0, egui::Button::new((up, "Monter"))).clicked() {
                                actions.push(Action::Player(Command::Move { from: i, to: i - 1 }));
                                ui.close();
                            }
                            let down = theme::ic(theme::icon::ARROW_DOWN, theme::size::BODY);
                            if ui.add_enabled(i + 1 < len, egui::Button::new((down, "Descendre"))).clicked() {
                                actions.push(Action::Player(Command::Move { from: i, to: i + 1 }));
                                ui.close();
                            }
                            if ui
                                .button((theme::ic(theme::icon::X, theme::size::BODY), "Retirer de la file"))
                                .clicked()
                            {
                                actions.push(Action::Player(Command::Remove(i)));
                                ui.close();
                            }
                        };
                        let mut clicked = false;
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;
                            drag_handle(ui, line, i, &tracks[i]);
                            clicked = track_row(ui, &row_ctx, &tracks[i], Some(i + 1), actions, menu);
                        });
                        queue_drop_target(ui, line, i, tracks, actions);
                        if clicked {
                            actions.push(Action::Player(Command::Jump(i)));
                        }
                        // ✕ au survol, dans la place libre à gauche du ♥ (dessiné
                        // après la ligne, il passe devant elle pour le clic).
                        if !is_current && ui.rect_contains_pointer(row) {
                            let center = egui::pos2(row.right() - REMOVE_FROM_RIGHT, row.center().y);
                            let rect = egui::Rect::from_center_size(center, Vec2::splat(32.0));
                            let resp =
                                ui.interact(rect, ui.scope_id().with(("remove", i)), egui::Sense::click());
                            let t = widgets::hover_t(ui, &resp);
                            ui.painter().circle_filled(
                                center,
                                16.0,
                                widgets::mix(Color32::TRANSPARENT, theme::BORDER, t),
                            );
                            ui.painter().text(
                                center,
                                egui::Align2::CENTER_CENTER,
                                theme::icon::X,
                                egui::FontId::new(16.0, egui::FontFamily::Name(theme::ICON_FAMILY.into())),
                                widgets::mix(theme::MUTED, theme::TEXT, t),
                            );
                            if resp.on_hover_text("Retirer de la file").clicked() {
                                actions.push(Action::Player(Command::Remove(i)));
                            }
                        }
                    }
                }
            }
            drag_autoscroll(ui);
        });
}

/// Titre de la file en cours de glisser-déposer : son index au départ et son
/// identifiant, pour ignorer le dépôt si la file a changé entre-temps.
struct QueueDrag {
    index: usize,
    video_id: String,
}

/// Largeur de la poignée de glisser-déposer, à gauche des lignes de la file.
const HANDLE_W: f32 = 22.0;

/// Poignée ⋮⋮ à gauche d'une ligne de la file : la saisir lance le glisser.
fn drag_handle(ui: &mut Ui, line: egui::Rect, i: usize, track: &Track) {
    let (rect, resp) = ui.allocate_exact_size(vec2(HANDLE_W, ROW_HEIGHT), egui::Sense::drag());
    if resp.drag_started() {
        egui::DragAndDrop::set_payload(ui.ctx(), QueueDrag { index: i, video_id: track.video_id.clone() });
    }
    let drag = egui::DragAndDrop::payload::<QueueDrag>(ui.ctx());
    let dragging_me = drag.as_ref().is_some_and(|d| d.index == i);
    if dragging_me {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        // Fantôme du titre sous le pointeur.
        if let Some(pos) = ui.ctx().pointer_latest_pos() {
            let painter = ui
                .ctx()
                .layer_painter(egui::LayerId::new(egui::Order::Tooltip, ui.scope_id().with("queue_drag")));
            let galley = painter.layout_no_wrap(
                track.title.clone(),
                egui::FontId::proportional(theme::size::BODY),
                theme::TEXT,
            );
            let ghost = egui::Rect::from_min_size(pos + vec2(14.0, 6.0), galley.size() + vec2(20.0, 12.0));
            painter.rect(
                ghost,
                theme::RADIUS_M,
                theme::SELECTED,
                egui::Stroke::new(1.0, theme::ACCENT),
                egui::StrokeKind::Inside,
            );
            painter.galley(ghost.min + vec2(10.0, 6.0), galley, theme::TEXT);
        }
    }
    let resp = resp.on_hover_cursor(egui::CursorIcon::Grab).on_hover_text("Glisser pour déplacer");
    if dragging_me || (drag.is_none() && ui.rect_contains_pointer(line)) {
        let color = if resp.hovered() || dragging_me { theme::TEXT } else { theme::MUTED };
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            theme::icon::DOTS_SIX_VERTICAL,
            egui::FontId::new(16.0, egui::FontFamily::Name(theme::ICON_FAMILY.into())),
            color,
        );
    }
}

/// Ligne de la file survolée pendant un glisser : trait violet là où le titre
/// arrivera, et déplacement au relâchement.
fn queue_drop_target(ui: &mut Ui, line: egui::Rect, i: usize, tracks: &[Track], actions: &mut Vec<Action>) {
    let Some(drag) = egui::DragAndDrop::payload::<QueueDrag>(ui.ctx()) else { return };
    let zone = line.expand2(vec2(0.0, ui.spacing().item_spacing.y / 2.0));
    if !ui.rect_contains_pointer(zone) {
        return;
    }
    let from = drag.index;
    if from != i {
        // Vers le bas, le titre se pose après la ligne visée ; vers le haut, avant.
        let y = if i > from { zone.bottom() } else { zone.top() };
        ui.painter().hline(line.x_range(), y, egui::Stroke::new(2.0, theme::ACCENT));
    }
    if ui.input(|inp| inp.pointer.any_released()) {
        egui::DragAndDrop::clear_payload(ui.ctx());
        let same = tracks.get(from).is_some_and(|t| t.video_id == drag.video_id);
        if from != i && same {
            actions.push(Action::Player(Command::Move { from, to: i }));
        }
    }
}

/// Fait défiler la file quand on glisse un titre près de son bord haut ou bas.
fn drag_autoscroll(ui: &mut Ui) {
    if !egui::DragAndDrop::has_payload_of_type::<QueueDrag>(ui.ctx()) {
        return;
    }
    let Some(pos) = ui.ctx().pointer_latest_pos() else { return };
    let clip = ui.clip_rect();
    const EDGE: f32 = 48.0;
    let delta = if !clip.x_range().contains(pos.x) {
        return;
    } else if pos.y < clip.top() + EDGE {
        8.0
    } else if pos.y > clip.bottom() - EDGE {
        -8.0
    } else {
        return;
    };
    ui.scroll_with_delta(vec2(0.0, delta));
    ui.ctx().request_repaint();
}

/// Distance entre le bord droit d'une ligne et le bouton ✕ : juste à gauche
/// du bloc ♥ · durée · ⋯ de [`track_row`].
const REMOVE_FROM_RIGHT: f32 = 8.0 + 120.0 + 6.0 + 16.0;

/// Une ligne de la file : intertitre, titre (indice dans la file) ou ligne
/// d'attente pendant que la radio cherche la suite.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum QueueEntry {
    Label(&'static str),
    Track(usize),
    Radio,
}

/// Lignes de la file : le titre en cours, ceux à suivre, puis ceux déjà
/// écoutés (la file est dans l'ordre de lecture).
fn queue_entries(len: usize, current: Option<usize>, radio_loading: bool) -> Vec<QueueEntry> {
    let mut out = Vec::with_capacity(len + 4);
    let current = current.filter(|&c| c < len);
    let next = current.map_or(0, |c| c + 1);
    if let Some(c) = current {
        out.push(QueueEntry::Label("En cours"));
        out.push(QueueEntry::Track(c));
    }
    if next < len || radio_loading {
        out.push(QueueEntry::Label("À suivre"));
        out.extend((next..len).map(QueueEntry::Track));
        if radio_loading {
            out.push(QueueEntry::Radio);
        }
    }
    if let Some(c) = current.filter(|&c| c > 0) {
        out.push(QueueEntry::Label("Déjà écoutés"));
        out.extend((0..c).map(QueueEntry::Track));
    }
    out
}

/// Intertitre de la file, en petites capitales, posé en bas de sa ligne.
fn queue_label(ui: &mut Ui, text: &str) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT), egui::Sense::hover());
    ui.painter().text(
        egui::pos2(rect.left() + 8.0, rect.bottom() - 10.0),
        egui::Align2::LEFT_BOTTOM,
        text.to_uppercase(),
        egui::FontId::proportional(theme::size::CAPTION),
        theme::MUTED,
    );
}

/// Pastille d'état (radio) : icône violette et texte clair sur fond violet léger.
fn radio_badge(ui: &mut Ui, label: &str) {
    let galley =
        widgets::line(ui.painter(), label, theme::size::BODY, theme::weight::SEMIBOLD, theme::TEXT, 300.0);
    let (rect, _) =
        ui.allocate_exact_size(vec2(galley.size().x + 12.0 + 18.0 + 8.0 + 14.0, 40.0), egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 20.0, theme::ACCENT.gamma_multiply(0.14));
    painter.text(
        egui::pos2(rect.left() + 12.0 + 9.0, rect.center().y),
        egui::Align2::CENTER_CENTER,
        theme::icon::RADIO,
        egui::FontId::new(18.0, egui::FontFamily::Name(theme::ICON_FAMILY.into())),
        theme::ACCENT,
    );
    let pos = egui::pos2(rect.left() + 12.0 + 18.0 + 8.0, rect.center().y - galley.size().y / 2.0);
    painter.galley(pos, galley, theme::TEXT);
}

#[cfg(test)]
mod page_tests {
    use super::{QueueEntry as E, SearchFilter, queue_entries, search_tabs, step_selection};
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
        });
        r.playlists.push(PlaylistInfo { id: s(), title: s(), subtitle: s(), thumbnail: None });
        let tabs: Vec<_> = search_tabs(&r).into_iter().map(|(f, _)| f).collect();
        assert_eq!(tabs, vec![SearchFilter::All, SearchFilter::Songs, SearchFilter::Playlists]);
    }

    #[test]
    fn queue_shows_current_then_next_then_played() {
        assert_eq!(
            queue_entries(4, Some(1), false),
            vec![
                E::Label("En cours"),
                E::Track(1),
                E::Label("À suivre"),
                E::Track(2),
                E::Track(3),
                E::Label("Déjà écoutés"),
                E::Track(0),
            ]
        );
        // Rien en cours : tout est à suivre.
        assert_eq!(queue_entries(2, None, false), vec![E::Label("À suivre"), E::Track(0), E::Track(1)]);
        // Dernier titre, la radio cherche la suite.
        assert_eq!(
            queue_entries(1, Some(0), true),
            vec![E::Label("En cours"), E::Track(0), E::Label("À suivre"), E::Radio]
        );
        // Indice hors de la file (file changée entre-temps) : ignoré.
        assert_eq!(queue_entries(1, Some(5), false), vec![E::Label("À suivre"), E::Track(0)]);
    }
}

#[cfg(test)]
mod tests {
    use super::subscribers_label as l;

    #[test]
    fn subscribers() {
        assert_eq!(l("7.24M"), "7.24M abonnés");
        assert_eq!(l("1,2\u{a0}M"), "1,2\u{a0}M abonnés");
        assert_eq!(l("7.24M subscribers"), "7.24M subscribers");
        assert_eq!(l(""), "Artiste");
    }
}

#[cfg(test)]
mod list_tests {
    use super::{Placeholder, filtered, list_placeholder, meta_line, total_duration};

    #[test]
    fn failed_list_is_not_shown_as_empty() {
        let err = Some("hors ligne");
        assert_eq!(list_placeholder(0, 0, false, err), Some(Placeholder::Failed("hors ligne")));
        assert_eq!(list_placeholder(0, 0, false, None), Some(Placeholder::Empty));
        // Nouvel essai en cours : le chargement remplace l'erreur.
        assert_eq!(list_placeholder(0, 0, true, err), Some(Placeholder::Loading));
        // Les titres déjà chargés restent affichés, filtrés ou non.
        assert_eq!(list_placeholder(3, 3, false, err), None);
        assert_eq!(list_placeholder(3, 0, false, err), Some(Placeholder::NoMatch));
    }

    #[test]
    fn meta_line_replaces_the_api_count() {
        let one = [track("a", "b", None, Some(125))];
        assert_eq!(meta_line("RedSnoww • 14 tracks", &one), "RedSnoww · 1 titre · 3 min");
        assert_eq!(meta_line("Album • 2015", &[]), "Album · 2015");
        assert_eq!(meta_line("", &[one[0].clone(), one[0].clone()]), "2 titres · 5 min");
        // Un nom qui commence par un chiffre n'est pas un décompte.
        assert_eq!(meta_line("50 Cent", &[]), "50 Cent");
    }
    use crate::api::Track;

    fn track(title: &str, artist: &str, album: Option<&str>, duration: Option<u64>) -> Track {
        Track {
            video_id: title.into(),
            title: title.into(),
            artist: artist.into(),
            album: album.map(Into::into),
            duration,
            thumbnail: None,
        }
    }

    #[test]
    fn filter_matches_title_artist_and_album() {
        let tracks = [
            track("Let It Happen", "Tame Impala", Some("Currents"), None),
            track("Nightcall", "Kavinsky", Some("OutRun"), None),
            track("Intro", "The xx", None, None),
        ];
        assert_eq!(filtered(&tracks, ""), [0, 1, 2]);
        assert_eq!(filtered(&tracks, "  "), [0, 1, 2]);
        assert_eq!(filtered(&tracks, "HAPPEN"), [0]);
        assert_eq!(filtered(&tracks, "kavinsky"), [1]);
        assert_eq!(filtered(&tracks, "currents "), [0]);
        assert_eq!(filtered(&tracks, "t"), [0, 1, 2]);
        assert!(filtered(&tracks, "zzz").is_empty());
    }

    #[test]
    fn total_duration_is_readable() {
        let t = |d| track("a", "b", None, d);
        assert_eq!(total_duration(&[]), None);
        assert_eq!(total_duration(&[t(None)]), None);
        assert_eq!(total_duration(&[t(Some(30))]).as_deref(), Some("1 min"));
        assert_eq!(total_duration(&[t(Some(200)), t(None), t(Some(400))]).as_deref(), Some("10 min"));
        assert_eq!(total_duration(&[t(Some(3600)), t(Some(300))]).as_deref(), Some("1 h 05 min"));
    }
}
