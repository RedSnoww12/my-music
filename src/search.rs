//! Recherche : texte du champ, suggestions, résultats et recherches récentes.
//! Les réponses à une recherche ou à un texte déjà remplacés sont ignorées.

use crate::api::SearchResults;
use crate::error::Error;
use crate::search_history::SearchHistory;
use std::path::Path;
use std::time::Instant;

/// Type de résultat affiché dans la recherche.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchFilter {
    All,
    Songs,
    Artists,
    Albums,
    Playlists,
    Videos,
}

pub struct Search {
    pub query: String,
    pub last_query: String,
    pub loading: bool,
    pub results: Option<SearchResults>,
    pub error: Option<String>,
    pub focus_search: bool,
    /// Type de résultat affiché (puces sous le champ).
    pub filter: SearchFilter,
    /// Suggestions affichées sous le champ pendant la frappe.
    pub suggestions: Vec<String>,
    /// Suggestion choisie avec ↑ / ↓.
    pub selected: Option<usize>,
    /// Liste des suggestions ouverte (fermée par Entrée, Échap ou un clic ailleurs).
    pub suggest_open: bool,
    /// Dernière frappe, pour n'interroger YouTube qu'après une pause.
    pub typed_at: Option<Instant>,
    /// Recherches récentes (sous le champ de recherche vide).
    pub history: SearchHistory,
}

impl Search {
    pub fn load(dir: &Path) -> Self {
        Self {
            query: String::new(),
            last_query: String::new(),
            loading: false,
            results: None,
            error: None,
            focus_search: false,
            filter: SearchFilter::All,
            suggestions: Vec::new(),
            selected: None,
            suggest_open: false,
            typed_at: None,
            history: SearchHistory::load(dir),
        }
    }

    /// Note le début de la recherche `query`, dans l'historique si `remember`.
    pub fn start(&mut self, query: &str, remember: bool) {
        self.last_query = query.to_owned();
        self.loading = true;
        self.error = None;
        self.suggest_open = false;
        self.typed_at = None;
        if remember {
            self.history.push(query);
        }
    }

    /// Applique la réponse à la recherche `query`.
    pub fn finish(&mut self, query: &str, result: Result<SearchResults, Error>) {
        if query != self.last_query {
            return;
        }
        self.loading = false;
        match result {
            Ok(r) => {
                self.results = Some(r);
                self.filter = SearchFilter::All;
                self.error = None;
            }
            Err(e) => self.error = Some(e.to_string()),
        }
    }

    /// Applique les suggestions reçues pour le texte `query`.
    pub fn suggest(&mut self, query: &str, result: Result<Vec<String>, Error>) {
        // Réponse pour un texte déjà modifié : une plus récente arrive.
        if query != self.query.trim() {
            return;
        }
        match result {
            Ok(list) => {
                self.suggestions = list;
                self.selected = None;
            }
            // Simple confort : pas de notification si elles échouent.
            Err(e) => log::debug!("Suggestions de recherche : {e}"),
        }
    }

    /// Vide le champ et les résultats (croix, Échap).
    pub fn clear(&mut self) {
        self.query.clear();
        self.last_query.clear();
        self.results = None;
        self.error = None;
        self.loading = false;
        self.suggestions.clear();
        self.suggest_open = false;
    }
}
