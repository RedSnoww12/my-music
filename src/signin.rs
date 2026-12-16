//! « Se connecter avec Google » : une petite fenêtre web montre la vraie page
//! de Google, puis les cookies de YouTube Music sont remis à l'app.
//!
//! La fenêtre tourne dans un processus à part (l'exe relancé avec [`FLAG`]) :
//! sa boucle d'événements ne se mélange pas à celle d'eframe, et toute la
//! mémoire du moteur web est rendue dès qu'elle se ferme. Les cookies passent
//! par la sortie standard du processus, jamais par un fichier ni un journal.
//!
//! Windows seulement pour l'instant (WebView2) ; ailleurs, on importe les
//! cookies du navigateur.

use anyhow::{Context, Result, bail};
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;
use tokio::io::AsyncReadExt;

/// Ce système sait ouvrir la fenêtre de connexion.
pub const AVAILABLE: bool = cfg!(windows);

/// Argument qui fait de l'exe la seule fenêtre de connexion.
const FLAG: &str = "--connexion-google";
/// Profil web temporaire, dans le dossier de données.
const PROFILE_DIR: &str = "connexion";

/// Ouvre la fenêtre et attend sa fermeture : les cookies, ou `None` si elle a
/// été fermée avant la fin.
pub async fn sign_in(data_dir: &Path) -> Result<Option<String>> {
    let profile = data_dir.join(PROFILE_DIR);
    // Reste possible d'une fenêtre coupée en route.
    remove_profile(&profile).await;
    let result = run_child(&profile).await;
    remove_profile(&profile).await;
    result
}

async fn run_child(profile: &Path) -> Result<Option<String>> {
    let exe = std::env::current_exe().context("chemin de l'application")?;
    let mut child = tokio::process::Command::new(exe)
        .arg(FLAG)
        .arg(profile)
        // Gardée ouverte jusqu'au bout : si l'app s'arrête, la fenêtre le voit et se ferme.
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .context("ouverture de la fenêtre de connexion")?;
    let _stdin = child.stdin.take();
    let mut cookie = String::new();
    if let Some(mut stdout) = child.stdout.take() {
        stdout.read_to_string(&mut cookie).await.context("lecture de la connexion")?;
    }
    let status = child.wait().await?;
    if !status.success() {
        bail!("la fenêtre de connexion s'est arrêtée ({status})");
    }
    let cookie = cookie.trim();
    Ok((!cookie.is_empty()).then(|| cookie.to_string()))
}

/// Le moteur web garde ses fichiers ouverts un instant après la fermeture.
async fn remove_profile(profile: &Path) {
    for _ in 0..20 {
        match std::fs::remove_dir_all(profile) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {}
            _ => return,
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    log::warn!("Profil de connexion non supprimé, nouvel essai à la prochaine connexion.");
}

/// Dans le processus de la fenêtre : la montre, puis renvoie `true` (il n'y a
/// plus qu'à quitter). `false` pour un lancement normal de l'app.
#[cfg(windows)]
pub fn run_if_requested() -> bool {
    let mut args = std::env::args_os().skip(1);
    if args.next().is_none_or(|a| a != FLAG) {
        return false;
    }
    let result = args.next().context("dossier manquant").and_then(|dir| window::run(dir.into()));
    if let Err(e) = result {
        log::error!("Fenêtre de connexion : {e:#}");
        std::process::exit(1);
    }
    true
}

#[cfg(not(windows))]
pub fn run_if_requested() -> bool {
    false
}

#[cfg(windows)]
mod window {
    use anyhow::Result;
    use std::io::{Read, Write};
    use std::path::PathBuf;
    use tao::dpi::LogicalSize;
    use tao::event::{Event, WindowEvent};
    use tao::event_loop::{ControlFlow, EventLoopBuilder};
    use tao::platform::run_return::EventLoopExtRunReturn;
    use tao::window::WindowBuilder;
    use wry::cookie::Cookie;
    use wry::{PageLoadEvent, WebContext, WebViewBuilder, WebViewBuilderExtWindows};

    const HOME: &str = "https://music.youtube.com/";
    const START: &str = "https://accounts.google.com/ServiceLogin?service=youtube&continue=https%3A%2F%2Fmusic.youtube.com%2F";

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

    pub fn run(profile: PathBuf) -> Result<()> {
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
}
