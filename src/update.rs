//! Vérification, au démarrage, qu'une version plus récente est publiée sur GitHub.
//! Une seule requête, aucune donnée sur l'utilisateur, aucune installation
//! automatique : on se contente d'afficher un lien vers la page de la release.

use anyhow::{Context, Result};
use serde::Deserialize;

const LATEST_RELEASE_URL: &str = "https://api.github.com/repos/RedSnoww12/my-music/releases/latest";

/// Version publiée plus récente que celle qui tourne.
#[derive(Debug, Clone, PartialEq)]
pub struct Update {
    /// Ex. « 0.3.0 ».
    pub version: String,
    /// Page de la release sur GitHub.
    pub url: String,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
}

/// Renvoie la dernière version publiée si elle est plus récente que celle-ci.
pub async fn check() -> Result<Option<Update>> {
    let body = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()?
        .get(LATEST_RELEASE_URL)
        // L'API GitHub refuse les requêtes sans User-Agent.
        .header("User-Agent", concat!("my-music/", env!("CARGO_PKG_VERSION")))
        .header("Accept", "application/vnd.github+json")
        .send()
        .await?
        .error_for_status()?
        .bytes()
        .await?;
    let release: Release = serde_json::from_slice(&body).context("réponse GitHub illisible")?;
    Ok(newer_release(release, env!("CARGO_PKG_VERSION")))
}

fn newer_release(release: Release, current: &str) -> Option<Update> {
    if release.draft || release.prerelease {
        return None;
    }
    let latest = parse_version(&release.tag_name)?;
    let current = parse_version(current)?;
    (latest > current).then(|| Update {
        version: release.tag_name.trim_start_matches('v').to_string(),
        url: release.html_url,
    })
}

/// « v1.2.3 » ou « 1.2.3 » → `(1, 2, 3)`. Un suffixe (« -beta ») rend la version
/// illisible : on préfère ne rien proposer que se tromper.
fn parse_version(s: &str) -> Option<(u64, u64, u64)> {
    let mut parts = s.trim().trim_start_matches('v').split('.').map(|p| p.parse::<u64>().ok());
    let version = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some(version)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(tag: &str) -> Release {
        Release {
            tag_name: tag.into(),
            html_url: format!("https://github.com/RedSnoww12/my-music/releases/tag/{tag}"),
            draft: false,
            prerelease: false,
        }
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
        let up = newer_release(release("v0.3.0"), "0.2.0").expect("plus récente");
        assert_eq!(up.version, "0.3.0");
        assert!(up.url.ends_with("/v0.3.0"));
        // Comparaison numérique, pas alphabétique.
        assert!(newer_release(release("v0.10.0"), "0.9.0").is_some());
        assert!(newer_release(release("v0.2.0"), "0.2.0").is_none());
        assert!(newer_release(release("v0.1.0"), "0.2.0").is_none());
    }

    #[test]
    fn ignores_drafts_and_prereleases() {
        assert!(newer_release(Release { prerelease: true, ..release("v9.0.0") }, "0.2.0").is_none());
        assert!(newer_release(Release { draft: true, ..release("v9.0.0") }, "0.2.0").is_none());
    }

    /// Interroge vraiment GitHub. `cargo test real_update_check -- --ignored --nocapture`
    #[tokio::test]
    #[ignore]
    async fn real_update_check() {
        println!("{:?}", check().await.expect("requête GitHub"));
    }
}
