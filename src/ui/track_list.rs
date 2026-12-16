//! Page d'une liste de titres : playlist, album ou titres aimés.

use super::kit::{self, Rows};
use super::pages::{Header, failed, page_header, remember_offset, scroll, sticky};
use super::theme::icon;
use super::views::{self, Placeholder};
use super::{PlayerView, widgets};
use crate::api::{AlbumInfo, Collection, PlaylistInfo, Track};
use crate::app::{Action, App, View, liked_playlist};
use egui::{Ui, vec2};

pub fn draw(app: &mut App, head: &mut Ui, ui: &mut Ui, pv: &PlayerView, actions: &mut Vec<Action>) {
    let liked = app.view == View::Liked;
    let album = matches!(app.view, View::Album(_));
    let (tracks, loading, partial, error): (&[Track], _, _, _) = if liked {
        let l = &app.liked;
        (&l.tracks, l.loading, l.partial_load().is_some(), l.error.as_ref())
    } else {
        let l = &app.list;
        (&l.list.tracks, l.loading, l.partial(), l.error.as_ref())
    };
    let l = &app.list.list;
    let item = match &app.view {
        View::Album(id) => Collection::Album(AlbumInfo {
            id: id.clone(),
            title: l.title.clone(),
            subtitle: l.subtitle.clone(),
            thumbnail: l.thumbnail.clone(),
        }),
        View::Playlist(id) => Collection::Playlist(PlaylistInfo {
            id: id.clone(),
            title: l.title.clone(),
            subtitle: l.subtitle.clone(),
            thumbnail: l.thumbnail.clone(),
        }),
        _ => Collection::Playlist(liked_playlist()),
    };
    let mut meta = views::meta_line(if liked { "" } else { item.subtitle() }, tracks);
    if partial && !tracks.is_empty() {
        meta.push_str(" · la suite arrive…");
    }
    let kind = if album { "Album" } else { "Playlist" };
    let header = Header { item, kind, meta, tracks, partial, follow: None };
    let mut filter = app.list_filter.clone();
    let stuck = sticky(head, app.visit, &header, actions);
    head.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.allocate_ui_with_layout(
            vec2(250.0, 36.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                views::filter_field(ui, &mut filter);
            },
        );
    });

    let shown = views::filtered(tracks, &filter);
    let single = tracks.first().map(|t| t.artist.as_str());
    let same = album && tracks.iter().all(|t| Some(t.artist.as_str()) == single);
    let rows =
        Rows { cover: !album, album: !album, hide_artist: single.filter(|_| same), ..Rows::new(app, pv) };
    let offset = scroll(ui, app.visit, |ui| {
        let searching = !filter.trim().is_empty();
        if !searching {
            page_header(ui, &header, actions);
            ui.add_space(14.0);
        }
        let failure = error.map(views::load_error_text);
        match views::list_placeholder(tracks.len(), shown.len(), loading, failure) {
            None => {
                rows.header(ui);
                if let Some(i) = rows.show(ui, "list", tracks, &shown, actions) {
                    actions.push(Action::PlayList(tracks.to_vec(), i));
                }
            }
            Some(Placeholder::Loading) => widgets::skeleton_rows(ui, 8),
            Some(Placeholder::Failed(text)) => failed(ui, "Impossible de charger les titres", text, actions),
            Some(Placeholder::Empty) => {
                let text = "Ajoute des titres depuis leur menu « … ».";
                let text = if liked { "Clique sur le cœur d'un titre pour le retrouver ici." } else { text };
                let go = Some((icon::MAGNIFYING_GLASS, "Rechercher"));
                if kit::empty_state(ui, icon::MUSIC_NOTES, "Cette liste est vide", text, go) {
                    actions.push(Action::Navigate(View::Search));
                }
            }
            Some(Placeholder::NoMatch) => {
                let text = format!("Aucun titre ne correspond à « {} ».", filter.trim());
                kit::empty_state(ui, icon::MAGNIFYING_GLASS, "Aucun titre trouvé", &text, None);
            }
        }
    });
    remember_offset(ui, app.visit, offset, stuck);
    app.list_filter = filter;
}
