//! Accès à YouTube Music (API interne « InnerTube ») via `ytmapi-rs`,
//! authentifié par les cookies du navigateur.

pub mod lyrics;
pub mod models;

pub use crate::error::{Error, Result};
use futures::StreamExt;
use std::sync::Arc;
use ytmapi_rs::auth::BrowserToken;
use ytmapi_rs::common::{
    AlbumID, ApiOutcome, ArtistChannelID, LikeStatus, PlaylistID, SetVideoID, Thumbnail, VideoID, YoutubeID,
};
use ytmapi_rs::parse::{AlbumResult, PlaylistItem, SearchResultVideo};
use ytmapi_rs::query::playlist::{GetPlaylistDetailsQuery, PrivacyStatus};
use ytmapi_rs::query::{
    CreatePlaylistQuery, EditPlaylistQuery, GetLibraryPlaylistsQuery, GetPlaylistTracksQuery,
};
use ytmapi_rs::{YtMusic, YtMusicBuilder};

pub use lyrics::Lyrics;
pub use models::*;

/// Identifiant de la playlist « Titres que j'aime » de YouTube Music.
pub const LIKED_PLAYLIST_ID: &str = "LM";
/// Nombre maximal de pages chargées pour une playlist (~100 titres par page).
const MAX_PAGES: usize = 50;
/// Nombre de suggestions affichées pendant la frappe.
const MAX_SUGGESTIONS: usize = 8;

#[derive(Clone)]
pub struct Api {
    yt: Arc<YtMusic<BrowserToken>>,
}

fn thumb(thumbs: &[Thumbnail]) -> Option<String> {
    small_thumbnail(thumbs.iter().map(|t| (t.url.as_str(), t.width)))
}

impl Api {
    pub async fn connect(cookie: &str) -> Result<Self> {
        // Compte de marque (chaîne secondaire rattachée au compte Google) :
        // YouTube indique la chaîne active dans la page (DATASYNC_ID = "page||user",
        // ou "user||" pour le compte principal).
        // Chaque requête doit agir « au nom de » cette chaîne, sinon on voit la
        // bibliothèque du compte principal (souvent vide).
        let session = detect_session(cookie).await.unwrap_or_else(|e| {
            log::warn!("Lecture de la session impossible : {e:#}");
            Session::default()
        });
        // Cookies refusés : la recherche et l'audio marcheraient encore (sans compte),
        // mais pas la bibliothèque. Mieux vaut renvoyer tout de suite vers la connexion.
        if session.logged_in == Some(false) {
            return Err(Error::SessionExpired("YouTube ne reconnaît plus ces cookies".into()));
        }
        let page_id = session.page_id;
        if page_id.is_some() {
            log::info!("Compte de marque détecté");
        }
        ytmapi_rs::set_on_behalf_of_user(page_id);
        let client = reqwest::Client::builder().http2_max_header_list_size(64 * 1024).build()?;
        let yt = YtMusicBuilder::new_with_client(ytmapi_rs::Client::new_from_reqwest_client(client))
            .with_browser_token_cookie(cookie.to_string())
            .build()
            .await
            .map_err(|e| Error::from(e).context("connexion à YouTube Music"))?;
        Ok(Self { yt: Arc::new(yt) })
    }

    pub async fn library_playlists(&self) -> Result<Vec<PlaylistInfo>> {
        let query = GetLibraryPlaylistsQuery;
        let mut out = Vec::new();
        let mut pages = self.yt.stream(&query).take(MAX_PAGES).boxed();
        while let Some(page) = pages.next().await {
            for p in page? {
                out.push(PlaylistInfo {
                    id: p.playlist_id.get_raw().to_string(),
                    title: p.title,
                    subtitle: [p.author, p.tracks]
                        .into_iter()
                        .filter(|s| !s.is_empty())
                        .collect::<Vec<_>>()
                        .join(" • "),
                    thumbnail: thumb(&p.thumbnails),
                });
            }
        }
        Ok(out)
    }

    /// Titres d'une playlist. `on_page` reçoit chaque page dès son arrivée.
    pub async fn playlist_tracks(&self, playlist_id: &str, on_page: impl Fn(&[Track])) -> Result<Vec<Track>> {
        let query = GetPlaylistTracksQuery::new(playlist_page(playlist_id));
        let mut out = Vec::new();
        let mut pages = self.yt.stream(&query).take(MAX_PAGES).boxed();
        while let Some(page) = pages.next().await {
            let seen = out.len();
            for item in page? {
                match item {
                    PlaylistItem::Song(s) if s.is_available => out.push(Track {
                        video_id: s.video_id.get_raw().to_string(),
                        title: s.title,
                        artist_id: first_artist(&s.artists),
                        album_id: Some(s.album.id.get_raw().to_string()),
                        entry_id: s.set_video_id.map(|id| id.get_raw().to_string()),
                        artist: s.artists.into_iter().map(|a| a.name).collect::<Vec<_>>().join(", "),
                        album: Some(s.album.name),
                        duration: parse_duration(&s.duration),
                        thumbnail: thumb(&s.thumbnails),
                    }),
                    PlaylistItem::Video(v) if v.is_available => out.push(Track {
                        video_id: v.video_id.get_raw().to_string(),
                        title: v.title,
                        artist: v.channel_name,
                        artist_id: v.channel_id.map(|id| id.get_raw().to_string()),
                        album_id: None,
                        entry_id: v.set_video_id.map(|id| id.get_raw().to_string()),
                        album: None,
                        duration: parse_duration(&v.duration),
                        thumbnail: thumb(&v.thumbnails),
                    }),
                    _ => {}
                }
            }
            on_page(&out[seen..]);
        }
        Ok(out)
    }

    /// Le compte peut renommer et supprimer cette playlist.
    pub async fn owns_playlist(&self, playlist_id: &str) -> Result<bool> {
        let page = self.yt.json_query(GetPlaylistDetailsQuery::new(playlist_page(playlist_id))).await?;
        Ok(has_editable_header(&ytmapi_rs::json::from_json(page)?))
    }

    pub async fn liked_tracks(&self, on_page: impl Fn(&[Track])) -> Result<Vec<Track>> {
        self.playlist_tracks(LIKED_PLAYLIST_ID, on_page).await
    }

    /// Artistes auxquels le compte est abonné.
    pub async fn library_artists(&self) -> Result<Vec<ArtistInfo>> {
        let artists = self.yt.get_library_artist_subscriptions().await?;
        Ok(artists
            .into_iter()
            .map(|a| ArtistInfo {
                id: a.channel_id.get_raw().to_string(),
                name: a.name,
                subtitle: a.subscribers,
                thumbnail: thumb(&a.thumbnails),
            })
            .collect())
    }

    /// Page d'un artiste. La liste complète de ses titres est une playlist : on la
    /// charge pour avoir durées et pochettes, absentes des « titres populaires ».
    pub async fn artist(&self, artist_id: &str) -> Result<(ArtistInfo, ArtistPage)> {
        let artist = self.yt.get_artist(ArtistChannelID::from_raw(artist_id.to_string())).await?;
        let info = ArtistInfo {
            id: artist_id.to_string(),
            name: artist.name.clone(),
            subtitle: artist.subscribers.clone().unwrap_or_default(),
            thumbnail: thumb(&artist.thumbnails),
        };
        let releases = artist.top_releases;
        let tracks = match releases.songs {
            Some(songs) => self
                .playlist_tracks(songs.browse_id.get_raw(), |_| {})
                .await
                .map_err(|e| e.context("titres de l'artiste"))?,
            None => Vec::new(),
        };
        let albums = |list: Option<ytmapi_rs::parse::GetArtistAlbums>| -> Vec<AlbumInfo> {
            list.map(|l| l.results.into_iter().map(|a| album_result(a, &artist.name)).collect())
                .unwrap_or_default()
        };
        let page = ArtistPage {
            channel_id: artist.channel_id.get_raw().to_string(),
            subscribed: artist.subscribed,
            tracks,
            albums: albums(releases.albums),
            singles: albums(releases.singles),
        };
        Ok((info, page))
    }

    pub async fn album_tracks(&self, album_id: &str) -> Result<(AlbumInfo, Vec<Track>)> {
        let album = self.yt.get_album(AlbumID::from_raw(album_id.to_string())).await?;
        let artist = album.artists.iter().map(|a| a.name.clone()).collect::<Vec<_>>().join(", ");
        let artist_id = first_artist(&album.artists);
        let cover = thumb(&album.thumbnails);
        let info = AlbumInfo {
            id: album_id.to_string(),
            title: album.title.clone(),
            subtitle: format!("{artist} • {}", album.year),
            thumbnail: cover.clone(),
        };
        let tracks = album
            .tracks
            .into_iter()
            .map(|t| Track {
                video_id: t.video_id.get_raw().to_string(),
                title: t.title,
                artist: artist.clone(),
                album: Some(album.title.clone()),
                duration: parse_duration(&t.duration),
                thumbnail: cover.clone(),
                artist_id: artist_id.clone(),
                album_id: Some(album_id.to_string()),
                entry_id: None,
            })
            .collect();
        Ok((info, tracks))
    }

    /// Recherche par catégories (titres, albums, playlists, vidéos) lancées en
    /// parallèle. La recherche « globale » de ytmapi-rs ne sait plus lire la
    /// réponse actuelle de YouTube ; les recherches filtrées, si. Une catégorie
    /// en erreur n'empêche pas d'afficher les autres.
    pub async fn search(&self, text: &str) -> Result<SearchResults> {
        let (artists, songs, albums, featured, community, videos) = futures::join!(
            self.yt.search_artists(text),
            self.yt.search_songs(text),
            self.yt.search_albums(text),
            self.yt.search_featured_playlists(text),
            self.yt.search_community_playlists(text),
            self.yt.search_videos(text),
        );
        let mut errors = Vec::new();
        fn keep<T>(r: ytmapi_rs::Result<Vec<T>>, what: &str, errors: &mut Vec<Error>) -> Vec<T> {
            r.unwrap_or_else(|e| {
                log::warn!("Recherche {what} : {e}");
                errors.push(Error::from(e).context(what));
                Vec::new()
            })
        }
        let artists: Vec<ArtistInfo> = keep(artists, "artistes", &mut errors)
            .into_iter()
            .map(|a: ytmapi_rs::parse::SearchResultArtist| ArtistInfo {
                id: a.browse_id.get_raw().to_string(),
                name: a.artist,
                subtitle: a.subscribers.unwrap_or_default(),
                thumbnail: thumb(&a.thumbnails),
            })
            .collect();
        let songs: Vec<Track> = keep(songs, "titres", &mut errors)
            .into_iter()
            .map(|s: ytmapi_rs::parse::SearchResultSong| Track {
                video_id: s.video_id.get_raw().to_string(),
                title: s.title,
                artist: s.artist,
                artist_id: None,
                album_id: s.album.as_ref().map(|a| a.id.get_raw().to_string()),
                entry_id: None,
                album: s.album.map(|a| a.name),
                duration: parse_duration(&s.duration),
                thumbnail: thumb(&s.thumbnails),
            })
            .collect();
        let albums: Vec<AlbumInfo> = keep(albums, "albums", &mut errors)
            .into_iter()
            .map(|a: ytmapi_rs::parse::SearchResultAlbum| AlbumInfo {
                id: a.album_id.get_raw().to_string(),
                subtitle: [a.artist, a.year]
                    .into_iter()
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(" • "),
                title: a.title,
                thumbnail: thumb(&a.thumbnails),
            })
            .collect();
        let mut playlists: Vec<PlaylistInfo> = keep(featured, "playlists", &mut errors)
            .into_iter()
            .map(|p: ytmapi_rs::parse::SearchResultFeaturedPlaylist| PlaylistInfo {
                id: p.playlist_id.get_raw().to_string(),
                title: p.title,
                subtitle: p.author,
                thumbnail: thumb(&p.thumbnails),
            })
            .collect();
        playlists.extend(keep(community, "playlists de la communauté", &mut errors).into_iter().filter_map(
            |p: ytmapi_rs::parse::SearchResultPlaylist| match p {
                ytmapi_rs::parse::SearchResultPlaylist::Community(p) => Some(PlaylistInfo {
                    id: p.playlist_id.get_raw().to_string(),
                    title: p.title,
                    subtitle: p.author,
                    thumbnail: thumb(&p.thumbnails),
                }),
                _ => None,
            },
        ));
        let videos: Vec<Track> = keep(videos, "vidéos", &mut errors)
            .into_iter()
            .filter_map(|v| match v {
                SearchResultVideo::Video { title, channel_name, video_id, length, thumbnails, .. } => {
                    Some(Track {
                        video_id: video_id.get_raw().to_string(),
                        title,
                        artist: channel_name,
                        artist_id: None,
                        album: None,
                        album_id: None,
                        entry_id: None,
                        duration: parse_duration(&length),
                        thumbnail: thumb(&thumbnails),
                    })
                }
                _ => None,
            })
            .collect();
        if errors.len() == 6 {
            return Err(search_failed(errors));
        }
        Ok(SearchResults { artists, songs, videos, albums, playlists })
    }

    /// Titres similaires (« radio ») à partir d'un titre.
    /// Suggestions de YouTube Music pour un début de recherche.
    pub async fn search_suggestions(&self, text: &str) -> Result<Vec<String>> {
        let suggestions = self.yt.get_search_suggestions(text).await?;
        Ok(suggestions
            .iter()
            .map(|s| s.get_text())
            .filter(|s| !s.trim().is_empty())
            .take(MAX_SUGGESTIONS)
            .collect())
    }

    pub async fn radio(&self, video_id: &str) -> Result<Vec<Track>> {
        let tracks =
            self.yt.get_watch_playlist_from_video_id(VideoID::from_raw(video_id.to_string())).await?;
        Ok(tracks
            .into_iter()
            .map(|t| Track {
                video_id: t.video_id.get_raw().to_string(),
                title: t.title,
                artist: t.author,
                artist_id: None,
                album: None,
                album_id: None,
                entry_id: None,
                duration: parse_duration(&t.duration),
                thumbnail: thumb(&t.thumbnails),
            })
            .collect())
    }

    pub async fn set_liked(&self, video_id: &str, liked: bool) -> Result<()> {
        let status = if liked { LikeStatus::Liked } else { LikeStatus::Indifferent };
        self.yt.rate_song(VideoID::from_raw(video_id.to_string()), status).await?;
        Ok(())
    }

    /// Suit (`true`) ou ne suit plus (`false`) la chaîne d'un artiste.
    pub async fn set_subscribed(&self, channel_id: &str, subscribed: bool) -> Result<()> {
        let id = ArtistChannelID::from_raw(channel_id.to_string());
        if subscribed {
            self.yt.subscribe_artist(id).await?;
        } else {
            self.yt.unsubscribe_artists([id]).await?;
        }
        Ok(())
    }

    pub async fn add_to_playlist(&self, playlist_id: &str, video_id: &str) -> Result<()> {
        self.yt
            .add_video_items_to_playlist(
                editable_playlist(playlist_id),
                [VideoID::from_raw(video_id.to_string())],
            )
            .await?;
        Ok(())
    }

    /// Crée une playlist privée, avec le titre `video_id` s'il est donné.
    /// Renvoie son identifiant.
    pub async fn create_playlist(&self, title: &str, video_id: Option<&str>) -> Result<String> {
        let query = CreatePlaylistQuery::new(title, None, PrivacyStatus::Private);
        let id = match video_id {
            Some(id) => {
                let first = VideoID::from_raw(id.to_string());
                self.yt.create_playlist(query.with_video_ids([first])).await?
            }
            None => self.yt.create_playlist(query).await?,
        };
        Ok(id.get_raw().to_string())
    }

    pub async fn rename_playlist(&self, playlist_id: &str, title: &str) -> Result<()> {
        let query = EditPlaylistQuery::new_title(editable_playlist(playlist_id), title);
        match self.yt.edit_playlist(query).await? {
            ApiOutcome::Success => Ok(()),
            ApiOutcome::Failure => Err(Error::other("YouTube Music a refusé le nouveau nom")),
        }
    }

    pub async fn delete_playlist(&self, playlist_id: &str) -> Result<()> {
        self.yt.delete_playlist(editable_playlist(playlist_id)).await?;
        Ok(())
    }

    /// `entry_id` : celui du titre à retirer ([`Track::entry_id`]).
    pub async fn remove_from_playlist(&self, playlist_id: &str, entry_id: &str) -> Result<()> {
        let entry = SetVideoID::from_raw(entry_id.to_string());
        self.yt.remove_playlist_items(editable_playlist(playlist_id), [entry]).await?;
        Ok(())
    }

    /// Signale l'écoute à YouTube Music (historique et recommandations).
    pub async fn add_history(&self, video_id: &str) -> Result<()> {
        let url = self.yt.get_song_tracking_url(VideoID::from_raw(video_id.to_string())).await?;
        self.yt.add_history_item(url).await?;
        Ok(())
    }
}

/// Identifiant attendu pour lire une page : préfixé par « VL » (ex. VLLM).
fn playlist_page(id: &str) -> PlaylistID<'static> {
    PlaylistID::from_raw(format!("VL{}", bare_playlist_id(id)))
}

/// Identifiant attendu pour modifier une playlist.
fn editable_playlist(id: &str) -> PlaylistID<'static> {
    PlaylistID::from_raw(bare_playlist_id(id).to_string())
}

/// YouTube Music donne un en-tête modifiable aux seules playlists du compte.
fn has_editable_header(page: &serde_json::Value) -> bool {
    page.pointer(
        "/contents/twoColumnBrowseResultsRenderer/tabs/0/tabRenderer/content/sectionListRenderer/contents/0\
         /musicEditablePlaylistDetailHeaderRenderer",
    )
    .is_some()
}

#[cfg(test)]
mod playlist_tests {
    use super::*;
    use serde_json::{Value, json};

    /// Page d'une playlist d'un titre, dont le menu contient `menu`.
    fn page(menu: Value) -> Value {
        let run = |text: &str, to: Value| json!({ "text": { "runs": [{ "text": text, "navigationEndpoint": to }] } });
        let column = |c: Value| json!({ "musicResponsiveListItemFlexColumnRenderer": c });
        let browse = |id: &str| json!({ "browseEndpoint": { "browseId": id } });
        let music = json!({ "watchEndpointMusicConfig": { "musicVideoType": "MUSIC_VIDEO_TYPE_OMV" } });
        let watch =
            json!({ "watchEndpoint": { "videoId": "v", "watchEndpointMusicSupportedConfigs": music } });
        let radio = json!({ "watchEndpoint": { "playlistId": "RDAMVMv" } });
        let play = json!({ "musicPlayButtonRenderer": { "playNavigationEndpoint": watch } });
        let row = json!({
            "flexColumns": [column(run("Titre", json!({}))), column(run("Chaîne", browse("UC1")))],
            "fixedColumns": [{ "musicResponsiveListItemFixedColumnRenderer": { "text": { "simpleText": "3:45" } } }],
            "overlay": { "musicItemThumbnailOverlayRenderer": { "content": play } },
            "thumbnail": { "musicThumbnailRenderer": { "thumbnail": { "thumbnails": [] } } },
            "menu": { "menuRenderer": {
                "items": [{ "menuNavigationItemRenderer": { "navigationEndpoint": radio } }, menu],
                "topLevelButtons": [{ "likeButtonRenderer": { "likeStatus": "INDIFFERENT" } }],
            } },
        });
        let shelf = json!({ "musicPlaylistShelfRenderer": {
            "contents": [{ "musicResponsiveListItemRenderer": row }]
        } });
        let secondary = json!({ "sectionListRenderer": { "contents": [shelf] } });
        json!({ "contents": { "twoColumnBrowseResultsRenderer": { "secondaryContents": secondary } } })
    }

    fn entry_id(menu: Value) -> Option<String> {
        let query = GetPlaylistTracksQuery::new(playlist_page("p"));
        let items = ytmapi_rs::process_json::<_, BrowserToken>(page(menu).to_string(), query).unwrap();
        let [PlaylistItem::Video(v)] = items.as_slice() else { panic!("{items:?}") };
        v.set_video_id.as_ref().map(|id| id.get_raw().to_string())
    }

    #[test]
    fn only_removable_tracks_have_an_entry() {
        let action = json!([{ "action": "ACTION_REMOVE_VIDEO", "setVideoId": "s1", "removedVideoId": "v" }]);
        let service = json!({ "playlistEditEndpoint": { "playlistId": "p", "actions": action } });
        let remove = json!({ "menuServiceItemRenderer": { "serviceEndpoint": service } });
        assert_eq!(entry_id(remove).as_deref(), Some("s1"));
        assert_eq!(entry_id(json!({ "menuServiceItemRenderer": {} })), None);
    }

    #[test]
    fn refused_removal_is_an_error() {
        let remove = |status: &str| {
            let query = ytmapi_rs::query::RemovePlaylistItemsQuery::new(editable_playlist("p"), []);
            ytmapi_rs::process_json::<_, BrowserToken>(json!({ "status": status }).to_string(), query)
        };
        assert!(remove("STATUS_SUCCEEDED").is_ok());
        assert!(remove("STATUS_FAILED").is_err());
    }

    #[test]
    fn editable_header_marks_own_playlists() {
        let page = |header: &str| {
            let section = json!({ "sectionListRenderer": { "contents": [{ header: {} }] } });
            let tabs = json!([{ "tabRenderer": { "content": section } }]);
            json!({ "contents": { "twoColumnBrowseResultsRenderer": { "tabs": tabs } } })
        };
        assert!(has_editable_header(&page("musicEditablePlaylistDetailHeaderRenderer")));
        assert!(!has_editable_header(&page("musicResponsiveHeaderRenderer")));
    }

    #[test]
    fn prefix_follows_the_request() {
        for id in ["PL1", "VLPL1"] {
            assert_eq!(playlist_page(id).get_raw(), "VLPL1");
            assert_eq!(editable_playlist(id).get_raw(), "PL1");
        }
    }
}

/// Chaîne du premier artiste crédité qui en a une.
fn first_artist(artists: &[ytmapi_rs::parse::ParsedSongArtist]) -> Option<String> {
    artists.iter().find_map(|a| a.id.as_ref()).map(|id| id.get_raw().to_string())
}

/// Album ou single de la page d'un artiste.
fn album_result(a: AlbumResult, artist: &str) -> AlbumInfo {
    AlbumInfo {
        id: a.album_id.get_raw().to_string(),
        subtitle: join_non_empty([artist, &a.year]),
        title: a.title,
        thumbnail: thumb(&a.thumbnails),
    }
}

/// Assemble les morceaux non vides avec « • ».
fn join_non_empty<'a>(parts: impl IntoIterator<Item = &'a str>) -> String {
    parts.into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" • ")
}

#[cfg(test)]
mod join_tests {
    #[test]
    fn join_skips_empty_parts() {
        assert_eq!(super::join_non_empty(["PNL", "2019"]), "PNL • 2019");
        assert_eq!(super::join_non_empty(["PNL", ""]), "PNL");
        assert_eq!(super::join_non_empty(["", ""]), "");
    }
}

pub(crate) const DESKTOP_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36";

/// État de la session lu dans la page d'accueil de YouTube Music.
#[derive(Debug, Default)]
pub(crate) struct Session {
    /// `Some(false)` : YouTube voit un visiteur anonyme, les cookies sont refusés.
    pub logged_in: Option<bool>,
    /// Chaîne active (compte de marque), si ce n'est pas le compte principal.
    pub page_id: Option<String>,
}

/// Lit la session (connecté ou non, chaîne active) dans la page d'accueil de YouTube Music.
pub(crate) async fn detect_session(cookie: &str) -> anyhow::Result<Session> {
    let html = reqwest::Client::builder()
        .http2_max_header_list_size(64 * 1024)
        .build()?
        .get("https://music.youtube.com/")
        .header("Cookie", cookie)
        .header("User-Agent", DESKTOP_UA)
        .send()
        .await?
        .text()
        .await?;
    Ok(Session { logged_in: parse_logged_in(&html), page_id: parse_datasync_page_id(&html) })
}

/// `"LOGGED_IN":true` / `"LOGGED_IN":false` → `Some(bool)` ; absent → `None`.
fn parse_logged_in(html: &str) -> Option<bool> {
    let rest = html.split_once("\"LOGGED_IN\":")?.1;
    if rest.starts_with("true") {
        Some(true)
    } else if rest.starts_with("false") {
        Some(false)
    } else {
        None
    }
}

/// Chaîne de marque active, d'après `DATASYNC_ID` (même format que yt-dlp) :
/// - chaîne de marque : `"page||utilisateur"` → `Some("page")` ;
/// - compte principal : `"utilisateur||"` → `None` (rien après `||`).
fn parse_datasync_page_id(html: &str) -> Option<String> {
    let value = html.split_once("\"DATASYNC_ID\":\"")?.1.split_once('"')?.0;
    let (page, user) = value.split_once("||")?;
    let is_id = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit());
    (is_id(page) && is_id(user)).then(|| page.to_string())
}

/// Toutes les catégories de la recherche ont échoué : une seule erreur, qui
/// reste « session expirée » si l'une d'elles l'était.
fn search_failed(errors: Vec<Error>) -> Error {
    let msg = errors.iter().map(Error::message).collect::<Vec<_>>().join(" ; ");
    if errors.iter().any(Error::is_session_expired) { Error::SessionExpired(msg) } else { Error::Other(msg) }
}

/// Seul endroit où une erreur de ytmapi-rs est classée : code 401 renvoyé par
/// InnerTube, jeton expiré, ou à défaut un message qui parle de connexion.
impl From<ytmapi_rs::Error> for Error {
    fn from(e: ytmapi_rs::Error) -> Self {
        use ytmapi_rs::error::ErrorKind;
        let msg = e.to_string();
        let expired = match e.into_kind() {
            ErrorKind::OtherErrorCodeInResponse { code: 401, .. } | ErrorKind::OAuthTokenExpired { .. } => {
                true
            }
            _ => mentions_auth_failure(&msg),
        };
        if expired { Error::SessionExpired(msg) } else { Error::Other(msg) }
    }
}

/// Heuristique sur le texte de l'erreur : cookies expirés / invalides ?
fn mentions_auth_failure(msg: &str) -> bool {
    let msg = msg.to_lowercase();
    ["401", "unauthenticated", "sign in", "sapisid", "login required"].iter().any(|k| msg.contains(k))
}

#[cfg(test)]
mod brand_tests {
    #[test]
    fn datasync_parsing() {
        use super::parse_datasync_page_id as p;
        // Chaîne de marque : "page||utilisateur".
        assert_eq!(p(r#"x "DATASYNC_ID":"1234||5678" y"#).as_deref(), Some("1234"));
        // Compte principal : "utilisateur||" (#73).
        assert_eq!(p(r#"x "DATASYNC_ID":"5678||" y"#), None);
        assert_eq!(p(r#""DATASYNC_ID":"||5678""#), None);
        assert_eq!(p(r#""DATASYNC_ID":"5678""#), None);
        assert_eq!(p(r#""DATASYNC_ID":"""#), None);
        assert_eq!(p("rien"), None);
    }

    #[test]
    fn logged_in_parsing() {
        use super::parse_logged_in as p;
        assert_eq!(p(r#"x "LOGGED_IN":true, y"#), Some(true));
        assert_eq!(p(r#"x "LOGGED_IN":false, y"#), Some(false));
        assert_eq!(p("rien"), None);
    }
}

#[cfg(test)]
mod session_expired_tests {
    use super::{Error, mentions_auth_failure, search_failed};

    #[test]
    fn auth_failure_messages_are_detected() {
        for msg in [
            "Error code 401 in response: Request is missing required authentication credential",
            "UNAUTHENTICATED",
            "Please sign in to continue",
            "SAPISID cookie not found",
            "Login required",
        ] {
            assert!(mentions_auth_failure(msg), "{msg}");
        }
    }

    #[test]
    fn other_messages_are_not_auth_failures() {
        for msg in ["Error code 500 in response: internal error", "Web error <timeout> received.", ""] {
            assert!(!mentions_auth_failure(msg), "{msg}");
        }
    }

    #[test]
    fn search_keeps_session_expired() {
        let errors = vec![Error::Other("titres : 500".into()), Error::SessionExpired("albums : 401".into())];
        assert_eq!(search_failed(errors), Error::SessionExpired("titres : 500 ; albums : 401".into()));
        let errors = vec![Error::Other("titres : 500".into()), Error::Other("albums : 503".into())];
        assert_eq!(search_failed(errors), Error::Other("titres : 500 ; albums : 503".into()));
    }
}
