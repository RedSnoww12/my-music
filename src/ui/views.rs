//! Vues centrales : recherche, bibliothèque, listes de titres, file, réglages.

use super::{PlayerView, ROW_HEIGHT, RowCtx, rounded_cover, section_title, theme, track_row, widgets};
use crate::api::{AlbumInfo, ArtistInfo, PlaylistInfo, Track, resize_google_thumb};
use crate::app::{Action, App, Collection, View};
use crate::player::Command;
use egui::{Color32, RichText, Ui, vec2};
use widgets::Kind;

pub fn draw(app: &mut App, ui: &mut Ui, pv: &PlayerView, actions: &mut Vec<Action>) {
    match app.view.clone() {
        View::Home => super::home::draw(app, ui, pv, actions),
        View::Search => search(app, ui, pv, actions),
        View::Library => library(app, ui, actions),
        View::Liked => {
            let header = Header {
                kind: "Playlist",
                title: "Titres aimés",
                subtitle: "Ta playlist « J'aime » de YouTube Music",
                cover: HeaderCover::Liked,
                loading: app.liked_loading,
                error: None,
                stats: true,
            };
            let mut filter = std::mem::take(&mut app.list_filter);
            let refresh = list_view(app, ui, pv, header, &app.liked, &mut filter, actions);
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
                error: list.error.as_deref(),
                stats: true,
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
        View::Settings => settings(app, ui, pv, actions),
        View::Login | View::NowPlaying => {}
    }
}

fn row_ctx<'a>(app: &'a App, pv: &'a PlayerView) -> RowCtx<'a> {
    RowCtx {
        library: &app.library,
        liked_ids: &app.liked_ids,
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
        let edit = ui.add(
            egui::TextEdit::singleline(&mut app.search.query)
                .hint_text("Titres, artistes, albums, playlists…")
                .desired_width(420.0)
                .font(egui::TextStyle::Heading),
        );
        if app.search.results.is_none() && !app.search.loading && app.search.query.is_empty() {
            edit.request_focus();
        }
        let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if ui.button(theme::text("Rechercher", theme::size::LABEL, theme::weight::SEMIBOLD)).clicked()
            || enter
        {
            actions.push(Action::Search(app.search.query.clone()));
        }
        if app.search.loading {
            ui.spinner();
        }
    });
    ui.add_space(8.0);
    if let Some(err) = &app.search.error {
        ui.colored_label(theme::DANGER, err);
    }
    let Some(results) = &app.search.results else {
        ui.add_space(40.0);
        ui.vertical_centered(|ui| {
            ui.label(
                RichText::new("Cherche un titre, un artiste ou un album.").color(theme::MUTED).size(16.0),
            );
        });
        return;
    };
    let ctx = row_ctx(app, pv);
    egui::ScrollArea::vertical().auto_shrink([false, false]).content_margin(super::scroll_margin()).show(
        ui,
        |ui| {
            if !results.artists.is_empty() {
                section_title(ui, "Artistes");
                // Les premiers résultats suffisent : la suite est surtout des chaînes « Topic ».
                let shown = &results.artists[..results.artists.len().min(SEARCH_ARTISTS)];
                artist_cards(ui, shown, actions);
            }
            if !results.songs.is_empty() {
                section_title(ui, "Titres");
                for t in &results.songs {
                    // Comme YouTube Music : lancer un titre, puis la radio prend le relais.
                    if track_row(ui, &ctx, t, None, actions, |_, _| {}) {
                        actions.push(Action::PlayList(vec![t.clone()], 0));
                    }
                }
            }
            if !results.albums.is_empty() {
                section_title(ui, "Albums");
                album_cards(ui, &results.albums, actions);
            }
            if !results.playlists.is_empty() {
                section_title(ui, "Playlists");
                playlist_cards(ui, &results.playlists, actions);
            }
            if !results.videos.is_empty() {
                section_title(ui, "Vidéos");
                for t in &results.videos {
                    if track_row(ui, &ctx, t, None, actions, |_, _| {}) {
                        actions.push(Action::PlayList(vec![t.clone()], 0));
                    }
                }
            }
            if results.songs.is_empty()
                && results.artists.is_empty()
                && results.albums.is_empty()
                && results.playlists.is_empty()
                && results.videos.is_empty()
            {
                ui.label(RichText::new("Aucun résultat.").color(theme::MUTED));
            }
        },
    );
}

fn library(app: &App, ui: &mut Ui, actions: &mut Vec<Action>) {
    ui.horizontal(|ui| {
        section_title(ui, "Bibliothèque");
        if app.library_loading {
            ui.spinner();
        }
    });
    egui::ScrollArea::vertical().auto_shrink([false, false]).content_margin(super::scroll_margin()).show(
        ui,
        |ui| {
            if app.library.is_empty() && !app.library_loading {
                ui.label(RichText::new("Aucune playlist dans ta bibliothèque.").color(theme::MUTED));
            }
            playlist_cards(ui, &app.library, actions);
            if !app.library_artists.is_empty() {
                ui.add_space(12.0);
                section_title(ui, "Artistes");
                artist_cards(ui, &app.library_artists, actions);
            }
        },
    );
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
            if empty && !state.loading && state.error.is_none() {
                ui.label(RichText::new("Rien à afficher pour cet artiste.").color(theme::MUTED));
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
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(4.0, 8.0);
        for a in artists {
            let subtitle = subscribers_label(&a.subtitle);
            let card = widgets::card(ui, &a.name, &subtitle, a.thumbnail.as_deref(), true, true);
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
    header: Header,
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
            refresh = list_header(ui, header, tracks, Some(filter), actions);
            super::column_header(ui, ctx.album_column);
            let shown = filtered(tracks, filter);
            for &i in &shown {
                if track_row(ui, &ctx, &tracks[i], Some(i + 1), actions, |_, _| {}) {
                    actions.push(Action::PlayList(tracks.to_vec(), i));
                }
            }
            if shown.is_empty() && !loading {
                ui.add_space(24.0);
                let msg = if tracks.is_empty() {
                    "Cette liste est vide.".to_string()
                } else {
                    format!("Aucun titre ne correspond à « {} ».", filter.trim())
                };
                ui.vertical_centered(|ui| ui.label(RichText::new(msg).color(theme::MUTED)));
            }
        },
    );
    refresh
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
        if header.loading {
            ui.add_space(6.0);
            ui.spinner();
        }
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
                if ui.input(|i| i.modifiers.command && i.key_pressed(egui::Key::F)) {
                    edit.request_focus();
                }
                if edit.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    filter.clear();
                    edit.surrender_focus();
                }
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
        section_title(ui, "File d'attente");
        ui.label(RichText::new(format!("{} titres", tracks.len())).color(theme::MUTED));
        if ui.add_enabled(!tracks.is_empty(), egui::Button::new("Vider")).clicked() {
            actions.push(Action::Player(Command::ClearQueue));
        }
        if pv.radio_loading {
            ui.spinner();
            ui.label(RichText::new("Radio…").color(theme::MUTED));
        }
    });
    if tracks.is_empty() {
        ui.label(
            RichText::new("La file est vide. Lance un titre depuis la recherche ou une playlist.")
                .color(theme::MUTED),
        );
        return;
    }
    let ctx = RowCtx {
        library: &app.library,
        liked_ids: &app.liked_ids,
        // Dans la file, on surligne par position (un titre peut apparaître deux fois).
        current_id: None,
        album_column: false,
    };
    let row_h = ROW_HEIGHT + ui.spacing().item_spacing.y;
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .content_margin(super::scroll_margin())
        .show_rows(ui, row_h, tracks.len(), |ui, range| {
            for i in range {
                let is_current = pv.current_index == Some(i);
                let row_ctx = RowCtx {
                    current_id: if is_current { Some(tracks[i].video_id.as_str()) } else { None },
                    ..ctx
                };
                let clicked = track_row(ui, &row_ctx, &tracks[i], Some(i + 1), actions, |ui, actions| {
                    ui.separator();
                    if ui.button("Retirer de la file").clicked() {
                        actions.push(Action::Player(Command::Remove(i)));
                        ui.close();
                    }
                });
                if clicked {
                    actions.push(Action::Player(Command::Jump(i)));
                }
            }
        });
}

fn settings(app: &mut App, ui: &mut Ui, pv: &PlayerView, actions: &mut Vec<Action>) {
    section_title(ui, "Réglages");
    let draft = app.settings_draft.get_or_insert_with(|| pv.config.clone());
    egui::ScrollArea::vertical().auto_shrink([false, false]).content_margin(super::scroll_margin()).show(
        ui,
        |ui| {
            ui.spacing_mut().item_spacing.y = 14.0;
            widgets::toggle_row(
                ui,
                &mut draft.radio,
                "Radio",
                Some("Continuer avec des titres similaires quand la file se termine"),
            );
            widgets::toggle_row(
                ui,
                &mut draft.send_history,
                "Historique",
                Some("Ajouter mes écoutes à l'historique YouTube Music"),
            );
            widgets::toggle_row(
                ui,
                &mut draft.check_updates,
                "Mises à jour",
                Some("Vérifier au démarrage si une nouvelle version est disponible (GitHub)"),
            );
            widgets::toggle_row(
                ui,
                &mut draft.use_ytdlp,
                "Moteur audio yt-dlp",
                Some("Recommandé : l'extracteur Rust seul est souvent bloqué par YouTube"),
            );
            ui.spacing_mut().item_spacing.y = 6.0;
            match crate::stream::ytdlp_path() {
                Some(path) => {
                    ui.label(
                        RichText::new(format!("yt-dlp trouvé : {}", path.display())).color(theme::MUTED),
                    );
                }
                None => {
                    ui.label(RichText::new("yt-dlp introuvable. Pour l'installer :").color(theme::DANGER));
                    let cmd = if cfg!(windows) {
                        "winget install yt-dlp.yt-dlp DenoLand.Deno"
                    } else if cfg!(target_os = "macos") {
                        "brew install yt-dlp deno"
                    } else {
                        "pipx install yt-dlp && curl -fsSL https://deno.land/install.sh | sh"
                    };
                    ui.horizontal(|ui| {
                        ui.code(cmd);
                        if ui.small_button("Copier").clicked() {
                            ui.ctx().copy_text(cmd.to_string());
                        }
                    });
                    ui.label(RichText::new("Puis relance l'application.").color(theme::MUTED));
                }
            }
            ui.add_space(8.0);
            ui.label("PO token (optionnel, seulement si YouTube bloque la lecture) :");
            ui.add(egui::TextEdit::singleline(&mut draft.po_token).desired_width(420.0).password(true));
            ui.add_space(8.0);
            if ui.button(theme::text("Enregistrer", theme::size::BODY, theme::weight::SEMIBOLD)).clicked() {
                let mut cfg = draft.clone();
                // Ces valeurs sont réglées depuis la barre de lecture.
                cfg.volume = pv.config.volume;
                cfg.shuffle = pv.config.shuffle;
                cfg.repeat = pv.config.repeat;
                actions.push(Action::SaveConfig(cfg));
            }

            ui.add_space(20.0);
            ui.separator();
            section_title(ui, "Compte");
            ui.label(
                RichText::new("Connecté via les cookies de ton navigateur (stockés chiffrés).")
                    .color(theme::MUTED),
            );
            if ui.button("Se déconnecter").clicked() {
                actions.push(Action::Logout);
            }

            ui.add_space(20.0);
            ui.separator();
            section_title(ui, "À propos");
            ui.label(format!("My Music {}", env!("CARGO_PKG_VERSION")));
            ui.label(RichText::new(format!("Données : {}", app.data_dir.display())).color(theme::MUTED));
            ui.label(
                RichText::new(
                    "Raccourcis : Espace = lecture/pause, ←/> = ±10 s, Ctrl+←/> = titre précédent/suivant",
                )
                .color(theme::MUTED),
            );
        },
    );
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
    use super::{filtered, meta_line, total_duration};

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
