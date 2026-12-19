//! File d'attente : logique pure, sans audio ni réseau (testée unitairement).

use crate::api::Track;
use rand::seq::SliceRandom;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Repeat {
    #[default]
    Off,
    All,
    One,
}

impl Repeat {
    pub fn cycle(self) -> Self {
        match self {
            Repeat::Off => Repeat::All,
            Repeat::All => Repeat::One,
            Repeat::One => Repeat::Off,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Queue {
    tracks: Vec<Track>,
    current: Option<usize>,
    pub repeat: Repeat,
    shuffle: bool,
}

impl Queue {
    pub fn tracks(&self) -> &[Track] {
        &self.tracks
    }
    pub fn current_index(&self) -> Option<usize> {
        self.current
    }
    pub fn current(&self) -> Option<&Track> {
        self.current.and_then(|i| self.tracks.get(i))
    }
    pub fn shuffle(&self) -> bool {
        self.shuffle
    }
    pub fn is_empty(&self) -> bool {
        self.tracks.is_empty()
    }

    /// Nombre de titres après le titre en cours.
    pub fn remaining(&self) -> usize {
        match self.current {
            Some(i) => self.tracks.len().saturating_sub(i + 1),
            None => self.tracks.len(),
        }
    }

    /// Remplace la file en gardant son ordre (même en aléatoire) et se place
    /// sur `index` : reprise d'une session enregistrée.
    pub fn restore(&mut self, tracks: Vec<Track>, index: usize) {
        self.current = (!tracks.is_empty()).then(|| index.min(tracks.len() - 1));
        self.tracks = tracks;
    }

    /// Remplace la file et se place sur `start`.
    pub fn set(&mut self, tracks: Vec<Track>, start: usize) {
        self.tracks = tracks;
        if self.tracks.is_empty() {
            self.current = None;
            return;
        }
        let start = start.min(self.tracks.len() - 1);
        if self.shuffle {
            let first = self.tracks.remove(start);
            self.tracks.shuffle(&mut rand::rng());
            self.tracks.insert(0, first);
            self.current = Some(0);
        } else {
            self.current = Some(start);
        }
    }

    pub fn append(&mut self, tracks: impl IntoIterator<Item = Track>) {
        self.tracks.extend(tracks);
    }

    /// Insère juste après le titre en cours (« Lire ensuite »).
    pub fn insert_next(&mut self, track: Track) {
        let pos = self.current.map(|i| i + 1).unwrap_or(0).min(self.tracks.len());
        self.tracks.insert(pos, track);
    }

    /// Titre qui suivra celui en cours, sans y passer : le premier de la file
    /// après le dernier avec « répéter toute la file ».
    pub fn peek_next(&self) -> Option<&Track> {
        let next = self.current? + 1;
        self.tracks.get(next).or_else(|| self.tracks.first().filter(|_| self.repeat == Repeat::All))
    }

    /// Passe au titre suivant. `manual` = l'utilisateur a cliqué « suivant »
    /// (dans ce cas « répéter un titre » est ignoré).
    pub fn next(&mut self, manual: bool) -> Option<&Track> {
        let i = self.current?;
        if self.repeat == Repeat::One && !manual {
            return self.current();
        }
        if i + 1 < self.tracks.len() {
            self.current = Some(i + 1);
        } else if self.repeat == Repeat::All && !self.tracks.is_empty() {
            self.current = Some(0);
        } else {
            return None;
        }
        self.current()
    }

    pub fn prev(&mut self) -> Option<&Track> {
        let i = self.current?;
        self.current = Some(i.saturating_sub(1));
        self.current()
    }

    pub fn jump(&mut self, index: usize) -> Option<&Track> {
        if index < self.tracks.len() {
            self.current = Some(index);
        }
        self.current()
    }

    /// Retire un titre. Renvoie `true` si c'était le titre en cours.
    pub fn remove(&mut self, index: usize) -> bool {
        if index >= self.tracks.len() {
            return false;
        }
        self.tracks.remove(index);
        match self.current {
            Some(c) if c == index => {
                if self.tracks.is_empty() {
                    self.current = None;
                } else {
                    self.current = Some(c.min(self.tracks.len() - 1));
                }
                true
            }
            Some(c) if c > index => {
                self.current = Some(c - 1);
                false
            }
            _ => false,
        }
    }

    /// Déplace le titre `from` pour qu'il se retrouve à l'index `to` ; le
    /// titre en cours reste le même. Renvoie `false` si un index est hors de
    /// la file (rien ne bouge).
    pub fn move_item(&mut self, from: usize, to: usize) -> bool {
        let len = self.tracks.len();
        if from >= len || to >= len {
            return false;
        }
        if from == to {
            return true;
        }
        let track = self.tracks.remove(from);
        self.tracks.insert(to, track);
        self.current = self.current.map(|c| match c {
            c if c == from => to,
            c if from < c && c <= to => c - 1,
            c if to <= c && c < from => c + 1,
            c => c,
        });
        true
    }

    pub fn clear(&mut self) {
        self.tracks.clear();
        self.current = None;
    }

    /// Active/désactive l'aléatoire : les titres à venir sont mélangés.
    pub fn set_shuffle(&mut self, on: bool) {
        self.shuffle = on;
        if on {
            let from = self.current.map(|i| i + 1).unwrap_or(0);
            if from < self.tracks.len() {
                self.tracks[from..].shuffle(&mut rand::rng());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(id: &str) -> Track {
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
    fn ids(q: &Queue) -> Vec<&str> {
        q.tracks().iter().map(|t| t.video_id.as_str()).collect()
    }

    #[test]
    fn peek_next_matches_the_next_button() {
        for repeat in [Repeat::Off, Repeat::All, Repeat::One] {
            for start in 0..3 {
                let mut q = Queue { repeat, ..Default::default() };
                q.set(vec![t("a"), t("b"), t("c")], start);
                let expected = q.peek_next().cloned();
                assert_eq!(q.next(true).cloned(), expected, "{repeat:?}, {start}");
            }
        }
        assert!(Queue::default().peek_next().is_none());
    }

    #[test]
    fn next_prev_and_end() {
        let mut q = Queue::default();
        q.set(vec![t("a"), t("b"), t("c")], 1);
        assert_eq!(q.current().unwrap().video_id, "b");
        assert_eq!(q.remaining(), 1);
        assert_eq!(q.next(false).unwrap().video_id, "c");
        assert!(q.next(false).is_none(), "fin de file sans répétition");
        assert_eq!(q.current().unwrap().video_id, "c");
        assert_eq!(q.prev().unwrap().video_id, "b");
    }

    #[test]
    fn repeat_modes() {
        let mut q = Queue::default();
        q.set(vec![t("a"), t("b")], 1);
        q.repeat = Repeat::All;
        assert_eq!(q.next(false).unwrap().video_id, "a");
        q.repeat = Repeat::One;
        assert_eq!(q.next(false).unwrap().video_id, "a");
        assert_eq!(q.next(true).unwrap().video_id, "b", "suivant manuel ignore la répétition");
        assert_eq!(Repeat::Off.cycle(), Repeat::All);
    }

    #[test]
    fn remove_adjusts_current() {
        let mut q = Queue::default();
        q.set(vec![t("a"), t("b"), t("c")], 2);
        assert!(!q.remove(0));
        assert_eq!(q.current().unwrap().video_id, "c");
        assert!(q.remove(1));
        assert_eq!(q.current().unwrap().video_id, "b");
        assert!(q.remove(0));
        assert!(q.current().is_none());
    }

    #[test]
    fn move_item_keeps_current() {
        let list = || vec![t("a"), t("b"), t("c"), t("d")];
        let mut q = Queue::default();

        // Déplacer le titre en cours : il reste en cours, à sa nouvelle place.
        q.set(list(), 1);
        assert!(q.move_item(1, 3));
        assert_eq!(ids(&q), ["a", "c", "d", "b"]);
        assert_eq!(q.current_index(), Some(3));
        assert_eq!(q.current().unwrap().video_id, "b");

        // Un titre d'avant passe après le titre en cours.
        q.set(list(), 2);
        assert!(q.move_item(0, 3));
        assert_eq!(ids(&q), ["b", "c", "d", "a"]);
        assert_eq!(q.current().unwrap().video_id, "c");
        assert_eq!(q.current_index(), Some(1));

        // Un titre d'après passe avant le titre en cours.
        q.set(list(), 1);
        assert!(q.move_item(3, 0));
        assert_eq!(ids(&q), ["d", "a", "b", "c"]);
        assert_eq!(q.current().unwrap().video_id, "b");
        assert_eq!(q.current_index(), Some(2));

        // Mouvement entièrement après le titre en cours : il ne bouge pas.
        q.set(list(), 0);
        assert!(q.move_item(3, 1));
        assert_eq!(ids(&q), ["a", "d", "b", "c"]);
        assert_eq!(q.current_index(), Some(0));
    }

    #[test]
    fn move_item_bounds_and_same_place() {
        let mut q = Queue::default();
        assert!(!q.move_item(0, 0), "file vide");
        q.set(vec![t("a"), t("b"), t("c")], 1);
        assert!(q.move_item(1, 1));
        assert_eq!(ids(&q), ["a", "b", "c"]);
        assert_eq!(q.current_index(), Some(1));
        assert!(!q.move_item(3, 0));
        assert!(!q.move_item(0, 3));
        assert_eq!(ids(&q), ["a", "b", "c"]);
        // Aux deux bouts de la file.
        assert!(q.move_item(0, 2));
        assert_eq!(ids(&q), ["b", "c", "a"]);
        assert_eq!(q.current().unwrap().video_id, "b");
        assert!(q.move_item(2, 0));
        assert_eq!(ids(&q), ["a", "b", "c"]);
        assert_eq!(q.current().unwrap().video_id, "b");
    }

    #[test]
    fn insert_next_and_append() {
        let mut q = Queue::default();
        q.set(vec![t("a"), t("b")], 0);
        q.insert_next(t("x"));
        q.append([t("radio")]);
        assert_eq!(ids(&q), ["a", "x", "b", "radio"]);
    }

    #[test]
    fn shuffle_keeps_start_first_and_all_tracks() {
        let mut q = Queue::default();
        q.set_shuffle(true);
        let list: Vec<Track> = (0..20).map(|i| t(&i.to_string())).collect();
        q.set(list, 5);
        assert_eq!(q.current().unwrap().video_id, "5");
        assert_eq!(q.current_index(), Some(0));
        let mut got: Vec<String> = q.tracks().iter().map(|t| t.video_id.clone()).collect();
        got.sort();
        let mut want: Vec<String> = (0..20).map(|i| i.to_string()).collect();
        want.sort();
        assert_eq!(got, want);
    }
}
