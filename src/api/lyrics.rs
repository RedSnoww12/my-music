//! Paroles en texte simple : lecture des deux réponses de YouTube Music, la
//! page « En lecture » du titre, puis la page de ses paroles.
//!
//! Les requêtes viennent de `ytmapi-rs`, mais sa lecture des réponses prend
//! l'absence de paroles pour une erreur : on lit donc le JSON ici.

use super::{Api, Error, Result};
use serde_json::Value;
use ytmapi_rs::YtMusic;
use ytmapi_rs::auth::AuthToken;
use ytmapi_rs::common::{LyricsID, VideoID, YoutubeID};
use ytmapi_rs::json::from_json;
use ytmapi_rs::query::{GetLyricsIDQuery, GetLyricsQuery};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lyrics {
    pub text: String,
    /// Fournisseur des paroles, par exemple « Musixmatch ».
    pub source: Option<String>,
}

/// Début de l'identifiant d'une page de paroles. Pour un podcast, le même
/// onglet mène à la description de l'épisode (`MPPE`).
const LYRICS_PAGE: &str = "MPLY";

impl Api {
    /// Paroles d'un titre ; `None` si YouTube Music n'en a pas.
    pub async fn lyrics(&self, video_id: &str) -> Result<Option<Lyrics>> {
        fetch(&self.yt, video_id).await
    }
}

async fn fetch<A: AuthToken>(yt: &YtMusic<A>, video_id: &str) -> Result<Option<Lyrics>> {
    let query = GetLyricsIDQuery::new(VideoID::from_raw(video_id));
    let Some(id) = lyrics_id(&from_json(yt.json_query(query).await?)?)? else { return Ok(None) };
    let query = GetLyricsQuery::new(LyricsID::from_raw(id));
    parse(&from_json(yt.json_query(query).await?)?)
}

/// Page des paroles, d'après l'onglet « Paroles » ; grisé, il n'y en a pas.
fn lyrics_id(next: &Value) -> Result<Option<String>> {
    const TAB: &str = "/contents/singleColumnMusicWatchNextResultsRenderer/tabbedRenderer\
                       /watchNextTabbedResultsRenderer/tabs/1/tabRenderer";
    let tab = next.pointer(TAB).ok_or_else(|| Error::other("paroles : onglet introuvable"))?;
    if tab["unselectable"] == true {
        return Ok(None);
    }
    let id = tab.pointer("/endpoint/browseEndpoint/browseId").and_then(Value::as_str);
    Ok(id.filter(|id| id.starts_with(LYRICS_PAGE)).map(str::to_owned))
}

fn parse(page: &Value) -> Result<Option<Lyrics>> {
    // « Lyrics not available »
    if page.pointer("/contents/messageRenderer").is_some() {
        return Ok(None);
    }
    let shelf = page
        .pointer("/contents/sectionListRenderer/contents/0/musicDescriptionShelfRenderer")
        .ok_or_else(|| Error::other("paroles : réponse inattendue"))?;
    let text = runs(&shelf["description"]).replace('\r', "").trim().to_owned();
    let source = runs(&shelf["footer"]);
    let source = source.trim_start_matches("Source").trim_start_matches([' ', '\u{a0}', ':']).trim();
    let source = (!source.is_empty()).then(|| source.to_owned());
    Ok((!text.is_empty()).then_some(Lyrics { text, source }))
}

/// Texte d'un champ, découpé en morceaux par YouTube.
fn runs(field: &Value) -> String {
    let runs = field["runs"].as_array().map_or(&[][..], Vec::as_slice);
    runs.iter().filter_map(|r| r["text"].as_str()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use ytmapi_rs::auth::noauth::NoAuthToken;

    fn next(tab: Value) -> Value {
        json!({ "contents": { "singleColumnMusicWatchNextResultsRenderer": { "tabbedRenderer": {
            "watchNextTabbedResultsRenderer": { "tabs": [{}, { "tabRenderer": tab }] }
        }}}})
    }

    fn tab(id: &str) -> Value {
        json!({ "title": "Lyrics", "endpoint": { "browseEndpoint": { "browseId": id } } })
    }

    fn page(shelf: Value) -> Value {
        json!({ "contents": { "sectionListRenderer": {
            "contents": [{ "musicDescriptionShelfRenderer": shelf }]
        }}})
    }

    #[test]
    fn lyrics_tab_gives_the_page() {
        assert_eq!(lyrics_id(&next(tab("MPLYt_abc"))), Ok(Some("MPLYt_abc".into())));
    }

    #[test]
    fn tab_without_lyrics_is_not_an_error() {
        let mut disabled = tab("MPLYt_abc");
        disabled["unselectable"] = true.into();
        assert_eq!(lyrics_id(&next(disabled)), Ok(None));
        assert_eq!(lyrics_id(&next(json!({ "title": "Lyrics" }))), Ok(None));
        assert_eq!(lyrics_id(&next(tab("MPPEabc"))), Ok(None), "description d'un podcast");
    }

    #[test]
    fn text_and_source_are_read() {
        let shelf = json!({
            "description": { "runs": [{ "text": "Un vers\r\ninventé\r\n" }, { "text": "\r\nFin\r\n" }] },
            "footer": { "runs": [{ "text": "Source: Exemple" }] },
        });
        let lyrics = Lyrics { text: "Un vers\ninventé\n\nFin".into(), source: Some("Exemple".into()) };
        assert_eq!(parse(&page(shelf)), Ok(Some(lyrics)));
        let shelf = json!({ "description": { "runs": [{ "text": "Un vers" }] } });
        assert_eq!(parse(&page(shelf)), Ok(Some(Lyrics { text: "Un vers".into(), source: None })));
    }

    #[test]
    fn missing_lyrics_differ_from_an_unknown_answer() {
        let message = json!({ "runs": [{ "text": "Lyrics not available" }] });
        let none = json!({ "contents": { "messageRenderer": { "text": message } } });
        assert_eq!(parse(&none), Ok(None));
        assert!(parse(&json!({ "contents": {} })).is_err());
        assert!(lyrics_id(&json!({})).is_err());
    }

    /// Vrai appel à YouTube Music, sans compte. Le texte n'est pas affiché.
    /// `cargo test real_lyrics -- --ignored --nocapture`
    #[tokio::test]
    #[ignore = "réseau"]
    async fn real_lyrics_without_account() {
        // `new_unauthenticated` ne sait plus lire la page d'accueil : jeton fait à la main.
        let token = json!({ "create_time": chrono::Utc::now(), "visitor_id": "" });
        let yt = YtMusic::from_auth_token(serde_json::from_value::<NoAuthToken>(token).unwrap());
        let lyrics = fetch(&yt, "dQw4w9WgXcQ").await.unwrap().expect("titre avec paroles");
        println!("{} lignes, source {:?}", lyrics.text.lines().count(), lyrics.source);
        assert!(lyrics.text.lines().count() > 10 && lyrics.source.is_some());
        assert_eq!(fetch(&yt, "CNXNLkqa3d4").await, Ok(None), "piano seul");
        assert_eq!(fetch(&yt, "KOgtVwmoMp4").await, Ok(None), "podcast");
    }
}
