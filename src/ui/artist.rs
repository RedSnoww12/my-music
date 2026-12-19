//! Page d'un artiste : titres populaires, albums, singles et EP. La liste des
//! artistes suivis est dans `artists`.

use super::kit::{self, Rows};
use super::pages::{Header, failed, page_header, remember_offset, scroll, sticky};
use super::theme::icon;
use super::{PlayerView, widgets};
use crate::api::{ArtistInfo, Collection};
use crate::app::{Action, App};
use egui::Ui;

/// Titres montrés avant « Tout afficher ».
const POPULAR: usize = 5;

pub fn draw(app: &mut App, head: &mut Ui, ui: &mut Ui, pv: &PlayerView, actions: &mut Vec<Action>) {
    let Some(state) = &app.artist else { return };
    let info: &ArtistInfo = &state.info;
    let tracks = &state.page.tracks;
    let header = Header {
        item: Collection::Artist(info.clone()),
        kind: "Artiste",
        meta: super::artists::subscribers_label(&info.subtitle),
        tracks,
        partial: false,
        owned: false,
        follow: (!state.page.channel_id.is_empty()).then_some(state.page.subscribed),
    };
    let stuck = sticky(head, app.visit, &header, actions);
    let rows = Rows { hide_artist: Some(&info.name), ..Rows::new(app, pv) };
    let mut toggle = false;
    let offset = scroll(ui, app.visit, |ui| {
        page_header(ui, &header, actions);
        if state.loading {
            ui.add_space(20.0);
            widgets::skeleton_rows(ui, 5);
            return;
        }
        if let Some(err) = &state.error {
            failed(ui, "Impossible de charger cet artiste", err, actions);
            return;
        }
        if tracks.is_empty() && state.page.albums.is_empty() && state.page.singles.is_empty() {
            let text = "YouTube Music ne propose ni titre ni album pour cet artiste.";
            kit::empty_state(ui, icon::MICROPHONE_STAGE, "Rien à afficher", text, None);
            return;
        }
        if !tracks.is_empty() {
            let n = if state.show_all { tracks.len() } else { tracks.len().min(POPULAR) };
            let label = if state.show_all { "Réduire" } else { "Tout afficher" };
            toggle = kit::section(ui, "Populaires", (tracks.len() > POPULAR).then_some(label));
            let order: Vec<_> = (0..n).collect();
            if let Some(i) = rows.show(ui, "top", tracks, &order, actions) {
                actions.push(Action::PlayList(tracks.clone(), i));
            }
        }
        for (title, list) in [("Albums", &state.page.albums), ("Singles et EP", &state.page.singles)] {
            if !list.is_empty() {
                kit::section(ui, title, None);
                let list: Vec<_> = list.iter().cloned().map(Collection::Album).collect();
                kit::cards(ui, &list, usize::MAX, actions);
            }
        }
    });
    remember_offset(ui, app.visit, offset, stuck);
    if toggle && let Some(s) = &mut app.artist {
        s.show_all = !s.show_all;
    }
}
