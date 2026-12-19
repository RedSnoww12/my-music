//! Dernière session d'écoute (`session.json`) : la file, le titre en cours,
//! la position et ce qui a été lancé. Le lecteur l'écrit pendant la lecture
//! et en quittant ; au démarrage, elle est restaurée en pause.

use crate::api::{Collection, Track};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Session {
    pub tracks: Vec<Track>,
    /// Index du titre en cours dans `tracks`.
    pub index: usize,
    /// Position dans le titre en cours, en secondes.
    pub position: f64,
    /// Playlist, album ou artiste d'où vient la file.
    pub source: Option<Collection>,
}

fn path(dir: &Path) -> PathBuf {
    dir.join("session.json")
}

impl Session {
    pub fn position(&self) -> Duration {
        Duration::try_from_secs_f64(self.position).unwrap_or_default()
    }

    /// Session enregistrée, si elle contient un titre valide.
    pub fn load(dir: &Path) -> Option<Self> {
        let s: Self = crate::paths::read_json(&path(dir))?;
        (s.index < s.tracks.len()).then_some(s)
    }

    /// Enregistre la session ; une file vide efface le fichier.
    pub fn save(&self, dir: &Path) {
        if self.tracks.is_empty() {
            let _ = std::fs::remove_file(path(dir));
        } else {
            crate::paths::write_json(&path(dir), self);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::PlaylistInfo;

    fn track(id: &str) -> Track {
        Track {
            video_id: id.into(),
            title: id.into(),
            artist: String::new(),
            album: None,
            duration: Some(200),
            thumbnail: None,
            artist_id: None,
            album_id: None,
            entry_id: None,
        }
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("my-music-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn round_trip() {
        let dir = temp_dir("session");
        let s = Session {
            tracks: vec![track("a"), track("b")],
            index: 1,
            position: 42.5,
            source: Some(Collection::Playlist(PlaylistInfo {
                id: "PL1".into(),
                title: "Ma playlist".into(),
                subtitle: String::new(),
                thumbnail: None,
            })),
        };
        s.save(&dir);
        let loaded = Session::load(&dir).unwrap();
        assert_eq!(loaded, s);
        assert_eq!(loaded.position(), Duration::from_millis(42_500));

        Session::default().save(&dir);
        assert!(Session::load(&dir).is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn reordered_queue_survives_restart() {
        use crate::player::queue::Queue;
        let dir = temp_dir("session-order");
        let mut q = Queue::default();
        q.set(vec![track("a"), track("b"), track("c")], 0);
        assert!(q.move_item(2, 1));
        // Comme le lecteur à l'enregistrement de la session.
        let s =
            Session { tracks: q.tracks().to_vec(), index: q.current_index().unwrap(), ..Default::default() };
        s.save(&dir);
        let loaded = Session::load(&dir).unwrap();
        let mut restored = Queue::default();
        restored.restore(loaded.tracks, loaded.index);
        let ids: Vec<_> = restored.tracks().iter().map(|t| t.video_id.as_str()).collect();
        assert_eq!(ids, ["a", "c", "b"]);
        assert_eq!(restored.current().unwrap().video_id, "a");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn invalid_index_is_ignored() {
        let dir = temp_dir("session-bad");
        let s = Session { tracks: vec![track("a")], index: 3, ..Default::default() };
        crate::paths::write_json(&path(&dir), &s);
        assert!(Session::load(&dir).is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn bad_position_falls_back_to_zero() {
        let s = Session { position: -4.0, ..Default::default() };
        assert_eq!(s.position(), Duration::ZERO);
    }
}
