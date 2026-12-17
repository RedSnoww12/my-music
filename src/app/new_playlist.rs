//! Création d'une playlist : petite fenêtre avec un nom, depuis la Bibliothèque
//! ou le menu d'un titre, qui en devient alors le premier.

use super::{App, ToastKind, UiMsg};
use crate::api::{LIKED_PLAYLIST_ID, PlaylistInfo, Track};
use crate::error::Error;
use crate::ui::views::load_error_text;

/// Fenêtre « Nouvelle playlist » ouverte.
pub struct NewPlaylist {
    /// Numéro de la fenêtre : la réponse d'une fenêtre fermée ne touche pas la suivante.
    id: u64,
    pub name: String,
    /// Titre à y mettre dès sa création.
    pub track: Option<Track>,
    /// Création demandée, réponse attendue.
    pub sending: bool,
    pub error: Option<&'static str>,
    /// Place le curseur dans le champ à la prochaine image.
    pub focus: bool,
}

impl App {
    pub(super) fn open_new_playlist(&mut self, track: Option<Track>) {
        self.new_playlists += 1;
        self.new_playlist = Some(NewPlaylist {
            id: self.new_playlists,
            name: String::new(),
            track,
            sending: false,
            error: None,
            focus: true,
        });
    }

    pub(super) fn create_playlist(&mut self) {
        let Some(api) = self.api.clone() else { return };
        let Some((form, title, track)) = self.start_create() else { return };
        self.spawn(async move {
            let video_id = track.as_ref().map(|t| t.video_id.as_str());
            let result = api.create_playlist(&title, video_id).await.map(|id| PlaylistInfo {
                id,
                title,
                subtitle: String::new(),
                thumbnail: track.and_then(|t| t.thumbnail),
            });
            UiMsg::PlaylistCreated { form, result }
        });
    }

    /// Numéro de la fenêtre, nom et titre à envoyer. `None` si le nom est vide
    /// ou si la création est déjà partie : deux clics ne font pas deux playlists.
    fn start_create(&mut self) -> Option<(u64, String, Option<Track>)> {
        let form = self.new_playlist.as_mut().filter(|f| !f.sending)?;
        let title = form.name.trim().to_owned();
        if title.is_empty() {
            return None;
        }
        (form.sending, form.error) = (true, None);
        Some((form.id, title, form.track.clone()))
    }

    pub(super) fn finish_new_playlist(&mut self, form: u64, result: Result<PlaylistInfo, Error>) {
        // Déconnecté entre-temps : cette playlist n'est pas celle du compte affiché.
        if self.api.is_none() {
            return;
        }
        self.playlist_created(form, result);
    }

    fn playlist_created(&mut self, form: u64, result: Result<PlaylistInfo, Error>) {
        let open = self.new_playlist.as_mut().filter(|f| f.id == form);
        match result {
            Ok(playlist) => {
                if open.is_some() {
                    self.new_playlist = None;
                }
                self.toast(ToastKind::Success, format!("Playlist « {} » créée", playlist.title));
                // Ajoutée ici sans recharger : YouTube Music met parfois un
                // moment à la montrer dans la bibliothèque.
                let after_liked = self.library.first().is_some_and(|p| p.id == LIKED_PLAYLIST_ID);
                self.library.insert(usize::from(after_liked), playlist);
            }
            Err(e @ Error::SessionExpired(_)) => {
                self.new_playlist = None;
                self.report_error("Création impossible", e);
            }
            Err(e) => match open {
                // Le nom saisi reste : il suffit de réessayer.
                Some(form) => {
                    log::warn!("Création de la playlist : {e}");
                    (form.sending, form.error, form.focus) = (false, Some(load_error_text(&e)), true);
                }
                None => self.report_error("Création de la playlist impossible", e),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::app;
    use super::*;

    fn playlist(id: &str) -> PlaylistInfo {
        PlaylistInfo { id: id.into(), title: id.into(), subtitle: String::new(), thumbnail: None }
    }

    #[test]
    fn creation_needs_a_name_and_is_sent_once() {
        let (mut app, _rt) = app();
        assert!(app.start_create().is_none(), "fenêtre fermée");
        app.open_new_playlist(None);
        app.new_playlist.as_mut().unwrap().name = "   ".into();
        assert!(app.start_create().is_none(), "nom vide");
        app.new_playlist.as_mut().unwrap().name = " Route ".into();
        assert_eq!(app.start_create().map(|(_, title, _)| title).as_deref(), Some("Route"));
        assert!(app.start_create().is_none(), "déjà envoyée");
    }

    #[test]
    fn created_playlist_comes_right_after_liked_songs() {
        let (mut app, _rt) = app();
        app.playlist_created(0, Ok(playlist("a")));
        app.library = vec![playlist(LIKED_PLAYLIST_ID), playlist("a")];
        app.open_new_playlist(None);
        let form = app.new_playlists;
        app.playlist_created(form, Ok(playlist("b")));
        assert!(app.new_playlist.is_none());
        let ids: Vec<_> = app.library.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, [LIKED_PLAYLIST_ID, "b", "a"]);
    }

    #[test]
    fn failure_keeps_the_name_and_never_touches_another_form() {
        let (mut app, _rt) = app();
        app.open_new_playlist(None);
        let first = app.new_playlists;
        app.new_playlist.as_mut().unwrap().name = "Route".into();
        app.start_create();
        app.playlist_created(first, Err(Error::other("hors ligne")));
        let form = app.new_playlist.as_ref().unwrap();
        assert!(!form.sending && form.error.is_some() && form.name == "Route");
        assert!(app.toasts.is_empty() && app.library.is_empty());

        // Fermée puis rouverte : la vieille réponse ne ferme pas la nouvelle fenêtre.
        app.open_new_playlist(None);
        app.playlist_created(first, Ok(playlist("a")));
        assert!(app.new_playlist.is_some());
        app.playlist_created(first, Err(Error::other("hors ligne")));
        assert!(app.new_playlist.as_ref().is_some_and(|f| f.error.is_none()));
        assert_eq!(app.toasts.len(), 2);
    }
}
