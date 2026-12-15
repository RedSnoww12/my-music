//! Onglet « Artistes » : dernière écoute de chaque artiste suivi (tri
//! « Écoutés récemment »), tri et affichage choisis (`artists.json`), et
//! la logique de filtre et de tri de la liste.

use crate::api::ArtistInfo;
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
    data: Data,
    path: PathBuf,
}

impl Artists {
    pub fn load(dir: &Path) -> Self {
        let path = dir.join("artists.json");
        Self { data: crate::paths::read_json(&path).unwrap_or_default(), path }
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

    /// Note l'écoute de l'artiste `id` maintenant.
    pub fn note_played(&mut self, id: &str) {
        if id.is_empty() {
            return;
        }
        self.data.played.insert(id.to_owned(), now());
        self.save();
    }

    /// Oublie les écoutes (déconnexion) ; le tri et l'affichage restent.
    pub fn clear_played(&mut self) {
        self.data.played.clear();
        self.save();
    }

    fn save(&self) {
        crate::paths::write_json(&self.path, &self.data);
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
        s.clear_played();
        let back = Artists::load(&dir);
        assert!(back.played().is_empty());
        assert_eq!(back.sort(), ArtistSort::Name);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
