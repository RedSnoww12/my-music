//! Fenêtre WebView2, fournie par Windows.

use anyhow::{Context, Result, anyhow};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Output, Stdio};
use std::time::Duration;
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::platform::run_return::EventLoopExtRunReturn;
use tao::window::WindowBuilder;
use wry::cookie::Cookie;
use wry::{PageLoadEvent, WebContext, WebViewBuilder, WebViewBuilderExtWindows};

pub const AVAILABLE: bool = true;

/// Argument qui fait de l'exe la seule fenêtre de connexion.
const FLAG: &str = "--connexion-google";
/// Profil web temporaire, dans le dossier de données.
const PROFILE_DIR: &str = "connexion";
/// Code de sortie de la fenêtre quand WebView2 manque.
const NO_WEBVIEW: i32 = 2;

pub async fn sign_in(data_dir: &Path) -> Result<Option<String>> {
    let profile = data_dir.join(PROFILE_DIR);
    // Reste possible d'une fenêtre coupée en route.
    remove_profile(&profile).await;
    let output = run_child(&profile).await;
    remove_profile(&profile).await;
    read_output(
        output.context("La fenêtre de connexion n'a pas pu s'ouvrir. Réessaie, ou importe tes cookies.")?,
    )
}

async fn run_child(profile: &Path) -> Result<Output> {
    let mut child = tokio::process::Command::new(std::env::current_exe()?)
        .arg(FLAG)
        .arg(profile)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()?;
    // Gardée ouverte jusqu'au bout (`wait_with_output` la fermerait) : si l'app
    // s'arrête, la fenêtre le voit et se ferme.
    let _stdin = child.stdin.take();
    Ok(child.wait_with_output().await?)
}

/// Les cookies, ou une erreur dont le premier niveau s'affiche tel quel et dont
/// la suite va au journal.
fn read_output(output: Output) -> Result<Option<String>> {
    let details = String::from_utf8_lossy(&output.stderr);
    let details = details.trim();
    if output.status.code() == Some(NO_WEBVIEW) {
        return Err(anyhow!("{details}").context(
            "Il manque WebView2, un composant de Windows, pour ouvrir la fenêtre. Installe-le depuis le site \
             de Microsoft, ou importe tes cookies.",
        ));
    }
    if !output.status.success() {
        return Err(anyhow!("{} : {details}", output.status)
            .context("La fenêtre de connexion s'est arrêtée. Réessaie, ou importe tes cookies."));
    }
    if !details.is_empty() {
        log::warn!("Fenêtre de connexion : {details}");
    }
    let cookie = String::from_utf8(output.stdout).context("Connexion illisible. Réessaie.")?;
    let cookie = cookie.trim();
    Ok((!cookie.is_empty()).then(|| cookie.to_string()))
}

/// Le moteur web garde ses fichiers ouverts un instant après la fermeture.
async fn remove_profile(profile: &Path) {
    for _ in 0..20 {
        match tokio::fs::remove_dir_all(profile).await {
            Ok(()) => return,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return,
            Err(_) => tokio::time::sleep(Duration::from_millis(250)).await,
        }
    }
    log::warn!("Profil de connexion non supprimé, nouvel essai à la prochaine connexion.");
}

pub fn run_if_requested() -> bool {
    let mut args = std::env::args_os().skip(1);
    if args.next().is_none_or(|a| a != FLAG) {
        return false;
    }
    if let Err(e) = wry::webview_version() {
        log::error!("WebView2 absent : {e}");
        std::process::exit(NO_WEBVIEW);
    }
    let result = args.next().context("dossier manquant").and_then(|dir| run_window(dir.into()));
    if let Err(e) = result {
        log::error!("{e:#}");
        std::process::exit(1);
    }
    true
}

const HOME: &str = "https://music.youtube.com/";
const START: &str =
    "https://accounts.google.com/ServiceLogin?service=youtube&continue=https%3A%2F%2Fmusic.youtube.com%2F";

/// `DeviceBoundSessions` et `EnableBoundSessionCredentials` : avec eux, Google
/// lie la session à une clé que seul ce moteur web possède, et les cookies
/// remis à l'app meurent en quelques heures. Sans eux, la session est la même
/// que depuis Firefox. Contrepartie : des cookies volés serviraient ailleurs,
/// d'où leur chiffrement dans `auth`.
///
/// Remplace les options par défaut de wry, qui coupent aussi SmartScreen : on
/// le garde, puisqu'un mot de passe est tapé ici.
const BROWSER_ARGS: &str =
    "--disable-features=msWebOOUI,msPdfOOUI,DeviceBoundSessions,EnableBoundSessionCredentials";

enum Wake {
    /// Une page a fini de se charger.
    Loaded(String),
    /// L'app qui a ouvert la fenêtre n'est plus là.
    ParentGone,
}

fn run_window(profile: PathBuf) -> Result<()> {
    let mut event_loop = EventLoopBuilder::<Wake>::with_user_event().build();
    let window = WindowBuilder::new()
        .with_title("Connexion à YouTube Music")
        .with_inner_size(LogicalSize::new(500.0, 720.0))
        .with_focused(true)
        .build(&event_loop)?;

    let proxy = event_loop.create_proxy();
    std::thread::spawn(move || {
        let _ = std::io::stdin().read(&mut [0]);
        let _ = proxy.send_event(Wake::ParentGone);
    });

    let proxy = event_loop.create_proxy();
    let mut context = WebContext::new(Some(profile));
    let webview = WebViewBuilder::new_with_web_context(&mut context)
        .with_incognito(true)
        .with_additional_browser_args(BROWSER_ARGS)
        .with_url(START)
        .with_on_page_load_handler(move |event, url| {
            if matches!(event, PageLoadEvent::Finished) {
                let _ = proxy.send_event(Wake::Loaded(url));
            }
        })
        .build(&window)?;

    let mut header = None;
    event_loop.run_return(|event, _, flow| {
        *flow = ControlFlow::Wait;
        match event {
            Event::UserEvent(Wake::Loaded(url)) => {
                // Pas de barre d'adresse : le titre dit sur quel site on tape son mot de passe.
                window.set_title(&format!("{} – connexion", host(&url)));
                if !url.starts_with(HOME) {
                    return;
                }
                match webview.cookies_for_url(HOME) {
                    Ok(cookies) => header = session_header(&cookies),
                    Err(e) => log::warn!("Lecture des cookies impossible : {e}"),
                }
                if header.is_some() {
                    *flow = ControlFlow::Exit;
                }
            }
            Event::UserEvent(Wake::ParentGone)
            | Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                *flow = ControlFlow::Exit;
            }
            _ => {}
        }
    });
    drop(webview);
    if let Some(header) = header {
        std::io::stdout().write_all(header.as_bytes())?;
    }
    Ok(())
}

fn host(url: &str) -> &str {
    url.split("://").nth(1).and_then(|rest| rest.split(['/', '?', '#']).next()).unwrap_or_default()
}

/// En-tête `Cookie`, ou `None` si personne n'est connecté : YouTube Music
/// s'ouvre aussi sans compte.
fn session_header(cookies: &[Cookie<'_>]) -> Option<String> {
    let has = |name: &str| cookies.iter().any(|c| c.name() == name && !c.value().is_empty());
    if !(has("SAPISID") && has("LOGIN_INFO")) {
        return None;
    }
    if has("__Secure-1PSIDRTS") || has("__Secure-3PSIDRTS") {
        // Google ou WebView2 a changé : voir `BROWSER_ARGS`.
        log::warn!("Session liée à la fenêtre de connexion : elle risque d'expirer en quelques heures.");
    }
    Some(cookies.iter().map(|c| format!("{}={}", c.name(), c.value())).collect::<Vec<_>>().join("; "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::windows::process::ExitStatusExt;

    fn output(code: u32, stdout: &str, stderr: &str) -> Output {
        let status = std::process::ExitStatus::from_raw(code);
        Output { status, stdout: stdout.into(), stderr: stderr.into() }
    }

    #[test]
    fn output_gives_cookies_or_the_cause() {
        assert_eq!(read_output(output(0, "SAPISID=x\n", "")).unwrap().as_deref(), Some("SAPISID=x"));
        assert_eq!(read_output(output(0, "", "")).unwrap(), None);

        let missing = read_output(output(2, "", "introuvable")).unwrap_err();
        assert!(missing.to_string().contains("WebView2") && !missing.to_string().contains("introuvable"));
        assert!(format!("{missing:#}").contains("introuvable"));

        let crash = read_output(output(1, "", "plantage")).unwrap_err();
        assert!(!crash.to_string().contains("WebView2"));
        assert!(format!("{crash:#}").contains("plantage"));
    }

    #[test]
    fn header_needs_a_signed_in_session() {
        let visitor = [Cookie::new("YSC", "a"), Cookie::new("PREF", "b")];
        assert_eq!(session_header(&visitor), None);
        let half = [Cookie::new("SAPISID", "x")];
        assert_eq!(session_header(&half), None);
        let signed_in = [Cookie::new("SAPISID", "x/y"), Cookie::new("LOGIN_INFO", "z=")];
        assert_eq!(session_header(&signed_in).as_deref(), Some("SAPISID=x/y; LOGIN_INFO=z="));
    }

    #[test]
    fn title_shows_the_real_host() {
        assert_eq!(host("https://accounts.google.com/v3/signin?x=1"), "accounts.google.com");
        assert_eq!(host("https://music.youtube.com"), "music.youtube.com");
        assert_eq!(host("about:blank"), "");
    }
}
