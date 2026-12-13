//! Vues centrales : recherche, bibliothèque, listes de titres, file, réglages.

use super::{PlayerView, ROW_HEIGHT, RowCtx, rounded_cover, section_title, theme, track_row};
use crate::api::{AlbumInfo, ArtistInfo, PlaylistInfo, Track, resize_google_thumb};
use crate::app::{Action, App, View};
use crate::player::Command;
use egui::{RichText, Sense, Ui, vec2};

pub fn draw(app: &mut App, ui: &mut Ui, pv: &PlayerView, actions: &mut Vec<Action>) {
    match app.view.clone() {
        View::Search => search(app, ui, pv, actions),
        View::Library => library(app, ui, actions),
        View::Liked => {
            let header = Header {
                title: "Titres aimés",
                subtitle: "Ta playlist « J'aime » de YouTube Music",
                thumbnail: None,
                loading: app.liked_loading,
                error: None,
                round: false,
            };
            let refresh = list_view(app, ui, pv, header, &app.liked, actions);
            if refresh || ui.input(|i| i.key_pressed(egui::Key::F5)) {
                app.reload_liked();
            }
        }
        View::Playlist(_) | View::Album(_) => {
            let list = &app.list;
            let header = Header {
                title: &list.list.title,
                subtitle: &list.list.subtitle,
                thumbnail: list.list.thumbnail.as_deref(),
                loading: list.loading,
                error: list.error.as_deref(),
                round: false,
            };
            if list_view(app, ui, pv, header, &list.list.tracks, actions) {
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
        View::Login => {}
    }
}

fn row_ctx<'a>(app: &'a App, pv: &'a PlayerView) -> RowCtx<'a> {
    RowCtx {
        library: &app.library,
        liked_ids: &app.liked_ids,
        current_id: pv.current.as_ref().map(|t| t.video_id.as_str()),
    }
}

// ---------------------------------------------------------------------------

fn search(app: &mut App, ui: &mut Ui, pv: &PlayerView, actions: &mut Vec<Action>) {
    ui.horizontal(|ui| {
        let mut output = egui::TextEdit::singleline(&mut app.search.query)
            .hint_text("Titres, artistes, albums, playlists…")
            .desired_width(420.0)
            .font(egui::TextStyle::Heading)
            .show(ui);
        let edit = output.response;
        if app.search.focus_search {
            app.search.focus_search = false;
            edit.request_focus();
            let char_len = app.search.query.chars().count();
            output.state.cursor.set_char_range(Some(egui::text::CCursorRange::two(
                egui::text::CCursor::new(0),
                egui::text::CCursor::new(char_len),
            )));
            output.state.store(ui.ctx(), edit.id);
        }
        if edit.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            edit.surrender_focus();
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
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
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
    });
}

fn library(app: &App, ui: &mut Ui, actions: &mut Vec<Action>) {
    ui.horizontal(|ui| {
        section_title(ui, "Bibliothèque");
        if app.library_loading {
            ui.spinner();
        }
    });
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        if app.library.is_empty() && !app.library_loading {
            ui.label(RichText::new("Aucune playlist dans ta bibliothèque.").color(theme::MUTED));
        }
        playlist_cards(ui, &app.library, actions);
        if !app.library_artists.is_empty() {
            ui.add_space(12.0);
            section_title(ui, "Artistes");
            artist_cards(ui, &app.library_artists, actions);
        }
    });
}

/// Nombre d'artistes affichés dans la recherche.
const SEARCH_ARTISTS: usize = 6;

/// Nombre de titres affichés avant « Afficher tout » sur la page d'un artiste.
const TOP_TRACKS: usize = 10;

fn artist(app: &mut App, ui: &mut Ui, pv: &PlayerView, actions: &mut Vec<Action>) {
    let Some(state) = &app.artist else { return };
    let subtitle = subscribers_label(&state.info.subtitle);
    let header = Header {
        title: &state.info.name,
        subtitle: &subtitle,
        thumbnail: state.info.thumbnail.as_deref(),
        loading: state.loading,
        error: state.error.as_deref(),
        round: true,
    };
    let page = &state.page;
    let tracks = &page.tracks;
    let refresh = list_header(ui, header, tracks, actions);
    ui.add_space(8.0);
    ui.separator();

    let ctx = row_ctx(app, pv);
    let mut toggle_all = false;
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        if !tracks.is_empty() {
            section_title(ui, "Titres");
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
                toggle_all = ui.button(label).clicked();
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
    });
    if refresh || ui.input(|i| i.key_pressed(egui::Key::F5)) {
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

const CARD_W: f32 = 168.0;

fn card(ui: &mut Ui, title: &str, subtitle: &str, thumb: Option<&str>) -> bool {
    card_with_radius(ui, title, subtitle, thumb, 4.0, egui::Align::Min)
}

fn card_with_radius(
    ui: &mut Ui,
    title: &str,
    subtitle: &str,
    thumb: Option<&str>,
    radius: f32,
    align: egui::Align,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(CARD_W, CARD_W + 52.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect.expand(4.0), 8.0, theme::HOVER);
    }
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::top_down(align)));
    let big = thumb.map(|u| resize_google_thumb(u, 300));
    rounded_cover(&mut child, big.as_deref(), CARD_W, radius);
    child.add(egui::Label::new(theme::text(title, theme::size::BODY, theme::weight::SEMIBOLD)).truncate());
    child.add(egui::Label::new(RichText::new(subtitle).color(theme::MUTED).small()).truncate());
    resp.clicked()
}

/// Cartes rondes et centrées, comme sur YouTube Music.
fn artist_cards(ui: &mut Ui, artists: &[ArtistInfo], actions: &mut Vec<Action>) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(18.0, 18.0);
        for a in artists {
            let subtitle = subscribers_label(&a.subtitle);
            let round = CARD_W / 2.0;
            if card_with_radius(ui, &a.name, &subtitle, a.thumbnail.as_deref(), round, egui::Align::Center) {
                actions.push(Action::OpenArtist(a.clone()));
            }
        }
    });
}

fn album_cards(ui: &mut Ui, albums: &[AlbumInfo], actions: &mut Vec<Action>) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(18.0, 18.0);
        for a in albums {
            if card(ui, &a.title, &a.subtitle, a.thumbnail.as_deref()) {
                actions.push(Action::OpenAlbum(a.clone()));
            }
        }
    });
}

fn playlist_cards(ui: &mut Ui, playlists: &[PlaylistInfo], actions: &mut Vec<Action>) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(18.0, 18.0);
        for p in playlists {
            if card(ui, &p.title, &p.subtitle, p.thumbnail.as_deref()) {
                actions.push(Action::OpenPlaylist(p.clone()));
            }
        }
    });
}

// ---------------------------------------------------------------------------

struct Header<'a> {
    title: &'a str,
    subtitle: &'a str,
    thumbnail: Option<&'a str>,
    loading: bool,
    error: Option<&'a str>,
    /// Image ronde (artiste).
    round: bool,
}

/// Vue d'une liste de titres (playlist, album, titres aimés).
/// Renvoie `true` si l'utilisateur a demandé à rafraîchir.
fn list_view(
    app: &App,
    ui: &mut Ui,
    pv: &PlayerView,
    header: Header,
    tracks: &[Track],
    actions: &mut Vec<Action>,
) -> bool {
    let refresh = list_header(ui, header, tracks, actions);
    ui.add_space(8.0);
    ui.separator();

    let ctx = row_ctx(app, pv);
    let row_h = ROW_HEIGHT + ui.spacing().item_spacing.y;
    egui::ScrollArea::vertical().auto_shrink([false, false]).show_rows(
        ui,
        row_h,
        tracks.len(),
        |ui, range| {
            for i in range {
                if track_row(ui, &ctx, &tracks[i], Some(i + 1), actions, |_, _| {}) {
                    actions.push(Action::PlayList(tracks.to_vec(), i));
                }
            }
        },
    );
    refresh
}

/// En-tête d'une liste : image, titre, boutons de lecture.
/// Renvoie `true` si l'utilisateur a demandé à rafraîchir.
fn list_header(ui: &mut Ui, header: Header, tracks: &[Track], actions: &mut Vec<Action>) -> bool {
    const COVER: f32 = 132.0;
    let mut refresh = false;
    ui.horizontal(|ui| {
        let thumb = header
            .thumbnail
            .or_else(|| tracks.first().and_then(|t| t.thumbnail.as_deref()))
            .map(|u| resize_google_thumb(u, 300));
        let radius = if header.round { COVER / 2.0 } else { 4.0 };
        rounded_cover(ui, thumb.as_deref(), COVER, radius);
        ui.vertical(|ui| {
            ui.add_space(6.0);
            ui.label(theme::text(header.title, theme::size::HEADING, theme::weight::EXTRABOLD));
            ui.label(RichText::new(header.subtitle).color(theme::MUTED));
            ui.label(RichText::new(format!("{} titres", tracks.len())).color(theme::MUTED).small());
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let enabled = !tracks.is_empty();
                if ui
                    .add_enabled(
                        enabled,
                        egui::Button::new((
                            theme::filled(theme::icon::PLAY, theme::size::BODY),
                            theme::text("Tout lire", theme::size::BODY, theme::weight::SEMIBOLD),
                        )),
                    )
                    .clicked()
                {
                    actions.push(Action::Player(Command::SetShuffle(false)));
                    actions.push(Action::PlayList(tracks.to_vec(), 0));
                }
                if ui
                    .add_enabled(
                        enabled,
                        egui::Button::new((theme::ic(theme::icon::SHUFFLE, theme::size::BODY), "Aléatoire")),
                    )
                    .clicked()
                {
                    actions.push(Action::PlayShuffled(tracks.to_vec()));
                }
                if ui
                    .add_enabled(
                        enabled,
                        egui::Button::new((
                            theme::ic(theme::icon::LIST_PLUS, theme::size::BODY),
                            "Ajouter à la file",
                        )),
                    )
                    .clicked()
                {
                    actions.push(Action::Enqueue(tracks.to_vec()));
                }
                if header.loading {
                    ui.spinner();
                } else if ui
                    .button(theme::ic(theme::icon::ARROW_CLOCKWISE, theme::size::BODY))
                    .on_hover_text("Rafraîchir")
                    .clicked()
                {
                    refresh = true;
                }
            });
        });
    });
    if let Some(err) = header.error {
        ui.colored_label(theme::DANGER, err);
    }
    refresh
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
    };
    let row_h = ROW_HEIGHT + ui.spacing().item_spacing.y;
    egui::ScrollArea::vertical().auto_shrink([false, false]).show_rows(
        ui,
        row_h,
        tracks.len(),
        |ui, range| {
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
        },
    );
}

fn settings(app: &mut App, ui: &mut Ui, pv: &PlayerView, actions: &mut Vec<Action>) {
    section_title(ui, "Réglages");
    let draft = app.settings_draft.get_or_insert_with(|| pv.config.clone());
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        ui.checkbox(
            &mut draft.radio,
            "Radio : continuer avec des titres similaires quand la file se termine",
        );
        ui.checkbox(&mut draft.send_history, "Ajouter mes écoutes à l'historique YouTube Music");
        ui.checkbox(
            &mut draft.check_updates,
            "Vérifier au démarrage si une nouvelle version de My Music est disponible (GitHub)",
        );
        ui.checkbox(
            &mut draft.use_ytdlp,
            "Moteur audio yt-dlp (recommandé : l'extracteur Rust seul est souvent bloqué par YouTube)",
        );
        match crate::stream::ytdlp_path() {
            Some(path) => {
                ui.label(RichText::new(format!("yt-dlp trouvé : {}", path.display())).color(theme::MUTED));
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
                "Raccourcis : Espace = lecture/pause, ←/> = ±10 s, Ctrl/Cmd+F = recherche, Ctrl+←/> = titre précédent/suivant",
            )
            .color(theme::MUTED),
        );
    });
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
