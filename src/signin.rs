//! « Se connecter avec Google » : une petite fenêtre web montre la vraie page
//! de Google, puis les cookies de YouTube Music sont remis à l'app.
//!
//! La fenêtre tourne dans un processus à part (l'exe relancé avec un argument) :
//! sa boucle d'événements ne se mélange pas à celle d'eframe, et toute la
//! mémoire du moteur web est rendue dès qu'elle se ferme. Les cookies passent
//! par la sortie standard du processus, jamais par un fichier ni un journal.
//!
//! Windows seulement pour l'instant : ce fichier choisit la version du système,
//! le reste de l'app n'a pas à le connaître.

#[cfg_attr(windows, path = "signin/windows.rs")]
#[cfg_attr(not(windows), path = "signin/unavailable.rs")]
mod imp;

use std::path::Path;

/// Ce système sait ouvrir la fenêtre de connexion.
pub const AVAILABLE: bool = imp::AVAILABLE;

/// Ouvre la fenêtre et attend sa fermeture : les cookies, ou `None` si elle a
/// été fermée avant la fin.
pub async fn sign_in(data_dir: &Path) -> anyhow::Result<Option<String>> {
    imp::sign_in(data_dir).await
}

/// Dans le processus de la fenêtre : la montre, puis renvoie `true` (il n'y a
/// plus qu'à quitter). `false` pour un lancement normal de l'app.
pub fn run_if_requested() -> bool {
    imp::run_if_requested()
}
