//! Linux et macOS : pas encore de fenêtre, on importe les cookies du navigateur.

use anyhow::{Result, bail};
use std::path::Path;

pub const AVAILABLE: bool = false;

pub async fn sign_in(_data_dir: &Path) -> Result<Option<String>> {
    bail!("La connexion avec Google n'existe pas encore sur ce système. Importe tes cookies.");
}

pub fn run_if_requested() -> bool {
    false
}
