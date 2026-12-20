//! Réglages persistants (JSON dans le dossier de données).

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

use crate::avatar::{Dance, Look};
use crate::player::queue::Repeat;
use crate::stream::AudioQuality;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Position du curseur de volume, de 0.0 à 1.0 (le lecteur en déduit le gain).
    pub volume: f32,
    /// `volume` suit la courbe adaptée à l'oreille. Absent des configs d'avant
    /// cette courbe, où `volume` était directement le gain : voir [`Config::migrate`].
    #[serde(default)]
    volume_curve: bool,
    /// Ajouter automatiquement des titres similaires quand la file se termine.
    pub radio: bool,
    pub shuffle: bool,
    pub repeat: Repeat,
    /// PO token optionnel transmis à l'extracteur audio si YouTube l'exige.
    pub po_token: String,
    /// Utiliser `yt-dlp` (s'il est installé) comme moteur audio principal.
    pub use_ytdlp: bool,
    /// Qualité du flux audio (« Haute » par défaut, y compris pour les
    /// configs enregistrées avant ce réglage).
    pub audio_quality: AudioQuality,
    /// Envoyer les écoutes dans l'historique YouTube Music.
    pub send_history: bool,
    /// Vérifier au démarrage si une nouvelle version est publiée sur GitHub.
    pub check_updates: bool,
    /// Retenir les recherches récentes sur cet ordinateur.
    pub search_history: bool,
    /// Notification système à chaque nouveau titre (fenêtre en arrière-plan).
    pub notify_track_change: bool,
    /// « En lecture » : pochette projetée par un haut-parleur qui suit le son.
    pub hologram: bool,
    /// Avatar danseur, au rythme du titre : seul au coin des pages, et en
    /// scène dans « En lecture » (à la place de l'hologramme).
    pub avatar: bool,
    /// Son apparence, et sa façon de danser.
    pub avatar_look: Look,
    pub avatar_dance: Dance,
    /// Titre en cours sur le profil Discord (Rich Presence).
    pub discord_presence: bool,
    /// Barre latérale repliée aux icônes, même dans une grande fenêtre.
    pub sidebar_collapsed: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            volume: 0.7,
            volume_curve: true,
            radio: true,
            shuffle: false,
            repeat: Repeat::Off,
            po_token: String::new(),
            use_ytdlp: true,
            audio_quality: AudioQuality::High,
            send_history: true,
            check_updates: true,
            search_history: true,
            notify_track_change: false,
            hologram: false,
            avatar: false,
            avatar_look: Look::default(),
            avatar_dance: Dance::default(),
            discord_presence: false,
            sidebar_collapsed: false,
        }
    }
}

impl Config {
    fn path(dir: &Path) -> PathBuf {
        dir.join("config.json")
    }

    pub fn load(dir: &Path) -> Self {
        crate::paths::read_json(&Self::path(dir)).map(Self::migrate).unwrap_or_default()
    }

    /// Convertit une seule fois le volume d'une ancienne config, pour que le
    /// son ne baisse pas d'un coup après la mise à jour.
    fn migrate(mut self) -> Self {
        if !self.volume_curve {
            self.volume = self.volume.clamp(0.0, 1.0).cbrt();
            self.volume_curve = true;
        }
        self
    }

    pub fn save(&self, dir: &Path) {
        crate::paths::write_json(&Self::path(dir), self);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_config_defaults_to_high_quality() {
        // Config enregistrée avant l'ajout du réglage de qualité.
        let old = r#"{ "volume": 0.5, "use_ytdlp": true, "radio": false }"#;
        let cfg: Config = serde_json::from_str(old).unwrap();
        assert_eq!(cfg.audio_quality, AudioQuality::High);
        assert!(!cfg.radio);
        assert!(!cfg.notify_track_change);
        assert!(!cfg.hologram);
        assert!(!cfg.avatar);
        assert_eq!(cfg.avatar_look, Look::default());
        assert!(!cfg.discord_presence);
    }

    #[test]
    fn old_volume_is_converted_once() {
        let load = |json: &str| serde_json::from_str::<Config>(json).unwrap().migrate();
        for old in [0.0, 0.1, 0.7, 1.0_f32] {
            let cfg = load(&format!(r#"{{ "volume": {old} }}"#));
            // Même son qu'avant une fois la courbe (cube) appliquée.
            assert!((cfg.volume.powi(3) - old).abs() < 1e-5);
            let again = load(&serde_json::to_string(&cfg).unwrap());
            assert_eq!(again.volume, cfg.volume);
        }
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("my-music-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn save_replaces_the_file_instead_of_rewriting_it() {
        let dir = temp_dir("config-atomic");
        Config { volume: 0.25, ..Config::default() }.save(&dir);
        // Second nom du même fichier : son contenu changerait si les réglages
        // étaient réécrits sur place, donc perdus en cas de coupure.
        let old = dir.join("old.json");
        std::fs::hard_link(Config::path(&dir), &old).unwrap();
        let before = std::fs::read(&old).unwrap();

        Config { volume: 0.5, ..Config::default() }.save(&dir);

        assert_eq!(std::fs::read(&old).unwrap(), before);
        assert_eq!(Config::load(&dir).volume, 0.5);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn indented_file_from_previous_versions_is_still_read() {
        let dir = temp_dir("config-indented");
        let cfg = Config { volume: 0.25, radio: false, ..Config::default() };
        std::fs::write(Config::path(&dir), serde_json::to_string_pretty(&cfg).unwrap()).unwrap();
        let cfg = Config::load(&dir);
        assert_eq!(cfg.volume, 0.25);
        assert!(!cfg.radio);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn quality_round_trip() {
        let cfg = Config { audio_quality: AudioQuality::DataSaver, ..Config::default() };
        let json = serde_json::to_string(&cfg).unwrap();
        assert!(json.contains(r#""audio_quality":"data_saver""#));
        let back: Config = serde_json::from_str(&json).unwrap();
        assert_eq!(back.audio_quality, AudioQuality::DataSaver);
    }
}
