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
    let owned = !liked && !album && l.owned;
    let header = Header { item, kind, meta, tracks, partial, owned, follow: None };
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
    let playlist = match &header.item {
        Collection::Playlist(p) if owned => Some(p),
        _ => None,
    };
    let hide_artist = single.filter(|_| same);
    let rows = Rows { cover: !album, album: !album, hide_artist, playlist, ..Rows::new(app, pv) };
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

#[cfg(test)]
mod tests {
    use crate::api::Track;
    use crate::app::{
        Action, App, Edit, View,
        tests::{app, open, track},
    };
    use egui::{Event, Modifiers, PointerButton};

    /// Dessine une image et renvoie les actions, et les boutons avec leur centre.
    fn frame(app: &mut App, events: Vec<Event>) -> (Vec<Action>, Vec<(String, egui::Pos2)>) {
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1120.0, 740.0));
        let input = egui::RawInput { screen_rect: Some(rect), events, ..Default::default() };
        let mut actions = Vec::new();
        let ctx = app.ctx.clone();
        let mut out = ctx.run_ui(input, |ui| crate::ui::draw(app, ui, &mut actions));
        out.textures_delta.clear();
        let nodes = out.platform_output.accesskit_update.expect("accesskit actif").nodes;
        let buttons = nodes.iter().filter_map(|(_, n)| {
            let b = n.bounds()?;
            let center = egui::pos2(((b.x0 + b.x1) / 2.0) as f32, ((b.y0 + b.y1) / 2.0) as f32);
            Some((n.label()?.to_owned(), center))
        });
        (actions, buttons.collect())
    }

    fn find(app: &mut App, name: &str) -> Option<egui::Pos2> {
        frame(app, Vec::new());
        frame(app, Vec::new()).1.into_iter().find(|(label, _)| label.ends_with(name)).map(|(_, at)| at)
    }

    fn click(app: &mut App, name: &str) -> Vec<Action> {
        let pos = find(app, name).unwrap_or_else(|| panic!("« {name} » absent"));
        let button = |pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        let mut actions = frame(app, vec![Event::PointerMoved(pos), button(true)]).0;
        actions.extend(frame(app, vec![button(false)]).0);
        actions
    }

    #[test]
    fn only_own_playlists_can_be_changed() {
        let (mut app, _rt) = app();
        crate::ui::theme::apply(&app.ctx);
        app.ctx.enable_accesskit();
        open(&mut app, "p");
        app.list.list.tracks = vec![Track { entry_id: Some("e".into()), ..track("a") }];

        assert!(find(&mut app, "Modifier la playlist").is_none());
        click(&mut app, "Plus d'actions");
        assert!(find(&mut app, "Copier le lien").is_some(), "menu du titre ouvert");
        assert!(find(&mut app, "Retirer de la playlist").is_none());
        click(&mut app, "Copier le lien");

        app.list.list.owned = true;
        click(&mut app, "Plus d'actions");
        let actions = click(&mut app, "Retirer de la playlist");
        let [Action::RemoveFromPlaylist { playlist, track }] = actions.as_slice() else { panic!("retrait") };
        assert_eq!((playlist.id.as_str(), track.entry_id.as_deref()), ("p", Some("e")));
        click(&mut app, "Modifier la playlist");
        let actions = click(&mut app, "Renommer…");
        assert!(matches!(actions.as_slice(), [Action::EditPlaylist(Edit::Rename(p))] if p.id == "p"));
        click(&mut app, "Modifier la playlist");
        let actions = click(&mut app, "Supprimer…");
        assert!(matches!(actions.as_slice(), [Action::EditPlaylist(Edit::Delete(p))] if p.id == "p"));
        assert_eq!(app.view, View::Playlist("p".into()));
    }
}
