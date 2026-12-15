//! Paroles du titre en cours : demandées seulement quand leur panneau est
//! affiché, une fois par titre.

use crate::api::Lyrics as Text;
use crate::error::Error;

#[derive(Debug, Default, PartialEq, Eq)]
pub enum Status {
    #[default]
    Loading,
    Ready(Text),
    /// YouTube Music n'a pas de paroles pour ce titre.
    Missing,
    Failed(Error),
}

#[derive(Default)]
pub struct Lyrics {
    /// Panneau ouvert, à la place de la file d'attente.
    pub open: bool,
    /// Titre dont les paroles ont été demandées.
    track: Option<String>,
    status: Status,
    /// Numéro de la dernière demande : les réponses plus anciennes sont ignorées.
    load: u64,
}

impl Lyrics {
    /// Faut-il demander les paroles de `track` ? Pas après un échec : c'est à
    /// « Réessayer » de le faire.
    pub fn needed(&self, track: &str) -> bool {
        self.open && self.track.as_deref() != Some(track)
    }

    /// Ce qu'il faut afficher pour `track`.
    pub fn status(&self, track: &str) -> &Status {
        if self.track.as_deref() == Some(track) { &self.status } else { &Status::Loading }
    }

    /// Note le début d'un chargement et renvoie son numéro, à rendre à `finish_load`.
    pub fn start_load(&mut self, track: String) -> u64 {
        self.track = Some(track);
        self.status = Status::Loading;
        self.load += 1;
        self.load
    }

    pub fn finish_load(&mut self, load: u64, result: Result<Option<Text>, Error>) {
        if load != self.load {
            return;
        }
        self.status = match result {
            Ok(Some(text)) => Status::Ready(text),
            Ok(None) => Status::Missing,
            Err(e) => {
                // Le panneau n'affiche qu'un message court.
                log::warn!("Paroles : {e}");
                Status::Failed(e)
            }
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(s: &str) -> Text {
        Text { text: s.into(), source: None }
    }

    fn opened() -> Lyrics {
        Lyrics { open: true, ..Lyrics::default() }
    }

    #[test]
    fn closed_panel_asks_for_nothing() {
        let mut lyrics = Lyrics::default();
        assert!(!lyrics.needed("a"));
        lyrics.open = true;
        assert!(lyrics.needed("a"));
    }

    #[test]
    fn each_track_is_asked_once() {
        let mut lyrics = opened();
        let load = lyrics.start_load("a".into());
        assert!(!lyrics.needed("a"), "demande en cours");
        lyrics.finish_load(load, Ok(Some(text("a"))));
        assert!(!lyrics.needed("a"));
        // Refermé puis rouvert sur le même titre : déjà là.
        lyrics.open = false;
        lyrics.open = true;
        assert!(!lyrics.needed("a"));
        assert_eq!(lyrics.status("a"), &Status::Ready(text("a")));
    }

    #[test]
    fn new_track_never_shows_the_previous_lyrics() {
        let mut lyrics = opened();
        let load = lyrics.start_load("a".into());
        lyrics.finish_load(load, Ok(Some(text("a"))));
        assert!(lyrics.needed("b"));
        assert_eq!(lyrics.status("b"), &Status::Loading);
    }

    #[test]
    fn late_answer_for_another_track_is_ignored() {
        let mut lyrics = opened();
        let old = lyrics.start_load("a".into());
        let new = lyrics.start_load("b".into());
        lyrics.finish_load(old, Ok(Some(text("a"))));
        assert_eq!(lyrics.status("b"), &Status::Loading);
        lyrics.finish_load(new, Ok(Some(text("b"))));
        lyrics.finish_load(old, Err(Error::other("hors ligne")));
        assert_eq!(lyrics.status("b"), &Status::Ready(text("b")));
    }

    #[test]
    fn missing_lyrics_are_not_a_failure() {
        let mut lyrics = opened();
        let load = lyrics.start_load("a".into());
        lyrics.finish_load(load, Ok(None));
        assert_eq!(lyrics.status("a"), &Status::Missing);
        assert!(!lyrics.needed("a"));
    }

    #[test]
    fn failure_waits_for_a_retry() {
        let mut lyrics = opened();
        let load = lyrics.start_load("a".into());
        lyrics.finish_load(load, Err(Error::other("hors ligne")));
        assert_eq!(lyrics.status("a"), &Status::Failed(Error::other("hors ligne")));
        assert!(!lyrics.needed("a"), "pas de nouvel essai automatique");
        let load = lyrics.start_load("a".into());
        assert_eq!(lyrics.status("a"), &Status::Loading);
        lyrics.finish_load(load, Ok(Some(text("a"))));
        assert_eq!(lyrics.status("a"), &Status::Ready(text("a")));
    }
}
