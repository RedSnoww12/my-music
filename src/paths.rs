//! Emplacement des données de l'application.
//!
//! Mode portable : si un dossier `data/` existe à côté de l'exécutable,
//! tout y est stocké (pratique sur une clé USB). Sinon on utilise le
//! dossier standard du système :
//! - Windows : `%APPDATA%\my-music`
//! - Linux   : `~/.config/my-music`
//! - macOS   : `~/Library/Application Support/io.github.my-music`

use std::path::{Path, PathBuf};

pub fn data_dir() -> PathBuf {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf));
    let dir = resolve(exe_dir.as_deref(), standard_dir());
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn standard_dir() -> Option<PathBuf> {
    let dir = project_dir("my-music")?;
    // Données de l'ancienne version (« my-youtube ») : on déplace le dossier.
    if !dir.exists() {
        if let Some(old) = project_dir("my-youtube").filter(|d| d.is_dir()) {
            if let Some(parent) = dir.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            if let Err(e) = std::fs::rename(&old, &dir) {
                log::warn!("Migration des données impossible : {e}");
            }
        }
    }
    Some(dir)
}

fn project_dir(name: &str) -> Option<PathBuf> {
    directories::ProjectDirs::from("io.github", "", name).map(|d| d.config_dir().to_path_buf())
}

/// Choisit le dossier : `<exe>/data` s'il existe, sinon le dossier standard,
/// sinon `<exe>/data` en dernier recours.
fn resolve(exe_dir: Option<&Path>, standard: Option<PathBuf>) -> PathBuf {
    if let Some(exe_dir) = exe_dir {
        let portable = exe_dir.join("data");
        if portable.is_dir() {
            return portable;
        }
    }
    standard
        .or_else(|| exe_dir.map(|d| d.join("data")))
        .unwrap_or_else(|| PathBuf::from("data"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portable_dir_wins_when_present() {
        let tmp = std::env::temp_dir().join(format!("myyt-test-{}", std::process::id()));
        std::fs::create_dir_all(tmp.join("data")).unwrap();
        let got = resolve(Some(&tmp), Some(PathBuf::from("/standard")));
        assert_eq!(got, tmp.join("data"));
        std::fs::remove_dir_all(&tmp).unwrap();
    }

    #[test]
    fn standard_dir_used_otherwise() {
        let tmp = std::env::temp_dir().join(format!("myyt-test2-{}", std::process::id()));
        std::fs::create_dir_all(&tmp).unwrap();
        let got = resolve(Some(&tmp), Some(PathBuf::from("/standard")));
        assert_eq!(got, PathBuf::from("/standard"));
        std::fs::remove_dir_all(&tmp).unwrap();
    }
}
