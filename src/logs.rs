//! Journal de l'application : sur la sortie d'erreur et dans `my-music.log`,
//! dans le dossier de données. La version Windows publiée n'a pas de console :
//! le fichier est alors la seule trace.

use env_logger::{Builder, Env, Logger, Target};
use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

const FILE_NAME: &str = "my-music.log";
/// Extension du fichier précédent : `my-music.old.log`.
const OLD_EXTENSION: &str = "old.log";
/// Au-delà, le fichier devient le précédent et un nouveau commence.
const MAX_BYTES: u64 = 1024 * 1024;

static FILE: OnceLock<Logger> = OnceLock::new();

struct Output {
    stderr: Logger,
}

impl log::Log for Output {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        self.stderr.enabled(metadata)
    }

    fn log(&self, record: &log::Record) {
        self.stderr.log(record);
        if let Some(file) = FILE.get() {
            file.log(record);
        }
    }

    fn flush(&self) {}
}

fn builder() -> Builder {
    Builder::from_env(Env::default().default_filter_or("warn,my_music=info"))
}

/// Journal sur la sortie d'erreur seulement, tant que [`open_file`] n'est pas
/// appelé. La fenêtre de connexion en reste là : l'app lit sa sortie d'erreur.
pub fn init() {
    let stderr = builder().build();
    log::set_max_level(stderr.filter());
    log::set_boxed_logger(Box::new(Output { stderr })).expect("journal déjà installé");
}

/// Écrit aussi le journal dans `dir`, à la suite des lancements précédents.
pub fn open_file(dir: &Path) {
    match LogFile::open(dir.join(FILE_NAME), MAX_BYTES) {
        Ok(file) => {
            let _ = FILE.set(builder().target(Target::Pipe(Box::new(file))).build());
            log::info!("My Music {} ({})", env!("CARGO_PKG_VERSION"), std::env::consts::OS);
        }
        Err(e) => log::warn!("Fichier de logs impossible à ouvrir : {e}"),
    }
}

/// Fichier d'au plus `max` octets, plus le précédent de même taille.
struct LogFile {
    path: PathBuf,
    max: u64,
    file: File,
    size: u64,
}

impl LogFile {
    fn open(path: PathBuf, max: u64) -> io::Result<Self> {
        let file = OpenOptions::new().create(true).append(true).open(&path)?;
        let size = file.metadata()?.len();
        Ok(Self { path, max, file, size })
    }
}

impl Write for LogFile {
    /// `env_logger` écrit un message entier par appel : aucun n'est coupé.
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.size > 0 && self.size + buf.len() as u64 > self.max {
            std::fs::rename(&self.path, self.path.with_extension(OLD_EXTENSION))?;
            *self = Self::open(self.path.clone(), self.max)?;
        }
        let written = self.file.write(buf)?;
        self.size += written as u64;
        Ok(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_previous_file_and_stays_bounded() {
        let dir = std::env::temp_dir().join(format!("my-music-logs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("my-music.log");
        let read = |name: &str| std::fs::read_to_string(dir.join(name)).unwrap();

        let mut log = LogFile::open(path.clone(), 10).unwrap();
        log.write_all(b"un\n").unwrap();
        drop(log);
        // Un nouveau lancement continue le fichier et compte ce qu'il contient.
        let mut log = LogFile::open(path, 10).unwrap();
        log.write_all(b"deux\n").unwrap();
        assert_eq!(read("my-music.log"), "un\ndeux\n");

        log.write_all(b"trois\n").unwrap();
        assert_eq!(read("my-music.log"), "trois\n");
        assert_eq!(read("my-music.old.log"), "un\ndeux\n");

        log.write_all(b"quatre\n").unwrap();
        assert_eq!(read("my-music.log"), "quatre\n");
        assert_eq!(read("my-music.old.log"), "trois\n");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);

        drop(log);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
