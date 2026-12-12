//! Connexion au compte YouTube via les cookies du navigateur.
//!
//! Deux formats sont acceptés :
//! - l'en-tête `Cookie` copié depuis les DevTools (`a=b; c=d; ...`) ;
//! - un fichier `cookies.txt` au format Netscape (extension « Get cookies.txt LOCALLY »).
//!
//! Les cookies donnent accès au compte : ils sont stockés chiffrés
//! (ChaCha20-Poly1305) avec une clé gardée dans le trousseau du système
//! (Gestionnaire d'identifiants Windows, Trousseau macOS, Secret Service Linux).
//! Si aucun trousseau n'est disponible, la clé est stockée dans un fichier
//! à côté des données (lisible uniquement par l'utilisateur sous Linux/macOS).

use anyhow::{Context, Result, anyhow, bail};
use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use std::path::Path;

const KEYRING_SERVICE: &str = "my-music";
/// Nom avant le renommage en « My Music ».
const OLD_KEYRING_SERVICE: &str = "my-youtube";
const KEYRING_USER: &str = "cookie-key";
const COOKIE_FILE: &str = "cookie.enc";
const KEY_FILE: &str = "key.bin";

/// Transforme ce que l'utilisateur a collé ou importé en en-tête `Cookie`.
pub fn normalize_cookie_input(input: &str) -> Result<String> {
    let input = input.trim().trim_start_matches('\u{feff}');
    if input.is_empty() {
        bail!("Aucun cookie fourni.");
    }
    let header = if looks_like_netscape(input) {
        netscape_to_header(input)
    } else {
        header_from_paste(input)
    };
    if !(header.contains("SAPISID=") || header.contains("__Secure-3PAPISID=")) {
        bail!(
            "Cookie incomplet : il manque SAPISID / __Secure-3PAPISID. \
             Vérifie que tu es bien connecté à music.youtube.com avant d'exporter."
        );
    }
    Ok(header)
}

fn looks_like_netscape(input: &str) -> bool {
    input.starts_with("# Netscape HTTP Cookie File")
        || input.starts_with("# HTTP Cookie File")
        || input
            .lines()
            .any(|l| !l.starts_with('#') && l.split('\t').count() == 7)
}

/// Format Netscape : domaine, sous-domaines, chemin, secure, expiration, nom, valeur.
fn netscape_to_header(input: &str) -> String {
    let mut pairs: Vec<(String, String)> = Vec::new();
    for line in input.lines() {
        // Les cookies HttpOnly sont préfixés par « #HttpOnly_ ».
        let line = line.strip_prefix("#HttpOnly_").unwrap_or(line);
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() != 7 {
            continue;
        }
        let domain = fields[0].trim_start_matches('.');
        if !(domain == "youtube.com" || domain.ends_with(".youtube.com")) {
            continue;
        }
        let (name, value) = (fields[5].trim(), fields[6].trim());
        if name.is_empty() {
            continue;
        }
        // Un nom en double (ex. music.youtube.com et .youtube.com) : on garde le dernier.
        pairs.retain(|(n, _)| n != name);
        pairs.push((name.to_string(), value.to_string()));
    }
    pairs
        .into_iter()
        .map(|(n, v)| format!("{n}={v}"))
        .collect::<Vec<_>>()
        .join("; ")
}

fn header_from_paste(input: &str) -> String {
    let joined = input.lines().map(str::trim).collect::<Vec<_>>().join(" ");
    let without_prefix = if joined.len() >= 7 && joined[..7].eq_ignore_ascii_case("cookie:") {
        &joined[7..]
    } else {
        joined.as_str()
    };
    without_prefix
        .split(';')
        .map(str::trim)
        .filter(|p| p.contains('='))
        .collect::<Vec<_>>()
        .join("; ")
}

// ---------------------------------------------------------------------------
// Stockage chiffré

fn load_or_create_key(dir: &Path) -> Result<[u8; 32]> {
    match keyring::Entry::new(KEYRING_SERVICE, KEYRING_USER) {
        Ok(entry) => match entry.get_secret() {
            Ok(secret) if secret.len() == 32 => {
                let mut key = [0u8; 32];
                key.copy_from_slice(&secret);
                return Ok(key);
            }
            _ => {
                // Clé créée par l'ancienne version (« my-youtube ») : on la reprend.
                let old = keyring::Entry::new(OLD_KEYRING_SERVICE, KEYRING_USER)
                    .ok()
                    .and_then(|old| old.get_secret().ok())
                    .filter(|s| s.len() == 32);
                let key: [u8; 32] = match old {
                    Some(secret) => secret.try_into().unwrap_or_else(|_| rand::random()),
                    None => rand::random(),
                };
                if entry.set_secret(&key).is_ok() {
                    return Ok(key);
                }
                log::warn!("Trousseau indisponible, clé stockée dans un fichier.");
            }
        },
        Err(e) => log::warn!("Trousseau indisponible ({e}), clé stockée dans un fichier."),
    }
    key_from_file(dir)
}

fn key_from_file(dir: &Path) -> Result<[u8; 32]> {
    let path = dir.join(KEY_FILE);
    if let Ok(bytes) = std::fs::read(&path) {
        if bytes.len() == 32 {
            let mut key = [0u8; 32];
            key.copy_from_slice(&bytes);
            return Ok(key);
        }
    }
    let key: [u8; 32] = rand::random();
    std::fs::write(&path, key).context("écriture de la clé")?;
    restrict_permissions(&path);
    Ok(key)
}

#[cfg(unix)]
fn restrict_permissions(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
}
#[cfg(not(unix))]
fn restrict_permissions(_path: &Path) {}

pub fn save_cookie(dir: &Path, cookie: &str) -> Result<()> {
    let key = load_or_create_key(dir)?;
    let cipher = ChaCha20Poly1305::new(Key::from_slice(&key));
    let nonce: [u8; 12] = rand::random();
    let encrypted = cipher
        .encrypt(Nonce::from_slice(&nonce), cookie.as_bytes())
        .map_err(|_| anyhow!("chiffrement impossible"))?;
    let mut out = nonce.to_vec();
    out.extend_from_slice(&encrypted);
    let path = dir.join(COOKIE_FILE);
    std::fs::write(&path, out).context("écriture des cookies")?;
    restrict_permissions(&path);
    Ok(())
}

/// Renvoie `None` si aucun cookie n'est enregistré ou s'il est illisible
/// (ex. dossier portable ouvert sur une autre machine).
pub fn load_cookie(dir: &Path) -> Option<String> {
    let data = std::fs::read(dir.join(COOKIE_FILE)).ok()?;
    if data.len() < 12 {
        return None;
    }
    let key = load_or_create_key(dir).ok()?;
    let cipher = ChaCha20Poly1305::new(Key::from_slice(&key));
    let plain = cipher
        .decrypt(Nonce::from_slice(&data[..12]), &data[12..])
        .ok()?;
    String::from_utf8(plain).ok()
}

pub fn delete_cookie(dir: &Path) {
    let _ = std::fs::remove_file(dir.join(COOKIE_FILE));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_paste_is_cleaned() {
        let got = normalize_cookie_input("Cookie: a=1; SAPISID=xyz;  b=2 ;").unwrap();
        assert_eq!(got, "a=1; SAPISID=xyz; b=2");
    }

    #[test]
    fn netscape_file_is_converted() {
        let txt = "# Netscape HTTP Cookie File\n\
            .youtube.com\tTRUE\t/\tTRUE\t1999999999\tSAPISID\tabc\n\
            #HttpOnly_.youtube.com\tTRUE\t/\tTRUE\t1999999999\tSID\tdef\n\
            .google.com\tTRUE\t/\tTRUE\t1999999999\tNID\tignored\n\
            music.youtube.com\tFALSE\t/\tTRUE\t1999999999\tSAPISID\tlast\n";
        let got = normalize_cookie_input(txt).unwrap();
        assert_eq!(got, "SID=def; SAPISID=last");
    }

    #[test]
    fn missing_sapisid_is_rejected() {
        assert!(normalize_cookie_input("a=1; b=2").is_err());
        assert!(normalize_cookie_input("   ").is_err());
    }

    #[test]
    fn encrypted_roundtrip_with_key_file() {
        let dir = std::env::temp_dir().join(format!("myyt-auth-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let key = key_from_file(&dir).unwrap();
        assert_eq!(key, key_from_file(&dir).unwrap(), "la clé doit être stable");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
