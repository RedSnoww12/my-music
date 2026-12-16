//! Connexion au compte : fenêtre Google ou cookies importés, vérification
//! auprès de YouTube Music, et nouvel essai quand le réseau ou le trousseau n'a
//! pas répondu.

use super::{Action, App, ToastKind, UiMsg, View};
use crate::api::Api;
use crate::error::Error;
use crate::player::Command;
use crate::{auth, signin, ui};

/// La clé des cookies n'a pas pu être lue : rien n'est perdu.
const KEYRING_ERROR: &str = "Le trousseau du système n'a pas répondu. Tes cookies sont gardés : \
                             réessaie dans un instant.";

/// Ce que la connexion attend.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Busy {
    /// YouTube Music vérifie les cookies.
    Connecting,
    /// La fenêtre de Google est ouverte.
    GoogleWindow,
}

/// Ce que refait « Réessayer ».
enum Retry {
    /// Les derniers cookies essayés : YouTube Music n'a pas répondu.
    Cookie { cookie: String, save: bool },
    /// Relire les cookies enregistrés : le trousseau n'a pas répondu.
    Saved,
}

pub struct Login {
    pub input: String,
    pub busy: Option<Busy>,
    pub error: Option<String>,
    /// La fenêtre de Google existe sur ce système. Sinon, il ne reste que
    /// l'import des cookies.
    pub google: bool,
    /// L'import des cookies est déplié.
    pub manual: bool,
    retry: Option<Retry>,
}

impl Login {
    pub fn new(google: bool) -> Self {
        Self { input: String::new(), busy: None, error: None, google, manual: !google, retry: None }
    }

    /// Les cookies sont peut-être encore bons : on propose de réessayer au lieu
    /// de demander une nouvelle connexion.
    pub fn can_retry(&self) -> bool {
        self.retry.is_some()
    }

    fn friendly_error(&self, e: &Error) -> String {
        match e {
            Error::SessionExpired(_) if self.google => {
                "Session expirée : YouTube ne te reconnaît plus. Connecte-toi à nouveau.".into()
            }
            Error::SessionExpired(_) => {
                "Session expirée : YouTube ne reconnaît plus tes cookies. Exporte-les \
                                         à nouveau depuis une fenêtre de navigation privée, puis ferme-la \
                                         tout de suite (étapes ci-dessus)."
                    .into()
            }
            Error::Other(_) => ui::views::load_error_text(e).into(),
        }
    }
}

impl App {
    /// Connexion avec les cookies enregistrés, s'il y en a.
    pub(super) fn reconnect(&mut self) {
        self.reconnect_with(auth::load_cookie(&self.data_dir));
    }

    /// Suite de `reconnect`, à part pour les tests : `saved` vient du trousseau.
    fn reconnect_with(&mut self, saved: anyhow::Result<Option<String>>) {
        self.login.retry = None;
        self.login.error = None;
        match saved {
            Ok(Some(cookie)) => self.connect(cookie, false),
            Ok(None) => {}
            Err(e) => {
                log::warn!("Cookies enregistrés : {e:#}");
                self.login.retry = Some(Retry::Saved);
                self.login.error = Some(KEYRING_ERROR.into());
            }
        }
    }

    fn connect(&mut self, cookie: String, save: bool) {
        self.login.busy = Some(Busy::Connecting);
        self.login.error = None;
        self.spawn(async move {
            let result = Api::connect(&cookie).await;
            UiMsg::Connected { result, cookie, save }
        });
    }

    /// « Réessayer » : les derniers cookies essayés, sinon ceux du trousseau.
    pub(super) fn retry_login(&mut self) {
        match self.login.retry.take() {
            Some(Retry::Cookie { cookie, save }) => self.connect(cookie, save),
            Some(Retry::Saved) | None => self.reconnect(),
        }
    }

    /// Cookies collés ou lus dans un fichier.
    pub(super) fn login_with(&mut self, text: &str) {
        match auth::normalize_cookie_input(text) {
            Ok(cookie) => self.connect(cookie, true),
            Err(e) => self.login.error = Some(format!("{e:#}")),
        }
    }

    pub(super) fn import_cookie_file(&mut self) {
        let file = rfd::FileDialog::new()
            .set_title("Choisir le fichier cookies.txt")
            .add_filter("cookies.txt", &["txt"])
            .pick_file();
        if let Some(path) = file {
            match std::fs::read_to_string(&path) {
                Ok(text) => self.apply(Action::Login(text)),
                Err(e) => self.login.error = Some(format!("Lecture impossible : {e}")),
            }
        }
    }

    pub(super) fn google_sign_in(&mut self) {
        if self.login.busy.is_some() {
            return;
        }
        self.login.busy = Some(Busy::GoogleWindow);
        self.login.error = None;
        let dir = self.data_dir.clone();
        self.spawn(async move { UiMsg::GoogleSignIn(signin::sign_in(&dir).await) });
    }

    /// Fenêtre de Google refermée : les cookies restent à vérifier.
    pub(super) fn finish_google_sign_in(&mut self, result: anyhow::Result<Option<String>>) {
        self.login.busy = None;
        match result {
            Ok(Some(cookie)) => self.connect(cookie, true),
            Ok(None) => {}
            Err(e) => {
                log::warn!("Connexion avec Google : {e:#}");
                self.login.error = Some(e.to_string());
                self.login.manual = true;
            }
        }
    }

    pub(super) fn finish_connect(&mut self, result: Result<Api, Error>, cookie: String, save: bool) {
        self.login.busy = None;
        self.login.retry = None;
        match result {
            Ok(api) => {
                if save && let Err(e) = auth::save_cookie(&self.data_dir, &cookie) {
                    self.toast(ToastKind::Error, format!("Cookies non enregistrés : {e:#}"));
                }
                self.login.input.clear();
                self.api = Some(api.clone());
                self.player.send(Command::SetApi(Some((api, cookie))));
                self.reload_library();
                self.reload_liked();
                if self.view == View::Login {
                    self.navigate(View::Home);
                }
            }
            Err(e) => {
                self.login.error = Some(self.login.friendly_error(&e));
                if !e.is_session_expired() {
                    self.login.retry = Some(Retry::Cookie { cookie, save });
                }
                self.view = View::Login;
            }
        }
    }

    /// « Se connecter autrement » : abandonne le nouvel essai.
    pub(super) fn show_login_form(&mut self) {
        self.login.retry = None;
        self.login.error = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::tests::app;

    const COOKIE: &str = "SAPISID=faux; LOGIN_INFO=faux";

    fn connection_failed(app: &mut App, e: Error) {
        app.handle_msg(UiMsg::Connected { result: Err(e), cookie: COOKIE.into(), save: true });
    }

    /// Cookies que « Réessayer » reprendrait, et s'il les enregistrerait.
    fn kept(app: &App) -> Option<(&str, bool)> {
        match &app.login.retry {
            Some(Retry::Cookie { cookie, save }) => Some((cookie, *save)),
            _ => None,
        }
    }

    #[test]
    fn network_error_offers_to_retry_the_same_cookies() {
        let (mut app, _rt) = app();
        app.apply(Action::Login(COOKIE.into()));
        assert_eq!(app.login.busy, Some(Busy::Connecting));
        connection_failed(&mut app, Error::other("hors ligne"));
        assert_eq!(kept(&app), Some((COOKIE, true)));
        assert!(app.login.busy.is_none());
        assert!(!app.login.error.as_deref().unwrap_or_default().contains("hors ligne"), "détail technique");

        app.apply(Action::Reconnect);
        assert_eq!(app.login.busy, Some(Busy::Connecting));
        assert!(app.login.error.is_none());

        // On peut quand même choisir de se connecter autrement.
        connection_failed(&mut app, Error::other("hors ligne"));
        app.apply(Action::ShowLoginForm);
        assert!(!app.login.can_retry() && app.login.error.is_none());
    }

    #[test]
    fn refused_session_shows_the_login_form() {
        let (mut app, _rt) = app();
        connection_failed(&mut app, Error::SessionExpired("401".into()));
        assert!(!app.login.can_retry() && app.login.busy.is_none());
        assert!(app.login.error.is_some());
    }

    #[test]
    fn reconnect_without_saved_cookies_shows_the_login_form() {
        let (mut app, _rt) = app();
        app.login.retry = Some(Retry::Saved);
        app.apply(Action::Reconnect);
        assert!(!app.login.can_retry() && app.login.busy.is_none());
    }

    #[test]
    fn google_sign_in_result_is_applied() {
        let (mut app, _rt) = app();
        let opened = |app: &mut App| app.login.busy = Some(Busy::GoogleWindow);

        // Fenêtre fermée avant la fin : retour au formulaire, sans erreur.
        opened(&mut app);
        app.handle_msg(UiMsg::GoogleSignIn(Ok(None)));
        assert!(app.login.busy.is_none() && app.login.error.is_none());

        // Connexion faite : l'app vérifie ces cookies auprès de YouTube.
        opened(&mut app);
        app.handle_msg(UiMsg::GoogleSignIn(Ok(Some(COOKIE.into()))));
        assert!(app.login.busy == Some(Busy::Connecting) && app.login.error.is_none());

        // Fenêtre impossible à ouvrir : l'import des cookies est proposé, et la
        // cause technique reste dans le journal.
        opened(&mut app);
        app.login.manual = false;
        let error = anyhow::anyhow!("détail technique").context("message");
        app.handle_msg(UiMsg::GoogleSignIn(Err(error)));
        assert!(app.login.busy.is_none() && app.login.manual);
        assert_eq!(app.login.error.as_deref(), Some("message"));
    }

    #[test]
    fn keyring_error_offers_to_retry() {
        let (mut app, _rt) = app();
        let locked = || Err(anyhow::anyhow!("trousseau verrouillé"));
        app.reconnect_with(locked());
        assert!(app.login.can_retry() && app.login.busy.is_none());
        assert_eq!(app.login.error.as_deref(), Some(KEYRING_ERROR));

        // Le trousseau répond de nouveau : connexion avec les cookies gardés.
        app.reconnect_with(Ok(Some(COOKIE.into())));
        assert!(app.login.busy == Some(Busy::Connecting) && app.login.error.is_none());

        // Il répond, mais sans cookies lisibles : formulaire, sans l'ancien message.
        app.login.busy = None;
        app.reconnect_with(locked());
        app.reconnect_with(Ok(None));
        assert!(!app.login.can_retry() && app.login.busy.is_none() && app.login.error.is_none());
    }
}
