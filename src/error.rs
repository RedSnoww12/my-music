//! Erreur typée qui traverse les canaux (`UiMsg`, `Command`) entre les tâches
//! asynchrones, le lecteur et l'interface.
//!
//! Le classement « session expirée » ou non se fait une seule fois, au plus
//! près de la réponse de YouTube Music (voir `crate::api`). Les destinataires
//! n'ont plus qu'à faire un `match` sur la variante.

/// Erreur transmise d'une tâche à l'interface ou au lecteur.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// YouTube ne reconnaît plus les cookies : il faut se reconnecter.
    #[error("Session expirée ({0})")]
    SessionExpired(String),
    /// Toute autre erreur (réseau, format de réponse, audio…).
    #[error("{0}")]
    Other(String),
}

pub type Result<T, E = Error> = std::result::Result<T, E>;

impl Error {
    /// Erreur générique ; `{:#}` garde toute la chaîne de causes d'une `anyhow::Error`.
    pub fn other(e: impl std::fmt::Display) -> Self {
        Self::Other(format!("{e:#}"))
    }

    /// Ajoute un contexte au message, sans changer la variante.
    pub fn context(self, what: impl std::fmt::Display) -> Self {
        match self {
            Self::SessionExpired(m) => Self::SessionExpired(format!("{what} : {m}")),
            Self::Other(m) => Self::Other(format!("{what} : {m}")),
        }
    }

    /// Texte de l'erreur, sans le préfixe propre à la variante.
    pub fn message(&self) -> &str {
        match self {
            Self::SessionExpired(m) | Self::Other(m) => m,
        }
    }

    pub fn is_session_expired(&self) -> bool {
        matches!(self, Self::SessionExpired(_))
    }
}

impl From<reqwest::Error> for Error {
    fn from(e: reqwest::Error) -> Self {
        Self::other(e)
    }
}

#[cfg(test)]
mod tests {
    use super::Error;

    #[test]
    fn context_keeps_the_variant() {
        let e = Error::SessionExpired("401".into()).context("titres");
        assert_eq!(e, Error::SessionExpired("titres : 401".into()));
        let e = Error::other("hors ligne").context("titres");
        assert_eq!(e, Error::Other("titres : hors ligne".into()));
    }

    #[test]
    fn other_keeps_the_cause_chain() {
        let e = anyhow::anyhow!("délai dépassé").context("téléchargement");
        assert_eq!(Error::other(e).to_string(), "téléchargement: délai dépassé");
    }
}
