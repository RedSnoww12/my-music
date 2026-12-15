//! Programmes externes (yt-dlp) : sortie récupérée, et arrêt complet si la
//! tâche qui les attend est annulée.
//!
//! `kill_on_drop` n'arrête que le processus lancé. Or le yt-dlp à un seul
//! fichier se relance lui-même et lance Deno : ces processus-là continueraient
//! plusieurs secondes.

use std::future::Future;
use std::io;
use std::pin::Pin;
use std::process::{Output, Stdio};
use tokio::process::Command;

type Wait = Pin<Box<dyn Future<Output = io::Result<Output>> + Send>>;

/// Programme en cours. Le détruire avant la fin arrête aussi ses enfants.
struct Running {
    pid: Option<u32>,
    wait: Option<Wait>,
}

/// Lance `cmd` et attend sa sortie. `keep` (un fichier temporaire que lit le
/// programme, par exemple) n'est libéré qu'une fois le programme arrêté.
pub async fn output(cmd: &mut Command, keep: impl Send + 'static) -> io::Result<Output> {
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    // Son propre groupe, pour pouvoir l'arrêter avec ses enfants.
    #[cfg(unix)]
    cmd.process_group(0);
    let child = cmd.stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true).spawn()?;
    let mut running = Running { pid: child.id(), wait: None };
    let wait = running.wait.insert(Box::pin(async move {
        let out = child.wait_with_output().await;
        drop(keep);
        out
    }));
    let out = wait.await;
    running.wait = None;
    out
}

impl Drop for Running {
    fn drop(&mut self) {
        let (Some(wait), Some(pid)) = (self.wait.take(), self.pid) else { return };
        // Sur un thread à part : on est sur un des deux threads du réseau.
        // `wait` garde le processus ouvert, donc son numéro ne peut pas être
        // réattribué ; le détruire ensuite l'arrête si `kill_tree` a échoué.
        let kill = move || {
            if let Err(e) = kill_tree(pid) {
                log::warn!("Arrêt des processus de yt-dlp impossible : {e}");
            }
            drop(wait);
        };
        if let Err(e) = std::thread::Builder::new().name("kill".into()).spawn(kill) {
            log::warn!("Arrêt des processus de yt-dlp impossible : {e}");
        }
    }
}

/// Pas de console qui s'ouvre.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Arrête le processus `pid` et tous ses descendants.
#[cfg(windows)]
fn kill_tree(pid: u32) -> io::Result<()> {
    use std::os::windows::process::CommandExt;
    std::process::Command::new("taskkill")
        .args(["/T", "/F", "/PID", &pid.to_string()])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map(drop)
}

/// Arrête le groupe de processus mené par `pid`.
#[cfg(unix)]
fn kill_tree(pid: u32) -> io::Result<()> {
    // `kill` est intégré au shell : pas besoin d'`unsafe` ni d'une crate de plus.
    std::process::Command::new("sh")
        .args(["-c", "kill -s KILL -- \"-$0\"", &pid.to_string()])
        .output()
        .map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};
    use std::time::Duration;

    /// Programme dont l'enfant crée `marker` au bout d'environ 2 s.
    fn parent_of_slow_child(marker: &Path) -> Command {
        let mut cmd;
        #[cfg(windows)]
        {
            cmd = Command::new("cmd");
            cmd.raw_arg(format!(
                "/D /C cmd /D /C \"ping -n 3 127.0.0.1 >nul & echo x>{}\" & rem",
                marker.display()
            ));
        }
        #[cfg(unix)]
        {
            cmd = Command::new("sh");
            cmd.args(["-c", "(sleep 2; touch \"$0\") & wait"]).arg(marker);
        }
        cmd
    }

    fn marker(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("my-music-{name}-{}", std::process::id()));
        let _ = std::fs::remove_file(&path);
        path
    }

    #[tokio::test]
    async fn waits_for_the_output_then_releases_what_is_kept() {
        let path = marker("process-done");
        let keep = std::sync::Arc::new(());
        let out = output(&mut parent_of_slow_child(&path), keep.clone()).await.unwrap();
        assert!(out.status.success());
        assert!(path.exists(), "le programme de test ne fait pas ce qu'on attend");
        assert_eq!(std::sync::Arc::strong_count(&keep), 1);
        let _ = std::fs::remove_file(&path);
    }

    #[tokio::test]
    async fn cancelling_also_stops_the_children() {
        let path = marker("process-cancelled");
        let mut cmd = parent_of_slow_child(&path);
        let keep = std::sync::Arc::new(());
        let kept = keep.clone();
        let task = tokio::spawn(async move { output(&mut cmd, kept).await });
        tokio::time::sleep(Duration::from_millis(700)).await;
        task.abort();
        assert!(task.await.unwrap_err().is_cancelled());
        tokio::time::sleep(Duration::from_secs(3)).await;
        assert!(!path.exists(), "un processus enfant a survécu");
        assert_eq!(std::sync::Arc::strong_count(&keep), 1);
    }
}
