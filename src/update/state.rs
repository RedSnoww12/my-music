//! Où en sont la vérification et l'installation d'une mise à jour, pour le
//! bandeau du menu de gauche et les réglages.

use super::{Installer, Progress, Relaunch, Update};
use std::sync::Arc;

/// Vérification lancée à la main depuis les réglages.
#[derive(Debug, Clone, PartialEq)]
pub enum CheckStatus {
    Idle,
    Checking,
    UpToDate,
    Failed(String),
}

/// Où en est la mise à jour sur place (bandeau du menu de gauche).
pub enum UpdateStatus {
    Idle,
    Downloading(Arc<Progress>),
    /// Nouvelle version installée : l'app enregistre la session et redémarre.
    Restarting,
    /// Échec : message court, il reste le lien vers la release.
    Failed(String),
}

/// Mise à jour proposée, son installation et la dernière vérification.
pub struct Updates {
    /// Nouvelle version disponible.
    pub available: Option<Update>,
    pub status: UpdateStatus,
    /// État du bouton « Rechercher une mise à jour » des réglages.
    pub check: CheckStatus,
}

impl Default for Updates {
    fn default() -> Self {
        Self { available: None, status: UpdateStatus::Idle, check: CheckStatus::Idle }
    }
}

impl Updates {
    /// Note le début d'une vérification. Renvoie `false` si une autre, lancée
    /// à la main elle aussi, est déjà en cours.
    pub fn start_check(&mut self, manual: bool) -> bool {
        if manual {
            if self.check == CheckStatus::Checking {
                return false;
            }
            self.check = CheckStatus::Checking;
        }
        true
    }

    /// Applique le résultat d'une vérification.
    pub fn finish_check(&mut self, manual: bool, result: Result<Option<Update>, String>) {
        if manual {
            self.check = match &result {
                Ok(Some(_)) => CheckStatus::Idle,
                Ok(None) => CheckStatus::UpToDate,
                Err(e) => CheckStatus::Failed(e.clone()),
            };
        }
        if let Ok(Some(update)) = result {
            log::info!("Nouvelle version disponible : {}", update.version);
            // Pendant un téléchargement ou un redémarrage, on garde la version en cours.
            if matches!(self.status, UpdateStatus::Idle | UpdateStatus::Failed(_)) {
                self.status = UpdateStatus::Idle;
                self.available = Some(update);
            }
        }
    }

    /// Note le début du téléchargement et renvoie de quoi le lancer. `None` si
    /// un autre est en cours ou si cette version ne s'installe pas sur place.
    pub fn start_install(&mut self) -> Option<(Installer, Arc<Progress>)> {
        if matches!(self.status, UpdateStatus::Downloading(_) | UpdateStatus::Restarting) {
            return None;
        }
        let installer = self.available.as_ref().and_then(|u| u.install.clone())?;
        let progress = Arc::new(Progress::default());
        self.status = UpdateStatus::Downloading(progress.clone());
        Some((installer, progress))
    }

    /// Fin du téléchargement suivi par `progress`. Renvoie le programme à
    /// lancer en quittant, si l'installation a réussi.
    pub fn finish_install(
        &mut self,
        progress: &Arc<Progress>,
        result: Result<Relaunch, String>,
    ) -> Option<Relaunch> {
        // Résultat d'un téléchargement annulé entre-temps : ignoré.
        if !matches!(&self.status, UpdateStatus::Downloading(p) if Arc::ptr_eq(p, progress)) {
            return None;
        }
        match result {
            Ok(relaunch) => {
                log::info!("Mise à jour installée, redémarrage");
                self.status = UpdateStatus::Restarting;
                Some(relaunch)
            }
            Err(e) => {
                self.status = UpdateStatus::Failed(e);
                None
            }
        }
    }

    /// Annule le téléchargement en cours.
    pub fn cancel(&mut self) {
        if let UpdateStatus::Downloading(progress) = &self.status {
            progress.cancel();
            self.status = UpdateStatus::Idle;
        }
    }

    /// Ferme le bandeau, en annulant le téléchargement en cours.
    pub fn dismiss(&mut self) {
        self.cancel();
        self.available = None;
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Asset, Format};
    use super::*;

    #[test]
    fn only_one_manual_check_at_a_time() {
        let mut updates = Updates::default();
        // Celle du démarrage ne change rien aux réglages.
        assert!(updates.start_check(false));
        assert_eq!(updates.check, CheckStatus::Idle);
        assert!(updates.start_check(true));
        assert!(!updates.start_check(true));
        updates.finish_check(true, Ok(None));
        assert!(updates.start_check(true));
    }

    #[test]
    fn only_one_install_at_a_time() {
        let asset = Asset { name: String::new(), browser_download_url: String::new() };
        let installer =
            Installer { format: Format::Portable, target: "app".into(), asset, sums_url: String::new() };
        let update = Update { version: "9.0.0".into(), url: String::new(), install: None };
        let mut updates = Updates { available: Some(update.clone()), ..Updates::default() };
        // Lien seul : rien à installer.
        assert!(updates.start_install().is_none());
        assert!(matches!(updates.status, UpdateStatus::Idle));
        updates.available = Some(Update { install: Some(installer.clone()), ..update });
        let (found, progress) = updates.start_install().expect("installation");
        assert_eq!(found, installer);
        assert!(updates.start_install().is_none());
        let relaunch = Relaunch { program: "app".into(), args: Vec::new() };
        assert!(updates.finish_install(&progress, Ok(relaunch)).is_some());
        assert!(matches!(updates.status, UpdateStatus::Restarting));
        assert!(updates.start_install().is_none());
    }
}
