//! Touches média du clavier et contrôles média du système, via `souvlaki` :
//! - Windows : SMTC (overlay du volume, écran de verrouillage) — a besoin du HWND ;
//! - Linux   : MPRIS (contrôles média de GNOME/KDE) ;
//! - macOS   : Centre de contrôle — doit vivre sur le thread principal.

use crate::player::{Command, MediaUpdate};
use crossbeam_channel::{Receiver, Sender};
use souvlaki::{
    MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig,
    SeekDirection,
};
use std::ffi::c_void;
use std::time::Duration;

const DISPLAY_NAME: &str = "My Music";
const DBUS_NAME: &str = "my_music";

/// Sur macOS, les contrôles restent sur le thread principal : l'application
/// appelle [`MediaKeys::poll`] régulièrement. Ailleurs, un thread dédié s'en
/// charge et `poll` ne fait rien.
pub struct MediaKeys {
    #[cfg(target_os = "macos")]
    controls: MediaControls,
    #[cfg(target_os = "macos")]
    rx: Receiver<MediaUpdate>,
}

impl MediaKeys {
    pub fn poll(&mut self) {
        #[cfg(target_os = "macos")]
        while let Ok(update) = self.rx.try_recv() {
            apply(&mut self.controls, &update);
        }
    }
}

/// `on_event` reçoit les demandes de l'OS (ex. afficher la fenêtre).
pub fn start(
    hwnd: Option<*mut c_void>,
    updates: Receiver<MediaUpdate>,
    player: Sender<Command>,
    on_raise: impl Fn() + Send + 'static,
) -> Option<MediaKeys> {
    #[cfg(target_os = "macos")]
    {
        let mut controls = create(hwnd, player, on_raise)?;
        controls.set_playback(MediaPlayback::Stopped).ok();
        Some(MediaKeys { controls, rx: updates })
    }
    #[cfg(not(target_os = "macos"))]
    {
        // Un HWND est un pointeur : on le transporte comme entier vers le thread.
        let hwnd_addr = hwnd.map(|h| h as usize);
        std::thread::Builder::new()
            .name("media-keys".into())
            .spawn(move || {
                let Some(mut controls) = create(hwnd_addr.map(|a| a as *mut c_void), player, on_raise)
                else {
                    return;
                };
                for update in updates.iter() {
                    apply(&mut controls, &update);
                }
            })
            .ok()?;
        Some(MediaKeys {})
    }
}

fn create(
    hwnd: Option<*mut c_void>,
    player: Sender<Command>,
    on_raise: impl Fn() + Send + 'static,
) -> Option<MediaControls> {
    if cfg!(target_os = "windows") && hwnd.is_none() {
        log::warn!("Pas de HWND : touches média désactivées");
        return None;
    }
    let config = PlatformConfig { display_name: DISPLAY_NAME, dbus_name: DBUS_NAME, hwnd };
    let mut controls = match MediaControls::new(config) {
        Ok(c) => c,
        Err(e) => {
            log::warn!("Contrôles média indisponibles : {e:?}");
            return None;
        }
    };
    let attached = controls.attach(move |event| {
        let cmd = match event {
            MediaControlEvent::Play => Command::Play,
            MediaControlEvent::Pause | MediaControlEvent::Stop => Command::Pause,
            MediaControlEvent::Toggle => Command::Toggle,
            MediaControlEvent::Next => Command::Next,
            MediaControlEvent::Previous => Command::Prev,
            MediaControlEvent::Seek(SeekDirection::Forward) => Command::SeekBy(10.0),
            MediaControlEvent::Seek(SeekDirection::Backward) => Command::SeekBy(-10.0),
            MediaControlEvent::SeekBy(SeekDirection::Forward, d) => Command::SeekBy(d.as_secs_f64()),
            MediaControlEvent::SeekBy(SeekDirection::Backward, d) => Command::SeekBy(-d.as_secs_f64()),
            MediaControlEvent::SetPosition(MediaPosition(d)) => Command::Seek(d),
            MediaControlEvent::SetVolume(v) => Command::SetVolume(v as f32),
            MediaControlEvent::Raise => {
                on_raise();
                return;
            }
            MediaControlEvent::Quit => Command::Quit,
            _ => return,
        };
        let _ = player.send(cmd);
    });
    if let Err(e) = attached {
        log::warn!("Contrôles média non attachés : {e:?}");
        return None;
    }
    Some(controls)
}

fn apply(controls: &mut MediaControls, u: &MediaUpdate) {
    if !u.has_track {
        let _ = controls.set_playback(MediaPlayback::Stopped);
        return;
    }
    let _ = controls.set_metadata(MediaMetadata {
        title: Some(&u.title),
        artist: Some(&u.artist),
        album: (!u.album.is_empty()).then_some(u.album.as_str()),
        cover_url: u.cover_url.as_deref(),
        duration: u.duration.filter(|d| *d > Duration::ZERO),
    });
    let progress = Some(MediaPosition(u.position));
    let playback = if u.playing {
        MediaPlayback::Playing { progress }
    } else {
        MediaPlayback::Paused { progress }
    };
    let _ = controls.set_playback(playback);
}
