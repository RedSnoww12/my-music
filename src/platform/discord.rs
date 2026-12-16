//! Titre en cours sur le profil Discord (Rich Presence, réglage désactivé par
//! défaut), via l'IPC local du client Discord : pas de réseau, pas de compte.
//!
//! Un thread dédié reçoit les [`MediaUpdate`] du lecteur. La présence est
//! effacée en fermant la connexion (pause, arrêt, réglage désactivé, sortie de
//! l'app). Si Discord n'est pas lancé, rien ne s'affiche et le thread réessaie
//! tant qu'un titre joue.

use crate::api;
use crate::player::{MediaUpdate, SharedState};
use crossbeam_channel::{Receiver, RecvTimeoutError};
use serde::Serialize;
use serde_json::{Value, json};
use std::io::{self, Read, Write};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Application « My Music » du portail développeur de Discord : son nom
/// s'affiche dans « Écoute My Music ».
const CLIENT_ID: &str = "1582820753441816679";

/// Opcodes du protocole IPC.
const OP_HANDSHAKE: u32 = 0;
const OP_FRAME: u32 = 1;

/// Type d'activité affiché « Écoute ».
const LISTENING: u8 = 2;
/// Longueur maximale des textes d'une activité, en caractères.
const MAX_TEXT: usize = 128;
/// Longueur maximale d'une image (clé ou URL).
const MAX_IMAGE: usize = 256;
/// Délai avant de retenter la connexion, et de relire le réglage.
const RETRY: Duration = Duration::from_secs(5);

/// Démarre le thread de la présence Discord.
pub fn start(updates: Receiver<MediaUpdate>, state: SharedState) {
    let spawned = std::thread::Builder::new().name("discord".into()).spawn(move || {
        let mut latest = None;
        let mut presence = Presence::default();
        loop {
            match updates.recv_timeout(RETRY) {
                Ok(update) => {
                    let start = unix_ms().saturating_sub(update.position.as_millis() as u64);
                    latest = activity(&update, start);
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            let enabled = state.lock().map(|s| s.config.discord_presence).unwrap_or(false);
            presence.show(latest.clone().filter(|_| enabled), connect);
        }
    });
    if let Err(e) = spawned {
        log::warn!("Présence Discord indisponible : {e}");
    }
}

fn unix_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

/// Ce que Discord affiche : la connexion ouverte et l'activité envoyée dessus.
struct Presence<S> {
    shown: Option<(Ipc<S>, Activity)>,
}

impl<S> Default for Presence<S> {
    fn default() -> Self {
        Self { shown: None }
    }
}

impl<S: Read + Write> Presence<S> {
    /// Affiche `wanted`, ou efface la présence en fermant la connexion.
    /// `connect` n'est appelé que s'il n'y a pas de connexion ouverte.
    fn show(&mut self, wanted: Option<Activity>, connect: impl FnOnce() -> Option<Ipc<S>>) {
        let Some(wanted) = wanted else {
            self.shown = None;
            return;
        };
        if self.shown.as_ref().is_some_and(|(_, shown)| *shown == wanted) {
            return;
        }
        let Some(mut ipc) = self.shown.take().map(|(ipc, _)| ipc).or_else(connect) else {
            return;
        };
        match ipc.set_activity(&wanted) {
            Ok(()) => self.shown = Some((ipc, wanted)),
            Err(e) => log::debug!("Présence Discord non envoyée : {e}"),
        }
    }
}

/// Une trame : opcode et longueur (u32 little endian), puis le JSON.
fn encode(op: u32, payload: &Value) -> Vec<u8> {
    let body = payload.to_string();
    let mut bytes = Vec::with_capacity(8 + body.len());
    bytes.extend_from_slice(&op.to_le_bytes());
    bytes.extend_from_slice(&(body.len() as u32).to_le_bytes());
    bytes.extend_from_slice(body.as_bytes());
    bytes
}

fn read_frame(r: &mut impl Read) -> io::Result<(u32, Value)> {
    let mut header = [0; 8];
    r.read_exact(&mut header)?;
    let [o0, o1, o2, o3, l0, l1, l2, l3] = header;
    let mut body = vec![0; u32::from_le_bytes([l0, l1, l2, l3]) as usize];
    r.read_exact(&mut body)?;
    Ok((u32::from_le_bytes([o0, o1, o2, o3]), serde_json::from_slice(&body)?))
}

struct Ipc<S> {
    stream: S,
    nonce: u64,
}

impl<S: Read + Write> Ipc<S> {
    fn handshake(stream: S) -> io::Result<Self> {
        let mut ipc = Self { stream, nonce: 0 };
        ipc.request(OP_HANDSHAKE, &json!({ "v": 1, "client_id": CLIENT_ID }))?;
        Ok(ipc)
    }

    fn set_activity(&mut self, activity: &Activity) -> io::Result<()> {
        self.nonce += 1;
        let payload = json!({
            "cmd": "SET_ACTIVITY",
            "args": { "pid": std::process::id(), "activity": activity },
            "nonce": self.nonce.to_string(),
        });
        self.request(OP_FRAME, &payload)
    }

    /// Envoie une trame et lit la réponse : Discord répond à chacune, et une
    /// réponse jamais lue finirait par bloquer le canal.
    fn request(&mut self, op: u32, payload: &Value) -> io::Result<()> {
        self.stream.write_all(&encode(op, payload))?;
        self.stream.flush()?;
        let (op, reply) = read_frame(&mut self.stream)?;
        if op != OP_FRAME || reply["evt"] == "ERROR" {
            return Err(io::Error::other(format!("refusé par Discord : {reply}")));
        }
        Ok(())
    }
}

/// Ouvre le canal IPC du client Discord lancé, s'il y en a un.
fn connect() -> Option<Ipc<impl Read + Write>> {
    sockets().into_iter().find_map(|path| {
        #[cfg(windows)]
        let stream = std::fs::OpenOptions::new().read(true).write(true).open(path).ok()?;
        #[cfg(unix)]
        let stream = std::os::unix::net::UnixStream::connect(path).ok()?;
        Ipc::handshake(stream).inspect_err(|e| log::debug!("Discord : {e}")).ok()
    })
}

/// Chemins possibles du canal : Discord prend le premier numéro libre.
#[cfg(windows)]
fn sockets() -> Vec<std::path::PathBuf> {
    (0..10).map(|i| format!(r"\\?\pipe\discord-ipc-{i}").into()).collect()
}

/// Chemins possibles du canal : dossier temporaire de la session, y compris
/// celui des paquets Flatpak et Snap de Discord.
#[cfg(unix)]
fn sockets() -> Vec<std::path::PathBuf> {
    let mut dirs: Vec<std::path::PathBuf> = ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"]
        .into_iter()
        .filter_map(std::env::var_os)
        .map(Into::into)
        .collect();
    dirs.push("/tmp".into());
    let mut paths = Vec::new();
    for dir in &dirs {
        for sub in ["", "app/com.discordapp.Discord", "snap.discord"] {
            paths.extend((0..10).map(|i| dir.join(sub).join(format!("discord-ipc-{i}"))));
        }
    }
    paths
}

/// Activité affichée sur le profil, au format de `SET_ACTIVITY`.
#[derive(Serialize, Clone, Debug, PartialEq)]
struct Activity {
    #[serde(rename = "type")]
    kind: u8,
    details: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    state: Option<String>,
    timestamps: Timestamps,
    #[serde(skip_serializing_if = "Option::is_none")]
    assets: Option<Assets>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    buttons: Vec<Button>,
}

/// Heures Unix (ms) : Discord en déduit le temps écoulé et la progression.
#[derive(Serialize, Clone, Debug, PartialEq)]
struct Timestamps {
    start: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    end: Option<u64>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
struct Assets {
    #[serde(skip_serializing_if = "Option::is_none")]
    large_image: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    large_text: Option<String>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
struct Button {
    label: &'static str,
    url: String,
}

/// Activité « Écoute » à afficher, ou `None` si rien ne joue. `start_ms` est
/// l'heure Unix (ms) à laquelle le titre aurait commencé.
fn activity(u: &MediaUpdate, start_ms: u64) -> Option<Activity> {
    if !u.has_track || !u.playing {
        return None;
    }
    let text = |s: &str| (!s.is_empty()).then(|| clip(s));
    let assets = Assets {
        large_image: u.cover_url.clone().filter(|url| url.len() <= MAX_IMAGE),
        large_text: text(&u.album),
    };
    let listen = (!u.video_id.is_empty())
        .then(|| Button { label: "Écouter sur YouTube Music", url: api::watch_url(&u.video_id) });
    Some(Activity {
        kind: LISTENING,
        details: clip(&u.title),
        state: text(&u.artist),
        timestamps: Timestamps {
            start: start_ms,
            end: u.duration.filter(|d| !d.is_zero()).map(|d| start_ms + d.as_millis() as u64),
        },
        assets: (assets.large_image.is_some() || assets.large_text.is_some()).then_some(assets),
        buttons: listen.into_iter().collect(),
    })
}

fn clip(s: &str) -> String {
    s.chars().take(MAX_TEXT).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn update() -> MediaUpdate {
        MediaUpdate {
            video_id: "abc".into(),
            title: "Titre".into(),
            artist: "Artiste".into(),
            album: "Album".into(),
            cover_url: Some("https://lh3.googleusercontent.com/pochette".into()),
            duration: Some(Duration::from_secs(200)),
            position: Duration::ZERO,
            playing: true,
            has_track: true,
        }
    }

    /// L'activité telle que Discord la reçoit.
    fn sent_activity(u: &MediaUpdate, start_ms: u64) -> Value {
        serde_json::to_value(activity(u, start_ms).unwrap()).unwrap()
    }

    /// Faux client Discord : lit ce qu'on lui envoie, répond `replies`.
    struct FakeDiscord {
        replies: io::Cursor<Vec<u8>>,
        sent: Vec<u8>,
    }

    impl FakeDiscord {
        fn new(replies: &[(u32, Value)]) -> Self {
            let bytes = replies.iter().flat_map(|(op, v)| encode(*op, v)).collect();
            Self { replies: io::Cursor::new(bytes), sent: Vec::new() }
        }

        fn sent_frames(&self) -> Vec<(u32, Value)> {
            let mut r = self.sent.as_slice();
            std::iter::from_fn(|| read_frame(&mut r).ok()).collect()
        }
    }

    impl Read for FakeDiscord {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            self.replies.read(buf)
        }
    }

    impl Write for FakeDiscord {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.sent.write(buf)
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    fn ready() -> (u32, Value) {
        (OP_FRAME, json!({ "cmd": "DISPATCH", "evt": "READY" }))
    }

    fn accepted() -> (u32, Value) {
        (OP_FRAME, json!({ "cmd": "SET_ACTIVITY", "evt": null }))
    }

    fn rejected() -> (u32, Value) {
        (OP_FRAME, json!({ "cmd": "SET_ACTIVITY", "evt": "ERROR", "data": { "code": 4000 } }))
    }

    /// Discord lancé, qui accepte toutes les activités envoyées.
    fn discord() -> Option<Ipc<FakeDiscord>> {
        let mut replies = vec![ready()];
        replies.extend(std::iter::repeat_with(accepted).take(10));
        Ipc::handshake(FakeDiscord::new(&replies)).ok()
    }

    /// Activités envoyées sur la connexion en cours.
    fn shown_activities(presence: &Presence<FakeDiscord>) -> Vec<Value> {
        let Some((ipc, _)) = &presence.shown else { return Vec::new() };
        let frames = ipc.stream.sent_frames();
        frames
            .into_iter()
            .filter(|(op, _)| *op == OP_FRAME)
            .map(|(_, f)| f["args"]["activity"].clone())
            .collect()
    }

    #[test]
    fn frame_is_opcode_then_length_little_endian() {
        let bytes = encode(OP_FRAME, &json!({ "a": 1 }));
        assert_eq!(&bytes[..4], &1u32.to_le_bytes());
        assert_eq!(&bytes[4..8], &7u32.to_le_bytes());
        assert_eq!(&bytes[8..], br#"{"a":1}"#);
        assert_eq!(read_frame(&mut bytes.as_slice()).unwrap(), (OP_FRAME, json!({ "a": 1 })));
    }

    #[test]
    fn truncated_frame_is_an_error() {
        let bytes = encode(OP_FRAME, &json!({ "a": 1 }));
        assert!(read_frame(&mut &bytes[..bytes.len() - 1]).is_err());
    }

    #[test]
    fn handshake_sends_the_client_id() {
        let ipc = Ipc::handshake(FakeDiscord::new(&[ready()])).unwrap();
        let sent = ipc.stream.sent_frames();
        assert_eq!(sent, [(OP_HANDSHAKE, json!({ "v": 1, "client_id": CLIENT_ID }))]);
    }

    #[test]
    fn handshake_refused_by_discord_is_an_error() {
        let close = (2, json!({ "code": 4000, "message": "Invalid Client ID" }));
        assert!(Ipc::handshake(FakeDiscord::new(&[close])).is_err());
    }

    #[test]
    fn activity_is_sent_with_the_process_id() {
        let mut ipc = Ipc::handshake(FakeDiscord::new(&[ready(), accepted()])).unwrap();
        ipc.set_activity(&activity(&update(), 0).unwrap()).unwrap();
        let (op, frame) = ipc.stream.sent_frames().pop().unwrap();
        assert_eq!(op, OP_FRAME);
        assert_eq!(frame["cmd"], "SET_ACTIVITY");
        assert_eq!(frame["args"]["pid"], std::process::id());
        assert_eq!(frame["args"]["activity"]["details"], "Titre");
        assert!(frame["nonce"].is_string());
    }

    #[test]
    fn activity_rejected_by_discord_is_an_error() {
        let mut ipc = Ipc::handshake(FakeDiscord::new(&[ready(), rejected()])).unwrap();
        assert!(ipc.set_activity(&activity(&update(), 0).unwrap()).is_err());
    }

    #[test]
    fn same_activity_is_sent_once() {
        let mut presence = Presence::default();
        let a = activity(&update(), 0);
        presence.show(a.clone(), discord);
        presence.show(a, || panic!("connexion déjà ouverte"));
        assert_eq!(shown_activities(&presence).len(), 1);
    }

    #[test]
    fn next_track_reuses_the_connection() {
        let mut presence = Presence::default();
        presence.show(activity(&update(), 0), discord);
        let next = MediaUpdate { title: "Suivant".into(), ..update() };
        presence.show(activity(&next, 0), || panic!("connexion déjà ouverte"));
        let titles: Vec<_> = shown_activities(&presence).iter().map(|a| a["details"].clone()).collect();
        assert_eq!(titles, ["Titre", "Suivant"]);
    }

    #[test]
    fn nothing_to_show_closes_the_connection() {
        let mut presence = Presence::default();
        presence.show(activity(&update(), 0), discord);
        presence.show(None, || panic!("rien à afficher"));
        assert!(presence.shown.is_none(), "Discord efface la présence d'une connexion fermée");
        let connects = Cell::new(0);
        presence.show(activity(&update(), 0), || {
            connects.set(connects.get() + 1);
            discord()
        });
        assert_eq!(connects.get(), 1);
        assert_eq!(shown_activities(&presence).len(), 1);
    }

    #[test]
    fn discord_launched_later_is_reached_on_retry() {
        let mut presence = Presence::default();
        presence.show(activity(&update(), 0), || None);
        assert!(presence.shown.is_none());
        presence.show(activity(&update(), 0), discord);
        assert_eq!(shown_activities(&presence).len(), 1);
    }

    #[test]
    fn rejected_activity_is_retried_on_a_new_connection() {
        let mut presence = Presence::default();
        presence
            .show(activity(&update(), 0), || Ipc::handshake(FakeDiscord::new(&[ready(), rejected()])).ok());
        assert!(presence.shown.is_none());
        presence.show(activity(&update(), 0), discord);
        assert_eq!(shown_activities(&presence).len(), 1);
    }

    /// Vrai client Discord : la présence s'affiche jusqu'à la fin du test.
    /// `cargo test real_discord -- --ignored`
    #[test]
    #[ignore = "Discord lancé"]
    fn real_discord_accepts_the_activity() {
        let mut ipc = connect().expect("Discord lancé et identifiant accepté");
        ipc.set_activity(&activity(&update(), unix_ms()).unwrap()).unwrap();
    }

    #[test]
    fn playing_track_is_shown_as_listening() {
        let a = sent_activity(&update(), 1_000_000);
        assert_eq!(a["type"], 2, "« Écoute »");
        assert_eq!(a["details"], "Titre");
        assert_eq!(a["state"], "Artiste");
        assert_eq!(a["timestamps"]["start"], 1_000_000);
        assert_eq!(a["timestamps"]["end"], 1_200_000);
        assert_eq!(a["assets"]["large_image"], "https://lh3.googleusercontent.com/pochette");
        assert_eq!(a["assets"]["large_text"], "Album");
        assert_eq!(a["buttons"][0]["label"], "Écouter sur YouTube Music");
        assert_eq!(a["buttons"][0]["url"], "https://music.youtube.com/watch?v=abc");
    }

    #[test]
    fn nothing_is_shown_when_paused_or_stopped() {
        assert!(activity(&MediaUpdate { playing: false, ..update() }, 0).is_none());
        assert!(activity(&MediaUpdate { has_track: false, ..update() }, 0).is_none());
    }

    #[test]
    fn unknown_fields_are_left_out() {
        let u = MediaUpdate {
            video_id: String::new(),
            artist: String::new(),
            album: String::new(),
            cover_url: None,
            duration: None,
            ..update()
        };
        let a = sent_activity(&u, 1_000);
        assert!(a.get("state").is_none());
        assert!(a.get("assets").is_none());
        assert!(a.get("buttons").is_none());
        assert!(a["timestamps"].get("end").is_none());
        assert_eq!(a["timestamps"]["start"], 1_000);
    }

    #[test]
    fn texts_are_cut_to_discord_limits() {
        let long = "é".repeat(200);
        let a = sent_activity(&MediaUpdate { title: long.clone(), artist: long, ..update() }, 0);
        assert_eq!(a["details"].as_str().unwrap().chars().count(), 128);
        assert_eq!(a["state"].as_str().unwrap().chars().count(), 128);
    }

    #[test]
    fn cover_url_too_long_for_discord_is_left_out() {
        let url = format!("https://lh3.googleusercontent.com/{}", "a".repeat(300));
        let a = sent_activity(&MediaUpdate { cover_url: Some(url), ..update() }, 0);
        assert!(a["assets"].get("large_image").is_none());
        assert_eq!(a["assets"]["large_text"], "Album");
    }
}
