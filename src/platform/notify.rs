//! Notification système au changement de titre (réglage, désactivé par défaut) :
//! - Windows : toast (via `notify-rust`) ;
//! - Linux   : `org.freedesktop.Notifications` sur D-Bus (via `zbus`, déjà présent) ;
//! - macOS   : centre de notifications (via `notify-rust`).
//!
//! Un thread dédié reçoit les [`MediaUpdate`] du lecteur ; il ne notifie que si le
//! réglage est actif et que la fenêtre n'est pas au premier plan.

use crate::player::{MediaUpdate, SharedState};
use crossbeam_channel::Receiver;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

const APP_NAME: &str = "My Music";

/// La fenêtre a le focus clavier (mise à jour par l'interface).
static FOREGROUND: AtomicBool = AtomicBool::new(true);

/// À appeler par l'interface quand la fenêtre gagne ou perd le premier plan
/// (focus, cachée dans l'icône système, minimisée).
pub fn set_foreground(foreground: bool) {
    FOREGROUND.store(foreground, Ordering::Relaxed);
}

/// Démarre le thread des notifications.
pub fn start(updates: Receiver<MediaUpdate>, state: SharedState, rt: tokio::runtime::Handle) {
    let spawned = std::thread::Builder::new().name("notify".into()).spawn(move || {
        let mut notifier = Notifier::new(rt);
        let mut last = None;
        for update in updates.iter() {
            if !new_track(&mut last, &update) || FOREGROUND.load(Ordering::Relaxed) {
                continue;
            }
            let enabled = state.lock().map(|s| s.config.notify_track_change).unwrap_or(false);
            if enabled {
                notifier.show(&update);
            }
        }
    });
    if let Err(e) = spawned {
        log::warn!("Notifications indisponibles : {e}");
    }
}

/// `true` si `update` annonce un titre qui joue et qui diffère du dernier vu
/// (mémorisé dans `last`). Un titre restauré en pause au démarrage n'est
/// annoncé qu'au moment où il se met à jouer.
fn new_track(last: &mut Option<(String, String)>, update: &MediaUpdate) -> bool {
    if !update.has_track || !update.playing {
        return false;
    }
    let key = (update.title.clone(), update.artist.clone());
    if last.as_ref() == Some(&key) {
        return false;
    }
    *last = Some(key);
    true
}

struct Notifier {
    rt: tokio::runtime::Handle,
    http: Option<reqwest::Client>,
    cover_path: PathBuf,
    #[cfg(target_os = "linux")]
    dbus: Option<zbus::blocking::Connection>,
    /// Identifiant de la notification précédente : la suivante la remplace.
    #[cfg(target_os = "linux")]
    last_id: u32,
}

impl Notifier {
    fn new(rt: tokio::runtime::Handle) -> Self {
        // Sans cela, macOS attribue la notification au Terminal.
        #[cfg(target_os = "macos")]
        let _ = notify_rust::set_application(&notify_rust::get_bundle_identifier_or_default(APP_NAME));
        Self {
            rt,
            http: reqwest::Client::builder().timeout(Duration::from_secs(5)).build().ok(),
            cover_path: std::env::temp_dir().join("my-music-notification-cover.jpg"),
            #[cfg(target_os = "linux")]
            dbus: None,
            #[cfg(target_os = "linux")]
            last_id: 0,
        }
    }

    fn show(&mut self, u: &MediaUpdate) {
        let cover = u.cover_url.as_deref().and_then(|url| self.download_cover(url));
        if let Err(e) = self.send(&u.title, &body(u), cover.as_deref()) {
            log::warn!("Notification non affichée : {e}");
        }
    }

    /// Télécharge la pochette dans un fichier temporaire (les API natives
    /// n'acceptent qu'un chemin local). `None` en cas d'échec : la notification
    /// part sans image.
    fn download_cover(&self, url: &str) -> Option<PathBuf> {
        let http = self.http.as_ref()?;
        let bytes = self.rt.block_on(async {
            let resp = http.get(url).send().await.ok()?.error_for_status().ok()?;
            resp.bytes().await.ok()
        })?;
        std::fs::write(&self.cover_path, &bytes).ok()?;
        Some(self.cover_path.clone())
    }

    #[cfg(not(target_os = "linux"))]
    fn send(&mut self, summary: &str, body: &str, cover: Option<&Path>) -> Result<(), String> {
        let mut n = notify_rust::Notification::new();
        n.appname(APP_NAME).summary(summary).body(body);
        if let Some(path) = cover.and_then(Path::to_str) {
            n.image_path(path);
        }
        n.show().map(drop).map_err(|e| e.to_string())
    }

    #[cfg(target_os = "linux")]
    fn send(&mut self, summary: &str, body: &str, cover: Option<&Path>) -> Result<(), String> {
        use std::collections::HashMap;
        use zbus::zvariant::Value;

        if self.dbus.is_none() {
            self.dbus = Some(zbus::blocking::Connection::session().map_err(|e| e.to_string())?);
        }
        let Some(conn) = &self.dbus else { return Ok(()) };
        let mut hints: HashMap<&str, Value<'_>> = HashMap::new();
        hints.insert("desktop-entry", Value::from("my-music"));
        hints.insert("category", Value::from("x-gnome.music"));
        let cover = cover.and_then(Path::to_str).unwrap_or_default();
        if !cover.is_empty() {
            hints.insert("image-path", Value::from(cover));
        }
        let actions: &[&str] = &[];
        let reply = conn.call_method(
            Some("org.freedesktop.Notifications"),
            "/org/freedesktop/Notifications",
            Some("org.freedesktop.Notifications"),
            "Notify",
            &(APP_NAME, self.last_id, "", summary, escape_markup(body), actions, hints, -1i32),
        );
        match reply {
            Ok(reply) => {
                self.last_id = reply.body().deserialize().unwrap_or(0);
                Ok(())
            }
            Err(e) => {
                // Connexion peut-être perdue : on en rouvrira une la prochaine fois.
                self.dbus = None;
                Err(e.to_string())
            }
        }
    }
}

/// Corps de la notification : « Artiste — Album » (album omis s'il est inconnu).
fn body(u: &MediaUpdate) -> String {
    match (u.artist.is_empty(), u.album.is_empty()) {
        (_, true) => u.artist.clone(),
        (true, false) => u.album.clone(),
        (false, false) => format!("{} — {}", u.artist, u.album),
    }
}

/// Le corps peut être interprété comme du balisage (spécification freedesktop).
#[cfg(any(target_os = "linux", test))]
fn escape_markup(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn update(title: &str, playing: bool) -> MediaUpdate {
        MediaUpdate {
            video_id: String::new(),
            title: title.into(),
            artist: "Artiste".into(),
            album: String::new(),
            cover_url: None,
            duration: None,
            position: Duration::ZERO,
            playing,
            has_track: true,
        }
    }

    #[test]
    fn announces_each_new_playing_track_once() {
        let mut last = None;
        // Session restaurée en pause : rien tant que le titre ne joue pas.
        assert!(!new_track(&mut last, &update("A", false)));
        assert!(new_track(&mut last, &update("A", true)));
        // Pause, reprise, avance : même titre.
        assert!(!new_track(&mut last, &update("A", false)));
        assert!(!new_track(&mut last, &update("A", true)));
        assert!(new_track(&mut last, &update("B", true)));
        let stopped = MediaUpdate { has_track: false, ..update("", false) };
        assert!(!new_track(&mut last, &stopped));
    }

    #[test]
    fn body_joins_artist_and_album() {
        let mut u = update("T", true);
        assert_eq!(body(&u), "Artiste");
        u.album = "Album".into();
        assert_eq!(body(&u), "Artiste — Album");
        u.artist.clear();
        assert_eq!(body(&u), "Album");
    }

    #[test]
    fn markup_is_escaped() {
        assert_eq!(escape_markup("Tom & <Jerry>"), "Tom &amp; &lt;Jerry&gt;");
    }
}
