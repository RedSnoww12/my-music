//! Titres aimés : bascule immédiate du cœur, retour en arrière si YouTube
//! refuse, et rechargement qui n'écrase pas les clics faits entre-temps.

use crate::api::Track;
use crate::error::Error;
use std::collections::HashSet;

/// « J'aime » ajouté ou retiré, déjà visible à l'écran.
struct Change {
    id: u64,
    /// Réponse de YouTube encore attendue.
    pending: bool,
    liked: bool,
    track: Track,
    /// État d'avant, pour revenir en arrière.
    was_liked: bool,
    position: Option<usize>,
}

#[derive(Default)]
pub struct Liked {
    /// Le plus récent d'abord. Se remplit au fil du premier chargement.
    pub tracks: Vec<Track>,
    pub ids: HashSet<String>,
    pub loading: bool,
    /// Échec du dernier chargement.
    pub error: Option<Error>,
    /// La liste est complète : elle a été chargée en entier au moins une fois.
    pub loaded: bool,
    /// Numéro du dernier chargement demandé : les réponses plus anciennes sont ignorées.
    load: u64,
    last_change: u64,
    /// Changements que la liste en cours de chargement ne contient peut-être pas.
    changes: Vec<Change>,
}

impl Liked {
    /// Note le début d'un chargement et renvoie son numéro, à rendre à `finish_load`.
    pub fn start_load(&mut self) -> u64 {
        self.loading = true;
        self.error = None;
        self.load += 1;
        if !self.loaded {
            self.tracks.clear();
        }
        // Les changements confirmés seront dans la réponse.
        self.changes.retain(|c| c.pending);
        self.load
    }

    /// Ajoute une page du premier chargement. Une liste déjà complète reste
    /// affichée telle quelle jusqu'à `finish_load`.
    pub fn add_page(&mut self, load: u64, tracks: Vec<Track>) {
        if load != self.load || !self.loading || self.loaded {
            return;
        }
        let removed = |id: &str| self.changes.iter().any(|c| !c.liked && c.track.video_id == id);
        self.ids.extend(tracks.iter().map(|t| t.video_id.clone()).filter(|id| !removed(id)));
        self.tracks.extend(tracks);
    }

    /// Chargement de la liste encore incomplète, s'il y en a un.
    pub fn partial_load(&self) -> Option<u64> {
        (self.loading && !self.loaded).then_some(self.load)
    }

    /// Applique la liste reçue. Renvoie l'erreur à signaler, s'il y en a une.
    pub fn finish_load(&mut self, load: u64, result: Result<Vec<Track>, Error>) -> Option<Error> {
        if load != self.load {
            return None;
        }
        self.loading = false;
        match result {
            Ok(tracks) => {
                self.ids = tracks.iter().map(|t| t.video_id.clone()).collect();
                self.tracks = tracks;
                self.loaded = true;
                // La liste a pu être lue avant ces changements : on les remet par-dessus.
                let mut changes = std::mem::take(&mut self.changes);
                for change in &mut changes {
                    self.apply(change);
                }
                self.changes = changes;
            }
            Err(e) => self.error = Some(e),
        }
        self.changes.retain(|c| c.pending);
        self.error.clone()
    }

    /// Bascule le cœur tout de suite et renvoie le numéro du changement, à
    /// rendre à `settle`. `None` si une demande est déjà en cours pour ce titre.
    pub fn set(&mut self, track: Track, liked: bool) -> Option<u64> {
        if self.changes.iter().any(|c| c.pending && c.track.video_id == track.video_id) {
            return None;
        }
        self.last_change += 1;
        let id = self.last_change;
        let mut change = Change { id, pending: true, liked, track, was_liked: false, position: None };
        self.apply(&mut change);
        self.changes.push(change);
        Some(id)
    }

    /// Réponse de YouTube au changement `id` : en cas d'échec, retour à l'état d'avant.
    /// Renvoie `false` si ce changement n'existe plus (déconnexion entre-temps).
    pub fn settle(&mut self, id: u64, ok: bool) -> bool {
        let Some(i) = self.changes.iter().position(|c| c.id == id) else { return false };
        if !ok {
            let change = self.changes.remove(i);
            self.undo(change);
        } else if self.loading {
            self.changes[i].pending = false;
        } else {
            self.changes.remove(i);
        }
        true
    }

    /// Déconnexion : oublie tout, y compris les réponses encore attendues.
    pub fn clear(&mut self) {
        // Les numéros continuent, pour ne pas confondre avec une réponse en retard.
        *self = Self { load: self.load + 1, last_change: self.last_change, ..Self::default() };
    }

    fn apply(&mut self, change: &mut Change) {
        let id = &change.track.video_id;
        change.was_liked =
            if change.liked { !self.ids.insert(id.clone()) } else { self.ids.remove(id.as_str()) };
        // Liste pas encore chargée : y mettre un seul titre la ferait passer pour complète.
        if !self.loaded {
            return;
        }
        change.position = self.tracks.iter().position(|t| t.video_id == *id);
        match (change.liked, change.position) {
            (true, None) => self.tracks.insert(0, change.track.clone()),
            (false, Some(i)) => change.track = self.tracks.remove(i),
            _ => {}
        }
    }

    fn undo(&mut self, change: Change) {
        let Change { liked, track, was_liked, position, .. } = change;
        if was_liked {
            self.ids.insert(track.video_id.clone());
        } else {
            self.ids.remove(&track.video_id);
        }
        if !self.loaded {
            return;
        }
        match (liked, position) {
            (true, None) => self.tracks.retain(|t| t.video_id != track.video_id),
            (false, Some(i)) => self.tracks.insert(i.min(self.tracks.len()), track),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(id: &str) -> Track {
        Track {
            video_id: id.into(),
            title: id.into(),
            artist: String::new(),
            album: None,
            duration: None,
            thumbnail: None,
            artist_id: None,
            album_id: None,
            entry_id: None,
        }
    }

    fn tracks(ids: &[&str]) -> Vec<Track> {
        ids.iter().map(|id| track(id)).collect()
    }

    fn loaded(ids: &[&str]) -> Liked {
        let mut liked = Liked::default();
        let load = liked.start_load();
        assert!(liked.finish_load(load, Ok(tracks(ids))).is_none());
        liked
    }

    /// La liste affichée et les cœurs doivent toujours dire la même chose.
    fn assert_list(liked: &Liked, ids: &[&str]) {
        assert_eq!(liked.tracks, tracks(ids));
        assert_eq!(liked.ids, ids.iter().map(|id| id.to_string()).collect());
    }

    #[test]
    fn like_and_unlike_show_at_once() {
        let mut liked = loaded(&["a", "b"]);
        let add = liked.set(track("c"), true).unwrap();
        assert_list(&liked, &["c", "a", "b"]);
        let remove = liked.set(track("a"), false).unwrap();
        assert_list(&liked, &["c", "b"]);
        assert!(liked.settle(remove, true));
        assert!(liked.settle(add, true));
        assert_list(&liked, &["c", "b"]);
    }

    #[test]
    fn failure_restores_the_previous_state() {
        let mut liked = loaded(&["a", "b", "c"]);
        let remove = liked.set(track("b"), false).unwrap();
        let add = liked.set(track("d"), true).unwrap();
        liked.settle(add, false);
        liked.settle(remove, false);
        assert_list(&liked, &["a", "b", "c"]);
    }

    #[test]
    fn clicks_are_ignored_while_the_same_track_is_pending() {
        let mut liked = loaded(&[]);
        let id = liked.set(track("a"), true).unwrap();
        assert!(liked.set(track("a"), false).is_none());
        assert!(liked.set(track("b"), true).is_some());
        liked.settle(id, true);
        assert!(liked.set(track("a"), false).is_some());
    }

    #[test]
    fn reload_does_not_overwrite_changes_made_meanwhile() {
        let mut liked = loaded(&["a", "b"]);
        let load = liked.start_load();
        let add = liked.set(track("c"), true).unwrap();
        liked.settle(add, true);
        let remove = liked.set(track("b"), false).unwrap();
        // Liste lue par YouTube avant les deux clics.
        liked.finish_load(load, Ok(tracks(&["a", "b"])));
        assert_list(&liked, &["c", "a"]);
        liked.settle(remove, false);
        assert_list(&liked, &["c", "a", "b"]);
    }

    #[test]
    fn reload_already_containing_the_change_does_not_duplicate_it() {
        let mut liked = loaded(&["a"]);
        let add = liked.set(track("b"), true).unwrap();
        let load = liked.start_load();
        liked.finish_load(load, Ok(tracks(&["b", "a"])));
        liked.settle(add, true);
        assert_list(&liked, &["b", "a"]);
    }

    #[test]
    fn only_the_latest_reload_counts() {
        let mut liked = loaded(&["a"]);
        let old = liked.start_load();
        let new = liked.start_load();
        liked.finish_load(old, Ok(tracks(&["x"])));
        assert!(liked.loading);
        assert_list(&liked, &["a"]);
        liked.finish_load(new, Ok(tracks(&["b"])));
        assert!(!liked.loading);
        assert_list(&liked, &["b"]);
    }

    #[test]
    fn like_before_the_list_is_loaded_does_not_look_like_a_full_list() {
        let mut liked = Liked::default();
        let load = liked.start_load();
        let id = liked.set(track("a"), true).unwrap();
        assert!(liked.ids.contains("a"));
        assert!(liked.tracks.is_empty());
        liked.settle(id, true);
        liked.finish_load(load, Ok(tracks(&["b"])));
        assert_list(&liked, &["a", "b"]);
    }

    #[test]
    fn first_load_fills_the_list_page_by_page() {
        let mut liked = Liked::default();
        let load = liked.start_load();
        liked.add_page(load, tracks(&["a", "b"]));
        assert_list(&liked, &["a", "b"]);
        // Le cœur retiré le reste quand la page de ce titre arrive.
        let remove = liked.set(track("c"), false).unwrap();
        liked.settle(remove, true);
        liked.add_page(load, tracks(&["c"]));
        assert!(!liked.ids.contains("c"));
        liked.finish_load(load, Ok(tracks(&["a", "b", "c"])));
        assert_list(&liked, &["a", "b"]);
        // Actualisation : la liste complète reste affichée.
        let load = liked.start_load();
        liked.add_page(load, tracks(&["x"]));
        assert_list(&liked, &["a", "b"]);
    }

    #[test]
    fn interrupted_first_load_starts_again_from_nothing() {
        let mut liked = Liked::default();
        let load = liked.start_load();
        liked.add_page(load, tracks(&["a"]));
        assert!(liked.finish_load(load, Err(Error::other("hors ligne"))).is_some());
        assert_list(&liked, &["a"]);
        let load = liked.start_load();
        liked.add_page(load, tracks(&["a", "b"]));
        assert_eq!(liked.tracks, tracks(&["a", "b"]));
    }

    #[test]
    fn late_answers_after_logout_are_ignored() {
        let mut liked = loaded(&["a"]);
        let load = liked.start_load();
        let remove = liked.set(track("a"), false).unwrap();
        liked.clear();
        assert!(!liked.settle(remove, false));
        liked.finish_load(load, Ok(tracks(&["a"])));
        assert_list(&liked, &[]);
        assert!(!liked.loading);
    }
}
