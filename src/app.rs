//! Application egui : état de l'interface, navigation, et réception des
//! résultats des tâches réseau. L'interface ne fait que lire l'état du
//! lecteur et lui envoyer des commandes.

use crate::api::{self, AlbumInfo, Api, ArtistInfo, ArtistPage, PlaylistInfo, SearchResults, Track};
use crate::artists::{ArtistState, Artists};
use crate::config::Config;
use crate::error::Error;
use crate::history::History;
use crate::liked::Liked;
use crate::platform::{self, media_keys::MediaKeys, tray::Tray};
use crate::player::{Command, PlayerHandle};
use crate::search::Search;
use crate::signin;
use crate::update::Updates;
use crate::{auth, ui};
use crossbeam_channel::{Receiver, Sender};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Messages envoyés à l'interface par les tâches asynchrones et le système.
pub enum UiMsg {
    ShowWindow,
    Connected {
        result: Result<Api, Error>,
        cookie: String,
        save: bool,
    },
    /// Fenêtre Google refermée : les cookies, ou `None` si la connexion est abandonnée.
    GoogleSignIn(anyhow::Result<Option<String>>),
    Library(Result<Vec<PlaylistInfo>, Error>),
    /// Page des titres aimés, pendant leur chargement.
    LikedPage {
        load: u64,
        tracks: Vec<Track>,
    },
    Liked {
        /// Numéro donné par `Liked::start_load`.
        load: u64,
        result: Result<Vec<Track>, Error>,
    },
    Lyrics {
        /// Numéro donné par `Lyrics::start_load`.
        load: u64,
        result: Result<Option<api::Lyrics>, Error>,
    },
    LibraryArtists(Result<Vec<ArtistInfo>, Error>),
    Artist {
        id: String,
        result: Result<(ArtistInfo, ArtistPage), Error>,
    },
    /// Page d'une playlist, pendant son chargement.
    ListPage {
        load: u64,
        tracks: Vec<Track>,
    },
    List {
        /// Valeur de `ListState::load` à la demande.
        load: u64,
        result: Result<TrackList, Error>,
    },
    Search {
        query: String,
        result: Result<SearchResults, Error>,
    },
    /// Suggestions de YouTube Music pour le texte `query` du champ.
    Suggestions {
        query: String,
        result: Result<Vec<String>, Error>,
    },
    Toast(ToastKind, String),
    /// Réponse à « J'aime » : en cas d'erreur, le cœur revient à l'état d'avant.
    LikeChanged {
        /// Numéro donné par `Liked::set`.
        change: u64,
        result: Result<(), Error>,
    },
    /// Réponse à « Suivre » / « Ne plus suivre » : en cas d'erreur, la page
    /// de l'artiste revient à l'état d'avant.
    SubscriptionChanged {
        artist_id: String,
        name: String,
        subscribed: bool,
        result: Result<(), Error>,
    },
    /// Titres d'une collection lancée depuis sa carte (bouton ▶).
    PlayTracks {
        /// Valeur de `App::play_request` à la demande.
        request: u64,
        collection: Collection,
        result: Result<Vec<Track>, Error>,
    },
    /// Résultat d'une vérification (`manual` : lancée depuis les réglages).
    UpdateChecked {
        manual: bool,
        result: Result<Option<crate::update::Update>, String>,
    },
    /// Fin du téléchargement et de l'installation lancés avec `progress`.
    UpdateInstalled {
        progress: Arc<crate::update::Progress>,
        result: Result<crate::update::Relaunch, String>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum View {
    Login,
    Home,
    Search,
    Library,
    /// Artistes suivis : recherche, tri, grille ou liste.
    Artists,
    Liked,
    Playlist(String),
    Album(String),
    Artist(String),
    Queue,
    Settings,
    /// « En lecture » : plein écran, sans barre latérale ni lecteur flottant.
    NowPlaying,
}

/// Une liste de titres affichée (playlist, album).
#[derive(Debug, Clone, Default)]
pub struct TrackList {
    pub title: String,
    pub subtitle: String,
    pub thumbnail: Option<String>,
    pub tracks: Vec<Track>,
}

pub use crate::api::Collection;

/// Actions demandées par les vues ; appliquées après le dessin pour éviter
/// les conflits d'emprunt.
pub enum Action {
    Navigate(View),
    FocusSearch,
    OpenPlaylist(PlaylistInfo),
    OpenAlbum(AlbumInfo),
    OpenArtist(ArtistInfo),
    PlayList(Vec<Track>, usize),
    PlayCollection(Collection),
    PlayShuffled(Vec<Track>),
    PlayNext(Track),
    Enqueue(Vec<Track>),
    SetLiked(Track, bool),
    /// « Copier le lien » : met le lien YouTube Music du titre dans le presse-papiers.
    CopyLink(Track),
    /// Suivre (`true`) ou ne plus suivre l'artiste de la page affichée.
    SetSubscribed(bool),
    AddToPlaylist {
        playlist: PlaylistInfo,
        track: Track,
    },
    Player(Command),
    Search(String),
    /// Demande les suggestions pour ce début de recherche.
    Suggest(String),
    /// Retire une recherche des recherches récentes.
    ForgetSearch(String),
    /// « Effacer l'historique » des recherches.
    ClearSearches,
    Login(String),
    /// « Se connecter avec Google » : ouvre la fenêtre de connexion.
    GoogleSignIn,
    /// Montre ou cache l'import des cookies.
    ToggleCookieImport,
    /// « Réessayer » : se connecte avec les cookies enregistrés.
    Reconnect,
    /// « Se connecter autrement » : montre le formulaire de connexion.
    ShowLoginForm,
    ImportCookieFile,
    Logout,
    SaveConfig(Config),
    DismissUpdate,
    /// « Mettre à jour et redémarrer ».
    InstallUpdate,
    CancelUpdate,
    /// « Rechercher une mise à jour » (réglages).
    CheckUpdate,
    /// Demande les paroles du titre (son identifiant).
    LoadLyrics(String),
    /// F5 et « Réessayer » : recharge la page affichée.
    Reload,
    /// Page précédente, puis « Suivant » pour y revenir.
    Back,
    Forward,
    /// Ouvre l'artiste ou l'album d'un titre, si YouTube Music a donné son identifiant.
    OpenArtistOf(Track),
    OpenAlbumOf(Track),
    /// Coupe le son, ou rend le volume d'avant.
    ToggleMute,
    Hide,
}

pub struct LoginState {
    pub input: String,
    pub busy: bool,
    pub error: Option<String>,
    /// Des cookies sont enregistrés et YouTube ne les a pas refusés : on propose
    /// de réessayer au lieu de demander une nouvelle connexion.
    pub reconnect: bool,
    /// La fenêtre de connexion de Google est ouverte (`busy` l'est aussi).
    pub google: bool,
    /// L'import des cookies est déplié : seule méthode là où la fenêtre n'existe pas.
    pub manual: bool,
    /// Connexion Google faite, pas encore vérifiée : si le réseau coupe à ce
    /// moment-là, « Réessayer » la reprend sans rouvrir la fenêtre.
    unverified: Option<String>,
}

/// Genre d'une notification : donne son icône et sa couleur.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Success,
    Info,
    Error,
}

/// Notification affichée quelques secondes au-dessus du lecteur.
pub struct Toast {
    pub kind: ToastKind,
    pub text: String,
    pub at: Instant,
}

#[derive(Clone)]
pub struct ListState {
    pub view: View,
    pub loading: bool,
    pub error: Option<Error>,
    pub list: TrackList,
    /// Tous les titres sont là : ils restent affichés pendant une actualisation.
    complete: bool,
    /// Numéro du chargement : les réponses plus anciennes sont ignorées.
    load: u64,
}

impl ListState {
    fn empty() -> Self {
        Self {
            view: View::Library,
            loading: false,
            error: None,
            list: TrackList::default(),
            complete: false,
            load: 0,
        }
    }

    /// Liste encore incomplète, en cours de chargement.
    pub fn partial(&self) -> bool {
        self.loading && !self.complete
    }
}

/// Liste lancée avant la fin de son chargement : la suite ira dans la file.
struct Rest {
    /// `View::Liked` ou la liste ouverte.
    liked: bool,
    load: u64,
    /// Titres déjà envoyés au lecteur.
    from: usize,
}

/// Page de l'historique de navigation.
pub struct Page {
    pub view: View,
    /// Identifie le défilement de cette page : « Retour » le retrouve, une
    /// nouvelle ouverture repart du haut.
    pub visit: u64,
    filter: String,
    /// Titres ou artiste déjà chargés, si une autre page a pris leur place.
    list: Option<Rc<ListState>>,
    artist: Option<Rc<ArtistState>>,
}

/// Nombre de pages gardées par « Retour » : leurs titres restent en mémoire.
const PAGES: usize = 20;

pub struct App {
    pub rt: tokio::runtime::Handle,
    pub data_dir: PathBuf,
    pub player: PlayerHandle,
    pub api: Option<Api>,
    pub ui_tx: Sender<UiMsg>,
    ui_rx: Receiver<UiMsg>,
    pub ctx: egui::Context,
    pub view: View,
    pub login: LoginState,
    pub library: Vec<PlaylistInfo>,
    pub library_loading: bool,
    /// Artistes suivis, tri, affichage et dernières écoutes de l'onglet Artistes.
    pub artists: Artists,
    /// Page d'artiste affichée.
    pub artist: Option<ArtistState>,
    pub liked: Liked,
    pub search: Search,
    pub list: ListState,
    pub settings_draft: Option<Config>,
    pub toasts: Vec<Toast>,
    /// Dernière valeur de `PlayerState::crashed` signalée.
    crashes_seen: u32,
    /// Section « Avancé » des réglages ouverte (`None` : ouverte seulement si yt-dlp manque).
    pub settings_advanced: Option<bool>,
    /// PO token affiché en clair.
    pub show_po_token: bool,
    pub lyrics: crate::lyrics::Lyrics,
    pub queue_cache: (u64, Vec<Track>),
    pub hologram: crate::ui::hologram::Hologram,
    /// Nouvelle version disponible (bandeau dans le menu de gauche).
    pub updates: Updates,
    /// Playlists, albums et artistes ouverts récemment (accueil).
    pub history: History,
    /// Couleur dominante des pochettes (haut des pages teinté).
    pub cover_colors: ui::cover_color::CoverColors,
    /// Texte du champ « Filtrer » de la liste ouverte (ou de la recherche
    /// de l'onglet Artistes).
    pub list_filter: String,
    /// Pages quittées (« Retour ») et pages d'où l'on est revenu (« Suivant »).
    pub back: Vec<Page>,
    pub forward: Vec<Page>,
    /// Numéro de la page affichée, unique : voir [`Page::visit`].
    pub visit: u64,
    visits: u64,
    /// File d'attente ouverte à côté de la page (ou de « En lecture »).
    pub queue_open: bool,
    /// Volume à rendre quand on rétablit le son.
    unmuted: f32,
    /// Numéro de la dernière lecture demandée : une collection qui finit de
    /// charger après une autre demande n'est pas lue.
    play_request: u64,
    /// Dernier numéro donné à `ListState::load`.
    list_loads: u64,
    rest: Option<Rest>,
    media: Option<MediaKeys>,
    _tray: Option<Tray>,
    hidden: bool,
}

impl App {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        rt: tokio::runtime::Handle,
        data_dir: PathBuf,
        player: PlayerHandle,
        ui_tx: Sender<UiMsg>,
        ui_rx: Receiver<UiMsg>,
        media_updates: Receiver<crate::player::MediaUpdate>,
    ) -> Self {
        let ctx = cc.egui_ctx.clone();
        ui::theme::apply(&ctx);
        egui_extras::install_image_loaders(&ctx);

        let show: platform::tray::ShowFn = {
            let (tx, ctx) = (ui_tx.clone(), ctx.clone());
            std::sync::Arc::new(move || {
                let _ = tx.send(UiMsg::ShowWindow);
                ctx.request_repaint();
            })
        };
        let tray = platform::tray::start(player.tx.clone(), show.clone(), &rt);
        let media =
            platform::media_keys::start(window_hwnd(cc), media_updates, player.tx.clone(), move || show());

        // Reprise de la dernière session, en pause.
        if let Some(session) = crate::session::Session::load(&data_dir) {
            player.send(Command::Restore(session));
        }

        let mut app = Self::build(ctx, rt, data_dir, player, (ui_tx, ui_rx), media, tray);
        app.reconnect();
        let check_updates = app.player.state.lock().map(|s| s.config.check_updates).unwrap_or(true);
        if check_updates {
            app.check_update(false);
        }
        app
    }

    /// État de départ, sans rien lancer.
    fn build(
        ctx: egui::Context,
        rt: tokio::runtime::Handle,
        data_dir: PathBuf,
        player: PlayerHandle,
        (ui_tx, ui_rx): (Sender<UiMsg>, Receiver<UiMsg>),
        media: Option<MediaKeys>,
        tray: Option<Tray>,
    ) -> Self {
        let history = History::load(&data_dir);
        let search = Search::load(&data_dir);
        let artists = Artists::load(&data_dir);
        Self {
            rt,
            data_dir,
            player,
            api: None,
            ui_tx,
            ui_rx,
            ctx,
            view: View::Login,
            login: LoginState {
                input: String::new(),
                busy: false,
                error: None,
                reconnect: false,
                google: false,
                manual: !signin::AVAILABLE,
                unverified: None,
            },
            library: Vec::new(),
            library_loading: false,
            artists,
            artist: None,
            liked: Liked::default(),
            search,
            list: ListState::empty(),
            settings_draft: None,
            toasts: Vec::new(),
            crashes_seen: 0,
            settings_advanced: None,
            show_po_token: false,
            lyrics: Default::default(),
            queue_cache: (u64::MAX, Vec::new()),
            hologram: Default::default(),
            updates: Updates::default(),
            history,
            cover_colors: Default::default(),
            list_filter: String::new(),
            back: Vec::new(),
            forward: Vec::new(),
            visit: 0,
            visits: 0,
            queue_open: false,
            unmuted: 0.5,
            play_request: 0,
            list_loads: 0,
            rest: None,
            media,
            _tray: tray,
            hidden: false,
        }
    }

    // -----------------------------------------------------------------------
    // Tâches asynchrones

    /// Lance une tâche sur le runtime tokio puis réveille l'interface.
    fn spawn<F>(&self, fut: F)
    where
        F: std::future::Future<Output = UiMsg> + Send + 'static,
    {
        let (tx, ctx) = (self.ui_tx.clone(), self.ctx.clone());
        self.rt.spawn(async move {
            let _ = tx.send(fut.await);
            ctx.request_repaint();
        });
    }

    /// Transmet à l'interface chaque page d'une liste dès son arrivée.
    fn page_sender<F: Fn(Vec<Track>) -> UiMsg + Send>(&self, msg: F) -> impl Fn(&[Track]) + Send + use<F> {
        let (tx, ctx) = (self.ui_tx.clone(), self.ctx.clone());
        move |tracks| {
            let _ = tx.send(msg(tracks.to_vec()));
            ctx.request_repaint();
        }
    }

    /// Connexion avec les cookies enregistrés, s'il y en a.
    fn reconnect(&mut self) {
        self.reconnect_with(auth::load_cookie(&self.data_dir));
    }

    /// Suite de `reconnect`, à part pour les tests : `saved` vient du trousseau.
    fn reconnect_with(&mut self, saved: anyhow::Result<Option<String>>) {
        self.login.reconnect = !matches!(saved, Ok(None));
        self.login.error = None;
        match saved {
            Ok(Some(cookie)) => self.connect(cookie, false),
            Ok(None) => {}
            Err(e) => {
                log::warn!("Cookies enregistrés : {e:#}");
                self.login.error = Some(KEYRING_ERROR.into());
            }
        }
    }

    fn connect(&mut self, cookie: String, save: bool) {
        self.login.busy = true;
        self.login.error = None;
        self.spawn(async move {
            let result = Api::connect(&cookie).await;
            UiMsg::Connected { result, cookie, save }
        });
    }

    fn google_sign_in(&mut self) {
        if self.login.busy {
            return;
        }
        self.login.busy = true;
        self.login.google = true;
        self.login.error = None;
        let dir = self.data_dir.clone();
        self.spawn(async move { UiMsg::GoogleSignIn(signin::sign_in(&dir).await) });
    }

    /// Demande à GitHub la dernière version publiée. Au démarrage (`manual`
    /// faux), silencieux en cas d'erreur (hors ligne, limite de l'API) : ce
    /// n'est qu'une information. Depuis les réglages, le résultat s'affiche.
    fn check_update(&mut self, manual: bool) {
        if !self.updates.start_check(manual) {
            return;
        }
        self.spawn(async move {
            let result = crate::update::check().await.map_err(|e| {
                log::debug!("Vérification des mises à jour impossible : {e:#}");
                e.to_string()
            });
            UiMsg::UpdateChecked { manual, result }
        });
    }

    /// Télécharge, vérifie et installe la nouvelle version, sur clic seulement.
    fn install_update(&mut self) {
        let Some((installer, progress)) = self.updates.start_install() else { return };
        self.spawn(async move {
            let result =
                crate::update::download_and_install(installer, progress.clone()).await.map_err(|e| {
                    log::warn!("Mise à jour impossible : {e:#}");
                    // Message court pour le bandeau ; le détail reste dans le journal.
                    e.to_string()
                });
            UiMsg::UpdateInstalled { progress, result }
        });
    }

    pub fn reload_library(&mut self) {
        let Some(api) = self.api.clone() else { return };
        self.library_loading = true;
        self.spawn(async move { UiMsg::Library(api.library_playlists().await) });
        self.reload_artists();
    }

    /// Recharge les artistes suivis.
    pub fn reload_artists(&mut self) {
        let Some(api) = self.api.clone() else { return };
        self.artists.loading = true;
        self.spawn(async move { UiMsg::LibraryArtists(api.library_artists().await) });
    }

    fn open_artist(&mut self, info: ArtistInfo) {
        if self.api.is_none() {
            return;
        }
        let id = info.id.clone();
        self.artists.note_played(&id);
        self.navigate(View::Artist(id));
        self.load_artist(info);
    }

    /// Charge la page d'un artiste, sans changer de vue.
    fn load_artist(&mut self, info: ArtistInfo) {
        let Some(api) = self.api.clone() else { return };
        let id = info.id.clone();
        self.stash_artist();
        self.artist = Some(ArtistState::new(info));
        self.spawn(async move {
            let result = api.artist(&id).await;
            UiMsg::Artist { id, result }
        });
    }

    pub fn reload_liked(&mut self) {
        let Some(api) = self.api.clone() else { return };
        let load = self.liked.start_load();
        let on_page = self.page_sender(move |tracks| UiMsg::LikedPage { load, tracks });
        self.spawn(async move { UiMsg::Liked { load, result: api.liked_tracks(on_page).await } });
    }

    fn open_list(&mut self, view: View, title: String, subtitle: String, thumbnail: Option<String>) {
        if self.api.is_none() {
            return;
        }
        self.navigate(view.clone());
        self.load_list(view, TrackList { title, subtitle, thumbnail, tracks: Vec::new() });
    }

    /// Charge les titres d'une playlist ou d'un album, sans changer de vue. Si
    /// la liste est encore en mémoire, elle s'affiche en attendant.
    fn load_list(&mut self, view: View, header: TrackList) {
        let Some(api) = self.api.clone() else { return };
        let load = self.start_list(view.clone(), header);
        let header = TrackList { tracks: Vec::new(), ..self.list.list.clone() };
        let on_page = self.page_sender(move |tracks| UiMsg::ListPage { load, tracks });
        self.spawn(async move {
            let result = match &view {
                View::Playlist(id) => {
                    api.playlist_tracks(id, on_page).await.map(|tracks| TrackList { tracks, ..header })
                }
                View::Album(id) => api.album_tracks(id).await.map(|(info, tracks)| TrackList {
                    title: info.title,
                    subtitle: info.subtitle,
                    thumbnail: info.thumbnail.or(header.thumbnail),
                    tracks,
                }),
                _ => Ok(header),
            };
            UiMsg::List { load, result }
        });
    }

    /// Affiche `view` en chargement et renvoie le numéro de ce chargement.
    fn start_list(&mut self, view: View, header: TrackList) -> u64 {
        self.stash_list();
        let known = self.known_list(&view);
        let complete = known.is_some();
        self.list_loads += 1;
        let load = self.list_loads;
        let list = known.unwrap_or(header);
        self.list = ListState { view, loading: true, error: None, list, complete, load };
        load
    }

    /// Titres de `view` gardés par l'historique, s'ils sont tous là.
    fn known_list(&self, view: &View) -> Option<TrackList> {
        let pages = self.back.iter().chain(&self.forward).filter(|p| p.view == *view);
        let mut lists = pages.filter_map(|p| p.list.as_ref()).filter(|l| l.complete);
        lists.next().map(|l| l.list.clone())
    }

    /// Charge les titres d'une collection puis les lit, sans changer de vue.
    fn play_collection(&mut self, c: Collection) {
        if let Collection::Playlist(p) = &c
            && p.id == api::LIKED_PLAYLIST_ID
            && self.liked.loaded
            && !self.liked.tracks.is_empty()
        {
            self.play(Some(c), self.liked.tracks.clone(), 0);
            return;
        }
        let Some(api) = self.api.clone() else { return };
        self.play_request += 1;
        let request = self.play_request;
        self.spawn(async move {
            let result = match &c {
                Collection::Playlist(p) => api.playlist_tracks(&p.id, |_| {}).await,
                Collection::Album(a) => api.album_tracks(&a.id).await.map(|(_, t)| t),
                Collection::Artist(a) => api.artist(&a.id).await.map(|(_, page)| page.tracks),
            };
            UiMsg::PlayTracks { request, collection: c, result }
        });
    }

    /// Lance `tracks` à partir de `start`, en retenant d'où ils viennent.
    fn play(&mut self, source: Option<Collection>, tracks: Vec<Track>, start: usize) {
        self.play_request += 1;
        self.rest = None;
        if let Some(c) = &source {
            if let Collection::Artist(a) = c {
                self.artists.note_played(&a.id);
            }
            self.remember(c.clone());
        }
        self.player.send(Command::SetSource(source));
        self.player.send(Command::PlayList { tracks, start });
    }

    /// Lance les titres de la page affichée. Si elle charge encore, la suite
    /// rejoindra la file.
    fn play_page(&mut self, tracks: Vec<Track>, start: usize) {
        let from = tracks.len();
        self.play(self.current_source(), tracks, start);
        self.rest = match self.view {
            View::Liked => self.liked.partial_load().map(|load| Rest { liked: true, load, from }),
            View::Playlist(_) if self.list.partial() => {
                Some(Rest { liked: false, load: self.list.load, from })
            }
            _ => None,
        };
    }

    /// Fin du chargement `load` : met en file les titres arrivés après le
    /// lancement de la liste, même si la page a été quittée.
    fn enqueue_rest(&mut self, liked: bool, load: u64, tracks: &[Track]) {
        let Some(rest) = self.rest.take_if(|r| r.liked == liked && r.load == load) else { return };
        let Some(tracks) = tracks.get(rest.from..).filter(|t| !t.is_empty()) else { return };
        self.player.send(Command::Enqueue(tracks.to_vec()));
        if self.player.state.lock().is_ok_and(|s| s.config.shuffle) {
            // Mélange la suite avec les titres à venir.
            self.player.send(Command::SetShuffle(true));
        }
    }

    /// Ajoute `c` aux écoutes récentes (sauf les titres aimés, toujours en raccourci).
    fn remember(&mut self, c: Collection) {
        if !matches!(&c, Collection::Playlist(p) if p.id == api::LIKED_PLAYLIST_ID) {
            self.history.push(c);
        }
    }

    /// Collection affichée par la vue courante, d'où sont lancés les titres.
    fn current_source(&self) -> Option<Collection> {
        match &self.view {
            View::Liked => Some(Collection::Playlist(liked_playlist())),
            View::Playlist(id) => Some(Collection::Playlist(PlaylistInfo {
                id: id.clone(),
                title: self.list.list.title.clone(),
                subtitle: self.list.list.subtitle.clone(),
                thumbnail: self.list.list.thumbnail.clone(),
            })),
            View::Album(id) => Some(Collection::Album(AlbumInfo {
                id: id.clone(),
                title: self.list.list.title.clone(),
                subtitle: self.list.list.subtitle.clone(),
                thumbnail: self.list.list.thumbnail.clone(),
            })),
            View::Artist(_) => self.artist.as_ref().map(|a| Collection::Artist(a.info.clone())),
            _ => None,
        }
    }

    pub fn toast(&mut self, kind: ToastKind, msg: impl Into<String>) {
        self.toasts.push(Toast { kind, text: msg.into(), at: Instant::now() });
    }

    /// Ouvre `view`. La page quittée passe dans l'historique.
    fn navigate(&mut self, view: View) {
        if view == View::Settings {
            self.settings_draft = None;
        }
        if view == self.view {
            return;
        }
        // « En lecture » se pose par-dessus la page ouverte et n'est pas une
        // page : on en sort par où l'on est entré. L'écran de connexion non plus.
        if !matches!(self.view, View::NowPlaying | View::Login) {
            let page = self.page();
            self.back.push(page);
            if self.back.len() > PAGES {
                self.back.remove(0);
            }
        }
        self.forward.clear();
        self.visits += 1;
        self.visit = self.visits;
        self.list_filter.clear();
        self.view = view;
    }

    fn page(&self) -> Page {
        Page {
            view: self.view.clone(),
            visit: self.visit,
            filter: self.list_filter.clone(),
            list: None,
            artist: None,
        }
    }

    /// « Retour » ou « Suivant ».
    fn travel(&mut self, back: bool) {
        let Some(page) = (if back { self.back.pop() } else { self.forward.pop() }) else { return };
        if self.view != View::NowPlaying {
            let here = self.page();
            if back { &mut self.forward } else { &mut self.back }.push(here);
        }
        // Une liste rangée pendant son chargement n'a pas reçu la réponse.
        let mut restored = false;
        self.view = page.view;
        self.visit = page.visit;
        self.list_filter = page.filter;
        match &self.view {
            View::Playlist(_) | View::Album(_) if self.list.view != self.view => match page.list {
                Some(list) => {
                    self.stash_list();
                    self.list = Rc::unwrap_or_clone(list);
                    restored = true;
                }
                None => self.view = View::Home,
            },
            View::Artist(id) if self.artist.as_ref().is_none_or(|a| a.info.id != *id) => match page.artist {
                Some(artist) => {
                    self.stash_artist();
                    self.artist = Some(Rc::unwrap_or_clone(artist));
                }
                None => self.view = View::Home,
            },
            _ => {}
        }
        // Page quittée pendant son chargement.
        let loading = match &self.view {
            View::Playlist(_) | View::Album(_) => restored && self.list.loading,
            View::Artist(_) => self.artist.as_ref().is_some_and(|a| a.loading),
            _ => false,
        };
        if loading {
            self.reload();
        }
    }

    /// Range les titres affichés dans la page de l'historique à laquelle ils
    /// appartiennent, avant de les remplacer.
    fn stash_list(&mut self) {
        let old = Rc::new(std::mem::replace(&mut self.list, ListState::empty()));
        for p in self.back.iter_mut().chain(&mut self.forward).filter(|p| p.view == old.view) {
            p.list = Some(old.clone());
        }
    }

    /// Même chose que [`Self::stash_list`] pour la page d'un artiste.
    fn stash_artist(&mut self) {
        let Some(old) = self.artist.take().map(Rc::new) else { return };
        let view = View::Artist(old.info.id.clone());
        for p in self.back.iter_mut().chain(&mut self.forward).filter(|p| p.view == view) {
            p.artist = Some(old.clone());
        }
    }

    /// Recharge la page affichée.
    fn reload(&mut self) {
        match self.view.clone() {
            View::Library | View::Artists => self.reload_library(),
            View::Liked => self.reload_liked(),
            view @ (View::Playlist(_) | View::Album(_)) => {
                let list = TrackList { tracks: Vec::new(), ..self.list.list.clone() };
                self.load_list(view, list);
            }
            View::Artist(_) => {
                if let Some(info) = self.artist.as_ref().map(|a| a.info.clone()) {
                    self.load_artist(info);
                }
            }
            View::Search if !self.search.last_query.is_empty() => {
                self.apply(Action::Search(self.search.last_query.clone()));
            }
            _ => {}
        }
    }

    // -----------------------------------------------------------------------
    // Messages et actions

    fn handle_msg(&mut self, msg: UiMsg) {
        match msg {
            UiMsg::ShowWindow => {
                self.hidden = false;
                self.ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                self.ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                self.ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            }
            UiMsg::Connected { result, cookie, save } => {
                self.login.busy = false;
                match result {
                    Ok(api) => {
                        if save && let Err(e) = auth::save_cookie(&self.data_dir, &cookie) {
                            self.toast(ToastKind::Error, format!("Cookies non enregistrés : {e:#}"));
                        }
                        self.login.input.clear();
                        self.login.reconnect = false;
                        self.login.unverified = None;
                        self.api = Some(api.clone());
                        self.player.send(Command::SetApi(Some((api, cookie))));
                        self.reload_library();
                        self.reload_liked();
                        if self.view == View::Login {
                            self.navigate(View::Home);
                        }
                    }
                    Err(e) => {
                        if e.is_session_expired() {
                            self.login.reconnect = false;
                            self.login.unverified = None;
                        }
                        self.login.error = Some(friendly_login_error(&e));
                        self.view = View::Login;
                    }
                }
            }
            UiMsg::GoogleSignIn(result) => {
                self.login.google = false;
                self.login.busy = false;
                match result {
                    Ok(Some(cookie)) => {
                        self.login.unverified = Some(cookie.clone());
                        self.login.reconnect = true;
                        self.connect(cookie, true);
                    }
                    Ok(None) => {}
                    Err(e) => {
                        log::warn!("Connexion avec Google : {e:#}");
                        self.login.error = Some(SIGN_IN_WINDOW_ERROR.into());
                        self.login.manual = true;
                    }
                }
            }
            UiMsg::Library(result) => {
                self.library_loading = false;
                match result {
                    Ok(list) => self.library = list,
                    Err(e) => self.report_error("Bibliothèque", e),
                }
            }
            UiMsg::LikedPage { load, tracks } => self.liked.add_page(load, tracks),
            UiMsg::Liked { load, result } => {
                if let Ok(tracks) = &result {
                    self.enqueue_rest(true, load, tracks);
                }
                if let Some(e) = self.liked.finish_load(load, result) {
                    self.report_error("Titres aimés", e);
                }
            }
            UiMsg::LibraryArtists(result) => self.artists.finish_load(result),
            UiMsg::Artist { id, result } => {
                let Some(state) = self.artist.as_mut().filter(|s| s.info.id == id) else { return };
                if state.finish_load(result) {
                    let c = Collection::Artist(state.info.clone());
                    self.remember(c);
                }
            }
            UiMsg::ListPage { load, tracks } => {
                if self.list.load == load && self.list.partial() {
                    self.list.list.tracks.extend(tracks);
                }
            }
            UiMsg::List { load, result } => {
                if let Ok(list) = &result {
                    self.enqueue_rest(false, load, &list.tracks);
                }
                if self.list.load != load {
                    return;
                }
                self.list.loading = false;
                match result {
                    Ok(list) => {
                        self.list.list = list;
                        self.list.complete = true;
                        if let Some(c) = self.current_source() {
                            self.remember(c);
                        }
                    }
                    Err(e) => {
                        // La page n'affiche qu'un message court.
                        log::warn!("Titres de la liste : {e}");
                        // Des titres sont affichés : l'erreur n'a pas de place dans la page.
                        if !self.list.list.tracks.is_empty() {
                            let what = if self.list.complete { "pas à jour" } else { "incomplète" };
                            let msg = format!("Liste {what} : {}", ui::views::load_error_text(&e));
                            self.toast(ToastKind::Error, msg);
                        }
                        self.list.error = Some(e);
                    }
                }
            }
            UiMsg::Search { query, result } => self.search.finish(&query, result),
            UiMsg::Suggestions { query, result } => self.search.suggest(&query, result),
            UiMsg::Toast(kind, msg) => self.toast(kind, msg),
            UiMsg::UpdateChecked { manual, result } => self.updates.finish_check(manual, result),
            UiMsg::UpdateInstalled { progress, result } => {
                if let Some(relaunch) = self.updates.finish_install(&progress, result) {
                    self.player.send(Command::QuitAndRun(relaunch));
                }
            }
            // Autre chose a été lancé entre-temps : la dernière action gagne.
            UiMsg::PlayTracks { request, .. } if request != self.play_request => {}
            UiMsg::PlayTracks { collection, result, .. } => match result {
                Ok(tracks) if !tracks.is_empty() => self.play(Some(collection), tracks, 0),
                Ok(_) => {
                    self.toast(ToastKind::Info, format!("« {} » ne contient aucun titre", collection.title()))
                }
                Err(e) => self.report_error(collection.title(), e),
            },
            UiMsg::Lyrics { load, result } => self.lyrics.finish_load(load, result),
            UiMsg::LikeChanged { change, result } => {
                if self.liked.settle(change, result.is_ok())
                    && let Err(e) = result
                {
                    self.report_error("J'aime impossible", e);
                }
            }
            UiMsg::SubscriptionChanged { artist_id, name, subscribed, result } => {
                let state = self.artist.as_mut().filter(|s| s.info.id == artist_id);
                if let Some(state) = state {
                    state.settle(subscribed, result.is_ok());
                }
                match result {
                    Ok(()) => {
                        let msg = if subscribed {
                            format!("Tu suis « {name} »")
                        } else {
                            format!("Tu ne suis plus « {name} »")
                        };
                        self.toast(ToastKind::Success, msg);
                        // L'onglet Artistes reflète le changement.
                        self.reload_artists();
                    }
                    Err(e) => {
                        let what = if subscribed { "Suivre impossible" } else { "Désabonnement impossible" };
                        self.report_error(what, e);
                    }
                }
            }
        }
    }

    /// Réglage « Historique des recherches ».
    pub fn search_history_enabled(&self) -> bool {
        self.player.state.lock().map(|s| s.config.search_history).unwrap_or(true)
    }

    /// Dit que le lecteur s'est arrêté, puis le redit à chaque commande perdue.
    fn report_crash(&mut self) {
        let crashed = self.player.state.lock().map_or(0, |s| s.crashed);
        if crashed != self.crashes_seen {
            self.crashes_seen = crashed;
            self.toasts.retain(|t| t.text != crate::player::CRASHED);
            self.toast(ToastKind::Error, crate::player::CRASHED);
        }
    }

    fn report_error(&mut self, what: &str, e: Error) {
        match e {
            Error::SessionExpired(_) => {
                self.toast(ToastKind::Error, "Session expirée : reconnecte-toi.");
                self.view = View::Login;
            }
            Error::Other(e) => self.toast(ToastKind::Error, format!("{what} : {e}")),
        }
    }

    pub fn apply(&mut self, action: Action) {
        match action {
            Action::Navigate(v) => {
                if v == View::Liked && !self.liked.loaded && !self.liked.loading {
                    self.reload_liked();
                }
                if v == View::Artists && self.artists.followed.is_empty() && !self.artists.loading {
                    self.reload_artists();
                }
                if v == View::Search && self.search.results.is_none() && self.search.query.is_empty() {
                    self.search.focus_search = true;
                }
                self.navigate(v);
            }
            Action::FocusSearch => {
                self.search.focus_search = true;
                self.navigate(View::Search);
            }
            Action::OpenPlaylist(p) => {
                if p.id == api::LIKED_PLAYLIST_ID {
                    self.apply(Action::Navigate(View::Liked));
                } else {
                    self.open_list(View::Playlist(p.id.clone()), p.title, p.subtitle, p.thumbnail);
                }
            }
            Action::OpenAlbum(a) => {
                self.open_list(View::Album(a.id.clone()), a.title, a.subtitle, a.thumbnail)
            }
            Action::OpenArtist(a) => self.open_artist(a),
            Action::PlayList(tracks, start) => self.play_page(tracks, start),
            Action::PlayCollection(c) => self.play_collection(c),
            Action::PlayShuffled(tracks) => {
                self.player.send(Command::SetShuffle(true));
                let start = rand::random_range(0..tracks.len().max(1));
                self.play_page(tracks, start);
            }
            Action::CopyLink(t) => {
                self.ctx.copy_text(watch_url(&t.video_id));
                self.toast(ToastKind::Success, "Lien copié");
            }
            Action::PlayNext(t) => {
                self.toast(ToastKind::Success, format!("« {} » sera lu ensuite", t.title));
                self.player.send(Command::PlayNext(t));
            }
            Action::Enqueue(tracks) => {
                self.toast(
                    ToastKind::Success,
                    match tracks.len() {
                        1 => format!("« {} » ajouté à la file", tracks[0].title),
                        n => format!("{n} titres ajoutés à la file"),
                    },
                );
                self.player.send(Command::Enqueue(tracks));
            }
            Action::SetLiked(track, liked) => {
                let Some(api) = self.api.clone() else { return };
                let video_id = track.video_id.clone();
                // Bascule optimiste : le cœur change tout de suite.
                let Some(change) = self.liked.set(track, liked) else { return };
                self.spawn(async move {
                    let result = api.set_liked(&video_id, liked).await;
                    UiMsg::LikeChanged { change, result }
                });
            }
            Action::SetSubscribed(subscribed) => {
                let Some(api) = self.api.clone() else { return };
                let Some(state) = self.artist.as_mut() else { return };
                if !state.set_subscribed(subscribed) {
                    return;
                }
                let (artist_id, name) = (state.info.id.clone(), state.info.name.clone());
                let channel_id = state.page.channel_id.clone();
                self.spawn(async move {
                    let result = api.set_subscribed(&channel_id, subscribed).await;
                    UiMsg::SubscriptionChanged { artist_id, name, subscribed, result }
                });
            }
            Action::AddToPlaylist { playlist, track } => {
                let Some(api) = self.api.clone() else { return };
                self.spawn(async move {
                    match api.add_to_playlist(&playlist.id, &track.video_id).await {
                        Ok(()) => {
                            UiMsg::Toast(ToastKind::Success, format!("Ajouté à « {} »", playlist.title))
                        }
                        Err(e) => UiMsg::Toast(ToastKind::Error, format!("Ajout impossible : {e:#}")),
                    }
                });
            }
            Action::Player(cmd) => {
                if matches!(cmd, Command::Jump(_)) {
                    self.play_request += 1;
                }
                if matches!(cmd, Command::ClearQueue) {
                    self.rest = None;
                }
                self.player.send(cmd);
            }
            Action::Search(query) => {
                let query = query.trim().to_string();
                let Some(api) = self.api.clone() else { return };
                if query.is_empty() {
                    return;
                }
                let remember = self.search_history_enabled();
                self.search.start(&query, remember);
                self.spawn(async move {
                    let result = api.search(&query).await;
                    UiMsg::Search { query, result }
                });
            }
            Action::Suggest(query) => {
                let Some(api) = self.api.clone() else { return };
                self.spawn(async move {
                    let result = api.search_suggestions(&query).await;
                    UiMsg::Suggestions { query, result }
                });
            }
            Action::ForgetSearch(query) => self.search.history.remove(&query),
            Action::ClearSearches => self.search.history.clear(),
            Action::Login(text) => match auth::normalize_cookie_input(&text) {
                Ok(cookie) => self.connect(cookie, true),
                Err(e) => self.login.error = Some(format!("{e:#}")),
            },
            Action::GoogleSignIn => self.google_sign_in(),
            Action::ToggleCookieImport => self.login.manual = !self.login.manual,
            Action::Reconnect => match self.login.unverified.clone() {
                Some(cookie) => self.connect(cookie, true),
                None => self.reconnect(),
            },
            Action::ShowLoginForm => {
                self.login.reconnect = false;
                self.login.unverified = None;
                self.login.error = None;
            }
            Action::ImportCookieFile => {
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
            Action::Logout => {
                auth::delete_cookie(&self.data_dir);
                self.api = None;
                self.library.clear();
                self.artist = None;
                self.liked.clear();
                self.rest = None;
                self.history.clear();
                self.search.history.clear();
                self.artists.clear();
                self.back.clear();
                self.forward.clear();
                self.player.send(Command::SetApi(None));
                self.player.send(Command::ClearQueue);
                self.view = View::Login;
            }
            Action::DismissUpdate => self.updates.dismiss(),
            Action::InstallUpdate => self.install_update(),
            Action::CheckUpdate => self.check_update(true),
            Action::CancelUpdate => self.updates.cancel(),
            Action::Reload => self.reload(),
            Action::Back => self.travel(true),
            Action::Forward => self.travel(false),
            Action::LoadLyrics(id) => {
                let Some(api) = self.api.clone() else { return };
                let load = self.lyrics.start_load(id.clone());
                self.spawn(async move { UiMsg::Lyrics { load, result: api.lyrics(&id).await } });
            }
            Action::OpenArtistOf(t) => {
                let Some(id) = t.artist_id else { return };
                let info = ArtistInfo { id, name: t.artist, subtitle: String::new(), thumbnail: None };
                self.open_artist(info);
            }
            Action::OpenAlbumOf(t) => {
                let Some(id) = t.album_id else { return };
                let title = t.album.unwrap_or_default();
                self.open_list(View::Album(id), title, t.artist, t.thumbnail);
            }
            Action::ToggleMute => {
                let volume = self.player.state.lock().map_or(0.0, |s| s.config.volume);
                if volume > 0.0 {
                    self.unmuted = volume;
                }
                let volume = if volume > 0.0 { 0.0 } else { self.unmuted };
                self.player.send(Command::SetVolume(volume));
            }
            Action::SaveConfig(cfg) => {
                // Le brouillon garde les nouvelles valeurs le temps que le lecteur
                // les applique : sinon la page réafficherait un instant les anciennes.
                self.settings_draft = Some(cfg.clone());
                // Historique désactivé : les recherches déjà gardées sont oubliées.
                if !cfg.search_history {
                    self.search.history.clear();
                }
                self.player.send(Command::SetConfig(cfg));
                self.toast(ToastKind::Success, "Réglages enregistrés");
            }
            Action::Hide => {
                self.hidden = true;
                // La fenêtre cachée ne redessine plus : on prévient tout de suite.
                platform::notify::set_foreground(false);
                if platform::HIDE_BY_MINIMIZING {
                    self.ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                } else {
                    self.ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                }
            }
        }
    }
}

/// La playlist « J'aime » (titres aimés).
pub fn liked_playlist() -> PlaylistInfo {
    PlaylistInfo {
        id: api::LIKED_PLAYLIST_ID.into(),
        title: "Titres aimés".into(),
        subtitle: "Ta playlist « J'aime »".into(),
        thumbnail: None,
    }
}

/// Lien à partager vers un titre sur YouTube Music.
fn watch_url(video_id: &str) -> String {
    format!("https://music.youtube.com/watch?v={video_id}")
}

/// La clé des cookies n'a pas pu être lue : rien n'est perdu.
const KEYRING_ERROR: &str = "Le trousseau du système n'a pas répondu. Tes cookies sont gardés : \
                             réessaie dans un instant.";

const SIGN_IN_WINDOW_ERROR: &str = "La fenêtre de connexion n'a pas pu s'ouvrir (WebView2 est peut-être \
                                    absent). Réessaie, ou importe tes cookies.";

fn friendly_login_error(e: &Error) -> String {
    match e {
        Error::SessionExpired(_) if signin::AVAILABLE => {
            "Session expirée : YouTube ne te reconnaît plus. Connecte-toi à nouveau.".into()
        }
        Error::SessionExpired(_) => "Session expirée : YouTube ne reconnaît plus tes cookies. Exporte-les à \
                                     nouveau depuis une fenêtre de navigation privée, puis ferme-la tout de \
                                     suite (étapes ci-dessus)."
            .into(),
        Error::Other(_) => ui::views::load_error_text(e).into(),
    }
}

#[cfg(target_os = "windows")]
fn window_hwnd(cc: &eframe::CreationContext<'_>) -> Option<*mut std::ffi::c_void> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match cc.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(h) => Some(h.hwnd.get() as *mut std::ffi::c_void),
        _ => None,
    }
}

#[cfg(not(target_os = "windows"))]
fn window_hwnd(_cc: &eframe::CreationContext<'_>) -> Option<*mut std::ffi::c_void> {
    None
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        while let Ok(msg) = self.ui_rx.try_recv() {
            self.handle_msg(msg);
        }
        if let Some(media) = &mut self.media {
            media.poll();
        }
        let focused =
            ctx.input(|i| i.viewport().focused.unwrap_or(true) && i.viewport().minimized != Some(true));
        platform::notify::set_foreground(focused && !self.hidden);
        // Fermer la fenêtre = la cacher ; on quitte via l'icône système.
        if ctx.input(|i| i.viewport().close_requested()) {
            if self._tray.is_some() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.apply(Action::Hide);
            } else {
                self.player.send(Command::Quit);
            }
        }
        self.report_crash();
        self.toasts.retain(|t| t.at.elapsed() < Duration::from_secs(4));
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let mut actions = Vec::new();
        ui::draw(self, ui, &mut actions);
        ui::covers::trim(ui.ctx());
        for action in actions {
            self.apply(action);
        }
        if !self.toasts.is_empty() {
            ui.ctx().request_repaint_after(Duration::from_millis(500));
        }
        let _ = self.hidden;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::SearchFilter;
    use crate::update::{CheckStatus, UpdateStatus};

    /// App sans fenêtre, sans compte et sans lecteur. Le runtime doit vivre
    /// aussi longtemps qu'elle.
    fn app() -> (App, tokio::runtime::Runtime) {
        let rt = tokio::runtime::Builder::new_current_thread().build().expect("runtime");
        let (tx, _) = crossbeam_channel::unbounded();
        let player = PlayerHandle { tx, state: Default::default(), scope: Default::default() };
        let dir = std::env::temp_dir().join("my-music-test-sans-donnees");
        let channel = crossbeam_channel::unbounded();
        let app = App::build(Default::default(), rt.handle().clone(), dir, player, channel, None, None);
        (app, rt)
    }

    fn connection_failed(app: &mut App, e: Error) {
        app.handle_msg(UiMsg::Connected { result: Err(e), cookie: "SAPISID=faux".into(), save: false });
    }

    #[test]
    fn network_error_offers_to_retry_with_the_saved_cookies() {
        let (mut app, _rt) = app();
        app.login.reconnect = true;
        connection_failed(&mut app, Error::other("hors ligne"));
        assert!(app.login.reconnect && !app.login.busy);
        assert!(!app.login.error.as_deref().unwrap_or_default().contains("hors ligne"), "détail technique");
        // On peut quand même choisir de donner d'autres cookies.
        app.apply(Action::ShowLoginForm);
        assert!(!app.login.reconnect && app.login.error.is_none());
    }

    #[test]
    fn refused_session_shows_the_login_form() {
        let (mut app, _rt) = app();
        app.login.reconnect = true;
        connection_failed(&mut app, Error::SessionExpired("401".into()));
        assert!(!app.login.reconnect);
        assert!(app.login.error.is_some());
    }

    #[test]
    fn reconnect_without_saved_cookies_shows_the_login_form() {
        let (mut app, _rt) = app();
        app.login.reconnect = true;
        app.apply(Action::Reconnect);
        assert!(!app.login.reconnect && !app.login.busy);
    }

    #[test]
    fn google_sign_in_result_is_applied() {
        let (mut app, _rt) = app();
        let opened = |app: &mut App| (app.login.busy, app.login.google) = (true, true);

        // Fenêtre fermée avant la fin : retour au formulaire, sans erreur.
        opened(&mut app);
        app.handle_msg(UiMsg::GoogleSignIn(Ok(None)));
        assert!(!app.login.busy && !app.login.google && app.login.error.is_none());

        // Connexion faite : l'app vérifie ces cookies auprès de YouTube.
        opened(&mut app);
        app.handle_msg(UiMsg::GoogleSignIn(Ok(Some("SAPISID=faux; LOGIN_INFO=faux".into()))));
        assert!(app.login.busy && !app.login.google && app.login.error.is_none());

        // Réseau coupé à ce moment-là : « Réessayer » reprend cette connexion…
        connection_failed(&mut app, Error::other("hors ligne"));
        assert!(app.login.reconnect && !app.login.busy);
        app.apply(Action::Reconnect);
        assert!(app.login.reconnect && app.login.busy);
        // … sauf si YouTube la refuse.
        connection_failed(&mut app, Error::SessionExpired("401".into()));
        assert!(!app.login.reconnect && app.login.unverified.is_none());

        // Fenêtre impossible à ouvrir : l'import des cookies est proposé.
        opened(&mut app);
        app.login.manual = false;
        app.handle_msg(UiMsg::GoogleSignIn(Err(anyhow::anyhow!("détail technique"))));
        assert!(!app.login.busy && app.login.manual);
        assert_eq!(app.login.error.as_deref(), Some(SIGN_IN_WINDOW_ERROR));
    }

    #[test]
    fn keyring_error_offers_to_retry() {
        let (mut app, _rt) = app();
        let locked = || Err(anyhow::anyhow!("trousseau verrouillé"));
        app.reconnect_with(locked());
        assert!(app.login.reconnect && !app.login.busy);
        assert_eq!(app.login.error.as_deref(), Some(KEYRING_ERROR));

        // Le trousseau répond de nouveau : connexion avec les cookies gardés.
        app.reconnect_with(Ok(Some("SAPISID=faux".into())));
        assert!(app.login.reconnect && app.login.busy && app.login.error.is_none());

        // Il répond, mais sans cookies lisibles : formulaire, sans l'ancien message.
        app.login.busy = false;
        app.reconnect_with(locked());
        app.reconnect_with(Ok(None));
        assert!(!app.login.reconnect && !app.login.busy && app.login.error.is_none());
    }

    #[test]
    fn stopped_player_is_reported_once_per_lost_command() {
        let (mut app, _rt) = app();
        app.report_crash();
        assert!(app.toasts.is_empty());
        app.player.state.lock().unwrap().crashed = 1;
        app.report_crash();
        assert_eq!(app.toasts.len(), 1);
        app.toasts.clear();
        app.report_crash();
        assert!(app.toasts.is_empty(), "déjà dit");
        app.player.state.lock().unwrap().crashed = 3;
        app.report_crash();
        assert_eq!(app.toasts.len(), 1);
    }

    /// Fin du chargement d'une collection lancée sous le numéro `request`.
    fn collection_loaded(app: &mut App, request: u64, result: Result<Vec<Track>, Error>) {
        let collection = Collection::Playlist(liked_playlist());
        app.handle_msg(UiMsg::PlayTracks { request, collection, result });
    }

    #[test]
    fn late_collection_does_not_replace_a_newer_choice() {
        let (mut app, _rt) = app();
        let (tx, commands) = crossbeam_channel::unbounded();
        app.player.tx = tx;
        let newer = [
            Action::PlayList(vec![track("b")], 0),
            Action::PlayShuffled(vec![track("b")]),
            Action::Player(Command::Jump(0)),
        ];
        for action in newer {
            let request = app.play_request;
            app.apply(action);
            while commands.try_recv().is_ok() {}
            collection_loaded(&mut app, request, Ok(vec![track("a")]));
            collection_loaded(&mut app, request, Err(Error::other("hors ligne")));
            assert!(commands.is_empty() && app.toasts.is_empty(), "réponse dépassée");
        }

        // Le volume ou la pause ne changent pas ce qui a été demandé.
        let request = app.play_request;
        app.apply(Action::Player(Command::Toggle));
        while commands.try_recv().is_ok() {}
        collection_loaded(&mut app, request, Ok(vec![track("a")]));
        assert!(commands.try_iter().any(|c| matches!(c, Command::PlayList { .. })));
    }

    /// Ouvre une playlist déjà chargée, comme le ferait `open_list`.
    fn open(app: &mut App, id: &str) {
        let view = View::Playlist(id.into());
        app.navigate(view.clone());
        app.stash_list();
        let list = TrackList { title: id.into(), ..TrackList::default() };
        app.list = ListState { view, list, complete: true, ..ListState::empty() };
    }

    fn track(id: &str) -> Track {
        Track {
            video_id: id.into(),
            title: id.into(),
            artist: String::new(),
            album: None,
            duration: None,
            thumbnail: None,
            artist_id: None,
            album_id: None,
        }
    }

    fn list(ids: &[&str]) -> TrackList {
        TrackList { tracks: ids.iter().map(|id| track(id)).collect(), ..TrackList::default() }
    }

    fn shown(app: &App) -> Vec<&str> {
        app.list.list.tracks.iter().map(|t| t.video_id.as_str()).collect()
    }

    /// Ouvre une playlist dont le chargement commence.
    fn start(app: &mut App, id: &str) -> u64 {
        let view = View::Playlist(id.into());
        app.navigate(view.clone());
        app.start_list(view, TrackList::default())
    }

    #[test]
    fn playlist_shows_each_page_and_stays_known() {
        let (mut app, _rt) = app();
        let load = start(&mut app, "p");
        app.handle_msg(UiMsg::ListPage { load, tracks: list(&["a"]).tracks });
        app.handle_msg(UiMsg::ListPage { load, tracks: list(&["b"]).tracks });
        assert_eq!(shown(&app), ["a", "b"]);
        assert!(app.list.partial());
        app.handle_msg(UiMsg::List { load, result: Ok(list(&["a", "b", "c"])) });
        assert_eq!(shown(&app), ["a", "b", "c"]);

        // Rouverte : affichée tout de suite, puis remplacée d'un coup.
        start(&mut app, "q");
        app.navigate(View::Home);
        let again = start(&mut app, "p");
        assert_eq!(shown(&app), ["a", "b", "c"]);
        app.handle_msg(UiMsg::ListPage { load: again, tracks: list(&["d"]).tracks });
        app.handle_msg(UiMsg::List { load, result: Ok(list(&["vieux"])) });
        assert_eq!(shown(&app), ["a", "b", "c"]);
        app.handle_msg(UiMsg::List { load: again, result: Ok(list(&["d", "a"])) });
        assert_eq!(shown(&app), ["d", "a"]);
    }

    #[test]
    fn interrupted_playlist_is_reported_and_not_kept() {
        let (mut app, _rt) = app();
        let load = start(&mut app, "p");
        app.handle_msg(UiMsg::ListPage { load, tracks: list(&["a"]).tracks });
        app.handle_msg(UiMsg::List { load, result: Err(Error::other("hors ligne")) });
        assert_eq!(shown(&app), ["a"]);
        assert!(app.toasts[0].text.starts_with("Liste incomplète"));
        start(&mut app, "q");
        start(&mut app, "p");
        assert!(shown(&app).is_empty());
    }

    #[test]
    fn rest_of_a_playlist_started_early_joins_the_queue() {
        let (mut app, _rt) = app();
        let (tx, commands) = crossbeam_channel::unbounded();
        app.player.tx = tx;
        let queued = || -> Vec<String> {
            let tracks = commands.try_iter().filter_map(|c| match c {
                Command::Enqueue(t) => Some(t),
                _ => None,
            });
            tracks.flatten().map(|t| t.video_id).collect()
        };
        let all = || Ok(list(&["a", "b", "c"]));
        let play = |app: &mut App| {
            let load = start(app, "p");
            app.handle_msg(UiMsg::ListPage { load, tracks: list(&["a"]).tracks });
            app.apply(Action::PlayList(app.list.list.tracks.clone(), 0));
            load
        };

        // Même si la page a été quittée entre-temps.
        let load = play(&mut app);
        start(&mut app, "q");
        app.handle_msg(UiMsg::List { load, result: all() });
        assert_eq!(queued(), ["b", "c"]);

        // Pas si autre chose a été lancé, ou si la file a été vidée.
        for action in [Action::PlayList(vec![track("z")], 0), Action::Player(Command::ClearQueue)] {
            app.navigate(View::Home);
            let load = play(&mut app);
            app.navigate(View::Search);
            app.apply(action);
            app.handle_msg(UiMsg::List { load, result: all() });
            assert!(queued().is_empty());
        }
    }

    #[test]
    fn back_restores_page_filter_and_scroll() {
        let (mut app, _rt) = app();
        app.navigate(View::Liked);
        app.list_filter = "marée".into();
        let visit = app.visit;
        app.navigate(View::Search);
        assert!(app.list_filter.is_empty());
        app.apply(Action::Back);
        assert_eq!((&app.view, app.list_filter.as_str(), app.visit), (&View::Liked, "marée", visit));
        app.apply(Action::Forward);
        assert_eq!(app.view, View::Search);
        // Rien après : « Suivant » ne fait rien.
        app.apply(Action::Forward);
        assert_eq!(app.view, View::Search);
        // Une nouvelle page oublie celles d'où l'on est revenu.
        app.apply(Action::Back);
        app.navigate(View::Library);
        assert!(app.forward.is_empty());
    }

    #[test]
    fn back_restores_lists_without_loading_them_again() {
        let (mut app, _rt) = app();
        open(&mut app, "a");
        open(&mut app, "b");
        app.navigate(View::Home);
        open(&mut app, "c");
        for expected in ["b", "a"] {
            while !matches!(app.view, View::Playlist(_)) || app.list.list.title != expected {
                app.apply(Action::Back);
                assert!(!app.back.is_empty() || app.view == View::Playlist("a".into()), "{expected} perdue");
            }
            assert_eq!(app.list.view, app.view);
        }
        for _ in 0..3 {
            app.apply(Action::Forward);
        }
        assert_eq!((&app.view, app.list.list.title.as_str()), (&View::Playlist("c".into()), "c"));
    }

    /// Dessine `view` et renvoie les éléments atteints par Tab qui n'ont pas
    /// de nom pour un lecteur d'écran.
    fn unnamed(app: &mut App, view: View) -> Vec<String> {
        let ctx = app.ctx.clone();
        app.view = view;
        let mut nodes = Vec::new();
        for _ in 0..3 {
            let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1120.0, 740.0));
            let input = egui::RawInput { screen_rect: Some(rect), ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| ui::draw(app, ui, &mut Vec::new()));
            out.textures_delta.clear();
            nodes = out.platform_output.accesskit_update.expect("accesskit actif").nodes;
        }
        assert!(nodes.len() > 5, "{:?} : rien de dessiné", app.view);
        let focusable = nodes.iter().filter(|(_, n)| n.supports_action(egui::accesskit::Action::Focus));
        let text_field = |n: &egui::accesskit::Node| n.placeholder().is_some();
        focusable
            .filter(|(_, n)| n.label().is_none_or(str::is_empty) && !text_field(n))
            .map(|(_, n)| format!("{:?} {:?}", n.role(), n.bounds()))
            .collect()
    }

    #[test]
    fn everything_reached_with_tab_has_a_name() {
        let (mut app, _rt) = app();
        ui::theme::apply(&app.ctx);
        app.ctx.enable_accesskit();
        let track = |id: &str| Track {
            video_id: id.into(),
            title: format!("Titre {id}"),
            artist: "Artiste".into(),
            album: Some("Album".into()),
            duration: Some(200),
            thumbnail: None,
            artist_id: Some("UC1".into()),
            album_id: Some("MP1".into()),
        };
        let tracks: Vec<Track> = ["a", "b", "c"].map(track).into();
        let playlist = PlaylistInfo {
            id: "p".into(),
            title: "Playlist".into(),
            subtitle: String::new(),
            thumbnail: None,
        };
        let artist =
            ArtistInfo { id: "UC1".into(), name: "Artiste".into(), subtitle: "12 K".into(), thumbnail: None };
        app.library = vec![playlist];
        app.liked.tracks = tracks.clone();
        app.artists.followed = vec![artist];
        app.search.history.push("daft punk");
        app.queue_open = true;
        {
            let mut s = app.player.state.lock().unwrap();
            (s.queue, s.queue_version, s.current) = (tracks, 1, Some(0));
            s.duration = Some(Duration::from_secs(200));
        }
        for view in [
            View::Login,
            View::Home,
            View::Search,
            View::Library,
            View::Artists,
            View::Liked,
            View::Settings,
            View::NowPlaying,
        ] {
            let missing = unnamed(&mut app, view);
            assert!(missing.is_empty(), "{:?} : {missing:#?}", app.view);
        }
        // Import des cookies déplié (Windows) : d'autres champs et boutons.
        app.login.manual = true;
        let missing = unnamed(&mut app, View::Login);
        assert!(missing.is_empty(), "import des cookies : {missing:#?}");
    }

    #[test]
    fn leaving_now_playing_returns_to_the_page_below() {
        let (mut app, _rt) = app();
        app.navigate(View::Library);
        let (visit, depth) = (app.visit, app.back.len());
        app.navigate(View::NowPlaying);
        app.apply(Action::Back);
        assert_eq!((&app.view, app.visit, app.back.len()), (&View::Library, visit, depth));
        assert!(app.forward.is_empty());
    }

    #[test]
    fn history_is_bounded() {
        let (mut app, _rt) = app();
        for i in 0..3 * PAGES {
            app.navigate(if i % 2 == 0 { View::Home } else { View::Library });
        }
        assert_eq!(app.back.len(), PAGES);
    }

    #[test]
    fn watch_url_points_to_youtube_music() {
        assert_eq!(watch_url("dQw4w9WgXcQ"), "https://music.youtube.com/watch?v=dQw4w9WgXcQ");
    }

    #[test]
    fn only_the_last_search_counts() {
        let (mut app, _rt) = app();
        app.search.last_query = "b".into();
        app.search.loading = true;
        app.search.filter = SearchFilter::Albums;
        app.handle_msg(UiMsg::Search { query: "a".into(), result: Ok(SearchResults::default()) });
        assert!(app.search.loading && app.search.results.is_none());
        app.handle_msg(UiMsg::Search { query: "b".into(), result: Err(Error::other("hors ligne")) });
        assert!(!app.search.loading);
        assert_eq!(app.search.error.as_deref(), Some("hors ligne"));
        app.handle_msg(UiMsg::Search { query: "b".into(), result: Ok(SearchResults::default()) });
        assert!(app.search.error.is_none() && app.search.results.is_some());
        assert_eq!(app.search.filter, SearchFilter::All);
    }

    #[test]
    fn suggestions_for_an_older_text_are_ignored() {
        let (mut app, _rt) = app();
        app.search.query = " daft ".into();
        app.search.selected = Some(1);
        app.handle_msg(UiMsg::Suggestions { query: "da".into(), result: Ok(vec!["dalida".into()]) });
        assert!(app.search.suggestions.is_empty());
        app.handle_msg(UiMsg::Suggestions { query: "daft".into(), result: Ok(vec!["daft punk".into()]) });
        assert_eq!(
            (app.search.suggestions.as_slice(), app.search.selected),
            (&["daft punk".into()][..], None)
        );
        // Un échec garde les suggestions affichées, sans notification.
        app.handle_msg(UiMsg::Suggestions { query: "daft".into(), result: Err(Error::other("hors ligne")) });
        assert_eq!(app.search.suggestions.len(), 1);
        assert!(app.toasts.is_empty());
    }

    #[test]
    fn refused_subscription_is_undone_on_the_same_artist_only() {
        let (mut app, _rt) = app();
        let info =
            ArtistInfo { id: "1".into(), name: "Air".into(), subtitle: String::new(), thumbnail: None };
        app.artist = Some(ArtistState {
            info,
            loading: false,
            error: None,
            page: ArtistPage { subscribed: true, ..ArtistPage::default() },
            show_all: false,
            follow_pending: true,
        });
        let refused = |id: &str| UiMsg::SubscriptionChanged {
            artist_id: id.into(),
            name: "Air".into(),
            subscribed: true,
            result: Err(Error::other("hors ligne")),
        };
        app.handle_msg(refused("2"));
        assert!(app.artist.as_ref().is_some_and(|a| a.follow_pending && a.page.subscribed));
        app.handle_msg(refused("1"));
        assert!(app.artist.as_ref().is_some_and(|a| !a.follow_pending && !a.page.subscribed));
        assert_eq!(app.toasts.last().map(|t| t.text.as_str()), Some("Suivre impossible : hors ligne"));
    }

    fn version(v: &str) -> crate::update::Update {
        crate::update::Update { version: v.into(), url: String::new(), install: None }
    }

    #[test]
    fn check_result_shows_only_when_asked() {
        let (mut app, _rt) = app();
        app.handle_msg(UiMsg::UpdateChecked { manual: false, result: Err("hors ligne".into()) });
        assert_eq!(app.updates.check, CheckStatus::Idle);
        app.handle_msg(UiMsg::UpdateChecked { manual: true, result: Err("hors ligne".into()) });
        assert_eq!(app.updates.check, CheckStatus::Failed("hors ligne".into()));
        app.handle_msg(UiMsg::UpdateChecked { manual: true, result: Ok(None) });
        assert_eq!(app.updates.check, CheckStatus::UpToDate);
        app.handle_msg(UiMsg::UpdateChecked { manual: true, result: Ok(Some(version("9.0.0"))) });
        assert_eq!(app.updates.check, CheckStatus::Idle);
        assert_eq!(app.updates.available, Some(version("9.0.0")));
    }

    #[test]
    fn running_download_keeps_its_version_and_can_be_cancelled() {
        let (mut app, _rt) = app();
        let progress = Arc::new(crate::update::Progress::default());
        app.updates.available = Some(version("9.0.0"));
        app.updates.status = UpdateStatus::Downloading(progress.clone());
        app.handle_msg(UiMsg::UpdateChecked { manual: false, result: Ok(Some(version("9.1.0"))) });
        assert_eq!(app.updates.available, Some(version("9.0.0")));
        assert!(matches!(app.updates.status, UpdateStatus::Downloading(_)));
        app.apply(Action::DismissUpdate);
        assert!(app.updates.available.is_none() && matches!(app.updates.status, UpdateStatus::Idle));
        // Sa réponse arrive après l'annulation : ignorée.
        app.handle_msg(UiMsg::UpdateInstalled { progress: progress.clone(), result: Err("annulé".into()) });
        assert!(matches!(app.updates.status, UpdateStatus::Idle));
        app.updates.status = UpdateStatus::Downloading(progress.clone());
        app.handle_msg(UiMsg::UpdateInstalled { progress, result: Err("disque plein".into()) });
        assert!(matches!(&app.updates.status, UpdateStatus::Failed(e) if e == "disque plein"));
    }
}
