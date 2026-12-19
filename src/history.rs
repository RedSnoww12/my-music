//! Historique local des playlists, albums et artistes ouverts ou lancés,
//! pour la section « Écoutés récemment » de l'accueil (`recent.json`).

use crate::api::{Collection, same_playlist};
use std::path::{Path, PathBuf};

/// Nombre d'éléments gardés.
pub const MAX: usize = 12;

pub struct History {
    items: Vec<Collection>,
    path: PathBuf,
}

impl History {
    pub fn load(dir: &Path) -> Self {
        let path = dir.join("recent.json");
        let mut items: Vec<Collection> = crate::paths::read_json(&path).unwrap_or_default();
        items.truncate(MAX);
        Self { items, path }
    }

    /// Du plus récent au plus ancien.
    pub fn items(&self) -> &[Collection] {
        &self.items
    }

    /// Place `c` en tête (sans doublon) puis enregistre.
    pub fn push(&mut self, c: Collection) {
        if self.items.first() == Some(&c) {
            return;
        }
        push_front(&mut self.items, c);
        crate::paths::write_json(&self.path, &self.items);
    }

    pub fn rename_playlist(&mut self, id: &str, title: &str) {
        for c in &mut self.items {
            if let Collection::Playlist(p) = c
                && same_playlist(&p.id, id)
            {
                title.clone_into(&mut p.title);
            }
        }
        crate::paths::write_json(&self.path, &self.items);
    }

    pub fn remove_playlist(&mut self, id: &str) {
        self.items.retain(|c| !matches!(c, Collection::Playlist(p) if same_playlist(&p.id, id)));
        crate::paths::write_json(&self.path, &self.items);
    }

    /// Oublie tout (déconnexion).
    pub fn clear(&mut self) {
        self.items.clear();
        let _ = std::fs::remove_file(&self.path);
    }
}

/// Met `c` en tête de `items`, retire son ancienne place et garde `MAX`
/// éléments au plus.
fn push_front(items: &mut Vec<Collection>, c: Collection) {
    items.retain(|x| !x.same_as(&c));
    items.insert(0, c);
    items.truncate(MAX);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::{AlbumInfo, PlaylistInfo};

    fn playlist(id: &str) -> Collection {
        Collection::Playlist(PlaylistInfo {
            id: id.into(),
            title: format!("Playlist {id}"),
            subtitle: String::new(),
            thumbnail: None,
        })
    }

    fn ids(items: &[Collection]) -> Vec<&str> {
        items.iter().map(Collection::id).collect()
    }

    #[test]
    fn most_recent_first_without_duplicates() {
        let mut items = Vec::new();
        for id in ["a", "b", "c", "a"] {
            push_front(&mut items, playlist(id));
        }
        assert_eq!(ids(&items), ["a", "c", "b"]);
    }

    #[test]
    fn same_id_but_other_kind_is_kept() {
        let mut items = vec![playlist("x")];
        let album = Collection::Album(AlbumInfo {
            id: "x".into(),
            title: "Album".into(),
            subtitle: String::new(),
            thumbnail: None,
        });
        push_front(&mut items, album);
        assert_eq!(items.len(), 2);
    }

    #[test]
    fn newer_title_replaces_the_old_one() {
        let mut items = vec![playlist("a")];
        let Collection::Playlist(mut renamed) = playlist("a") else { unreachable!() };
        renamed.title = "Nouveau nom".into();
        push_front(&mut items, Collection::Playlist(renamed));
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].title(), "Nouveau nom");
    }

    #[test]
    fn capped_at_max() {
        let mut items = Vec::new();
        for i in 0..MAX + 5 {
            push_front(&mut items, playlist(&i.to_string()));
        }
        assert_eq!(items.len(), MAX);
        assert_eq!(items[0].id(), (MAX + 4).to_string());
    }

    #[test]
    fn saved_and_reloaded() {
        let dir = std::env::temp_dir().join(format!("my-music-history-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut h = History::load(&dir);
        h.push(playlist("a"));
        h.push(playlist("b"));
        assert_eq!(ids(History::load(&dir).items()), ["b", "a"]);
        h.clear();
        assert!(History::load(&dir).items().is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
