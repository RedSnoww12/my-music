//! Application egui : état de l'interface, navigation, et réception des
//! résultats des tâches réseau. L'interface ne fait que lire l'état du
//! lecteur et lui envoyer des commandes.

use crate::api::{self, AlbumInfo, Api, ArtistInfo, ArtistPage, PlaylistInfo, SearchResults, Track};
use crate::config::Config;
use crate::error::Error;
use crate::history::History;
use crate::platform::{self, media_keys::MediaKeys, tray::Tray};
use crate::player::{Command, PlayerHandle};
use crate::search_history::SearchHistory;
use crate::{auth, ui};
use crossbeam_channel::{Receiver, Sender};
use std::collections::HashSet;
use std::path::PathBuf;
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
    Library(Result<Vec<PlaylistInfo>, Error>),
    Liked(Result<Vec<Track>, Error>),
    LibraryArtists(Result<Vec<ArtistInfo>, Error>),
    Artist {
        id: String,
        result: Result<(ArtistInfo, ArtistPage), Error>,
    },
    List {
        view: View,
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
    LikeChanged {
        video_id: String,
        liked: bool,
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

/// Vérification lancée à la main depuis les réglages.
#[derive(Debug, Clone, PartialEq)]
pub enum CheckStatus {
    Idle,
    Checking,
    UpToDate,
    Failed(String),
}

/// Où en est la mise à jour sur place (bandeau du menu de gauche).
pub enum UpdateStatus {
    Idle,
    Downloading(Arc<crate::update::Progress>),
    /// Nouvelle version installée : l'app enregistre la session et redémarre.
    Restarting,
    /// Échec : message court, il reste le lien vers la release.
    Failed(String),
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
    ImportCookieFile,
    Logout,
    SaveConfig(Config),
    DismissUpdate,
    /// « Mettre à jour et redémarrer ».
    InstallUpdate,
    CancelUpdate,
    /// « Rechercher une mise à jour » (réglages).
    CheckUpdate,
    ReloadLibrary,
    Hide,
}

pub struct LoginState {
    pub input: String,
    pub busy: bool,
    pub error: Option<String>,
}

pub struct SearchState {
    pub query: String,
    pub last_query: String,
    pub loading: bool,
    pub results: Option<SearchResults>,
    pub error: Option<String>,
    pub focus_search: bool,
    /// Type de résultat affiché (puces sous le champ).
    pub filter: SearchFilter,
    /// Suggestions affichées sous le champ pendant la frappe.
    pub suggestions: Vec<String>,
    /// Suggestion choisie avec ↑ / ↓.
    pub selected: Option<usize>,
    /// Liste des suggestions ouverte (fermée par Entrée, Échap ou un clic ailleurs).
    pub suggest_open: bool,
    /// Dernière frappe, pour n'interroger YouTube qu'après une pause.
    pub typed_at: Option<Instant>,
}

/// Type de résultat affiché dans la recherche.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchFilter {
    All,
    Songs,
    Artists,
    Albums,
    Playlists,
    Videos,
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

pub struct ListState {
    pub view: View,
    pub loading: bool,
    pub error: Option<Error>,
    pub list: TrackList,
}

/// Page d'artiste affichée.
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
    pub library_artists: Vec<ArtistInfo>,
    pub artists_loading: bool,
    /// Tri, affichage et dernières écoutes de l'onglet Artistes.
    pub artists: crate::artists::Artists,
    /// Dernier titre lu dont on a noté les artistes.
    last_track: Option<String>,
    pub artist: Option<ArtistState>,
    pub liked: Vec<Track>,
    pub liked_loading: bool,
    /// Échec du dernier chargement des titres aimés.
    pub liked_error: Option<Error>,
    pub liked_ids: HashSet<String>,
    pub search: SearchState,
    pub list: ListState,
    pub settings_draft: Option<Config>,
    pub toasts: Vec<Toast>,
    /// Section « Avancé » des réglages ouverte (`None` : ouverte seulement si yt-dlp manque).
    pub settings_advanced: Option<bool>,
    /// PO token affiché en clair.
    pub show_po_token: bool,
    pub queue_cache: (u64, Vec<Track>),
    /// Nouvelle version disponible (bandeau dans le menu de gauche).
    pub update: Option<crate::update::Update>,
    pub update_status: UpdateStatus,
    /// État du bouton « Rechercher une mise à jour » des réglages.
    pub update_check: CheckStatus,
    /// Playlists, albums et artistes ouverts récemment (accueil).
    pub history: History,
    /// Recherches récentes (sous le champ de recherche vide).
    pub searches: SearchHistory,
    /// Couleur dominante des pochettes (haut des pages teinté).
    pub cover_colors: ui::cover_color::CoverColors,
    /// Texte du champ « Filtrer » de la liste ouverte (ou de la recherche
    /// de l'onglet Artistes).
    pub list_filter: String,
    /// Vue à retrouver en quittant « En lecture ».
    pub previous_view: View,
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

        let history = History::load(&data_dir);
        let searches = SearchHistory::load(&data_dir);
        let artists = crate::artists::Artists::load(&data_dir);
        // Reprise de la dernière session, en pause.
        if let Some(session) = crate::session::Session::load(&data_dir) {
            player.send(Command::Restore(session));
        }

        let mut app = Self {
            rt,
            data_dir,
            player,
            api: None,
            ui_tx,
            ui_rx,
            ctx,
            view: View::Login,
            login: LoginState { input: String::new(), busy: false, error: None },
            library: Vec::new(),
            library_loading: false,
            library_artists: Vec::new(),
            artists_loading: false,
            artists,
            last_track: None,
            artist: None,
            liked: Vec::new(),
            liked_loading: false,
            liked_error: None,
            liked_ids: HashSet::new(),
            search: SearchState {
                query: String::new(),
                last_query: String::new(),
                loading: false,
                results: None,
                error: None,
                focus_search: false,
                filter: SearchFilter::All,
                suggestions: Vec::new(),
                selected: None,
                suggest_open: false,
                typed_at: None,
            },
            list: ListState { view: View::Library, loading: false, error: None, list: TrackList::default() },
            settings_draft: None,
            toasts: Vec::new(),
            settings_advanced: None,
            show_po_token: false,
            queue_cache: (u64::MAX, Vec::new()),
            update: None,
            update_status: UpdateStatus::Idle,
            update_check: CheckStatus::Idle,
            history,
            searches,
            cover_colors: Default::default(),
            list_filter: String::new(),
            previous_view: View::Home,
            media,
            _tray: tray,
            hidden: false,
        };
        if let Some(cookie) = auth::load_cookie(&app.data_dir) {
            app.connect(cookie, false);
        }
        let check_updates = app.player.state.lock().map(|s| s.config.check_updates).unwrap_or(true);
        if check_updates {
            app.check_update(false);
        }
        app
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

    fn connect(&mut self, cookie: String, save: bool) {
        self.login.busy = true;
        self.login.error = None;
        self.spawn(async move {
            let result = Api::connect(&cookie).await;
            UiMsg::Connected { result, cookie, save }
        });
    }

    /// Demande à GitHub la dernière version publiée. Au démarrage (`manual`
    /// faux), silencieux en cas d'erreur (hors ligne, limite de l'API) : ce
    /// n'est qu'une information. Depuis les réglages, le résultat s'affiche.
    fn check_update(&mut self, manual: bool) {
        if manual {
            if self.update_check == CheckStatus::Checking {
                return;
            }
            self.update_check = CheckStatus::Checking;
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
        if matches!(self.update_status, UpdateStatus::Downloading(_) | UpdateStatus::Restarting) {
            return;
        }
        let Some(installer) = self.update.as_ref().and_then(|u| u.install.clone()) else { return };
        let progress = Arc::new(crate::update::Progress::default());
        self.update_status = UpdateStatus::Downloading(progress.clone());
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
        self.artists_loading = true;
        self.spawn(async move { UiMsg::LibraryArtists(api.library_artists().await) });
    }

    /// Appelé à chaque image avec le titre en cours : au début de la lecture
    /// d'un nouveau titre, note l'écoute des artistes suivis qu'il crédite.
    pub fn track_seen(&mut self, track: Option<&Track>, playing: bool) {
        let Some(track) = track.filter(|_| playing) else { return };
        if self.last_track.as_deref() == Some(track.video_id.as_str()) {
            return;
        }
        self.last_track = Some(track.video_id.clone());
        let ids: Vec<String> = crate::artists::credited(&track.artist, &self.library_artists)
            .into_iter()
            .map(|a| a.id.clone())
            .collect();
        for id in ids {
            self.artists.note_played(&id);
        }
    }

    fn open_artist(&mut self, info: ArtistInfo) {
        let Some(api) = self.api.clone() else { return };
        let id = info.id.clone();
        self.artists.note_played(&id);
        self.artist = Some(ArtistState {
            info,
            loading: true,
            error: None,
            page: ArtistPage::default(),
            show_all: false,
            follow_pending: false,
        });
        self.navigate(View::Artist(id.clone()));
        self.spawn(async move {
            let result = api.artist(&id).await;
            UiMsg::Artist { id, result }
        });
    }

    pub fn reload_liked(&mut self) {
        let Some(api) = self.api.clone() else { return };
        self.liked_loading = true;
        self.liked_error = None;
        self.spawn(async move { UiMsg::Liked(api.liked_tracks().await) });
    }

    fn open_list(&mut self, view: View, title: String, subtitle: String, thumbnail: Option<String>) {
        let Some(api) = self.api.clone() else { return };
        self.list = ListState {
            view: view.clone(),
            loading: true,
            error: None,
            list: TrackList { title, subtitle, thumbnail, tracks: Vec::new() },
        };
        self.navigate(view.clone());
        let header = self.list.list.clone();
        self.spawn(async move {
            let result = match &view {
                View::Playlist(id) => {
                    api.playlist_tracks(id).await.map(|tracks| TrackList { tracks, ..header })
                }
                View::Album(id) => api.album_tracks(id).await.map(|(info, tracks)| TrackList {
                    title: info.title,
                    subtitle: info.subtitle,
                    thumbnail: info.thumbnail.or(header.thumbnail),
                    tracks,
                }),
                _ => Ok(header),
            };
            UiMsg::List { view, result }
        });
    }

    /// Charge les titres d'une collection puis les lit, sans changer de vue.
    fn play_collection(&mut self, c: Collection) {
        if let Collection::Playlist(p) = &c
            && p.id == api::LIKED_PLAYLIST_ID
            && !self.liked.is_empty()
        {
            self.play(Some(c), self.liked.clone(), 0);
            return;
        }
        let Some(api) = self.api.clone() else { return };
        self.spawn(async move {
            let result = match &c {
                Collection::Playlist(p) => api.playlist_tracks(&p.id).await,
                Collection::Album(a) => api.album_tracks(&a.id).await.map(|(_, t)| t),
                Collection::Artist(a) => api.artist(&a.id).await.map(|(_, page)| page.tracks),
            };
            UiMsg::PlayTracks { collection: c, result }
        });
    }

    /// Lance `tracks` à partir de `start`, en retenant d'où ils viennent.
    fn play(&mut self, source: Option<Collection>, tracks: Vec<Track>, start: usize) {
        if let Some(c) = &source {
            if let Collection::Artist(a) = c {
                self.artists.note_played(&a.id);
            }
            self.remember(c.clone());
        }
        self.player.send(Command::SetSource(source));
        self.player.send(Command::PlayList { tracks, start });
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

    fn navigate(&mut self, view: View) {
        // « En lecture » se pose par-dessus la vue ouverte : on garde celle-ci
        // (filtre, pochettes) pour la retrouver telle quelle en revenant.
        let overlay = view == View::NowPlaying || self.view == View::NowPlaying;
        if view == View::NowPlaying && self.view != View::NowPlaying {
            self.previous_view = self.view.clone();
        }
        if view != self.view && !overlay {
            self.list_filter.clear();
            // Libère les pochettes de la vue précédente pour garder peu de RAM.
            self.ctx.forget_all_images();
        }
        if view == View::Settings {
            self.settings_draft = None;
        }
        self.view = view;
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
                        self.api = Some(api.clone());
                        self.player.send(Command::SetApi(Some((api, cookie))));
                        self.reload_library();
                        self.reload_liked();
                        if self.view == View::Login {
                            self.navigate(View::Home);
                        }
                    }
                    Err(e) => {
                        self.login.error = Some(friendly_login_error(&e));
                        self.view = View::Login;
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
            UiMsg::Liked(result) => {
                self.liked_loading = false;
                match result {
                    Ok(tracks) => {
                        self.liked_ids = tracks.iter().map(|t| t.video_id.clone()).collect();
                        self.liked = tracks;
                    }
                    Err(e) => {
                        self.liked_error = Some(e.clone());
                        self.report_error("Titres aimés", e);
                    }
                }
            }
            UiMsg::LibraryArtists(result) => {
                self.artists_loading = false;
                match result {
                    Ok(list) => self.library_artists = list,
                    // Les playlists signalent déjà les erreurs de bibliothèque : pas de second toast.
                    Err(e) => log::warn!("Artistes suivis : {e}"),
                }
            }
            UiMsg::Artist { id, result } => {
                let Some(state) = self.artist.as_mut().filter(|s| s.info.id == id) else { return };
                state.loading = false;
                match result {
                    Ok((info, page)) => {
                        // Garde la miniature déjà affichée si la page n'en fournit pas.
                        let thumbnail = info.thumbnail.or(state.info.thumbnail.take());
                        state.info = ArtistInfo { thumbnail, ..info };
                        state.page = page;
                        let c = Collection::Artist(state.info.clone());
                        self.remember(c);
                    }
                    Err(e) => state.error = Some(e.to_string()),
                }
            }
            UiMsg::List { view, result } => {
                if self.list.view != view {
                    return;
                }
                self.list.loading = false;
                match result {
                    Ok(list) => {
                        self.list.list = list;
                        if let Some(c) = self.current_source() {
                            self.remember(c);
                        }
                    }
                    Err(e) => {
                        // La page n'affiche qu'un message court.
                        log::warn!("Titres de la liste : {e}");
                        self.list.error = Some(e);
                    }
                }
            }
            UiMsg::Search { query, result } => {
                if query != self.search.last_query {
                    return;
                }
                self.search.loading = false;
                match result {
                    Ok(r) => {
                        self.search.results = Some(r);
                        self.search.filter = SearchFilter::All;
                        self.search.error = None;
                    }
                    Err(e) => self.search.error = Some(e.to_string()),
                }
            }
            UiMsg::Suggestions { query, result } => {
                // Réponse pour un texte déjà modifié : une plus récente arrive.
                if query != self.search.query.trim() {
                    return;
                }
                match result {
                    Ok(list) => {
                        self.search.suggestions = list;
                        self.search.selected = None;
                    }
                    // Simple confort : pas de notification si elles échouent.
                    Err(e) => log::debug!("Suggestions de recherche : {e}"),
                }
            }
            UiMsg::Toast(kind, msg) => self.toast(kind, msg),
            UiMsg::UpdateChecked { manual, result } => {
                if manual {
                    self.update_check = match &result {
                        Ok(Some(_)) => CheckStatus::Idle,
                        Ok(None) => CheckStatus::UpToDate,
                        Err(e) => CheckStatus::Failed(e.clone()),
                    };
                }
                if let Ok(Some(update)) = result {
                    log::info!("Nouvelle version disponible : {}", update.version);
                    // Pendant un téléchargement ou un redémarrage, on garde la version en cours.
                    if matches!(self.update_status, UpdateStatus::Idle | UpdateStatus::Failed(_)) {
                        self.update_status = UpdateStatus::Idle;
                        self.update = Some(update);
                    }
                }
            }
            UiMsg::UpdateInstalled { progress, result } => {
                // Résultat d'un téléchargement annulé entre-temps : ignoré.
                if !matches!(&self.update_status, UpdateStatus::Downloading(p) if Arc::ptr_eq(p, &progress)) {
                    return;
                }
                match result {
                    Ok(relaunch) => {
                        log::info!("Mise à jour installée, redémarrage");
                        self.update_status = UpdateStatus::Restarting;
                        self.player.send(Command::QuitAndRun(relaunch));
                    }
                    Err(e) => self.update_status = UpdateStatus::Failed(e),
                }
            }
            UiMsg::PlayTracks { collection, result } => match result {
                Ok(tracks) if !tracks.is_empty() => self.play(Some(collection), tracks, 0),
                Ok(_) => {
                    self.toast(ToastKind::Info, format!("« {} » ne contient aucun titre", collection.title()))
                }
                Err(e) => self.report_error(collection.title(), e),
            },
            UiMsg::LikeChanged { video_id, liked } => {
                if liked {
                    self.liked_ids.insert(video_id);
                } else {
                    self.liked_ids.remove(&video_id);
                }
                self.reload_liked();
            }
            UiMsg::SubscriptionChanged { artist_id, name, subscribed, result } => {
                let state = self.artist.as_mut().filter(|s| s.info.id == artist_id);
                if let Some(state) = state {
                    state.follow_pending = false;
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
                        // Retour à l'état d'avant la bascule optimiste.
                        if let Some(state) = self.artist.as_mut().filter(|s| s.info.id == artist_id) {
                            state.page.subscribed = !subscribed;
                        }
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
                if v == View::Liked && self.liked.is_empty() && !self.liked_loading {
                    self.reload_liked();
                }
                if v == View::Artists && self.library_artists.is_empty() && !self.artists_loading {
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
            Action::PlayList(tracks, start) => self.play(self.current_source(), tracks, start),
            Action::PlayCollection(c) => self.play_collection(c),
            Action::PlayShuffled(tracks) => {
                self.player.send(Command::SetShuffle(true));
                let start = rand::random_range(0..tracks.len().max(1));
                self.play(self.current_source(), tracks, start);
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
                self.spawn(async move {
                    match api.set_liked(&track.video_id, liked).await {
                        Ok(()) => UiMsg::LikeChanged { video_id: track.video_id, liked },
                        Err(e) => UiMsg::Toast(ToastKind::Error, format!("J'aime impossible : {e:#}")),
                    }
                });
            }
            Action::SetSubscribed(subscribed) => {
                let Some(api) = self.api.clone() else { return };
                let Some(state) = self.artist.as_mut() else { return };
                if state.follow_pending || state.page.channel_id.is_empty() {
                    return;
                }
                // Bascule optimiste : le bouton change tout de suite.
                state.page.subscribed = subscribed;
                state.follow_pending = true;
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
            Action::Player(cmd) => self.player.send(cmd),
            Action::Search(query) => {
                let query = query.trim().to_string();
                let Some(api) = self.api.clone() else { return };
                if query.is_empty() {
                    return;
                }
                self.search.last_query = query.clone();
                self.search.loading = true;
                self.search.suggest_open = false;
                self.search.typed_at = None;
                if self.search_history_enabled() {
                    self.searches.push(&query);
                }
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
            Action::ForgetSearch(query) => self.searches.remove(&query),
            Action::ClearSearches => self.searches.clear(),
            Action::Login(text) => match auth::normalize_cookie_input(&text) {
                Ok(cookie) => self.connect(cookie, true),
                Err(e) => self.login.error = Some(format!("{e:#}")),
            },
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
                self.library_artists.clear();
                self.artist = None;
                self.liked.clear();
                self.liked_ids.clear();
                self.history.clear();
                self.searches.clear();
                self.artists.clear_played();
                self.last_track = None;
                self.player.send(Command::SetApi(None));
                self.player.send(Command::ClearQueue);
                self.view = View::Login;
            }
            Action::DismissUpdate => {
                self.apply(Action::CancelUpdate);
                self.update = None;
            }
            Action::InstallUpdate => self.install_update(),
            Action::CheckUpdate => self.check_update(true),
            Action::CancelUpdate => {
                if let UpdateStatus::Downloading(progress) = &self.update_status {
                    progress.cancel();
                    self.update_status = UpdateStatus::Idle;
                }
            }
            Action::ReloadLibrary => self.reload_library(),
            Action::SaveConfig(cfg) => {
                // Le brouillon garde les nouvelles valeurs le temps que le lecteur
                // les applique : sinon la page réafficherait un instant les anciennes.
                self.settings_draft = Some(cfg.clone());
                // Historique désactivé : les recherches déjà gardées sont oubliées.
                if !cfg.search_history {
                    self.searches.clear();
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

fn friendly_login_error(e: &Error) -> String {
    match e {
        Error::SessionExpired(_) => "Session expirée : YouTube ne reconnaît plus tes cookies. Exporte-les à \
                                     nouveau depuis une fenêtre de navigation privée, puis ferme-la tout de \
                                     suite (étapes ci-dessus)."
            .into(),
        Error::Other(e) => format!("Connexion impossible : {e}"),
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
        self.toasts.retain(|t| t.at.elapsed() < Duration::from_secs(4));
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let mut actions = Vec::new();
        ui::draw(self, ui, &mut actions);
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
    use super::watch_url;

    #[test]
    fn watch_url_points_to_youtube_music() {
        assert_eq!(watch_url("dQw4w9WgXcQ"), "https://music.youtube.com/watch?v=dQw4w9WgXcQ");
    }
}
