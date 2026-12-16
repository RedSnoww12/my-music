//! Titre en cours sur le profil Discord (Rich Presence, réglage désactivé par
//! défaut), via l'IPC local du client Discord : pas de réseau, pas de compte.
//!
//! Un thread dédié reçoit les [`MediaUpdate`] du lecteur. La présence est
//! effacée en fermant la connexion (pause, arrêt, réglage désactivé, sortie de
//! l'app). Si Discord n'est pas lancé, rien ne s'affiche et le thread réessaie
//! tant qu'un titre joue.

use crate::player::{MediaUpdate, SharedState};
use crossbeam_channel::{Receiver, RecvTimeoutError};
use serde_json::{Map, Value, json};
use std::io::{self, Read, Write};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Application « My Music » du portail développeur de Discord : son nom
/// s'affiche dans « Écoute My Music ».
const CLIENT_ID: &str = "1582820753441816679";

/// Opcodes du protocole IPC.
const OP_HANDSHAKE: u32 = 0;
const OP_FRAME: u32 = 1;

/// Longueur maximale des textes d'une activité, en caractères.
const MAX_TEXT: usize = 128;
/// Longueur maximale d'une image (clé ou URL).
const MAX_IMAGE: usize = 256;
/// Délai avant de retenter la connexion, et de relire le réglage.
const RETRY: Duration = Duration::from_secs(5);

/// Démarre le thread de la présence Discord.
pub fn start(updates: Receiver<MediaUpdate>, state: SharedState) {
    let spawned = std::thread::Builder::new().name("discord".into()).spawn(move || {
        // Dernier état reçu, avec l'heure de début du titre (ms Unix).
        let mut current: Option<(MediaUpdate, u64)> = None;
        let mut ipc = None;
        let mut sent = false;
        loop {
            match updates.recv_timeout(RETRY) {
                Ok(update) => {
                    let start = unix_ms().saturating_sub(update.position.as_millis() as u64);
                    current = Some((update, start));
                    sent = false;
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            let enabled = state.lock().map(|s| s.config.discord_presence).unwrap_or(false);
            let wanted = current.as_ref().filter(|_| enabled).and_then(|(u, start)| activity(u, *start));
            let Some(wanted) = wanted else {
                ipc = None;
                sent = false;
                continue;
            };
            if sent {
                continue;
            }
            if ipc.is_none() {
                ipc = connect();
            }
            if let Some(conn) = &mut ipc {
                match conn.set_activity(wanted) {
                    Ok(()) => sent = true,
                    Err(e) => {
                        log::debug!("Présence Discord non envoyée : {e}");
                        ipc = None;
                    }
                }
            }
        }
    });
    if let Err(e) = spawned {
        log::warn!("Présence Discord indisponible : {e}");
    }
}

fn unix_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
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

    fn set_activity(&mut self, activity: Value) -> io::Result<()> {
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

/// Activité « Écoute » à afficher, ou `None` si rien ne joue. `start_ms` est
/// l'heure Unix (ms) à laquelle le titre aurait commencé, pour le temps écoulé.
fn activity(u: &MediaUpdate, start_ms: u64) -> Option<Value> {
    if !u.has_track || !u.playing {
        return None;
    }
    let mut a = Map::new();
    a.insert("type".into(), json!(2));
    a.insert("details".into(), json!(clip(&u.title)));
    if !u.artist.is_empty() {
        a.insert("state".into(), json!(clip(&u.artist)));
    }
    let mut timestamps = json!({ "start": start_ms });
    if let Some(d) = u.duration.filter(|d| !d.is_zero()) {
        timestamps["end"] = json!(start_ms + d.as_millis() as u64);
    }
    a.insert("timestamps".into(), timestamps);
    let mut assets = Map::new();
    if let Some(url) = u.cover_url.as_deref().filter(|url| url.len() <= MAX_IMAGE) {
        assets.insert("large_image".into(), json!(url));
    }
    if !u.album.is_empty() {
        assets.insert("large_text".into(), json!(clip(&u.album)));
    }
    if !assets.is_empty() {
        a.insert("assets".into(), assets.into());
    }
    if !u.video_id.is_empty() {
        let url = format!("https://music.youtube.com/watch?v={}", u.video_id);
        a.insert("buttons".into(), json!([{ "label": "Écouter sur YouTube Music", "url": url }]));
    }
    Some(a.into())
}

fn clip(s: &str) -> String {
    s.chars().take(MAX_TEXT).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let reply = (OP_FRAME, json!({ "cmd": "SET_ACTIVITY", "evt": null }));
        let mut ipc = Ipc::handshake(FakeDiscord::new(&[ready(), reply])).unwrap();
        ipc.set_activity(json!({ "details": "Titre" })).unwrap();
        let (op, frame) = ipc.stream.sent_frames().pop().unwrap();
        assert_eq!(op, OP_FRAME);
        assert_eq!(frame["cmd"], "SET_ACTIVITY");
        assert_eq!(frame["args"]["pid"], std::process::id());
        assert_eq!(frame["args"]["activity"]["details"], "Titre");
        assert!(frame["nonce"].is_string());
    }

    #[test]
    fn activity_rejected_by_discord_is_an_error() {
        let error = (OP_FRAME, json!({ "cmd": "SET_ACTIVITY", "evt": "ERROR", "data": { "code": 4000 } }));
        let mut ipc = Ipc::handshake(FakeDiscord::new(&[ready(), error])).unwrap();
        assert!(ipc.set_activity(json!({ "details": "Titre" })).is_err());
    }

    #[test]
    fn playing_track_is_shown_as_listening() {
        let a = activity(&update(), 1_000_000).unwrap();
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
            artist: String::new(),
            album: String::new(),
            cover_url: None,
            duration: None,
            ..update()
        };
        let a = activity(&u, 1_000).unwrap();
        assert!(a.get("state").is_none());
        assert!(a.get("assets").is_none());
        assert!(a["timestamps"].get("end").is_none());
        assert_eq!(a["timestamps"]["start"], 1_000);
    }

    #[test]
    fn texts_are_cut_to_discord_limits() {
        let long = "é".repeat(200);
        let a = activity(&MediaUpdate { title: long.clone(), artist: long, ..update() }, 0).unwrap();
        assert_eq!(a["details"].as_str().unwrap().chars().count(), 128);
        assert_eq!(a["state"].as_str().unwrap().chars().count(), 128);
    }

    /// Vrai client Discord : la présence s'affiche jusqu'à la fin du test.
    /// `cargo test real_discord -- --ignored`
    #[test]
    #[ignore = "Discord lancé"]
    fn real_discord_accepts_the_activity() {
        let mut ipc = connect().expect("Discord lancé et identifiant accepté");
        ipc.set_activity(activity(&update(), unix_ms()).unwrap()).unwrap();
    }

    #[test]
    fn cover_url_too_long_for_discord_is_left_out() {
        let url = format!("https://lh3.googleusercontent.com/{}", "a".repeat(300));
        let a = activity(&MediaUpdate { cover_url: Some(url), ..update() }, 0).unwrap();
        assert!(a["assets"].get("large_image").is_none());
        assert_eq!(a["assets"]["large_text"], "Album");
    }
}
