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
    let header =
        if looks_like_netscape(input) { netscape_to_header(input) } else { header_from_paste(input) };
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
        || input.lines().any(|l| !l.starts_with('#') && l.split('\t').count() == 7)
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
    pairs.into_iter().map(|(n, v)| format!("{n}={v}")).collect::<Vec<_>>().join("; ")
}

fn header_from_paste(input: &str) -> String {
    let joined = input.lines().map(str::trim).collect::<Vec<_>>().join(" ");
    // `split_at_checked` : le 7e octet peut tomber au milieu d'un accent ou d'un emoji.
    let without_prefix = match joined.split_at_checked(7) {
        Some((prefix, rest)) if prefix.eq_ignore_ascii_case("cookie:") => rest,
        _ => joined.as_str(),
    };
    without_prefix.split(';').map(str::trim).filter(|p| p.contains('=')).collect::<Vec<_>>().join("; ")
}

// ---------------------------------------------------------------------------
// Stockage chiffré

/// Accès au trousseau du système, remplacé par un faux dans les tests.
trait Keyring {
    fn get(&self, service: &str) -> keyring::Result<Vec<u8>>;
    fn set(&self, service: &str, secret: &[u8]) -> keyring::Result<()>;
}

struct SystemKeyring;

impl Keyring for SystemKeyring {
    fn get(&self, service: &str) -> keyring::Result<Vec<u8>> {
        keyring::Entry::new(service, KEYRING_USER)?.get_secret()
    }

    fn set(&self, service: &str, secret: &[u8]) -> keyring::Result<()> {
        keyring::Entry::new(service, KEYRING_USER)?.set_secret(secret)
    }
}

/// Clé gardée dans le trousseau, sans jamais en créer. `None` seulement si le
/// trousseau répond qu'il n'y en a pas : une erreur de lecture ne dit pas que
/// la clé a disparu.
fn keyring_key(keyring: &dyn Keyring) -> keyring::Result<Option<[u8; 32]>> {
    for service in [KEYRING_SERVICE, OLD_KEYRING_SERVICE] {
        match keyring.get(service) {
            Ok(secret) => {
                if let Ok(key) = secret.try_into() {
                    return Ok(Some(key));
                }
                log::warn!("Clé du trousseau ignorée : taille inattendue.");
            }
            Err(keyring::Error::NoEntry) => {}
            Err(e) => return Err(e),
        }
    }
    Ok(None)
}

fn file_key(dir: &Path) -> Option<[u8; 32]> {
    std::fs::read(dir.join(KEY_FILE)).ok()?.try_into().ok()
}

/// Clé pour chiffrer de nouveaux cookies, créée s'il n'y en a pas encore.
fn load_or_create_key(dir: &Path, keyring: &dyn Keyring) -> Result<[u8; 32]> {
    match keyring_key(keyring) {
        Ok(Some(key)) => return Ok(key),
        Ok(None) => {
            let key: [u8; 32] = rand::random();
            match keyring.set(KEYRING_SERVICE, &key) {
                Ok(()) => return Ok(key),
                Err(e) => log::warn!("Trousseau indisponible ({e}), clé stockée dans un fichier."),
            }
        }
        // Pas de trousseau sur ce système.
        Err(keyring::Error::NoDefaultStore) => {
            log::warn!("Aucun trousseau, clé stockée dans un fichier.");
        }
        Err(e) => return file_key(dir).ok_or_else(|| anyhow!("lecture du trousseau impossible ({e})")),
    }
    key_from_file(dir)
}

fn key_from_file(dir: &Path) -> Result<[u8; 32]> {
    if let Some(key) = file_key(dir) {
        return Ok(key);
    }
    let key: [u8; 32] = rand::random();
    write_private(&dir.join(KEY_FILE), &key, false).context("écriture de la clé")?;
    Ok(key)
}

/// Écrit `data` dans un fichier lisible par le seul utilisateur (`0o600` sous
/// Linux et macOS) dès sa création : à aucun moment un autre compte de la
/// machine ne peut le lire. Avec `create_new`, un fichier déjà présent est
/// refusé (`AlreadyExists`) ; sinon il est écrasé, et ses droits sont
/// resserrés avant l'écriture s'il datait d'une version précédente.
///
/// Sous Windows, les données de l'app et le dossier temporaire sont déjà
/// propres à l'utilisateur : rien de plus à faire.
pub(crate) fn write_private(path: &Path, data: &[u8], create_new: bool) -> std::io::Result<()> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true);
    if create_new {
        options.create_new(true);
    } else {
        options.create(true).truncate(true);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path)?;
    let written = restrict_and_write(&mut file, data);
    if written.is_err() && create_new {
        // Créé par cet appel : pas de fichier à moitié écrit qui traîne.
        drop(file);
        let _ = std::fs::remove_file(path);
    }
    written
}

fn restrict_and_write(file: &mut std::fs::File, data: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    // `mode` ne vaut qu'à la création : un fichier existant garde ses droits.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
    }
    file.write_all(data)
}

pub fn save_cookie(dir: &Path, cookie: &str) -> Result<()> {
    save_cookie_with(dir, cookie, &SystemKeyring)
}

fn save_cookie_with(dir: &Path, cookie: &str, keyring: &dyn Keyring) -> Result<()> {
    let key = load_or_create_key(dir, keyring)?;
    let cipher = ChaCha20Poly1305::new(Key::from_slice(&key));
    let nonce: [u8; 12] = rand::random();
    let encrypted = cipher
        .encrypt(Nonce::from_slice(&nonce), cookie.as_bytes())
        .map_err(|_| anyhow!("chiffrement impossible"))?;
    let mut out = nonce.to_vec();
    out.extend_from_slice(&encrypted);
    let path = dir.join(COOKIE_FILE);
    write_private(&path, &out, false).context("écriture des cookies")?;
    Ok(())
}

/// Renvoie `None` si aucun cookie n'est enregistré ou s'il est illisible
/// (ex. dossier portable ouvert sur une autre machine), et une erreur si la
/// clé n'a pas pu être lue : les cookies sont peut-être encore bons.
pub fn load_cookie(dir: &Path) -> Result<Option<String>> {
    load_cookie_with(dir, &SystemKeyring)
}

fn load_cookie_with(dir: &Path, keyring: &dyn Keyring) -> Result<Option<String>> {
    let Ok(data) = std::fs::read(dir.join(COOKIE_FILE)) else { return Ok(None) };
    if data.len() < 12 {
        return Ok(None);
    }
    let from_keyring = keyring_key(keyring);
    // La clé du fichier a pu servir un jour où le trousseau ne répondait pas.
    let keys = from_keyring.as_ref().ok().copied().flatten().into_iter().chain(file_key(dir));
    for key in keys {
        let cipher = ChaCha20Poly1305::new(Key::from_slice(&key));
        if let Ok(plain) = cipher.decrypt(Nonce::from_slice(&data[..12]), &data[12..]) {
            return Ok(String::from_utf8(plain).ok());
        }
    }
    match from_keyring {
        Ok(_) => Ok(None),
        Err(e) => Err(anyhow!("lecture du trousseau impossible ({e})")),
    }
}

pub fn delete_cookie(dir: &Path) {
    let _ = std::fs::remove_file(dir.join(COOKIE_FILE));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};
    use std::collections::HashMap;

    fn scratch(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("my-music-test-{name}-{:016x}", rand::random::<u64>()))
    }

    #[test]
    fn write_private_creates_new_and_refuses_existing() {
        let path = scratch("new");
        write_private(&path, b"secret", true).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"secret");
        let err = write_private(&path, b"other", true).unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::AlreadyExists);
        assert_eq!(std::fs::read(&path).unwrap(), b"secret");
        // Sans `create_new`, le fichier est écrasé (pas de reste de l'ancien contenu).
        write_private(&path, b"ok", false).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"ok");
        let _ = std::fs::remove_file(&path);
    }

    #[cfg(unix)]
    #[test]
    fn write_private_is_owner_only() {
        use std::os::unix::fs::PermissionsExt;
        let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;

        let path = scratch("mode");
        write_private(&path, b"secret", true).unwrap();
        assert_eq!(mode(&path), 0o600);
        // Un fichier d'une version précédente, trop ouvert, est resserré.
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
        write_private(&path, b"secret", false).unwrap();
        assert_eq!(mode(&path), 0o600);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn header_paste_is_cleaned() {
        let got = normalize_cookie_input("Cookie: a=1; SAPISID=xyz;  b=2 ;").unwrap();
        assert_eq!(got, "a=1; SAPISID=xyz; b=2");
    }

    #[test]
    fn paste_with_multibyte_characters_does_not_panic() {
        // Le 7e octet tombe au milieu d'un caractère de 2, 3 ou 4 octets.
        for text in ["abcdefé", "abcde€", "abcd🎵", "éééé", "Cookie\u{a0}: SID=faux"] {
            assert!(normalize_cookie_input(text).is_err());
        }
        // Un accent après le préfixe ou dans un en-tête sans préfixe ne gêne pas.
        let got = normalize_cookie_input("COOKIE:é=1; SAPISID=faux").unwrap();
        assert_eq!(got, "é=1; SAPISID=faux");
        let got = normalize_cookie_input("abcdefé=1; SAPISID=faux").unwrap();
        assert_eq!(got, "abcdefé=1; SAPISID=faux");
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

    /// Faux trousseau : jamais celui du système dans les tests.
    #[derive(Default)]
    struct FakeKeyring {
        secrets: RefCell<HashMap<String, Vec<u8>>>,
        /// Erreur renvoyée par chaque lecture.
        failure: Cell<Option<fn() -> keyring::Error>>,
        read_only: bool,
    }

    impl Keyring for FakeKeyring {
        fn get(&self, service: &str) -> keyring::Result<Vec<u8>> {
            match self.failure.get() {
                Some(failure) => Err(failure()),
                None => self.secrets.borrow().get(service).cloned().ok_or(keyring::Error::NoEntry),
            }
        }

        fn set(&self, service: &str, secret: &[u8]) -> keyring::Result<()> {
            if self.read_only {
                return Err(locked());
            }
            self.secrets.borrow_mut().insert(service.into(), secret.to_vec());
            Ok(())
        }
    }

    fn locked() -> keyring::Error {
        keyring::Error::NoStorageAccess("verrouillé".into())
    }

    fn scratch_dir(name: &str) -> std::path::PathBuf {
        let dir = scratch(name);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn cookie_is_encrypted_with_the_keyring_key() {
        let (dir, ring) = (scratch_dir("ring"), FakeKeyring::default());
        assert_eq!(load_cookie_with(&dir, &ring).unwrap(), None);
        assert!(ring.secrets.borrow().is_empty(), "lire ne crée pas de clé");
        save_cookie_with(&dir, "SAPISID=faux", &ring).unwrap();
        let data = std::fs::read(dir.join(COOKIE_FILE)).unwrap();
        assert!(!data.windows(4).any(|w| w == b"faux"), "cookies en clair");
        assert!(!dir.join(KEY_FILE).exists());
        assert_eq!(load_cookie_with(&dir, &ring).unwrap().as_deref(), Some("SAPISID=faux"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn keyring_read_error_keeps_key_and_cookie() {
        let (dir, ring) = (scratch_dir("locked"), FakeKeyring::default());
        save_cookie_with(&dir, "SAPISID=faux", &ring).unwrap();
        let before = (ring.secrets.borrow().clone(), std::fs::read(dir.join(COOKIE_FILE)).unwrap());

        ring.failure.set(Some(locked));
        assert!(load_cookie_with(&dir, &ring).is_err());
        assert!(save_cookie_with(&dir, "SAPISID=autre", &ring).is_err());
        let after = (ring.secrets.borrow().clone(), std::fs::read(dir.join(COOKIE_FILE)).unwrap());
        assert_eq!(before, after);
        assert!(!dir.join(KEY_FILE).exists());

        ring.failure.set(None);
        assert_eq!(load_cookie_with(&dir, &ring).unwrap().as_deref(), Some("SAPISID=faux"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn key_from_the_old_name_is_still_used() {
        let (dir, ring) = (scratch_dir("old"), FakeKeyring::default());
        ring.set(OLD_KEYRING_SERVICE, &[7; 32]).unwrap();
        assert_eq!(load_or_create_key(&dir, &ring).unwrap(), [7; 32]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn encrypted_roundtrip_with_key_file() {
        // Aucun trousseau sur le système, puis un trousseau qui refuse l'écriture.
        let none = FakeKeyring::default();
        none.failure.set(Some(|| keyring::Error::NoDefaultStore));
        for ring in [none, FakeKeyring { read_only: true, ..Default::default() }] {
            let dir = scratch_dir("file");
            save_cookie_with(&dir, "SAPISID=faux", &ring).unwrap();
            let key = file_key(&dir).expect("clé dans le fichier");
            assert_eq!(load_cookie_with(&dir, &ring).unwrap().as_deref(), Some("SAPISID=faux"));
            save_cookie_with(&dir, "SAPISID=autre", &ring).unwrap();
            assert_eq!(file_key(&dir), Some(key), "la clé doit être stable");
            // Le trousseau revient avec une autre clé : le fichier sert encore.
            let back = FakeKeyring::default();
            back.set(KEYRING_SERVICE, &[7; 32]).unwrap();
            assert_eq!(load_cookie_with(&dir, &back).unwrap().as_deref(), Some("SAPISID=autre"));
            std::fs::remove_dir_all(&dir).unwrap();
        }
    }

    #[test]
    fn unreadable_cookie_is_ignored() {
        let (dir, ring) = (scratch_dir("other"), FakeKeyring::default());
        save_cookie_with(&dir, "SAPISID=faux", &ring).unwrap();
        // Dossier portable ouvert sur une autre machine : autre trousseau.
        assert_eq!(load_cookie_with(&dir, &FakeKeyring::default()).unwrap(), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
