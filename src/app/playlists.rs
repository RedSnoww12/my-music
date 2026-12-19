//! Modifier ses playlists : créer, renommer et supprimer passent par une petite
//! fenêtre ; retirer un titre est immédiat, et annulé si YouTube refuse.

use super::{App, Page, ToastKind, TrackList, UiMsg, View};
use crate::api::{LIKED_PLAYLIST_ID, PlaylistInfo, Track, same_playlist};
use crate::error::Error;
use crate::ui::views::load_error_text;
use std::rc::Rc;

/// Ce que fait la fenêtre.
#[derive(Clone)]
pub enum Edit {
    /// Avec le titre à y mettre dès sa création.
    Create(Option<Track>),
    Rename(PlaylistInfo),
    Delete(PlaylistInfo),
}

impl Edit {
    fn failure(&self) -> &'static str {
        match self {
            Self::Create(_) => "Création de la playlist impossible",
            Self::Rename(_) => "Changement de nom impossible",
            Self::Delete(_) => "Suppression de la playlist impossible",
        }
    }
}

/// Modification acceptée par YouTube Music.
pub enum Saved {
    Created(PlaylistInfo),
    Renamed { id: String, title: String },
    Deleted(PlaylistInfo),
}

/// Fenêtre ouverte.
pub struct PlaylistDialog {
    /// Numéro de la fenêtre : la réponse d'une fenêtre fermée ne touche pas la suivante.
    id: u64,
    pub edit: Edit,
    pub name: String,
    /// Demande envoyée, réponse attendue.
    pub sending: bool,
    pub error: Option<&'static str>,
    /// Place le curseur dans la fenêtre à la prochaine image.
    pub focus: bool,
}

impl PlaylistDialog {
    /// Prête à être envoyée : deux clics ne font pas deux demandes.
    pub fn ready(&self) -> bool {
        let name = self.name.trim();
        !self.sending
            && match &self.edit {
                Edit::Create(_) => !name.is_empty(),
                Edit::Rename(p) => !name.is_empty() && name != p.title,
                Edit::Delete(_) => true,
            }
    }
}

impl App {
    pub(super) fn open_playlist_dialog(&mut self, edit: Edit) {
        self.playlist_dialogs += 1;
        let name = if let Edit::Rename(p) = &edit { p.title.clone() } else { String::new() };
        self.playlist_dialog = Some(PlaylistDialog {
            id: self.playlist_dialogs,
            edit,
            name,
            sending: false,
            error: None,
            focus: true,
        });
    }

    pub(super) fn submit_playlist_dialog(&mut self) {
        let Some(api) = self.api.clone() else { return };
        let Some((form, edit, title)) = self.start_edit() else { return };
        self.spawn(async move {
            let failure = edit.failure();
            let result = match edit {
                Edit::Create(track) => {
                    let video_id = track.as_ref().map(|t| t.video_id.as_str());
                    api.create_playlist(&title, video_id).await.map(|id| {
                        Saved::Created(PlaylistInfo {
                            id,
                            title,
                            subtitle: String::new(),
                            thumbnail: track.and_then(|t| t.thumbnail),
                        })
                    })
                }
                Edit::Rename(p) => {
                    api.rename_playlist(&p.id, &title).await.map(|()| Saved::Renamed { id: p.id, title })
                }
                Edit::Delete(p) => api.delete_playlist(&p.id).await.map(|()| Saved::Deleted(p)),
            };
            UiMsg::PlaylistSaved { form, failure, result }
        });
    }

    /// Numéro de la fenêtre, demande et nom à envoyer.
    fn start_edit(&mut self) -> Option<(u64, Edit, String)> {
        let form = self.playlist_dialog.as_mut().filter(|f| f.ready())?;
        (form.sending, form.error) = (true, None);
        Some((form.id, form.edit.clone(), form.name.trim().to_owned()))
    }

    pub(super) fn playlist_saved(&mut self, form: u64, failure: &str, result: Result<Saved, Error>) {
        let open = self.playlist_dialog.as_mut().filter(|f| f.id == form);
        match result {
            Ok(saved) => {
                if open.is_some() {
                    self.playlist_dialog = None;
                }
                self.show_saved(saved);
            }
            Err(e @ Error::SessionExpired(_)) => {
                self.playlist_dialog = None;
                self.report_error(failure, e);
            }
            Err(e) => match open {
                // Le nom saisi reste : il suffit de réessayer.
                Some(form) => {
                    log::warn!("{failure} : {e}");
                    (form.sending, form.error, form.focus) = (false, Some(load_error_text(&e)), true);
                }
                None => self.report_error(failure, e),
            },
        }
    }

    /// Montre la modification partout sans recharger : YouTube Music met parfois
    /// un moment à la montrer dans la bibliothèque.
    fn show_saved(&mut self, saved: Saved) {
        match saved {
            Saved::Created(playlist) => {
                self.toast(ToastKind::Success, format!("Playlist « {} » créée", playlist.title));
                let after_liked = self.library.first().is_some_and(|p| p.id == LIKED_PLAYLIST_ID);
                self.library.insert(usize::from(after_liked), playlist);
            }
            Saved::Renamed { id, title } => {
                self.toast(ToastKind::Success, format!("Playlist renommée « {title} »"));
                for p in self.library.iter_mut().filter(|p| same_playlist(&p.id, &id)) {
                    p.title.clone_from(&title);
                }
                self.history.rename_playlist(&id, &title);
                self.edit_lists(&id, |list| list.title.clone_from(&title));
            }
            Saved::Deleted(playlist) => {
                self.toast(ToastKind::Success, format!("Playlist « {} » supprimée", playlist.title));
                self.library.retain(|p| !same_playlist(&p.id, &playlist.id));
                self.history.remove_playlist(&playlist.id);
                self.leave_playlist(&playlist.id);
            }
        }
    }

    /// Oublie les pages d'une playlist supprimée. Si elle est affichée, revient
    /// à la page d'avant, ou à la Bibliothèque.
    fn leave_playlist(&mut self, id: &str) {
        let other = |p: &Page| !p.view.is_playlist(id);
        self.back.retain(other);
        let shown = self.view.is_playlist(id);
        // « En lecture » se ferme aussi par « Retour » : il lui faut une page.
        if self.back.is_empty() && (shown || self.view == View::NowPlaying) {
            self.visits += 1;
            let (view, visit) = (View::Library, self.visits);
            self.back.push(Page { view, visit, filter: String::new(), list: None, artist: None });
        }
        if shown {
            self.travel(true);
        }
        self.forward.retain(other);
    }

    /// Retire une ligne de la playlist, sans attendre la réponse.
    pub(super) fn remove_from_playlist(&mut self, playlist: PlaylistInfo, track: Track) {
        let Some(api) = self.api.clone() else { return };
        let Some(entry) = track.entry_id.clone() else { return };
        let Some(index) = self.list.list.tracks.iter().position(|t| t.entry_id == track.entry_id) else {
            return;
        };
        self.drop_entry(&playlist.id, &entry);
        self.spawn(async move {
            let result = api.remove_from_playlist(&playlist.id, &entry).await;
            UiMsg::TrackRemoved { playlist, track, index, result }
        });
    }

    fn drop_entry(&mut self, playlist_id: &str, entry: &str) {
        self.edit_lists(playlist_id, |list| {
            list.tracks.retain(|t| t.entry_id.as_deref() != Some(entry));
        });
    }

    pub(super) fn track_removed(
        &mut self,
        playlist: &PlaylistInfo,
        track: &Track,
        index: usize,
        result: Result<(), Error>,
    ) {
        match result {
            Ok(()) => {
                // Une actualisation partie avant a pu ramener le titre.
                if let Some(entry) = &track.entry_id {
                    self.drop_entry(&playlist.id, entry);
                }
                let text = format!("« {} » retiré de « {} »", track.title, playlist.title);
                self.toast(ToastKind::Success, text);
                // Le nombre de titres change aussi sur la carte.
                self.reload_playlists();
            }
            Err(e) => {
                self.edit_lists(&playlist.id, |list| {
                    if !list.tracks.iter().any(|t| t.entry_id == track.entry_id) {
                        list.tracks.insert(index.min(list.tracks.len()), track.clone());
                    }
                });
                self.report_error("Retrait impossible", e);
            }
        }
    }

    /// Modifie cette playlist sur la page affichée et sur celles que garde
    /// l'historique.
    fn edit_lists(&mut self, id: &str, edit: impl Fn(&mut TrackList)) {
        if self.list.view.is_playlist(id) {
            edit(&mut self.list.list);
        }
        let pages = self.back.iter_mut().chain(&mut self.forward).filter(|p| p.view.is_playlist(id));
        for list in pages.filter_map(|p| p.list.as_mut()) {
            edit(&mut Rc::make_mut(list).list);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{app, open, shown, track};
    use super::*;
    use crate::api::Collection;

    fn playlist(id: &str) -> PlaylistInfo {
        PlaylistInfo { id: id.into(), title: id.into(), subtitle: String::new(), thumbnail: None }
    }

    fn entry(id: &str) -> Track {
        Track { entry_id: Some(id.into()), ..track(id) }
    }

    fn offline<T>() -> Result<T, Error> {
        Err(Error::other("hors ligne"))
    }

    #[test]
    fn edit_needs_a_new_name_and_is_sent_once() {
        let (mut app, _rt) = app();
        assert!(app.start_edit().is_none(), "fenêtre fermée");
        app.open_playlist_dialog(Edit::Create(None));
        app.playlist_dialog.as_mut().unwrap().name = "   ".into();
        assert!(app.start_edit().is_none(), "nom vide");
        app.playlist_dialog.as_mut().unwrap().name = " Route ".into();
        assert_eq!(app.start_edit().map(|(_, _, title)| title).as_deref(), Some("Route"));
        assert!(app.start_edit().is_none(), "déjà envoyée");

        app.open_playlist_dialog(Edit::Rename(playlist("Route")));
        assert!(app.start_edit().is_none(), "même nom");
        app.playlist_dialog.as_mut().unwrap().name = "Mer".into();
        assert!(app.start_edit().is_some());
        app.open_playlist_dialog(Edit::Delete(playlist("Route")));
        assert!(app.start_edit().is_some() && app.start_edit().is_none());
    }

    #[test]
    fn created_playlist_comes_right_after_liked_songs() {
        let (mut app, _rt) = app();
        app.playlist_saved(0, "", Ok(Saved::Created(playlist("a"))));
        app.library = vec![playlist(LIKED_PLAYLIST_ID), playlist("a")];
        app.open_playlist_dialog(Edit::Create(None));
        let form = app.playlist_dialogs;
        app.playlist_saved(form, "", Ok(Saved::Created(playlist("b"))));
        assert!(app.playlist_dialog.is_none());
        let ids: Vec<_> = app.library.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, [LIKED_PLAYLIST_ID, "b", "a"]);
    }

    #[test]
    fn failure_keeps_the_name_and_never_touches_another_form() {
        let (mut app, _rt) = app();
        app.open_playlist_dialog(Edit::Create(None));
        let first = app.playlist_dialogs;
        app.playlist_dialog.as_mut().unwrap().name = "Route".into();
        app.start_edit();
        app.playlist_saved(first, "", offline());
        let form = app.playlist_dialog.as_ref().unwrap();
        assert!(!form.sending && form.error.is_some() && form.name == "Route");
        assert!(app.toasts.is_empty() && app.library.is_empty());

        // Fermée puis rouverte : la vieille réponse ne ferme pas la nouvelle fenêtre.
        app.open_playlist_dialog(Edit::Create(None));
        app.playlist_saved(first, "", Ok(Saved::Created(playlist("a"))));
        assert!(app.playlist_dialog.is_some());
        app.playlist_saved(first, "", offline());
        assert!(app.playlist_dialog.as_ref().is_some_and(|f| f.error.is_none()));
        assert_eq!(app.toasts.len(), 2);
    }

    #[test]
    fn new_name_shows_everywhere() {
        let (mut app, _rt) = app();
        app.data_dir = std::env::temp_dir().join(format!("my-music-test-nom-{}", std::process::id()));
        std::fs::create_dir_all(&app.data_dir).unwrap();
        app.history = crate::history::History::load(&app.data_dir);
        // La bibliothèque donne des identifiants préfixés par « VL ».
        app.library = vec![playlist("VLa"), playlist("b")];
        app.history.push(Collection::Playlist(playlist("a")));
        open(&mut app, "a");
        open(&mut app, "b");
        let renamed = Saved::Renamed { id: "a".into(), title: "Mer".into() };
        app.playlist_saved(0, "", Ok(renamed));
        assert_eq!((app.library[0].title.as_str(), app.library[1].title.as_str()), ("Mer", "b"));
        assert_eq!(app.history.items()[0].title(), "Mer");
        assert_eq!(app.list.list.title, "b");
        app.travel(true);
        assert_eq!(app.list.list.title, "Mer");
        app.playlist_saved(0, "", Ok(Saved::Deleted(playlist("VLa"))));
        assert!(app.history.items().is_empty());
        std::fs::remove_dir_all(&app.data_dir).unwrap();
    }

    #[test]
    fn deleted_playlist_leaves_no_page_behind() {
        let (mut app, _rt) = app();
        app.library = vec![playlist("a"), playlist("b")];
        app.navigate(View::Library);
        open(&mut app, "a");
        open(&mut app, "b");
        open(&mut app, "a");
        app.playlist_saved(0, "", Ok(Saved::Deleted(playlist("a"))));
        assert_eq!(app.view, View::Playlist("b".into()));
        assert_eq!(app.library, [playlist("b")]);
        assert!(app.forward.is_empty() && !app.back.iter().any(|p| p.view.is_playlist("a")));

        // Supprimée sous « En lecture », sans autre page : on peut encore en sortir.
        app.back.clear();
        app.navigate(View::NowPlaying);
        app.playlist_saved(0, "", Ok(Saved::Deleted(playlist("b"))));
        assert_eq!(app.view, View::NowPlaying);
        app.travel(true);
        assert_eq!(app.view, View::Library);
    }

    #[test]
    fn refused_removal_puts_the_track_back_in_place() {
        let (mut app, _rt) = app();
        open(&mut app, "p");
        // Le même titre deux fois : seule la ligne choisie part.
        let twice = Track { entry_id: Some("b2".into()), ..entry("b") };
        app.list.list.tracks = vec![entry("a"), entry("b"), twice.clone(), entry("c")];
        app.drop_entry("p", "b2");
        assert_eq!(shown(&app), ["a", "b", "c"]);
        app.track_removed(&playlist("p"), &twice, 2, offline());
        assert_eq!(app.list.list.tracks[2], twice);
        assert_eq!(app.toasts.last().map(|t| t.text.as_str()), Some("Retrait impossible : hors ligne"));
        // Ramené par une actualisation : pas de doublon, et un succès le retire.
        app.track_removed(&playlist("p"), &twice, 2, offline());
        assert_eq!(shown(&app), ["a", "b", "b", "c"]);
        app.track_removed(&playlist("p"), &twice, 2, Ok(()));
        assert_eq!(shown(&app), ["a", "b", "c"]);
    }
}
