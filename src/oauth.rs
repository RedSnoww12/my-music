//! Connexion avec le compte Google : flux OAuth « par code d'appareil »
//! (comme sur une TV).
//!
//! 1. [`start`] demande un code à Google (ex. `ABCD-EFGH`) ;
//! 2. l'utilisateur ouvre l'adresse affichée, entre le code et se connecte chez Google
//!    (mot de passe et validation en 2 étapes ne passent jamais par l'app) ;
//! 3. [`wait_for_token`] interroge Google jusqu'à la validation et renvoie un jeton
//!    limité au scope `youtube`, renouvelable sans intervention.
//!
//! Le client OAuth par défaut est injecté à la compilation (variables
//! `MY_MUSIC_OAUTH_CLIENT_ID` / `MY_MUSIC_OAUTH_CLIENT_SECRET`, secrets de la CI de
//! release). Sans elles, l'utilisateur peut saisir son propre client.
//!
//! ⚠️ Pas encore branché à l'interface (issue #36, bloquée) : Google délivre bien le
//! jeton, mais l'API interne de YouTube Music refuse toutes les requêtes faites avec
//! (HTTP 400 « Request contains an invalid argument »), comme pour ytmusicapi.
//! `real_oauth_library` (`make test-real`) permet de revérifier.
#![allow(dead_code)]

use anyhow::{Result, bail};
use std::time::{Duration, Instant};
use ytmapi_rs::auth::{OAuthToken, OAuthTokenGenerator};

/// Client OAuth Google (type « TV et appareils à saisie limitée »).
#[derive(Clone)]
pub struct OAuthClient {
    pub id: String,
    pub secret: String,
}

impl std::fmt::Debug for OAuthClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "OAuthClient(…)")
    }
}

/// Client fourni à la compilation, s'il y en a un.
pub fn default_client() -> Option<OAuthClient> {
    let id = option_env!("MY_MUSIC_OAUTH_CLIENT_ID")?.trim();
    let secret = option_env!("MY_MUSIC_OAUTH_CLIENT_SECRET")?.trim();
    (!id.is_empty() && !secret.is_empty()).then(|| OAuthClient { id: id.into(), secret: secret.into() })
}

/// Code à afficher à l'utilisateur, et de quoi attendre sa validation.
#[derive(Clone)]
pub struct DeviceCode {
    /// Code à saisir chez Google (ex. `ABCD-EFGH`).
    pub user_code: String,
    /// Adresse à ouvrir (ex. `https://www.google.com/device`).
    pub verification_url: String,
    device_code: ytmapi_rs::auth::oauth::OAuthDeviceCode,
    interval: Duration,
    expires_at: Instant,
}

fn client() -> Result<ytmapi_rs::Client> {
    let inner = reqwest::Client::builder().build()?;
    Ok(ytmapi_rs::Client::new_from_reqwest_client(inner))
}

/// Demande un code d'appareil à Google.
pub async fn start(oauth: &OAuthClient) -> Result<DeviceCode> {
    let generator = OAuthTokenGenerator::new(&client()?, oauth.id.clone())
        .await
        .map_err(|e| anyhow::anyhow!("demande du code à Google : {}", clean(&e.to_string())))?;
    Ok(DeviceCode {
        user_code: generator.user_code,
        verification_url: generator.verification_url,
        device_code: generator.device_code,
        interval: Duration::from_secs(generator.interval.max(1) as u64),
        expires_at: Instant::now() + Duration::from_secs(generator.expires_in as u64),
    })
}

/// Réponse de Google pendant l'attente.
#[derive(Debug, PartialEq)]
enum Poll {
    Pending,
    SlowDown,
    Denied,
    Expired,
    Other,
}

/// Lit l'erreur renvoyée par Google (`{"error": "authorization_pending", ...}`),
/// incluse dans le message d'erreur de ytmapi-rs.
fn classify(msg: &str) -> Poll {
    if msg.contains("authorization_pending") {
        Poll::Pending
    } else if msg.contains("slow_down") {
        Poll::SlowDown
    } else if msg.contains("access_denied") {
        Poll::Denied
    } else if msg.contains("expired_token") {
        Poll::Expired
    } else {
        Poll::Other
    }
}

/// Garde un message d'erreur lisible, sans le corps JSON complet.
fn clean(msg: &str) -> String {
    for key in ["error_description", "error"] {
        if let Some(rest) = msg.split_once(&format!("\"{key}\""))
            && let Some(value) = rest.1.split('"').nth(1)
        {
            return value.to_string();
        }
    }
    msg.chars().take(200).collect()
}

/// Attend que l'utilisateur valide le code chez Google.
pub async fn wait_for_token(oauth: &OAuthClient, code: &DeviceCode) -> Result<OAuthToken> {
    let client = client()?;
    let mut interval = code.interval;
    loop {
        tokio::time::sleep(interval).await;
        if Instant::now() >= code.expires_at {
            bail!("Le code a expiré : recommence.");
        }
        match OAuthToken::from_code(&client, code.device_code.clone(), oauth.id.clone(), oauth.secret.clone())
            .await
        {
            Ok(token) => return Ok(token),
            Err(e) => {
                let msg = e.to_string();
                match classify(&msg) {
                    Poll::Pending => {}
                    Poll::SlowDown => interval += Duration::from_secs(5),
                    Poll::Denied => bail!("Connexion refusée sur la page de Google."),
                    Poll::Expired => bail!("Le code a expiré : recommence."),
                    Poll::Other => bail!("Connexion Google impossible : {}", clean(&msg)),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn google_poll_errors_are_classified() {
        let wrap =
            |e: &str| format!("Response is invalid json - unable to deserialize. <{{\"error\": \"{e}\"}}>");
        assert_eq!(classify(&wrap("authorization_pending")), Poll::Pending);
        assert_eq!(classify(&wrap("slow_down")), Poll::SlowDown);
        assert_eq!(classify(&wrap("access_denied")), Poll::Denied);
        assert_eq!(classify(&wrap("expired_token")), Poll::Expired);
        assert_eq!(classify("timeout"), Poll::Other);
    }

    #[test]
    fn error_message_is_cleaned() {
        let msg = r#"x <{"error": "invalid_client", "error_description": "Unauthorized"}>"#;
        assert_eq!(clean(msg), "Unauthorized");
        assert_eq!(clean(r#"<{"error": "invalid_client"}>"#), "invalid_client");
        assert_eq!(clean("réseau"), "réseau");
    }

    /// Test réel : flux appareil puis bibliothèque, titres aimés et recherche.
    /// Nécessite `MY_MUSIC_OAUTH_CLIENT_ID` / `_SECRET` à la compilation. Le jeton est
    /// gardé dans le fichier indiqué par `MY_MUSIC_TEST_OAUTH_TOKEN` (hors du dépôt)
    /// pour ne pas refaire la connexion à chaque essai.
    #[tokio::test]
    #[ignore]
    async fn real_oauth_library() {
        use futures::StreamExt;
        use ytmapi_rs::common::YoutubeID;
        use ytmapi_rs::query::GetLibraryPlaylistsQuery;

        let oauth = default_client().expect("client OAuth absent à la compilation");
        let saved = std::env::var("MY_MUSIC_TEST_OAUTH_TOKEN").ok().map(std::path::PathBuf::from);
        let token: OAuthToken = match saved.as_ref().and_then(|p| std::fs::read(p).ok()) {
            Some(bytes) => serde_json::from_slice(&bytes).expect("jeton enregistré illisible"),
            None => {
                let code = start(&oauth).await.expect("code d'appareil");
                println!("\n>>> Ouvre {} et entre le code {}\n", code.verification_url, code.user_code);
                let token = wait_for_token(&oauth, &code).await.expect("jeton");
                if let Some(p) = &saved {
                    std::fs::write(p, serde_json::to_vec(&token).unwrap()).unwrap();
                }
                token
            }
        };
        let token = token.refresh(&client().unwrap()).await.expect("renouvellement du jeton");
        println!("Jeton renouvelé");
        let yt = ytmapi_rs::YtMusicBuilder::new_with_client(client().unwrap())
            .with_auth_token(token)
            .build()
            .expect("YtMusic");

        fn show<T>(what: &str, r: ytmapi_rs::Result<Vec<T>>) {
            match r {
                Ok(v) => println!("OK     {what} : {}", v.len()),
                Err(e) => println!("ÉCHEC  {what} : {e}"),
            }
        }
        let mut pages = yt.stream(&GetLibraryPlaylistsQuery).take(1).boxed();
        if let Some(page) = pages.next().await {
            show("playlists de la bibliothèque", page);
        }
        drop(pages);
        show("titres aimés", yt.get_playlist_tracks(ytmapi_rs::common::PlaylistID::from_raw("VLLM")).await);
        show("recherche", yt.search_songs("daft punk").await);
        show("artistes suivis", yt.get_library_artist_subscriptions().await);
    }
}
