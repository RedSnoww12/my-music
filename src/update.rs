//! Mises à jour : vérification, au démarrage, qu'une version plus récente est
//! publiée sur GitHub, puis, sur demande de l'utilisateur seulement,
//! téléchargement, vérification (SHA-256) et installation.
//!
//! Formats mis à jour sur place : exe portable et installateur NSIS (Windows),
//! AppImage (Linux). Les autres (.deb, .dmg, build de dev) gardent le simple
//! lien vers la page de la release.
//!
//! Seul l'en-tête `User-Agent: my-music/<version>` est envoyé : aucune donnée
//! sur l'utilisateur.

use anyhow::{Context, Result, bail};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

mod state;
pub use state::{CheckStatus, UpdateStatus, Updates};

const LATEST_RELEASE_URL: &str = "https://api.github.com/repos/RedSnoww12/my-music/releases/latest";
const USER_AGENT: &str = concat!("my-music/", env!("CARGO_PKG_VERSION"));
/// Nom du fichier de sommes joint à chaque release.
const SUMS_NAME: &str = "SHA256SUMS";

/// Version publiée plus récente que celle qui tourne.
#[derive(Debug, Clone, PartialEq)]
pub struct Update {
    /// Ex. « 0.3.0 ».
    pub version: String,
    /// Page de la release sur GitHub.
    pub url: String,
    /// Mise à jour sur place possible (format reconnu, fichier et sommes publiés).
    pub install: Option<Installer>,
}

/// Comment l'app a été installée, donc comment la mettre à jour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// Exe portable Windows : remplacé sur place.
    #[cfg_attr(not(windows), allow(dead_code))]
    Portable,
    /// Installation NSIS (Windows) : on lance le nouvel installateur en silencieux.
    #[cfg_attr(not(windows), allow(dead_code))]
    Setup,
    /// AppImage (Linux) : le fichier pointé par `$APPIMAGE` est remplacé.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    AppImage,
}

/// Fichier à télécharger et emplacement à mettre à jour.
#[derive(Debug, Clone, PartialEq)]
pub struct Installer {
    format: Format,
    /// Exécutable remplacé (portable, AppImage) ou installé (NSIS).
    target: PathBuf,
    asset: Asset,
    sums_url: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<Asset>,
}

/// Renvoie la dernière version publiée si elle est plus récente que celle-ci.
pub async fn check() -> Result<Option<Update>> {
    // Pour tester de bout en bout avec une release de test.
    let url = std::env::var("MY_MUSIC_UPDATE_URL").unwrap_or_else(|_| LATEST_RELEASE_URL.into());
    let body = client(Some(Duration::from_secs(10)))?
        .get(url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await?
        .error_for_status()?
        .bytes()
        .await?;
    let release: Release = serde_json::from_slice(&body).context("réponse GitHub illisible")?;
    Ok(newer_release(release, env!("CARGO_PKG_VERSION"), detect(), std::env::consts::ARCH))
}

pub fn client(timeout: Option<Duration>) -> Result<reqwest::Client> {
    let mut builder = reqwest::Client::builder()
        // L'API GitHub refuse les requêtes sans User-Agent.
        .user_agent(USER_AGENT)
        .connect_timeout(Duration::from_secs(15))
        .read_timeout(Duration::from_secs(30));
    if let Some(timeout) = timeout {
        builder = builder.timeout(timeout);
    }
    Ok(builder.build()?)
}

fn newer_release(
    release: Release,
    current: &str,
    installed: Option<(Format, PathBuf)>,
    arch: &str,
) -> Option<Update> {
    if release.draft || release.prerelease {
        return None;
    }
    let latest = parse_version(&release.tag_name)?;
    let current = parse_version(current)?;
    if latest <= current {
        return None;
    }
    let version = release.tag_name.trim_start_matches('v').to_string();
    let install = installed.and_then(|(format, target)| {
        let name = asset_name(format, &version, arch)?;
        let find = |name: &str| release.assets.iter().find(|a| a.name == name);
        // Sans fichier de sommes (anciennes releases), pas d'installation.
        let sums = find(SUMS_NAME)?;
        Some(Installer {
            format,
            target,
            asset: find(&name)?.clone(),
            sums_url: sums.browser_download_url.clone(),
        })
    });
    Some(Update { version, url: release.html_url, install })
}

/// « v1.2.3 » ou « 1.2.3 » → `(1, 2, 3)`. Un suffixe (« -beta ») rend la version
/// illisible : on préfère ne rien proposer que se tromper.
fn parse_version(s: &str) -> Option<(u64, u64, u64)> {
    let mut parts = s.trim().trim_start_matches('v').split('.').map(|p| p.parse::<u64>().ok());
    let version = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some(version)
}

/// Nom du fichier publié pour ce format et cette architecture
/// (`std::env::consts::ARCH`), tel que le produit la CI de release.
fn asset_name(format: Format, version: &str, arch: &str) -> Option<String> {
    let windows_arch = || match arch {
        "x86_64" => Some("x64"),
        "aarch64" => Some("arm64"),
        "x86" => Some("x86"),
        _ => None,
    };
    Some(match format {
        Format::Portable => format!("my-music_{version}_{}-portable.exe", windows_arch()?),
        Format::Setup => format!("my-music_{version}_{}-setup.exe", windows_arch()?),
        Format::AppImage => match arch {
            "x86_64" | "aarch64" => format!("my-music_{version}_{arch}.AppImage"),
            _ => return None,
        },
    })
}

/// Comment l'app a été installée ; `None` si elle ne sait pas se mettre à jour
/// seule (build de dev, .deb, macOS…).
fn detect() -> Option<(Format, PathBuf)> {
    if cfg!(debug_assertions) {
        return None;
    }
    let exe = std::env::current_exe().ok()?;
    detect_from(exe, std::env::var_os("APPIMAGE"))
}

#[cfg(windows)]
fn detect_from(exe: PathBuf, _appimage: Option<std::ffi::OsString>) -> Option<(Format, PathBuf)> {
    // L'installateur NSIS pose « uninstall.exe » à côté de l'exe.
    let format = if exe.with_file_name("uninstall.exe").is_file() { Format::Setup } else { Format::Portable };
    Some((format, exe))
}

#[cfg(target_os = "linux")]
fn detect_from(_exe: PathBuf, appimage: Option<std::ffi::OsString>) -> Option<(Format, PathBuf)> {
    // Sans `$APPIMAGE` : paquet .deb (droits root) ou build manuel.
    let path = PathBuf::from(appimage?);
    path.is_file().then_some((Format::AppImage, path))
}

#[cfg(not(any(windows, target_os = "linux")))]
fn detect_from(_exe: PathBuf, _appimage: Option<std::ffi::OsString>) -> Option<(Format, PathBuf)> {
    // macOS : sans signature Apple, Gatekeeper bloquerait le .app remplacé.
    None
}

// ---------------------------------------------------------------------------
// Téléchargement et installation

/// Avancement d'un téléchargement, partagé avec l'interface.
#[derive(Default)]
pub struct Progress {
    done: AtomicU64,
    total: AtomicU64,
    cancel: AtomicBool,
}

impl Progress {
    /// Fraction téléchargée (0 à 1), `None` tant que la taille est inconnue.
    pub fn fraction(&self) -> Option<f32> {
        let total = self.total.load(Ordering::Relaxed);
        (total > 0).then(|| (self.done.load(Ordering::Relaxed) as f64 / total as f64).min(1.0) as f32)
    }

    /// Taille totale attendue, en octets.
    pub fn set_total(&self, bytes: u64) {
        self.total.store(bytes, Ordering::Relaxed);
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    pub fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }
}

/// Programme à lancer juste avant de quitter (après l'enregistrement de la session).
#[derive(Debug)]
pub struct Relaunch {
    program: PathBuf,
    args: Vec<&'static str>,
}

impl Relaunch {
    pub fn spawn(&self) -> std::io::Result<()> {
        let mut cmd = std::process::Command::new(&self.program);
        cmd.args(&self.args)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        // Variables posées par le lanceur de l'ancienne AppImage : la nouvelle
        // pose les siennes.
        for var in ["APPIMAGE", "APPDIR", "ARGV0", "OWD"] {
            cmd.env_remove(var);
        }
        cmd.spawn().map(drop)
    }
}

/// Télécharge la nouvelle version, vérifie sa somme SHA-256 puis l'installe.
/// L'exécutable en place n'est touché qu'une fois le nouveau fichier vérifié.
/// Renvoie le programme à lancer en quittant.
pub async fn download_and_install(installer: Installer, progress: Arc<Progress>) -> Result<Relaunch> {
    let file = download(&installer, &progress).await?;
    if progress.cancelled() {
        let _ = std::fs::remove_file(&file);
        bail!("téléchargement annulé");
    }
    install(&installer, file)
}

async fn download(installer: &Installer, progress: &Progress) -> Result<PathBuf> {
    let client = client(None)?;
    let sums = client
        .get(&installer.sums_url)
        .timeout(Duration::from_secs(30))
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .context("téléchargement de SHA256SUMS impossible")?
        .text()
        .await?;
    let name = &installer.asset.name;
    let expected = parse_sums(&sums, name).with_context(|| format!("somme de contrôle de {name} absente"))?;

    // Dans le dossier de la cible, pour que le renommage final reste sur le même disque.
    let dir = match installer.format {
        Format::Setup => std::env::temp_dir(),
        Format::Portable | Format::AppImage => {
            installer.target.parent().context("dossier de l'exécutable introuvable")?.to_path_buf()
        }
    };
    let path = dir.join(format!(".{name}.part"));
    fetch(&client, &installer.asset.browser_download_url, &expected, path, progress).await
}

/// Télécharge `url` dans `path` et vérifie sa somme SHA-256 (`expected`, en
/// hexadécimal minuscule). Rien ne reste sur le disque en cas d'échec. La
/// taille n'est notée dans `progress` que si elle n'y est pas déjà.
pub async fn fetch(
    client: &reqwest::Client,
    url: &str,
    expected: &str,
    path: PathBuf,
    progress: &Progress,
) -> Result<PathBuf> {
    let mut response = client
        .get(url)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .context("téléchargement impossible")?;
    if progress.total.load(Ordering::Relaxed) == 0 {
        progress.set_total(response.content_length().unwrap_or(0));
    }
    let part = PartFile::create(path)?;
    let mut out = std::io::BufWriter::new(part.file());
    let mut hasher = Sha256::new();
    while let Some(chunk) = response.chunk().await.context("téléchargement interrompu")? {
        if progress.cancelled() {
            bail!("téléchargement annulé");
        }
        hasher.update(&chunk);
        out.write_all(&chunk).context("écriture du fichier impossible")?;
        progress.done.fetch_add(chunk.len() as u64, Ordering::Relaxed);
    }
    out.flush().context("écriture du fichier impossible")?;
    drop(out);
    part.file().sync_all().context("écriture du fichier impossible")?;

    let actual = hex(&hasher.finalize());
    if actual != expected {
        bail!("fichier corrompu (somme de contrôle invalide)");
    }
    Ok(part.keep())
}

fn install(installer: &Installer, file: PathBuf) -> Result<Relaunch> {
    let remove_on_error = |e: anyhow::Error| {
        let _ = std::fs::remove_file(&file);
        e
    };
    match installer.format {
        Format::Portable => {
            replace_running_exe(&file).map_err(remove_on_error)?;
            let _ = std::fs::remove_file(&file);
            Ok(Relaunch { program: installer.target.clone(), args: Vec::new() })
        }
        Format::AppImage => {
            make_executable(&file).map_err(remove_on_error)?;
            // Sous Linux, remplacer un fichier en cours d'exécution ne gêne pas le processus.
            std::fs::rename(&file, &installer.target)
                .with_context(|| format!("remplacement de {} impossible", installer.target.display()))
                .map_err(remove_on_error)?;
            Ok(Relaunch { program: installer.target.clone(), args: Vec::new() })
        }
        Format::Setup => {
            let setup = file.with_file_name(&installer.asset.name);
            std::fs::rename(&file, &setup).context("installateur inutilisable").map_err(remove_on_error)?;
            // /S : silencieux (ferme l'app si elle tourne encore) ; /R : relance l'app.
            Ok(Relaunch { program: setup, args: vec!["/S", "/R"] })
        }
    }
}

#[cfg(windows)]
fn replace_running_exe(new: &Path) -> Result<()> {
    self_replace::self_replace(new).context("remplacement de l'exécutable impossible")
}

#[cfg(not(windows))]
fn replace_running_exe(_new: &Path) -> Result<()> {
    bail!("format portable réservé à Windows")
}

#[cfg(unix)]
pub fn make_executable(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).context("chmod impossible")
}

#[cfg(not(unix))]
pub fn make_executable(_path: &Path) -> Result<()> {
    Ok(())
}

/// Fichier en cours de téléchargement, supprimé s'il n'est pas gardé.
pub struct PartFile {
    path: Option<PathBuf>,
    /// Fermé avant la suppression (Windows refuse de supprimer un fichier ouvert).
    file: Option<std::fs::File>,
}

impl PartFile {
    /// Fichier déjà écrit et fermé.
    pub fn closed(path: PathBuf) -> Self {
        Self { path: Some(path), file: None }
    }

    pub fn path(&self) -> &Path {
        self.path.as_deref().expect("chemin présent")
    }

    pub fn create(path: PathBuf) -> Result<Self> {
        let file = std::fs::File::create(&path).with_context(|| {
            format!("pas de droits d'écriture dans {}", path.parent().unwrap_or(&path).display())
        })?;
        Ok(Self { path: Some(path), file: Some(file) })
    }

    pub fn file(&self) -> &std::fs::File {
        self.file.as_ref().expect("fichier ouvert")
    }

    /// Ferme le fichier et le garde.
    pub fn keep(mut self) -> PathBuf {
        self.file = None;
        self.path.take().expect("chemin présent")
    }
}

impl Drop for PartFile {
    fn drop(&mut self) {
        self.file = None;
        if let Some(path) = &self.path {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// Somme attendue pour `name` dans un fichier au format `sha256sum`
/// (« <hex>  <nom> », ou « <hex> *<nom> » en mode binaire). Un éventuel
/// dossier devant le nom est ignoré.
fn parse_sums(text: &str, name: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let (hash, file) = line.trim().split_once(char::is_whitespace)?;
        let file = file.trim_start().trim_start_matches('*');
        let file = file.rsplit(['/', '\\']).next()?;
        let valid = hash.len() == 64 && hash.chars().all(|c| c.is_ascii_hexdigit());
        (file == name && valid).then(|| hash.to_ascii_lowercase())
    })
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asset(name: &str) -> Asset {
        Asset { name: name.into(), browser_download_url: format!("https://example.test/{name}") }
    }

    fn release(tag: &str) -> Release {
        let v = tag.trim_start_matches('v');
        Release {
            tag_name: tag.into(),
            html_url: format!("https://github.com/RedSnoww12/my-music/releases/tag/{tag}"),
            draft: false,
            prerelease: false,
            assets: vec![
                asset(&format!("my-music_{v}_x64-portable.exe")),
                asset(&format!("my-music_{v}_x64-setup.exe")),
                asset(&format!("my-music_{v}_x86_64.AppImage")),
                asset(&format!("my-music_{v}_amd64.deb")),
                asset(SUMS_NAME),
            ],
        }
    }

    fn newer(release: Release, current: &str) -> Option<Update> {
        newer_release(release, current, None, "x86_64")
    }

    #[test]
    fn versions() {
        assert_eq!(parse_version("v0.2.0"), Some((0, 2, 0)));
        assert_eq!(parse_version("1.10.3"), Some((1, 10, 3)));
        assert_eq!(parse_version("v1.0.0-beta"), None);
        assert_eq!(parse_version("1.0"), None);
        assert_eq!(parse_version("1.0.0.1"), None);
    }

    #[test]
    fn only_newer_versions() {
        let up = newer(release("v0.3.0"), "0.2.0").expect("plus récente");
        assert_eq!(up.version, "0.3.0");
        assert!(up.url.ends_with("/v0.3.0"));
        assert!(up.install.is_none(), "pas d'installation sans format détecté");
        // Comparaison numérique, pas alphabétique.
        assert!(newer(release("v0.10.0"), "0.9.0").is_some());
        assert!(newer(release("v0.2.0"), "0.2.0").is_none());
        assert!(newer(release("v0.1.0"), "0.2.0").is_none());
    }

    #[test]
    fn ignores_drafts_and_prereleases() {
        assert!(newer(Release { prerelease: true, ..release("v9.0.0") }, "0.2.0").is_none());
        assert!(newer(Release { draft: true, ..release("v9.0.0") }, "0.2.0").is_none());
    }

    #[test]
    fn asset_names() {
        let cases = [
            (Format::Portable, "x86_64", Some("my-music_1.2.0_x64-portable.exe")),
            (Format::Portable, "aarch64", Some("my-music_1.2.0_arm64-portable.exe")),
            (Format::Setup, "x86_64", Some("my-music_1.2.0_x64-setup.exe")),
            (Format::Setup, "x86", Some("my-music_1.2.0_x86-setup.exe")),
            (Format::AppImage, "x86_64", Some("my-music_1.2.0_x86_64.AppImage")),
            (Format::AppImage, "aarch64", Some("my-music_1.2.0_aarch64.AppImage")),
            (Format::AppImage, "x86", None),
            (Format::Portable, "riscv64", None),
        ];
        for (format, arch, expected) in cases {
            assert_eq!(asset_name(format, "1.2.0", arch).as_deref(), expected, "{format:?} {arch}");
        }
    }

    #[test]
    fn picks_the_installer() {
        let target = PathBuf::from("my-music.exe");
        for (format, name) in [
            (Format::Portable, "my-music_0.3.0_x64-portable.exe"),
            (Format::Setup, "my-music_0.3.0_x64-setup.exe"),
            (Format::AppImage, "my-music_0.3.0_x86_64.AppImage"),
        ] {
            let up = newer_release(release("v0.3.0"), "0.2.0", Some((format, target.clone())), "x86_64")
                .expect("plus récente");
            let install = up.install.expect("installable");
            assert_eq!(install.format, format);
            assert_eq!(install.asset.name, name);
            assert!(install.sums_url.ends_with(SUMS_NAME));
        }
        // Architecture non publiée : seulement le lien.
        let up = newer_release(release("v0.3.0"), "0.2.0", Some((Format::Portable, target)), "aarch64");
        assert!(up.expect("plus récente").install.is_none());
    }

    #[test]
    fn no_install_without_sums() {
        let mut r = release("v0.3.0");
        r.assets.retain(|a| a.name != SUMS_NAME);
        let up = newer_release(r, "0.2.0", Some((Format::Portable, "a.exe".into())), "x86_64");
        assert!(up.expect("plus récente").install.is_none());
    }

    #[test]
    fn sums_file() {
        let a = "a".repeat(64);
        let b = "B".repeat(64);
        let text = format!(
            "{a}  my-music_1.0.0_x64-portable.exe\n\
             {b} *dist/my-music_1.0.0_x86_64.AppImage\r\n\
             1234  my-music_1.0.0_x64-setup.exe\n\
             \n"
        );
        assert_eq!(parse_sums(&text, "my-music_1.0.0_x64-portable.exe"), Some(a));
        assert_eq!(parse_sums(&text, "my-music_1.0.0_x86_64.AppImage"), Some("b".repeat(64)));
        // Somme mal formée ou fichier absent.
        assert_eq!(parse_sums(&text, "my-music_1.0.0_x64-setup.exe"), None);
        assert_eq!(parse_sums(&text, "my-music_1.0.0_amd64.deb"), None);
        assert_eq!(parse_sums(&text, "x64-portable.exe"), None);
    }

    #[test]
    fn hashes_like_sha256sum() {
        assert_eq!(
            hex(&Sha256::digest(b"abc")),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    /// Interroge vraiment GitHub. `cargo test real_update_check -- --ignored --nocapture`
    #[tokio::test]
    #[ignore]
    async fn real_update_check() {
        println!("{:?}", check().await.expect("requête GitHub"));
    }
}
