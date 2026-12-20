//! Récupération de l'audio d'un titre.
//!
//! Moteur principal : `yt-dlp` (s'il est installé), qui sait passer les
//! protections actuelles de YouTube (signatures, PO tokens, défis JS via Deno).
//! Il envoie l'audio sur sa sortie standard (`-o -`) : l'adresse du flux est
//! liée à son client, un téléchargement fait par nous est refusé (403).
//!
//! yt-dlp est d'abord lancé avec le client [`FAST_CLIENT`] : les clients
//! choisis par défaut (TV) imposent une attente de 4 à 15 s avant le
//! téléchargement et un défi JS résolu par Deno. En cas d'échec, on relance
//! yt-dlp avec ses clients par défaut, puis avec le compte si YouTube l'exige.
//!
//! Secours : extraction 100 % Rust (`rusty_ytdl`), utilisée si yt-dlp est
//! absent ou désactivé. Elle est souvent bloquée par YouTube (403) fin 2026.
//!
//! Dans les deux cas on choisit un flux audio seul au format MP4/AAC,
//! décodable par symphonia. Le titre est jouable dès ses premières secondes
//! (voir [`buffer`]), puis gardé entier en mémoire (3 à 8 Mo,
//! environ deux fois moins en « Économie de données », voir [`AudioQuality`]).

pub mod buffer;

use anyhow::{Context, Result, anyhow, bail};
use buffer::{AudioBuffer, AudioWriter};
use rusty_ytdl::{
    DownloadOptions, RequestOptions, Video, VideoFormat, VideoOptions, VideoQuality, VideoSearchOptions,
};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

const CHUNK_SIZE: u64 = 1024 * 1024;
/// Format yt-dlp en qualité haute : meilleur flux m4a (AAC ≈ 128 kbit/s, itag 140).
const YTDLP_FORMAT_HIGH: &str = "bestaudio[ext=m4a]/140";
/// Format yt-dlp en économie de données : plus petit flux m4a (HE-AAC
/// ≈ 48 kbit/s, itag 139), sinon le flux 140 si le titre n'a que lui.
const YTDLP_FORMAT_DATA_SAVER: &str = "worstaudio[ext=m4a]/139/140";
/// Client YouTube demandé en premier à yt-dlp : ses flux se téléchargent
/// sans attente imposée ni défi JS (≈ 3,5 s pour démarrer au lieu de ≈ 10 s).
const FAST_CLIENT: &str = "visionos";

/// Qualité du flux audio téléchargé. Le choix vaut pour les titres
/// suivants : le titre en cours n'est pas rechargé.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioQuality {
    /// Meilleur flux audio disponible (comportement historique).
    #[default]
    High,
    /// Plus petit flux audio disponible (≈ 48 à 64 kbit/s) : moins de
    /// données consommées et démarrage plus rapide.
    DataSaver,
}

impl AudioQuality {
    pub const ALL: [Self; 2] = [Self::High, Self::DataSaver];

    /// Nom affiché dans les réglages.
    pub fn label(self) -> &'static str {
        match self {
            Self::High => "Haute",
            Self::DataSaver => "Économie de données",
        }
    }

    /// Sélecteur de format passé à yt-dlp (`-f`).
    fn ytdlp_format(self) -> &'static str {
        match self {
            Self::High => YTDLP_FORMAT_HIGH,
            Self::DataSaver => YTDLP_FORMAT_DATA_SAVER,
        }
    }

    /// Qualité demandée à l'extracteur Rust, parmi les flux audio seuls non webm.
    fn native_quality(self) -> VideoQuality {
        match self {
            Self::High => VideoQuality::HighestAudio,
            Self::DataSaver => VideoQuality::LowestAudio,
        }
    }
}

#[derive(Clone, Default)]
pub struct AudioFetcher {
    pub po_token: Option<String>,
    /// Qualité des prochains titres téléchargés.
    pub quality: AudioQuality,
    pub use_ytdlp: bool,
    /// En-tête Cookie du compte connecté. Transmis à yt-dlp seulement si
    /// YouTube refuse la lecture anonyme (« confirmer que vous n'êtes pas un robot »).
    pub cookies: Option<String>,
}

/// Appelé quand un titre devient jouable avant la fin de son téléchargement,
/// et de nouveau à l'essai suivant si celui-ci échoue en route.
pub type OnPlayable = Arc<dyn Fn(Arc<AudioBuffer>) + Send + Sync>;

impl AudioFetcher {
    /// Télécharge un titre et rend son audio complet.
    pub async fn fetch(&self, video_id: &str, on_playable: &OnPlayable) -> Result<Arc<AudioBuffer>> {
        let ytdlp = if self.use_ytdlp { ytdlp_path() } else { None };
        let Some(ytdlp) = ytdlp else {
            return self.fetch_native(video_id, on_playable).await;
        };
        match self.fetch_with_ytdlp(&ytdlp, video_id, on_playable).await {
            Ok(audio) => Ok(audio),
            Err(e) => {
                log::warn!("yt-dlp a échoué ({e:#}), essai avec l'extracteur Rust");
                self.fetch_native(video_id, on_playable)
                    .await
                    .map_err(|native| anyhow!("{e:#} / extracteur Rust : {native:#}"))
            }
        }
    }

    async fn fetch_with_ytdlp(
        &self,
        exe: &PathBuf,
        video_id: &str,
        on_playable: &OnPlayable,
    ) -> Result<Arc<AudioBuffer>> {
        let run = |client, cookies| run_ytdlp(exe, video_id, self.quality, client, cookies, on_playable);
        let mut err = match run(Some(FAST_CLIENT), None).await {
            Ok(audio) => return Ok(audio),
            Err(e) => e,
        };
        // Si YouTube réclame une session, les clients par défaut la réclameront
        // aussi : on passe directement au compte.
        if !(needs_login(&err) && self.cookies.is_some()) {
            log::info!("client {FAST_CLIENT} refusé ({err:#}), essai avec les clients par défaut");
            err = match run(None, None).await {
                Ok(audio) => return Ok(audio),
                Err(e) => e,
            };
        }
        match &self.cookies {
            Some(cookies) if needs_login(&err) => {
                log::info!("YouTube exige une session, nouvel essai avec le compte");
                let file = CookieFile::write(cookies)?;
                run(None, Some(file)).await
            }
            _ => Err(err),
        }
    }

    async fn fetch_native(&self, video_id: &str, on_playable: &OnPlayable) -> Result<Arc<AudioBuffer>> {
        let filter = |f: &VideoFormat| f.has_audio && !f.has_video && f.mime_type.container != "webm";
        let options = VideoOptions {
            quality: self.quality.native_quality(),
            filter: VideoSearchOptions::Custom(Arc::new(filter)),
            download_options: DownloadOptions { dl_chunk_size: Some(CHUNK_SIZE) },
            request_options: RequestOptions {
                po_token: self.po_token.clone().filter(|t| !t.is_empty()),
                cookies: self.cookies.clone(),
                ..Default::default()
            },
        };
        let video = Video::new_with_options(video_id, &options).context("identifiant invalide")?;
        let stream = video.stream().await.context("flux audio introuvable")?;
        let writer = AudioWriter::new();
        let audio = writer.audio();
        while let Some(chunk) = stream.chunk().await.context("téléchargement interrompu")? {
            if audio.push(&chunk) {
                on_playable(audio.clone());
            }
        }
        if audio.len() == 0 {
            bail!("flux audio vide");
        }
        Ok(writer.finish())
    }
}

// ---------------------------------------------------------------- yt-dlp

pub fn exe_name(base: &str) -> String {
    if cfg!(windows) { format!("{base}.exe") } else { base.to_string() }
}

/// Dossiers où chercher yt-dlp et Deno en plus du PATH : à côté de l'app
/// (version portable), là où l'app les installe, et les emplacements d'installation habituels, car
/// une app lancée depuis le menu ne voit pas toujours le PATH à jour.
fn extra_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(PathBuf::from)) {
        dirs.push(dir);
    }
    dirs.push(crate::paths::tools_dir());
    #[cfg(windows)]
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        dirs.push(PathBuf::from(local).join("Microsoft").join("WinGet").join("Links"));
    }
    #[cfg(not(windows))]
    {
        dirs.push(PathBuf::from("/opt/homebrew/bin"));
        dirs.push(PathBuf::from("/usr/local/bin"));
        if let Some(home) = std::env::var_os("HOME") {
            dirs.push(PathBuf::from(&home).join(".local").join("bin"));
            dirs.push(PathBuf::from(&home).join(".deno").join("bin"));
        }
    }
    dirs
}

/// PATH enrichi transmis à yt-dlp, pour qu'il trouve aussi Deno.
fn child_path() -> std::ffi::OsString {
    let mut all = extra_dirs();
    if let Some(path) = std::env::var_os("PATH") {
        all.extend(std::env::split_paths(&path));
    }
    std::env::join_paths(all).unwrap_or_default()
}

/// Chemin d'un programme, tel que yt-dlp le chercherait.
pub fn find_tool(base: &str) -> Option<PathBuf> {
    let name = exe_name(base);
    std::env::split_paths(&child_path()).map(|dir| dir.join(&name)).find(|p| p.is_file())
}

/// Résultat de la dernière recherche de yt-dlp, `None` si elle est à faire.
static YTDLP: Mutex<Option<Option<PathBuf>>> = Mutex::new(None);

/// Chemin de yt-dlp s'il est installé (résultat mis en cache).
pub fn ytdlp_path() -> Option<PathBuf> {
    let mut found = YTDLP.lock().unwrap_or_else(PoisonError::into_inner);
    found.get_or_insert_with(|| find_tool("yt-dlp")).clone()
}

/// À appeler après une installation : yt-dlp sera cherché à nouveau.
pub fn forget_ytdlp_path() {
    *YTDLP.lock().unwrap_or_else(PoisonError::into_inner) = None;
}

/// Arguments de yt-dlp. `quality` choisit le format ; `client` force le
/// client YouTube (sinon ceux par défaut de yt-dlp) ; `cookies` est le chemin
/// d'un fichier cookies.txt.
fn ytdlp_args(
    video_id: &str,
    quality: AudioQuality,
    client: Option<&str>,
    cookies: Option<&PathBuf>,
) -> Vec<std::ffi::OsString> {
    let mut args: Vec<std::ffi::OsString> =
        ["-f", quality.ytdlp_format(), "-o", "-", "--no-playlist", "--no-part", "--quiet", "--no-warnings"]
            .into_iter()
            .map(Into::into)
            .collect();
    if let Some(client) = client {
        args.push("--extractor-args".into());
        args.push(format!("youtube:player_client={client}").into());
    }
    if let Some(file) = cookies {
        args.push("--cookies".into());
        args.push(file.into());
    }
    args.push(crate::api::watch_url(video_id).into());
    args
}

/// Lance yt-dlp et récupère l'audio sur sa sortie standard, à mesure qu'il
/// arrive. Annuler la tâche
/// arrête yt-dlp et ses enfants, puis efface `cookies`.
async fn run_ytdlp(
    exe: &PathBuf,
    video_id: &str,
    quality: AudioQuality,
    client: Option<&str>,
    cookies: Option<CookieFile>,
    on_playable: &OnPlayable,
) -> Result<Arc<AudioBuffer>> {
    let mut cmd = tokio::process::Command::new(exe);
    let cookie_path = cookies.as_ref().map(|f| &f.0);
    cmd.env("PATH", child_path()).args(ytdlp_args(video_id, quality, client, cookie_path));
    // Gardé ici et non dans `receive` : annuler la tâche interrompt l'audio tout
    // de suite, sans attendre l'arrêt de yt-dlp.
    let writer = AudioWriter::new();
    let (audio, on_playable) = (writer.audio(), on_playable.clone());
    let receive = move |bytes: &[u8]| {
        if audio.push(bytes) {
            on_playable(audio.clone());
        }
    };
    let (status, stderr) = crate::platform::process::stream(&mut cmd, cookies, receive)
        .await
        .context("impossible de lancer yt-dlp")?;
    if !status.success() || writer.audio().len() == 0 {
        bail!("yt-dlp : {}", String::from_utf8_lossy(&stderr).trim());
    }
    Ok(writer.finish())
}

fn needs_login(e: &anyhow::Error) -> bool {
    let msg = format!("{e:#}").to_lowercase();
    ["sign in", "login", "bot", "cookies", "confirm your age"].iter().any(|k| msg.contains(k))
}

/// Fichier cookies.txt temporaire (format Netscape) pour yt-dlp, effacé à la
/// fin. Passer un fichier évite d'exposer les cookies dans la ligne de commande.
struct CookieFile(PathBuf);

impl CookieFile {
    /// Crée le fichier en `0o600` et sans écraser un fichier existant
    /// (`create_new`) : un autre compte ne peut ni le lire ni le préparer à
    /// l'avance sous le même nom.
    fn write(header: &str) -> Result<Self> {
        let content = netscape_cookies(header);
        for _ in 0..8 {
            let path = std::env::temp_dir().join(format!("my-music-{:016x}.txt", rand::random::<u64>()));
            match crate::auth::write_private(&path, content.as_bytes(), true) {
                Ok(()) => return Ok(Self(path)),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(e) => return Err(e).context("fichier cookies temporaire"),
            }
        }
        bail!("fichier cookies temporaire : aucun nom libre")
    }
}

impl Drop for CookieFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn netscape_cookies(header: &str) -> String {
    let mut out = String::from("# Netscape HTTP Cookie File\n");
    for pair in header.split(';') {
        if let Some((name, value)) = pair.trim().split_once('=')
            && !name.is_empty()
        {
            out.push_str(&format!(".youtube.com\tTRUE\t/\tTRUE\t2147483647\t{name}\t{value}\n"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn netscape_format() {
        let s = netscape_cookies("SAPISID=abc; HSID=x=y; ;bad");
        assert!(s.contains(".youtube.com\tTRUE\t/\tTRUE\t2147483647\tSAPISID\tabc\n"));
        assert!(s.contains("\tHSID\tx=y\n"));
        assert_eq!(s.lines().count(), 3);
    }

    #[test]
    fn cookie_file_is_written_then_removed() {
        let file = CookieFile::write("SAPISID=abc").unwrap();
        let path = file.0.clone();
        assert!(std::fs::read_to_string(&path).unwrap().contains("\tSAPISID\tabc\n"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
        }
        drop(file);
        assert!(!path.exists());
    }

    #[test]
    fn ytdlp_args_client_and_cookies() {
        let strs =
            |a: Vec<std::ffi::OsString>| a.into_iter().map(|s| s.into_string().unwrap()).collect::<Vec<_>>();

        let fast = strs(ytdlp_args("abc", AudioQuality::High, Some(FAST_CLIENT), None));
        let i = fast.iter().position(|a| a == "--extractor-args").expect("client forcé");
        assert_eq!(fast[i + 1], "youtube:player_client=visionos");
        assert!(!fast.contains(&"--cookies".to_string()));
        assert_eq!(fast.last().unwrap(), "https://music.youtube.com/watch?v=abc");

        let account = strs(ytdlp_args("abc", AudioQuality::High, None, Some(&PathBuf::from("c.txt"))));
        assert!(!account.contains(&"--extractor-args".to_string()));
        let i = account.iter().position(|a| a == "--cookies").expect("cookies");
        assert_eq!(account[i + 1], "c.txt");
        assert_eq!(account.last().unwrap(), "https://music.youtube.com/watch?v=abc");
    }

    fn format_arg(quality: AudioQuality) -> String {
        let args = ytdlp_args("abc", quality, None, None);
        let i = args.iter().position(|a| a == "-f").expect("-f");
        args[i + 1].clone().into_string().unwrap()
    }

    #[test]
    fn quality_selects_ytdlp_format() {
        assert_eq!(AudioQuality::default(), AudioQuality::High);
        assert_eq!(format_arg(AudioQuality::High), "bestaudio[ext=m4a]/140");
        // Plus petit flux m4a, avec un repli sur le 140 qui existe toujours.
        let saver = format_arg(AudioQuality::DataSaver);
        assert!(saver.starts_with("worstaudio[ext=m4a]"));
        assert!(saver.ends_with("/140"));
    }

    #[test]
    fn quality_selects_native_stream() {
        assert!(matches!(AudioQuality::High.native_quality(), VideoQuality::HighestAudio));
        assert!(matches!(AudioQuality::DataSaver.native_quality(), VideoQuality::LowestAudio));
    }

    #[test]
    fn quality_serde_names() {
        assert_eq!(serde_json::to_string(&AudioQuality::DataSaver).unwrap(), "\"data_saver\"");
        assert_eq!(serde_json::from_str::<AudioQuality>("\"high\"").unwrap(), AudioQuality::High);
    }

    fn ignore_playable() -> OnPlayable {
        Arc::new(|_| ())
    }

    /// Économie de données sur un vrai titre : le flux est plus petit et
    /// reste décodable. `cargo test real_data_saver -- --ignored --nocapture`
    #[tokio::test]
    #[ignore]
    async fn real_data_saver() {
        let exe = ytdlp_path().expect("yt-dlp absent");
        let mut sizes = Vec::new();
        for quality in AudioQuality::ALL {
            let data = run_ytdlp(&exe, "sOS9aOIXPEk", quality, Some(FAST_CLIENT), None, &ignore_playable())
                .await
                .expect("yt-dlp");
            let dec = buffer::open(&data).expect("décodage").0;
            let rate = rodio::Source::sample_rate(&dec);
            let samples = dec.count();
            println!("{quality:?} : {} octets, {rate} Hz, {samples} échantillons", data.len());
            assert!(samples > 0);
            sizes.push(data.len());
        }
        assert!(sizes[1] < sizes[0], "le flux économique doit être plus petit");
    }

    /// Test réseau réel : `cargo test real_fetch -- --ignored --nocapture`
    #[tokio::test]
    #[ignore]
    async fn real_fetch_and_decode() {
        use rodio::Source;
        let fetcher = AudioFetcher { use_ytdlp: true, ..Default::default() };
        println!("yt-dlp : {:?}", ytdlp_path());
        let t = std::time::Instant::now();
        let on_playable: OnPlayable =
            Arc::new(move |audio| println!("jouable : {} octets en {:?}", audio.len(), t.elapsed()));
        let data = fetcher.fetch("sOS9aOIXPEk", &on_playable).await.expect("téléchargement");
        println!("{} octets en {:?}", data.len(), t.elapsed());
        let dec = buffer::open(&data).expect("décodage").0;
        println!("durée : {:?}", dec.total_duration());

        // Compare le client rapide aux clients par défaut de yt-dlp.
        let exe = ytdlp_path().expect("yt-dlp absent");
        for client in [Some(FAST_CLIENT), None] {
            let t = std::time::Instant::now();
            let r =
                run_ytdlp(&exe, "sOS9aOIXPEk", AudioQuality::High, client, None, &ignore_playable()).await;
            let ok = r.map(|d| buffer::open(&d).is_ok()).map_err(|e| format!("{e:#}"));
            println!("client {:?} : décodable {ok:?} en {:?}", client.unwrap_or("par défaut"), t.elapsed());
        }
    }

    /// Test réel avec le compte : lit `cookie.txt` à la racine du projet
    /// (jamais affiché). `cargo test real_account -- --ignored --nocapture`
    #[tokio::test]
    #[ignore]
    async fn real_account() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/cookie.txt");
        let raw = std::fs::read_to_string(path).expect("cookie.txt absent");
        let cookie = crate::auth::normalize_cookie_input(&raw).expect("cookie invalide");

        match crate::api::detect_session(&cookie).await {
            Ok(s) => println!(
                "SESSION : connecté {:?}, compte de marque {}",
                s.logged_in,
                if s.page_id.is_some() { "oui" } else { "non" }
            ),
            Err(e) => println!("COMPTE DE MARQUE : échec ({e:#})"),
        }
        let api = crate::api::Api::connect(&cookie).await;
        match &api {
            Ok(_) => println!("CONNEXION : ok"),
            Err(e) => println!("CONNEXION : échec ({e:#})"),
        }
        if let Ok(api) = &api {
            match api.library_playlists().await {
                Ok(p) => println!("PLAYLISTS : {} trouvées", p.len()),
                Err(e) => println!("PLAYLISTS : échec ({e:#})"),
            }
            match api.liked_tracks(|_| {}).await {
                Ok(t) => println!("TITRES AIMÉS : {}", t.len()),
                Err(e) => println!("TITRES AIMÉS : échec ({e:#})"),
            }
            match api.library_artists().await {
                Ok(a) => println!("ARTISTES SUIVIS : {}", a.len()),
                Err(e) => println!("ARTISTES SUIVIS : échec ({e:#})"),
            }
            match api.search("daft punk").await {
                Ok(r) => {
                    println!("RECHERCHE : {} titres, {} artistes", r.songs.len(), r.artists.len());
                    if let Some(a) = r.artists.first() {
                        match api.artist(&a.id).await {
                            Ok((info, page)) => println!(
                                "ARTISTE « {} » ({}) : {} titres, {} albums, {} singles",
                                info.name,
                                info.subtitle,
                                page.tracks.len(),
                                page.albums.len(),
                                page.singles.len()
                            ),
                            Err(e) => println!("ARTISTE : échec ({e:#})"),
                        }
                    }
                }
                Err(e) => println!("RECHERCHE : échec ({e:#})"),
            }
        }

        // Force le passage par les cookies pour vérifier ce chemin aussi.
        let exe = ytdlp_path().expect("yt-dlp absent");
        let file = CookieFile::write(&cookie).expect("fichier cookies");
        match run_ytdlp(&exe, "sOS9aOIXPEk", AudioQuality::High, None, Some(file), &ignore_playable()).await {
            Ok(data) => {
                let ok = buffer::open(&data).is_ok();
                println!("AUDIO (compte) : {} octets, décodable : {ok}", data.len());
            }
            // Pas de `{e:#}` : la sortie d'erreur de yt-dlp ne contient pas les cookies,
            // mais on reste prudent et on n'affiche que la dernière ligne.
            Err(e) => println!("AUDIO (compte) : échec ({})", format!("{e:#}").lines().last().unwrap_or("")),
        }
    }
}
