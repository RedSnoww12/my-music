//! Récupération de l'audio d'un titre.
//!
//! Moteur principal : `yt-dlp` (s'il est installé), qui sait passer les
//! protections actuelles de YouTube (signatures, PO tokens, défis JS via Deno).
//! Il envoie l'audio sur sa sortie standard (`-o -`) : l'adresse du flux est
//! liée à son client, un téléchargement fait par nous est refusé (403).
//!
//! Secours : extraction 100 % Rust (`rusty_ytdl`), utilisée si yt-dlp est
//! absent ou désactivé. Elle est souvent bloquée par YouTube (403) fin 2026.
//!
//! Dans les deux cas on choisit un flux audio seul au format MP4/AAC,
//! décodable par symphonia, et le titre entier est gardé en mémoire (3 à 8 Mo).

use anyhow::{Context, Result, anyhow, bail};
use rusty_ytdl::{
    DownloadOptions, RequestOptions, Video, VideoFormat, VideoOptions, VideoQuality, VideoSearchOptions,
};
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

const CHUNK_SIZE: u64 = 1024 * 1024;
const YTDLP_FORMAT: &str = "bestaudio[ext=m4a]/140";

#[derive(Clone, Default)]
pub struct AudioFetcher {
    pub po_token: Option<String>,
    pub use_ytdlp: bool,
    /// En-tête Cookie du compte connecté. Transmis à yt-dlp seulement si
    /// YouTube refuse la lecture anonyme (« confirmer que vous n'êtes pas un robot »).
    pub cookies: Option<String>,
}

impl AudioFetcher {
    pub async fn fetch(&self, video_id: &str) -> Result<Vec<u8>> {
        let ytdlp = if self.use_ytdlp { ytdlp_path() } else { None };
        let Some(ytdlp) = ytdlp else {
            return self.fetch_native(video_id).await;
        };
        match self.fetch_with_ytdlp(&ytdlp, video_id).await {
            Ok(bytes) => Ok(bytes),
            Err(e) => {
                log::warn!("yt-dlp a échoué ({e:#}), essai avec l'extracteur Rust");
                self.fetch_native(video_id)
                    .await
                    .map_err(|native| anyhow!("{e:#} / extracteur Rust : {native:#}"))
            }
        }
    }

    async fn fetch_with_ytdlp(&self, exe: &PathBuf, video_id: &str) -> Result<Vec<u8>> {
        match run_ytdlp(exe, video_id, None).await {
            Ok(bytes) => Ok(bytes),
            Err(e) if needs_login(&e) && self.cookies.is_some() => {
                log::info!("YouTube exige une session, nouvel essai avec le compte");
                let file = CookieFile::write(self.cookies.as_deref().unwrap_or_default())?;
                run_ytdlp(exe, video_id, Some(&file.0)).await
            }
            Err(e) => Err(e),
        }
    }

    async fn fetch_native(&self, video_id: &str) -> Result<Vec<u8>> {
        let filter = |f: &VideoFormat| f.has_audio && !f.has_video && f.mime_type.container != "webm";
        let options = VideoOptions {
            quality: VideoQuality::HighestAudio,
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
        let mut data = Vec::with_capacity(stream.content_length());
        while let Some(chunk) = stream.chunk().await.context("téléchargement interrompu")? {
            data.extend_from_slice(&chunk);
        }
        if data.is_empty() {
            bail!("flux audio vide");
        }
        Ok(data)
    }
}

// ---------------------------------------------------------------- yt-dlp

fn exe_name(base: &str) -> String {
    if cfg!(windows) { format!("{base}.exe") } else { base.to_string() }
}

/// Dossiers où chercher yt-dlp et Deno en plus du PATH : à côté de l'app
/// (version portable), et les emplacements d'installation habituels, car
/// une app lancée depuis le menu ne voit pas toujours le PATH à jour.
fn extra_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(PathBuf::from)) {
        dirs.push(dir);
    }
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

/// Chemin de yt-dlp s'il est installé (résultat mis en cache).
pub fn ytdlp_path() -> Option<PathBuf> {
    static FOUND: OnceLock<Option<PathBuf>> = OnceLock::new();
    FOUND
        .get_or_init(|| {
            let name = exe_name("yt-dlp");
            std::env::split_paths(&child_path()).map(|dir| dir.join(&name)).find(|p| p.is_file())
        })
        .clone()
}

/// Lance yt-dlp et récupère l'audio sur sa sortie standard.
async fn run_ytdlp(exe: &PathBuf, video_id: &str, cookies: Option<&PathBuf>) -> Result<Vec<u8>> {
    let url = format!("https://music.youtube.com/watch?v={video_id}");
    let mut cmd = tokio::process::Command::new(exe);
    cmd.env("PATH", child_path()).args([
        "-f",
        YTDLP_FORMAT,
        "-o",
        "-",
        "--no-playlist",
        "--no-part",
        "--quiet",
        "--no-warnings",
    ]);
    if let Some(file) = cookies {
        cmd.arg("--cookies").arg(file);
    }
    cmd.arg(&url).kill_on_drop(true);
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW : pas de console qui s'ouvre
    let out = cmd.output().await.context("impossible de lancer yt-dlp")?;
    if !out.status.success() || out.stdout.is_empty() {
        bail!("yt-dlp : {}", String::from_utf8_lossy(&out.stderr).trim());
    }
    Ok(out.stdout)
}

fn needs_login(e: &anyhow::Error) -> bool {
    let msg = format!("{e:#}").to_lowercase();
    ["sign in", "login", "bot", "cookies", "confirm your age"].iter().any(|k| msg.contains(k))
}

/// Fichier cookies.txt temporaire (format Netscape) pour yt-dlp, effacé à la
/// fin. Passer un fichier évite d'exposer les cookies dans la ligne de commande.
struct CookieFile(PathBuf);

impl CookieFile {
    fn write(header: &str) -> Result<Self> {
        let path = std::env::temp_dir().join(format!("my-music-{}.txt", rand::random::<u64>()));
        std::fs::write(&path, netscape_cookies(header)).context("fichier cookies temporaire")?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
        }
        Ok(Self(path))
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

    /// Test réseau réel : `cargo test real_fetch -- --ignored --nocapture`
    #[tokio::test]
    #[ignore]
    async fn real_fetch_and_decode() {
        use rodio::Source;
        let fetcher = AudioFetcher { use_ytdlp: true, ..Default::default() };
        println!("yt-dlp : {:?}", ytdlp_path());
        let t = std::time::Instant::now();
        let data = fetcher.fetch("sOS9aOIXPEk").await.expect("téléchargement");
        println!("{} octets en {:?}", data.len(), t.elapsed());
        let dec = rodio::Decoder::try_from(std::io::Cursor::new(data)).expect("décodage");
        println!("durée : {:?}", dec.total_duration());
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
            match api.liked_tracks().await {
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
        match run_ytdlp(&exe, "sOS9aOIXPEk", Some(&file.0)).await {
            Ok(data) => {
                let ok = rodio::Decoder::try_from(std::io::Cursor::new(data.clone())).is_ok();
                println!("AUDIO (compte) : {} octets, décodable : {ok}", data.len());
            }
            // Pas de `{e:#}` : la sortie d'erreur de yt-dlp ne contient pas les cookies,
            // mais on reste prudent et on n'affiche que la dernière ligne.
            Err(e) => println!("AUDIO (compte) : échec ({})", format!("{e:#}").lines().last().unwrap_or("")),
        }
        drop(file);
    }
}
