//! Nos propres types, indépendants de la librairie ytmapi-rs :
//! si elle change ou si on en change, seul `api/mod.rs` est à adapter.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Track {
    pub video_id: String,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    /// Durée en secondes, si connue.
    pub duration: Option<u64>,
    pub thumbnail: Option<String>,
    /// Chaîne du premier artiste et album d'origine, quand YouTube Music les
    /// donne. Absents des sessions enregistrées avant leur ajout.
    #[serde(default)]
    pub artist_id: Option<String>,
    #[serde(default)]
    pub album_id: Option<String>,
    /// Ligne de la playlist dont le compte peut retirer ce titre. Propre à la
    /// page ouverte : jamais enregistrée.
    #[serde(skip)]
    pub entry_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlaylistInfo {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub thumbnail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AlbumInfo {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub thumbnail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArtistInfo {
    /// Identifiant de chaîne de l'artiste (`UC…`).
    pub id: String,
    pub name: String,
    /// Ex. « 1,2 M abonnés ».
    pub subtitle: String,
    pub thumbnail: Option<String>,
}

/// Une playlist, un album ou un artiste : ce qu'on peut ouvrir ou lancer
/// depuis une carte, et ce que retiennent l'historique et la session.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Collection {
    Playlist(PlaylistInfo),
    Album(AlbumInfo),
    Artist(ArtistInfo),
}

impl Collection {
    pub fn id(&self) -> &str {
        match self {
            Self::Playlist(p) => &p.id,
            Self::Album(a) => &a.id,
            Self::Artist(a) => &a.id,
        }
    }

    pub fn title(&self) -> &str {
        match self {
            Self::Playlist(p) => &p.title,
            Self::Album(a) => &a.title,
            Self::Artist(a) => &a.name,
        }
    }

    pub fn subtitle(&self) -> &str {
        match self {
            Self::Playlist(p) => &p.subtitle,
            Self::Album(a) => &a.subtitle,
            Self::Artist(a) => &a.subtitle,
        }
    }

    pub fn thumbnail(&self) -> Option<&str> {
        match self {
            Self::Playlist(p) => p.thumbnail.as_deref(),
            Self::Album(a) => a.thumbnail.as_deref(),
            Self::Artist(a) => a.thumbnail.as_deref(),
        }
    }

    /// Même playlist, album ou artiste (les titres peuvent différer).
    pub fn same_as(&self, other: &Self) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(other) && self.id() == other.id()
    }
}

/// Page d'un artiste : ses titres, ses albums et ses singles.
#[derive(Debug, Clone, Default)]
pub struct ArtistPage {
    /// Chaîne à suivre, lue sur le bouton « S'abonner » de la page.
    pub channel_id: String,
    /// Le compte suit déjà cet artiste.
    pub subscribed: bool,
    pub tracks: Vec<Track>,
    pub albums: Vec<AlbumInfo>,
    pub singles: Vec<AlbumInfo>,
}

#[derive(Debug, Clone, Default)]
pub struct SearchResults {
    pub artists: Vec<ArtistInfo>,
    pub songs: Vec<Track>,
    pub videos: Vec<Track>,
    pub albums: Vec<AlbumInfo>,
    pub playlists: Vec<PlaylistInfo>,
}

/// « 3:45 » ou « 1:02:03 » → secondes.
pub fn parse_duration(s: &str) -> Option<u64> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    let mut total = 0u64;
    for part in s.split(':') {
        total = total * 60 + part.trim().parse::<u64>().ok()?;
    }
    Some(total)
}

pub fn format_duration(secs: u64) -> String {
    let (h, m, s) = (secs / 3600, (secs % 3600) / 60, secs % 60);
    if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m}:{s:02}") }
}

/// Choisit une miniature petite (~120 px) pour économiser la mémoire.
/// Les URLs googleusercontent acceptent un suffixe de taille (`=w120-h120`).
pub fn small_thumbnail<'a>(thumbs: impl IntoIterator<Item = (&'a str, u64)>) -> Option<String> {
    let mut list: Vec<(&str, u64)> = thumbs.into_iter().collect();
    if list.is_empty() {
        return None;
    }
    list.sort_by_key(|(_, w)| *w);
    let (url, _) = list.iter().find(|(_, w)| *w >= 100).copied().unwrap_or(*list.last()?);
    Some(resize_google_thumb(url, 120))
}

/// Identifiant de playlist sans le préfixe « VL » des pages : la bibliothèque le
/// met, une playlist tout juste créée non, et les modifications ne l'attendent pas.
pub fn bare_playlist_id(id: &str) -> &str {
    id.strip_prefix("VL").unwrap_or(id)
}

pub fn same_playlist(a: &str, b: &str) -> bool {
    bare_playlist_id(a) == bare_playlist_id(b)
}

/// Lien vers un titre sur YouTube Music.
pub fn watch_url(video_id: &str) -> String {
    format!("https://music.youtube.com/watch?v={video_id}")
}

/// Remplace le suffixe de taille d'une URL googleusercontent / ggpht.
pub fn resize_google_thumb(url: &str, size: u32) -> String {
    let is_google = url.contains("googleusercontent.com") || url.contains("ggpht.com");
    match (is_google, url.rfind('=')) {
        (true, Some(pos)) if !url[pos..].contains('/') => {
            format!("{}=w{size}-h{size}-l90-rj", &url[..pos])
        }
        _ => url.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations() {
        assert_eq!(parse_duration("3:45"), Some(225));
        assert_eq!(parse_duration("1:02:03"), Some(3723));
        assert_eq!(parse_duration(""), None);
        assert_eq!(parse_duration("abc"), None);
        assert_eq!(format_duration(225), "3:45");
        assert_eq!(format_duration(3723), "1:02:03");
    }

    #[test]
    fn thumbnails() {
        let url = "https://lh3.googleusercontent.com/abc=w60-h60-l90-rj";
        assert_eq!(resize_google_thumb(url, 120), "https://lh3.googleusercontent.com/abc=w120-h120-l90-rj");
        let yt = "https://i.ytimg.com/vi/xyz/hqdefault.jpg";
        assert_eq!(resize_google_thumb(yt, 120), yt);
        let got = small_thumbnail([("https://i.ytimg.com/a.jpg", 60), ("https://i.ytimg.com/b.jpg", 226)]);
        assert_eq!(got.as_deref(), Some("https://i.ytimg.com/b.jpg"));
        assert_eq!(small_thumbnail(std::iter::empty()), None);
    }

    #[test]
    fn watch_url_points_to_youtube_music() {
        assert_eq!(watch_url("dQw4w9WgXcQ"), "https://music.youtube.com/watch?v=dQw4w9WgXcQ");
    }
}
