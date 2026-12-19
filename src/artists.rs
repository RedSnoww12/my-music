//! Onglet « Artistes » : dernière écoute de chaque artiste suivi (tri
//! « Écoutés récemment »), tri et affichage choisis (`artists.json`), et
//! la logique de filtre et de tri de la liste. Contient aussi l'état de la
//! page d'un artiste.

use crate::api::{ArtistInfo, ArtistPage, Track};
use crate::error::Error;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Ordre de la liste des artistes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArtistSort {
    /// Dernière écoute d'abord ; les artistes jamais écoutés à la fin.
    #[default]
    Recent,
    /// Ordre alphabétique, sans tenir compte des accents ni de la casse.
    Name,
    /// Ordre renvoyé par YouTube Music (abonnements les plus récents d'abord).
    Added,
}

impl ArtistSort {
    pub const ALL: [Self; 3] = [Self::Recent, Self::Name, Self::Added];

    pub fn label(self) -> &'static str {
        match self {
            Self::Recent => "Écoutés récemment",
            Self::Name => "Nom (A → Z)",
            Self::Added => "Ajoutés récemment",
        }
    }
}

/// Présentation de la liste des artistes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArtistLayout {
    #[default]
    Grid,
    List,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Data {
    sort: ArtistSort,
    layout: ArtistLayout,
    /// Id de l'artiste → dernière écoute (secondes depuis 1970).
    played: HashMap<String, u64>,
}

pub struct Artists {
    /// Artistes suivis, dans l'ordre de YouTube Music.
    pub followed: Vec<ArtistInfo>,
    pub loading: bool,
    /// Dernier titre lu dont on a noté les artistes.
    last_track: Option<String>,
    data: Data,
    path: PathBuf,
}

impl Artists {
    pub fn load(dir: &Path) -> Self {
        let path = dir.join("artists.json");
        let data = crate::paths::read_json(&path).unwrap_or_default();
        Self { followed: Vec::new(), loading: false, last_track: None, data, path }
    }

    pub fn sort(&self) -> ArtistSort {
        self.data.sort
    }

    pub fn layout(&self) -> ArtistLayout {
        self.data.layout
    }

    pub fn played(&self) -> &HashMap<String, u64> {
        &self.data.played
    }

    pub fn set_sort(&mut self, sort: ArtistSort) {
        if self.data.sort != sort {
            self.data.sort = sort;
            self.save();
        }
    }

    pub fn set_layout(&mut self, layout: ArtistLayout) {
        if self.data.layout != layout {
            self.data.layout = layout;
            self.save();
        }
    }

    /// Applique la liste des artistes suivis reçue.
    pub fn finish_load(&mut self, result: Result<Vec<ArtistInfo>, Error>) {
        self.loading = false;
        match result {
            Ok(list) => self.followed = list,
            // Les playlists signalent déjà les erreurs de bibliothèque : pas de second toast.
            Err(e) => log::warn!("Artistes suivis : {e}"),
        }
    }

    /// Appelé à chaque image avec le titre en cours : au début de la lecture
    /// d'un nouveau titre, note l'écoute des artistes suivis qu'il crédite.
    pub fn track_seen(&mut self, track: Option<&Track>, playing: bool) {
        let Some(track) = track.filter(|_| playing) else { return };
        if self.last_track.as_deref() == Some(track.video_id.as_str()) {
            return;
        }
        self.last_track = Some(track.video_id.clone());
        let ids: Vec<String> =
            credited(&track.artist, &self.followed).into_iter().map(|a| a.id.clone()).collect();
        for id in ids {
            self.note_played(&id);
        }
    }

    /// Note l'écoute de l'artiste `id` maintenant.
    pub fn note_played(&mut self, id: &str) {
        if id.is_empty() {
            return;
        }
        self.data.played.insert(id.to_owned(), now());
        self.save();
    }

    /// Déconnexion : oublie les artistes et les écoutes ; le tri et l'affichage restent.
    pub fn clear(&mut self) {
        self.followed.clear();
        self.last_track = None;
        self.data.played.clear();
        self.save();
    }

    fn save(&self) {
        crate::paths::write_json(&self.path, &self.data);
    }
}

/// Page d'artiste affichée.
#[derive(Clone)]
pub struct ArtistState {
    pub info: ArtistInfo,
    pub loading: bool,
    pub error: Option<String>,
    pub page: ArtistPage,
    /// Afficher tous les titres plutôt que les plus populaires.
    pub show_all: bool,
    /// Requête « Suivre » / « Ne plus suivre » en cours : on ignore les clics.
    pub follow_pending: bool,
}

impl ArtistState {
    /// Page de `info`, en cours de chargement.
    pub fn new(info: ArtistInfo) -> Self {
        Self {
            info,
            loading: true,
            error: None,
            page: ArtistPage::default(),
            show_all: false,
            follow_pending: false,
        }
    }

    /// Applique la page reçue. Renvoie `true` si elle est arrivée.
    pub fn finish_load(&mut self, result: Result<(ArtistInfo, ArtistPage), Error>) -> bool {
        self.loading = false;
        match result {
            Ok((info, page)) => {
                // Garde la miniature déjà affichée si la page n'en fournit pas.
                let thumbnail = info.thumbnail.or(self.info.thumbnail.take());
                self.info = ArtistInfo { thumbnail, ..info };
                self.page = page;
                true
            }
            Err(e) => {
                self.error = Some(e.to_string());
                false
            }
        }
    }

    /// Bascule « Suivre » tout de suite. Renvoie `false` si une demande est
    /// déjà en cours ou si la page ne permet pas de suivre l'artiste.
    pub fn set_subscribed(&mut self, subscribed: bool) -> bool {
        if self.follow_pending || self.page.channel_id.is_empty() {
            return false;
        }
        // Bascule optimiste : le bouton change tout de suite.
        self.page.subscribed = subscribed;
        self.follow_pending = true;
        true
    }

    /// Réponse de YouTube à `set_subscribed(subscribed)`.
    pub fn settle(&mut self, subscribed: bool, ok: bool) {
        self.follow_pending = false;
        if !ok {
            // Retour à l'état d'avant la bascule optimiste.
            self.page.subscribed = !subscribed;
        }
    }
}

/// Secondes écoulées depuis 1970.
pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Texte de recherche ou nom ramené en minuscules sans accents :
/// « Angèle » et « angele » donnent la même chose.
pub fn fold(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.trim().chars().flat_map(char::to_lowercase) {
        match c {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' => out.push('a'),
            'ç' | 'ć' | 'č' => out.push('c'),
            'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ě' => out.push('e'),
            'ì' | 'í' | 'î' | 'ï' | 'ī' => out.push('i'),
            'ñ' | 'ń' | 'ň' => out.push('n'),
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' => out.push('o'),
            'ù' | 'ú' | 'û' | 'ü' | 'ū' | 'ů' => out.push('u'),
            'ý' | 'ÿ' => out.push('y'),
            'š' | 'ś' => out.push('s'),
            'ž' | 'ź' | 'ż' => out.push('z'),
            'œ' => out.push_str("oe"),
            'æ' => out.push_str("ae"),
            'ß' => out.push_str("ss"),
            c => out.push(c),
        }
    }
    out
}

/// Artistes de `artists` dont le nom contient `query`, dans l'ordre `sort`.
pub fn arrange<'a>(
    artists: &'a [ArtistInfo],
    query: &str,
    sort: ArtistSort,
    played: &HashMap<String, u64>,
) -> Vec<&'a ArtistInfo> {
    let query = fold(query);
    let mut out: Vec<(String, &ArtistInfo)> = artists
        .iter()
        .map(|a| (fold(&a.name), a))
        .filter(|(name, _)| query.is_empty() || name.contains(&query))
        .collect();
    let by_name = |a: &(String, &ArtistInfo), b: &(String, &ArtistInfo)| -> Ordering {
        a.0.cmp(&b.0).then_with(|| a.1.name.cmp(&b.1.name))
    };
    match sort {
        // `sort_by` est stable : l'ordre de YouTube Music est gardé.
        ArtistSort::Added => {}
        ArtistSort::Name => out.sort_by(by_name),
        ArtistSort::Recent => out.sort_by(|a, b| {
            let (pa, pb) = (played.get(&a.1.id), played.get(&b.1.id));
            // Plus récent d'abord ; `None` (jamais écouté) après tous les autres.
            pb.cmp(&pa).then_with(|| by_name(a, b))
        }),
    }
    out.into_iter().map(|(_, a)| a).collect()
}

/// Artistes suivis crédités sur un titre dont le champ artiste vaut
/// `credit` (« Angèle, Damso », « Daft Punk & Pharrell Williams »…).
pub fn credited<'a>(credit: &str, followed: &'a [ArtistInfo]) -> Vec<&'a ArtistInfo> {
    let mut names: Vec<String> = Vec::new();
    for part in credit.split([',', '&']) {
        let part = fold(part);
        // « X feat. Y », « X ft. Y », « X x Y » : on garde chaque nom.
        let mut rest = part.as_str();
        for sep in [" feat. ", " feat ", " ft. ", " x ", " et ", " and "] {
            if let Some((a, b)) = rest.split_once(sep) {
                names.push(a.trim().to_owned());
                rest = b;
            }
        }
        names.push(rest.trim().to_owned());
    }
    names.retain(|n| !n.is_empty());
    followed.iter().filter(|a| names.contains(&fold(&a.name))).collect()
}

/// « il y a 5 min » pour une écoute à `then`, vue à `now` (en secondes).
pub fn ago(then: u64, now: u64) -> String {
    let s = now.saturating_sub(then);
    match s {
        0..60 => "à l'instant".to_owned(),
        60..3_600 => format!("il y a {} min", s / 60),
        3_600..86_400 => format!("il y a {} h", s / 3_600),
        86_400..2_592_000 => format!("il y a {} j", s / 86_400),
        2_592_000..31_536_000 => format!("il y a {} mois", s / 2_592_000),
        _ => "il y a plus d'un an".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn artist(id: &str, name: &str) -> ArtistInfo {
        ArtistInfo { id: id.into(), name: name.into(), subtitle: String::new(), thumbnail: None }
    }

    fn names(list: &[&ArtistInfo]) -> Vec<String> {
        list.iter().map(|a| a.name.clone()).collect()
    }

    fn sample() -> Vec<ArtistInfo> {
        vec![
            artist("1", "Stromae"),
            artist("2", "angèle"),
            artist("3", "Aya Nakamura"),
            artist("4", "Ólafur Arnalds"),
            artist("5", "Damso"),
        ]
    }

    #[test]
    fn search_ignores_case_and_accents() {
        let a = sample();
        let played = HashMap::new();
        assert_eq!(names(&arrange(&a, "ANGELE", ArtistSort::Added, &played)), ["angèle"]);
        assert_eq!(names(&arrange(&a, "olaf", ArtistSort::Added, &played)), ["Ólafur Arnalds"]);
        assert_eq!(arrange(&a, "  ", ArtistSort::Added, &played).len(), 5);
        assert!(arrange(&a, "zzz", ArtistSort::Added, &played).is_empty());
    }

    #[test]
    fn name_sort_ignores_case_and_accents() {
        let a = sample();
        let list = arrange(&a, "", ArtistSort::Name, &HashMap::new());
        assert_eq!(names(&list), ["angèle", "Aya Nakamura", "Damso", "Ólafur Arnalds", "Stromae"]);
    }

    #[test]
    fn added_keeps_youtube_order() {
        let a = sample();
        let list = arrange(&a, "", ArtistSort::Added, &HashMap::new());
        assert_eq!(names(&list), ["Stromae", "angèle", "Aya Nakamura", "Ólafur Arnalds", "Damso"]);
    }

    #[test]
    fn recent_first_then_never_played_by_name() {
        let a = sample();
        let played = HashMap::from([("5".to_owned(), 100), ("1".to_owned(), 300)]);
        let list = arrange(&a, "", ArtistSort::Recent, &played);
        assert_eq!(names(&list), ["Stromae", "Damso", "angèle", "Aya Nakamura", "Ólafur Arnalds"]);
    }

    #[test]
    fn credits_match_followed_artists() {
        let a = vec![artist("1", "Daft Punk"), artist("2", "Angèle"), artist("3", "Pharrell Williams")];
        let ids = |credit: &str| credited(credit, &a).iter().map(|x| x.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids("Daft Punk & Pharrell Williams"), ["1", "3"]);
        assert_eq!(ids("angele, Damso"), ["2"]);
        assert_eq!(ids("Daft Punk feat. Pharrell Williams"), ["1", "3"]);
        assert!(ids("Daft Punkers").is_empty());
    }

    #[test]
    fn ago_labels() {
        assert_eq!(ago(1_000, 1_030), "à l'instant");
        assert_eq!(ago(0, 125), "il y a 2 min");
        assert_eq!(ago(0, 7_200), "il y a 2 h");
        assert_eq!(ago(0, 3 * 86_400), "il y a 3 j");
        assert_eq!(ago(0, 65 * 86_400), "il y a 2 mois");
        assert_eq!(ago(0, 400 * 86_400), "il y a plus d'un an");
        // Horloge reculée : pas de dépassement.
        assert_eq!(ago(500, 100), "à l'instant");
    }

    #[test]
    fn saved_and_reloaded() {
        let dir = std::env::temp_dir().join(format!("my-music-artists-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut s = Artists::load(&dir);
        assert_eq!((s.sort(), s.layout()), (ArtistSort::Recent, ArtistLayout::Grid));
        s.set_sort(ArtistSort::Name);
        s.set_layout(ArtistLayout::List);
        s.note_played("UC1");
        let back = Artists::load(&dir);
        assert_eq!((back.sort(), back.layout()), (ArtistSort::Name, ArtistLayout::List));
        assert!(back.played().contains_key("UC1"));
        s.clear();
        let back = Artists::load(&dir);
        assert!(back.played().is_empty());
        assert_eq!(back.sort(), ArtistSort::Name);
        std::fs::remove_dir_all(&dir).unwrap();
    }
    #[test]
    fn plays_of_followed_artists_are_noted_once_per_track() {
        let dir = std::env::temp_dir().join(format!("my-music-seen-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut artists = Artists::load(&dir);
        artists.followed = vec![artist("1", "Angèle"), artist("2", "Damso")];
        let track = Track {
            video_id: "a".into(),
            title: "a".into(),
            artist: "Angèle".into(),
            album: None,
            duration: None,
            thumbnail: None,
            artist_id: None,
            album_id: None,
            entry_id: None,
        };
        // En pause : ce n'est pas une écoute.
        artists.track_seen(Some(&track), false);
        assert!(artists.played().is_empty());
        artists.track_seen(Some(&track), true);
        assert_eq!(artists.played().keys().collect::<Vec<_>>(), ["1"]);
        // Même titre à l'image suivante : rien de plus.
        artists.data.played.clear();
        artists.track_seen(Some(&track), true);
        assert!(artists.played().is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn page_keeps_the_thumbnail_already_shown() {
        let shown = ArtistInfo { thumbnail: Some("ancienne".into()), ..artist("1", "Air") };
        let mut state = ArtistState::new(shown);
        assert!(!state.finish_load(Err(Error::other("hors ligne"))));
        assert!(!state.loading && state.error.is_some());
        assert!(state.finish_load(Ok((artist("1", "AIR"), ArtistPage::default()))));
        assert_eq!((state.info.name.as_str(), state.info.thumbnail.as_deref()), ("AIR", Some("ancienne")));
    }

    #[test]
    fn follow_clicks_are_ignored_while_pending() {
        let mut state = ArtistState::new(artist("1", "Air"));
        // Page sans chaîne : on ne peut pas suivre.
        assert!(!state.set_subscribed(true));
        state.page.channel_id = "UC1".into();
        assert!(state.set_subscribed(true));
        assert!(!state.set_subscribed(false));
        assert!(state.page.subscribed);
        state.settle(true, true);
        assert!(state.page.subscribed && !state.follow_pending);
    }
}
