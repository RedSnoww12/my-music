//! Ouvre un dossier dans l'explorateur de fichiers du système.

use std::io;
use std::path::Path;
use std::process::Command;

#[cfg(windows)]
const OPENER: &str = "explorer";
#[cfg(target_os = "macos")]
const OPENER: &str = "open";
#[cfg(not(any(windows, target_os = "macos")))]
const OPENER: &str = "xdg-open";

pub fn open(dir: &Path) -> io::Result<()> {
    let mut child = Command::new(OPENER).arg(dir).spawn()?;
    // Le code de sortie ne dit rien : `explorer` renvoie 1 même s'il a réussi.
    std::thread::Builder::new().name("folder".into()).spawn(move || child.wait())?;
    Ok(())
}
