//! Moteur audio : installe yt-dlp et Deno à la place de l'utilisateur.
//!
//! Sur clic seulement, les fichiers officiels des deux projets sont téléchargés
//! depuis GitHub, comparés à l'empreinte SHA-256 publiée, essayés, puis rangés
//! dans [`crate::paths::tools_dir`]. Un yt-dlp ou un Deno déjà installé sur
//! l'ordinateur est utilisé tel quel : on n'y touche jamais.
//!
//! YouTube change souvent ses protections : le yt-dlp installé ici est remplacé
//! au démarrage dès qu'une version plus récente existe ([`keep_current`]).

use crate::update::{self, PartFile, Progress};
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// Temps laissé à un programme pour donner sa version. Le premier lancement est
/// long : l'antivirus l'analyse et yt-dlp se décompresse.
const TRY_TIMEOUT: Duration = Duration::from_secs(90);
const DAY: u64 = 24 * 3600;

/// Une seule installation ou mise à jour à la fois.
static BUSY: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    YtDlp,
    Deno,
}

impl Tool {
    const ALL: [Self; 2] = [Self::YtDlp, Self::Deno];

    /// Nom du programme, sans extension.
    pub fn name(self) -> &'static str {
        match self {
            Self::YtDlp => "yt-dlp",
            Self::Deno => "deno",
        }
    }

    fn latest_url(self) -> &'static str {
        match self {
            Self::YtDlp => "https://api.github.com/repos/yt-dlp/yt-dlp/releases/latest",
            Self::Deno => "https://api.github.com/repos/denoland/deno/releases/latest",
        }
    }

    /// Fichier publié pour ce système (`std::env::consts`), `None` s'il n'y en a pas.
    fn asset(self, os: &str, arch: &str) -> Option<&'static str> {
        Some(match (self, os, arch) {
            (Self::YtDlp, "windows", "x86_64") => "yt-dlp.exe",
            (Self::YtDlp, "windows", "aarch64") => "yt-dlp_arm64.exe",
            (Self::YtDlp, "linux", "x86_64") => "yt-dlp_linux",
            (Self::YtDlp, "linux", "aarch64") => "yt-dlp_linux_aarch64",
            (Self::YtDlp, "macos", _) => "yt-dlp_macos",
            (Self::Deno, "windows", "x86_64") => "deno-x86_64-pc-windows-msvc.zip",
            (Self::Deno, "windows", "aarch64") => "deno-aarch64-pc-windows-msvc.zip",
            (Self::Deno, "linux", "x86_64") => "deno-x86_64-unknown-linux-gnu.zip",
            (Self::Deno, "linux", "aarch64") => "deno-aarch64-unknown-linux-gnu.zip",
            (Self::Deno, "macos", "x86_64") => "deno-x86_64-apple-darwin.zip",
            (Self::Deno, "macos", "aarch64") => "deno-aarch64-apple-darwin.zip",
            _ => return None,
        })
    }

    /// Taille approchée du téléchargement, en Mo, annoncée avant le clic.
    fn megabytes(self) -> u32 {
        match self {
            Self::YtDlp if cfg!(windows) => 24,
            Self::YtDlp => 41,
            Self::Deno => 44,
        }
    }

    /// Délai entre deux recherches d'une version plus récente. Deno est gros et
    /// n'a pas besoin d'être du jour.
    fn refresh_after(self) -> u64 {
        match self {
            Self::YtDlp => DAY,
            Self::Deno => 180 * DAY,
        }
    }

    fn path(self, dir: &Path) -> PathBuf {
        dir.join(crate::stream::exe_name(self.name()))
    }
}

// ---------------------------------------------------------------------------
// État, pour le bandeau du menu de gauche et les réglages

pub enum Status {
    Idle,
    Downloading(Arc<Progress>),
    /// Échec : message court.
    Failed(String),
}

/// Ce qui manque pour lire la musique, et où en est son installation.
pub struct Engine {
    missing: Vec<Tool>,
    pub status: Status,
    /// Bandeau masqué jusqu'au prochain lancement.
    hidden: bool,
}

impl Default for Engine {
    fn default() -> Self {
        Self { missing: Vec::new(), status: Status::Idle, hidden: false }
    }
}

impl Engine {
    /// Ni yt-dlp ni Deno, quel que soit l'ordinateur qui lance le test.
    #[cfg(test)]
    pub fn nothing_found(status: Status) -> Self {
        Self { missing: Tool::ALL.to_vec(), status, hidden: false }
    }

    /// Cherche les programmes sur l'ordinateur. `wanted` : l'utilisateur se sert
    /// de yt-dlp, sinon rien ne lui est proposé hors des réglages.
    pub fn look(wanted: bool) -> Self {
        let missing =
            Tool::ALL.into_iter().filter(|t| crate::stream::find_tool(t.name()).is_none()).collect();
        Self { missing, hidden: !wanted, ..Self::default() }
    }

    /// Après un échec ou une annulation : un des deux programmes a pu être
    /// installé avant.
    pub fn look_again(&mut self) {
        crate::stream::forget_ytdlp_path();
        self.missing.retain(|t| crate::stream::find_tool(t.name()).is_none());
    }

    /// L'app peut installer ce qui manque.
    pub fn installable(&self) -> bool {
        use std::env::consts::{ARCH, OS};
        !self.missing.is_empty() && self.missing.iter().all(|t| t.asset(OS, ARCH).is_some())
    }

    /// Afficher le bandeau du menu de gauche.
    pub fn banner(&self) -> bool {
        self.installable() && !self.hidden
    }

    /// Programmes à installer, « yt-dlp et Deno ».
    pub fn names(&self) -> String {
        let label = |t: &Tool| match t {
            Tool::YtDlp => "yt-dlp",
            Tool::Deno => "Deno",
        };
        self.missing.iter().map(label).collect::<Vec<_>>().join(" et ")
    }

    pub fn megabytes(&self) -> u32 {
        self.missing.iter().map(|t| t.megabytes()).sum()
    }

    /// Note le début de l'installation ; `None` s'il y en a déjà une.
    pub fn start(&mut self) -> Option<(Vec<Tool>, Arc<Progress>)> {
        if !self.installable() || matches!(self.status, Status::Downloading(_)) {
            return None;
        }
        let progress = Arc::new(Progress::default());
        self.status = Status::Downloading(progress.clone());
        Some((self.missing.clone(), progress))
    }

    /// Fin de l'installation suivie par `progress`. `true` si tout est prêt.
    pub fn finish(&mut self, progress: &Arc<Progress>, result: Result<(), String>) -> bool {
        // Installation annulée entre-temps : son résultat ne compte plus.
        if !matches!(&self.status, Status::Downloading(p) if Arc::ptr_eq(p, progress)) {
            return false;
        }
        match result {
            Ok(()) => {
                self.missing.clear();
                self.status = Status::Idle;
                true
            }
            Err(e) => {
                self.status = Status::Failed(e);
                false
            }
        }
    }

    pub fn cancel(&mut self) {
        if let Status::Downloading(progress) = &self.status {
            progress.cancel();
            self.status = Status::Idle;
        }
    }

    /// Ferme le bandeau, en annulant l'installation en cours.
    pub fn dismiss(&mut self) {
        self.cancel();
        self.hidden = true;
    }
}

// ---------------------------------------------------------------------------
// Installation et mise à jour

/// Version installée par l'app, gardée à côté des programmes.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct Installed {
    version: String,
    /// Dernière recherche d'une version plus récente (secondes Unix).
    checked: u64,
}

type Versions = BTreeMap<String, Installed>;

fn versions_file(dir: &Path) -> PathBuf {
    dir.join("versions.json")
}

fn record(dir: &Path, tool: Tool, version: String) {
    let file = versions_file(dir);
    let mut versions: Versions = crate::paths::read_json(&file).unwrap_or_default();
    versions.insert(tool.name().into(), Installed { version, checked: now() });
    crate::paths::write_json(&file, &versions);
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    size: u64,
    browser_download_url: String,
    /// « sha256:<hex> », calculée par GitHub à la publication.
    digest: Option<String>,
}

/// Fichier à télécharger.
#[derive(Debug, PartialEq)]
struct Download {
    tool: Tool,
    version: String,
    url: String,
    size: u64,
    sha256: String,
}

fn pick(tool: Tool, release: Release, os: &str, arch: &str) -> Result<Download> {
    let name = tool.asset(os, arch).context("système non pris en charge")?;
    let asset = release
        .assets
        .into_iter()
        .find(|a| a.name == name)
        .with_context(|| format!("{name} absent de la dernière version"))?;
    let sha256 = asset
        .digest
        .as_deref()
        .and_then(|d| d.strip_prefix("sha256:"))
        .filter(|h| h.len() == 64)
        .with_context(|| format!("empreinte de {name} absente"))?
        .to_ascii_lowercase();
    Ok(Download {
        tool,
        version: release.tag_name,
        url: asset.browser_download_url,
        size: asset.size,
        sha256,
    })
}

async fn latest(client: &reqwest::Client, tool: Tool) -> Result<Download> {
    let body = client
        .get(tool.latest_url())
        .header("Accept", "application/vnd.github+json")
        .timeout(Duration::from_secs(20))
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .context("GitHub ne répond pas")?
        .bytes()
        .await
        .context("GitHub ne répond pas")?;
    let release = serde_json::from_slice(&body).context("réponse GitHub illisible")?;
    pick(tool, release, std::env::consts::OS, std::env::consts::ARCH)
}

/// Installe `tools` dans le dossier de l'app.
pub async fn install(tools: Vec<Tool>, progress: Arc<Progress>) -> Result<()> {
    let _busy = BUSY.lock().await;
    let dir = crate::paths::tools_dir();
    std::fs::create_dir_all(&dir).with_context(|| format!("{} impossible à créer", dir.display()))?;
    let client = update::client(None)?;
    let mut downloads = Vec::new();
    for tool in tools {
        downloads.push(latest(&client, tool).await?);
    }
    progress.set_total(downloads.iter().map(|d| d.size).sum());
    for download in downloads {
        put(&client, download, &dir, &progress).await?;
    }
    crate::stream::forget_ytdlp_path();
    Ok(())
}

/// Remplace les programmes installés par l'app s'ils sont dépassés. Ceux que
/// l'utilisateur a installés lui-même ne sont pas concernés.
pub async fn keep_current() {
    let _busy = BUSY.lock().await;
    let dir = crate::paths::tools_dir();
    let versions: Versions = crate::paths::read_json(&versions_file(&dir)).unwrap_or_default();
    for tool in Tool::ALL {
        let installed = versions.get(tool.name()).cloned().unwrap_or_default();
        if tool.path(&dir).is_file()
            && due(tool, installed.checked, now())
            && let Err(e) = refresh(tool, &installed, &dir).await
        {
            // L'ancienne version reste en place et sert encore.
            log::warn!("Mise à jour de {} impossible : {e:#}", tool.name());
        }
    }
}

/// Une date dans le futur (horloge reculée) compte comme dépassée.
fn due(tool: Tool, checked: u64, now: u64) -> bool {
    now.checked_sub(checked).is_none_or(|age| age >= tool.refresh_after())
}

async fn refresh(tool: Tool, installed: &Installed, dir: &Path) -> Result<()> {
    let client = update::client(None)?;
    let download = latest(&client, tool).await?;
    if download.version == installed.version {
        record(dir, tool, download.version);
        return Ok(());
    }
    log::info!("Mise à jour de {} : {} → {}", tool.name(), installed.version, download.version);
    put(&client, download, dir, &Progress::default()).await
}

/// Télécharge, vérifie, essaie puis met en place un programme.
async fn put(client: &reqwest::Client, download: Download, dir: &Path, progress: &Progress) -> Result<()> {
    let Download { tool, version, url, sha256, .. } = download;
    // Garde l'extension : Windows ne lance pas n'importe quel fichier.
    let fresh = dir.join(crate::stream::exe_name(&format!("{}-nouveau", tool.name())));
    let program = match tool {
        Tool::YtDlp => update::fetch(client, &url, &sha256, fresh, progress).await?,
        Tool::Deno => {
            let archive = dir.join("deno.zip.part");
            let archive = update::fetch(client, &url, &sha256, archive, progress).await?;
            let entry = crate::stream::exe_name("deno");
            tokio::task::spawn_blocking(move || {
                let out = unzip(&archive, &entry, fresh);
                let _ = std::fs::remove_file(&archive);
                out
            })
            .await
            .context("décompression interrompue")??
        }
    };
    // Supprimé si la suite échoue.
    let part = PartFile::closed(program);
    update::make_executable(part.path())?;
    try_run(part.path()).await.with_context(|| format!("{} ne se lance pas", tool.name()))?;
    if progress.cancelled() {
        bail!("installation annulée");
    }
    replace(part.path(), &tool.path(dir))
        .with_context(|| format!("{} impossible à remplacer", tool.name()))?;
    part.keep();
    log::info!("{} {version} installé", tool.name());
    record(dir, tool, version);
    Ok(())
}

/// Lance `program --version` : un fichier intact peut ne pas convenir au système
/// (bibliothèque trop ancienne, antivirus).
async fn try_run(program: &Path) -> Result<()> {
    let mut cmd = tokio::process::Command::new(program);
    cmd.arg("--version").stdin(std::process::Stdio::null());
    let run = crate::platform::process::stream(&mut cmd, (), |_| ());
    let (status, stderr) = tokio::time::timeout(TRY_TIMEOUT, run).await.context("pas de réponse")??;
    if !status.success() {
        bail!("{status} {}", String::from_utf8_lossy(&stderr).trim());
    }
    Ok(())
}

/// Met `new` à la place de `target`. Windows refuse d'écraser un programme qui
/// tourne (un titre en téléchargement), mais accepte de le renommer.
fn replace(new: &Path, target: &Path) -> std::io::Result<()> {
    let old = target.with_extension("ancien");
    let _ = std::fs::remove_file(&old);
    if std::fs::rename(new, target).is_ok() {
        return Ok(());
    }
    std::fs::rename(target, &old)?;
    if let Err(e) = std::fs::rename(new, target) {
        let _ = std::fs::rename(&old, target);
        return Err(e);
    }
    // Échoue tant qu'il tourne : effacé au remplacement suivant.
    let _ = std::fs::remove_file(&old);
    Ok(())
}

/// Sort le fichier `name` de l'archive de Deno, qui n'en contient qu'un. Lire ce
/// seul cas évite une dépendance pour le format zip complet.
fn unzip(archive: &Path, name: &str, to: PathBuf) -> Result<PathBuf> {
    let mut zip = std::io::BufReader::new(std::fs::File::open(archive).context("archive illisible")?);
    let mut header = [0; 30];
    zip.read_exact(&mut header).context("archive illisible")?;
    let word = |at: usize| u16::from_le_bytes([header[at], header[at + 1]]);
    let (method, name_len, extra_len) = (word(8), word(26), word(28));
    let mut entry = vec![0; usize::from(name_len)];
    zip.read_exact(&mut entry).context("archive illisible")?;
    if !header.starts_with(b"PK\x03\x04") || method != 8 || entry != name.as_bytes() {
        bail!("archive de Deno inattendue");
    }
    std::io::copy(&mut (&mut zip).take(extra_len.into()), &mut std::io::sink())?;
    let part = PartFile::create(to)?;
    // La fin des données est marquée dans le flux lui-même.
    std::io::copy(&mut flate2::bufread::DeflateDecoder::new(zip), &mut part.file())
        .context("décompression impossible")?;
    part.file().sync_all().context("écriture du fichier impossible")?;
    Ok(part.keep())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("my-music-moteur-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn release(name: &str, digest: Option<String>) -> Release {
        let url = format!("https://example.test/{name}");
        Release {
            tag_name: "v1".into(),
            assets: vec![Asset { name: name.into(), size: 5, browser_download_url: url, digest }],
        }
    }

    #[test]
    fn every_published_system_has_both_tools() {
        for (os, arch) in
            [("windows", "x86_64"), ("linux", "x86_64"), ("macos", "x86_64"), ("macos", "aarch64")]
        {
            for tool in Tool::ALL {
                assert!(tool.asset(os, arch).is_some(), "{tool:?} {os} {arch}");
            }
        }
        assert_eq!(Tool::Deno.asset("windows", "x86"), None);
    }

    #[test]
    fn refuses_a_file_without_fingerprint() {
        let pick = |r| pick(Tool::YtDlp, r, "windows", "x86_64");
        let good = pick(release("yt-dlp.exe", Some(format!("sha256:{}", "A".repeat(64))))).unwrap();
        assert_eq!((good.sha256, good.size), ("a".repeat(64), 5));
        assert!(pick(release("yt-dlp.exe", None)).is_err());
        assert!(pick(release("yt-dlp.exe", Some("sha256:abc".into()))).is_err());
        assert!(pick(release("autre.exe", Some(format!("sha256:{}", "a".repeat(64))))).is_err());
    }

    #[test]
    fn looks_for_updates_at_the_right_pace() {
        let now = 1_000 * DAY;
        assert!(!due(Tool::YtDlp, now - 3600, now));
        assert!(due(Tool::YtDlp, now - DAY, now));
        assert!(!due(Tool::Deno, now - 30 * DAY, now));
        assert!(due(Tool::Deno, now - 181 * DAY, now));
        assert!(due(Tool::YtDlp, now + DAY, now), "horloge reculée");
    }

    #[test]
    fn state_follows_the_installation() {
        let mut engine = Engine::nothing_found(Status::Idle);
        assert!(engine.banner());
        assert_eq!(engine.names(), "yt-dlp et Deno");
        let (tools, progress) = engine.start().expect("installation");
        assert_eq!(tools.len(), 2);
        assert!(engine.start().is_none(), "pas deux à la fois");
        assert!(!engine.finish(&progress, Err("hors ligne".into())));
        assert!(matches!(&engine.status, Status::Failed(e) if e == "hors ligne"));

        // Annulée : la réponse qui arrive ensuite est ignorée.
        let (_, progress) = engine.start().expect("nouvel essai");
        engine.dismiss();
        assert!(progress.cancelled() && !engine.banner() && engine.installable());
        assert!(!engine.finish(&progress, Ok(())));
        assert!(engine.installable());

        let (_, progress) = engine.start().expect("depuis les réglages");
        assert!(engine.finish(&progress, Ok(())));
        assert!(!engine.installable());
    }

    #[test]
    fn unzips_the_only_file() {
        let dir = temp("zip");
        let content = b"programme ".repeat(5000);
        let mut deflate = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
        deflate.write_all(&content).unwrap();
        let mut zip = b"PK\x03\x04".to_vec();
        zip.resize(30, 0);
        (zip[8], zip[26], zip[28]) = (8, 8, 3);
        zip.extend(b"deno.exe+++");
        zip.extend(deflate.finish().unwrap());
        zip.extend(b"PK\x01\x02 suite ignoree");
        let archive = dir.join("a.zip");
        std::fs::write(&archive, &zip).unwrap();

        let out = unzip(&archive, "deno.exe", dir.join("deno-nouveau.exe")).unwrap();
        assert_eq!(std::fs::read(out).unwrap(), content);
        assert!(unzip(&archive, "autre.exe", dir.join("autre.exe")).is_err());
        std::fs::write(&archive, &zip[..60]).unwrap();
        assert!(unzip(&archive, "deno.exe", dir.join("coupe.exe")).is_err());
        assert!(!dir.join("coupe.exe").exists(), "rien ne reste d'une archive coupée");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn replaces_the_old_program() {
        let dir = temp("remplacement");
        let (new, target) = (dir.join("new"), dir.join("yt-dlp.exe"));
        for text in ["un", "deux"] {
            std::fs::write(&new, text).unwrap();
            replace(&new, &target).unwrap();
            assert_eq!(std::fs::read_to_string(&target).unwrap(), text);
            assert!(!new.exists());
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Télécharge vraiment les deux programmes (environ 70 Mo) à côté du test,
    /// puis vieillit yt-dlp pour le faire remplacer.
    /// `cargo test real_engine_install -- --ignored --nocapture`
    #[tokio::test]
    #[ignore]
    async fn real_engine_install() {
        let data = std::env::current_exe().unwrap().with_file_name("data");
        std::fs::create_dir_all(&data).unwrap();
        let dir = crate::paths::tools_dir();
        assert!(dir.starts_with(&data));
        let progress = Arc::new(Progress::default());
        install(Tool::ALL.to_vec(), progress.clone()).await.expect("installation");
        assert_eq!(progress.fraction(), Some(1.0));
        assert_eq!(crate::stream::ytdlp_path(), Some(Tool::YtDlp.path(&dir)));
        assert_eq!(crate::stream::find_tool("deno"), Some(Tool::Deno.path(&dir)));

        let old = Installed { version: "ancienne".into(), checked: 0 };
        let file = versions_file(&dir);
        let mut versions: Versions = crate::paths::read_json(&file).unwrap();
        versions.insert("yt-dlp".into(), old);
        crate::paths::write_json(&file, &versions);
        keep_current().await;
        let versions: Versions = crate::paths::read_json(&file).unwrap();
        println!("{versions:?}");
        assert_ne!(versions["yt-dlp"].version, "ancienne");
        let mut files: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|f| f.unwrap().file_name()).collect();
        files.sort();
        println!("{files:?}");
        assert_eq!(files.len(), 3, "aucun fichier temporaire ne reste");
        std::fs::remove_dir_all(&data).unwrap();
    }
}
