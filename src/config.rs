//! Réglages persistants (JSON dans le dossier de données).

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

use crate::player::queue::Repeat;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Volume de 0.0 à 1.0.
    pub volume: f32,
    /// Ajouter automatiquement des titres similaires quand la file se termine.
    pub radio: bool,
    pub shuffle: bool,
    pub repeat: Repeat,
    /// PO token optionnel transmis à l'extracteur audio si YouTube l'exige.
    pub po_token: String,
    /// Utiliser `yt-dlp` (s'il est installé) comme moteur audio principal.
    pub use_ytdlp: bool,
    /// Envoyer les écoutes dans l'historique YouTube Music.
    pub send_history: bool,
    /// Vérifier au démarrage si une nouvelle version est publiée sur GitHub.
    pub check_updates: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            volume: 0.7,
            radio: true,
            shuffle: false,
            repeat: Repeat::Off,
            po_token: String::new(),
            use_ytdlp: true,
            send_history: true,
            check_updates: true,
        }
    }
}

impl Config {
    fn path(dir: &Path) -> PathBuf {
        dir.join("config.json")
    }

    pub fn load(dir: &Path) -> Self {
        std::fs::read_to_string(Self::path(dir))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, dir: &Path) {
        match serde_json::to_string_pretty(self) {
            Ok(s) => {
                if let Err(e) = std::fs::write(Self::path(dir), s) {
                    log::warn!("Impossible d'enregistrer la config : {e}");
                }
            }
            Err(e) => log::warn!("Config non sérialisable : {e}"),
        }
    }
}
