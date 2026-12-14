//! Recherches récentes, gardées en local uniquement (`searches.json`) et
//! affichées sous le champ de recherche vide.

use std::path::{Path, PathBuf};

/// Nombre de recherches gardées.
pub const MAX: usize = 10;

pub struct SearchHistory {
    items: Vec<String>,
    path: PathBuf,
}

impl SearchHistory {
    pub fn load(dir: &Path) -> Self {
        let path = dir.join("searches.json");
        let mut items: Vec<String> = crate::paths::read_json(&path).unwrap_or_default();
        items.truncate(MAX);
        Self { items, path }
    }

    /// De la plus récente à la plus ancienne.
    pub fn items(&self) -> &[String] {
        &self.items
    }

    /// Place `query` en tête (sans doublon) puis enregistre.
    pub fn push(&mut self, query: &str) {
        if push_front(&mut self.items, query) {
            crate::paths::write_json(&self.path, &self.items);
        }
    }

    /// Oublie une recherche puis enregistre.
    pub fn remove(&mut self, query: &str) {
        let before = self.items.len();
        self.items.retain(|q| q != query);
        if self.items.len() != before {
            crate::paths::write_json(&self.path, &self.items);
        }
    }

    /// Oublie tout (« Effacer l'historique », réglage désactivé, déconnexion).
    pub fn clear(&mut self) {
        self.items.clear();
        let _ = std::fs::remove_file(&self.path);
    }
}

/// Met `query` (sans espaces autour) en tête de `items`, retire son ancienne
/// place (casse ignorée) et garde `MAX` recherches au plus. Renvoie `false`
/// si rien n'a changé.
fn push_front(items: &mut Vec<String>, query: &str) -> bool {
    let query = query.trim();
    if query.is_empty() || items.first().is_some_and(|q| q == query) {
        return false;
    }
    let key = query.to_lowercase();
    items.retain(|q| q.to_lowercase() != key);
    items.insert(0, query.to_owned());
    items.truncate(MAX);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pushed(queries: &[&str]) -> Vec<String> {
        let mut items = Vec::new();
        for q in queries {
            push_front(&mut items, q);
        }
        items
    }

    #[test]
    fn most_recent_first_without_duplicates() {
        assert_eq!(pushed(&["a", "b", "c", "a"]), ["a", "c", "b"]);
    }

    #[test]
    fn duplicates_ignore_case_and_spaces() {
        assert_eq!(pushed(&["Daft Punk", "muse", "  daft punk "]), ["daft punk", "muse"]);
    }

    #[test]
    fn empty_query_is_ignored() {
        let mut items = vec!["a".to_owned()];
        assert!(!push_front(&mut items, "   "));
        assert!(!push_front(&mut items, "a"));
        assert_eq!(items, ["a"]);
    }

    #[test]
    fn capped_at_max() {
        let queries: Vec<String> = (0..MAX + 5).map(|i| i.to_string()).collect();
        let items = pushed(&queries.iter().map(String::as_str).collect::<Vec<_>>());
        assert_eq!(items.len(), MAX);
        assert_eq!(items[0], (MAX + 4).to_string());
        assert_eq!(items[MAX - 1], "5");
    }

    #[test]
    fn saved_removed_and_cleared() {
        let dir = std::env::temp_dir().join(format!("my-music-searches-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut h = SearchHistory::load(&dir);
        h.push("a");
        h.push("b");
        h.push("c");
        assert_eq!(SearchHistory::load(&dir).items(), ["c", "b", "a"]);
        h.remove("b");
        assert_eq!(SearchHistory::load(&dir).items(), ["c", "a"]);
        h.clear();
        assert!(SearchHistory::load(&dir).items().is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
