//! Tout le code spécifique à un système d'exploitation est ici.

pub mod discord;
pub mod folder;
pub mod icon;
pub mod media_keys;
pub mod notify;
pub mod process;
pub mod tray;

/// Sous Linux (Wayland en particulier), une fenêtre ne peut pas toujours être
/// cachée : on la minimise à la place quand l'utilisateur la ferme.
pub const HIDE_BY_MINIMIZING: bool = cfg!(target_os = "linux");
