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
        }
    }
    fn ids(q: &Queue) -> Vec<&str> {
        q.tracks().iter().map(|t| t.video_id.as_str()).collect()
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
