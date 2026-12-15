//! Morceaux des pages (voir `pages`) : champs de filtre, suggestions, état et
//! infos des listes de titres.

use super::{theme, widgets};
use crate::api::{SearchResults, Track, resize_google_thumb};
use crate::app::{App, SearchFilter, View};
use crate::error::Error;
use egui::{Color32, RichText, Ui, vec2};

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

/// Ligne d'une suggestion : loupe et texte, fond violet si choisie au clavier.
pub fn suggestion_row(ui: &mut Ui, text: &str, selected: bool) -> egui::Response {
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

/// Suggestion suivante (`down`) ou précédente parmi `len`. Dépasser la
/// première ou la dernière revient au texte tapé (`None`).
pub fn step_selection(selected: Option<usize>, len: usize, down: bool) -> Option<usize> {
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
pub const SUGGEST_DELAY: std::time::Duration = std::time::Duration::from_millis(200);

/// Puces proposées pour des résultats : « Tout », puis chaque type présent.
/// Une seule puce (« Tout ») : aucun résultat.
pub fn search_tabs(r: &SearchResults) -> Vec<(SearchFilter, &'static str)> {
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

/// Explication courte d'un chargement raté ; le détail technique va dans le journal.
pub fn load_error_text(e: &Error) -> &'static str {
    match e {
        Error::SessionExpired(_) => "Ta session a expiré : reconnecte-toi.",
        Error::Other(_) => "YouTube Music n'a pas répondu. Vérifie ta connexion, puis réessaie.",
    }
}

/// Ce qu'on affiche quand une liste n'a aucun titre à montrer.
#[derive(Debug, PartialEq, Eq)]
pub enum Placeholder<'a> {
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
pub fn list_placeholder(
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
pub fn filtered(tracks: &[Track], filter: &str) -> Vec<usize> {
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
pub fn meta_line(subtitle: &str, tracks: &[Track]) -> String {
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

/// Ctrl+F place le curseur dans le champ `edit` ; Échap le vide.
pub fn filter_keys(ui: &Ui, edit: &egui::Response, text: &mut String) {
    if ui.input(|i| i.modifiers.command && i.key_pressed(egui::Key::F)) {
        edit.request_focus();
    }
    if edit.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        text.clear();
        edit.surrender_focus();
    }
}

/// Champ « Filtrer » : loupe, saisie, croix pour vider. Ctrl+F y place le
/// curseur, Échap le vide.
pub fn filter_field(ui: &mut Ui, filter: &mut String) {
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

#[cfg(test)]
mod page_tests {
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
        });
        r.playlists.push(PlaylistInfo { id: s(), title: s(), subtitle: s(), thumbnail: None });
        let tabs: Vec<_> = search_tabs(&r).into_iter().map(|(f, _)| f).collect();
        assert_eq!(tabs, vec![SearchFilter::All, SearchFilter::Songs, SearchFilter::Playlists]);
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
            artist_id: None,
            album_id: None,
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
