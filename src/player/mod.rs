//! Thread « contrôleur » : possède la sortie audio, la file d'attente et les
//! réglages de lecture. Il est indépendant de l'interface, ce qui permet aux
//! touches média et à l'icône système de fonctionner fenêtre cachée.
//!
//! On lui parle avec des [`Command`] ; il publie son état dans un
//! [`SharedState`] lu par l'interface, et des [`MediaUpdate`] pour les
//! contrôles média du système.

pub mod queue;
pub mod scope;
pub mod sleep;

use crate::api::{Api, Collection, Track};
use crate::avatar::{Dance, Look};
use crate::config::Config;
use crate::error::Error;
use crate::session::Session;
use crate::stream::buffer::{self, AudioBuffer, START_AHEAD};
use crate::stream::{AudioFetcher, OnPlayable};
use crossbeam_channel::{Receiver, Sender};
use queue::Queue;
use rodio::Source;
use sleep::{SleepMode, SleepStatus, SleepStep, SleepTimer};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::task::AbortHandle;

pub enum Command {
    /// Remplace la file et lance `start`.
    PlayList {
        tracks: Vec<Track>,
        start: usize,
    },
    Enqueue(Vec<Track>),
    PlayNext(Track),
    Toggle,
    Play,
    Pause,
    Next,
    Prev,
    Seek(Duration),
    SeekBy(f64),
    SetVolume(f32),
    /// Arme la minuterie de sommeil, ou l'annule avec `None`.
    SetSleepTimer(Option<SleepMode>),
    Jump(usize),
    Remove(usize),
    /// Déplace un titre de la file : il se retrouve à l'index `to`.
    Move {
        from: usize,
        to: usize,
    },
    ClearQueue,
    SetShuffle(bool),
    CycleRepeat,
    SetRadio(bool),
    /// « En lecture » en hologramme, ou avec la pochette simple. Éteint l'avatar.
    SetHologram(bool),
    /// Avatar danseur au coin des pages et sur la scène d'« En lecture ».
    /// Éteint l'hologramme.
    SetAvatar(bool),
    /// Apparence et réglages de danse choisis dans « Mon avatar ».
    SetAvatarLook(Look),
    SetAvatarDance(Dance),
    /// Barre latérale repliée aux icônes (choix enregistré avec la config).
    SetSidebarCollapsed(bool),
    SetConfig(Config),
    /// Session YouTube Music (API + cookies pour l'extraction audio).
    SetApi(Option<(Api, String)>),
    /// Reprend une session enregistrée : file et position, en pause, sans
    /// rien télécharger avant « Lecture ». Ignoré si la file n'est pas vide.
    Restore(Session),
    /// Playlist, album ou artiste d'où vient la file (pour la reprise).
    SetSource(Option<Collection>),
    /// Enregistre la config et la session puis quitte l'application.
    Quit,
    /// Comme [`Command::Quit`], puis lance la nouvelle version (ou son installateur).
    QuitAndRun(crate::update::Relaunch),
    // --- messages internes (résultats des tâches asynchrones)
    /// Le titre, encore en téléchargement, peut commencer à jouer.
    Playable {
        video_id: String,
        audio: Arc<AudioBuffer>,
    },
    Loaded {
        generation: u64,
        video_id: String,
        result: Result<Arc<AudioBuffer>, Error>,
    },
    Prefetched {
        video_id: String,
        result: Result<Arc<AudioBuffer>, Error>,
    },
    RadioLoaded {
        queue_id: u64,
        result: Result<Vec<Track>, Error>,
    },
}

/// État lu par l'interface.
#[derive(Default, Clone)]
pub struct PlayerState {
    pub queue: Vec<Track>,
    pub current: Option<usize>,
    pub playing: bool,
    pub loading: bool,
    pub position: Duration,
    pub duration: Option<Duration>,
    pub config: Config,
    pub radio_loading: bool,
    pub error: Option<String>,
    /// Incrémenté à chaque changement de file (pour l'interface).
    pub queue_version: u64,
    /// Playlist, album ou artiste d'où vient la file.
    pub source: Option<Collection>,
    /// Minuterie de sommeil armée.
    pub sleep: Option<SleepStatus>,
    /// Zéro tant que le lecteur fonctionne. Après son arrêt, augmente à chaque
    /// commande perdue, pour que l'interface le dise.
    pub crashed: u32,
}

impl PlayerState {
    pub fn current_track(&self) -> Option<&Track> {
        self.current.and_then(|i| self.queue.get(i))
    }
}

pub type SharedState = Arc<Mutex<PlayerState>>;

/// Titre en cours, envoyé aux abonnés du lecteur : contrôles média du système
/// (SMTC, MPRIS, macOS), notifications et présence Discord.
#[derive(Clone, Debug, PartialEq)]
pub struct MediaUpdate {
    pub video_id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub cover_url: Option<String>,
    pub duration: Option<Duration>,
    pub position: Duration,
    pub playing: bool,
    pub has_track: bool,
}

#[derive(Clone)]
pub struct PlayerHandle {
    pub tx: Sender<Command>,
    pub state: SharedState,
    /// Derniers échantillons joués, pour l'hologramme.
    pub scope: Arc<scope::Scope>,
}

impl PlayerHandle {
    pub fn send(&self, cmd: Command) {
        let _ = self.tx.send(cmd);
    }
}

pub struct SpawnArgs {
    pub rt: tokio::runtime::Handle,
    pub config: Config,
    pub data_dir: PathBuf,
    /// Appelé à chaque changement d'état (ex. `ctx.request_repaint()`).
    pub notify: Box<dyn Fn() + Send>,
}

/// Démarre le thread contrôleur. Les abonnés média s'ajoutent ensuite avec
/// [`PlayerHandle::send`] … via `media_subscribers`.
pub fn spawn(args: SpawnArgs, media_subscribers: Vec<Sender<MediaUpdate>>) -> PlayerHandle {
    let (tx, rx) = crossbeam_channel::unbounded();
    let state = Arc::new(Mutex::new(PlayerState { config: args.config.clone(), ..Default::default() }));
    let scope = Arc::new(scope::Scope::default());
    let handle = PlayerHandle { tx: tx.clone(), state: state.clone(), scope: scope.clone() };
    std::thread::Builder::new()
        .name("player".into())
        .spawn(move || {
            let mut c = Controller::new(args, tx, rx, state, media_subscribers);
            c.scope = scope;
            // Sur une erreur imprévue, ce thread continue de répondre : sans lui,
            // les commandes seraient perdues sans message, « Quitter » compris.
            if catch_unwind(AssertUnwindSafe(|| c.run())).is_err() {
                c.run_crashed();
            }
        })
        .expect("thread player");
    handle
}

/// État de lecture du titre courant.
///
/// `paused` est l'intention de l'utilisateur : un titre chargé pendant une
/// pause démarre en pause. Elle survit aux chargements et aux changements de
/// titre ; les variantes sans source audio la portent dans leurs données.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Playback {
    /// Aucune source audio : file vide, lecture arrêtée ou abandonnée.
    Idle { paused: bool },
    /// Téléchargement du titre courant : seule la réponse portant
    /// `generation` sera prise en compte.
    Loading { generation: u64, paused: bool },
    /// Titre chargé dans la sortie audio, en cours de lecture.
    Playing,
    /// Titre chargé dans la sortie audio, en pause.
    Paused,
    /// La file est arrivée au bout et rien n'y a été ajouté depuis.
    Ended { paused: bool },
}

impl Default for Playback {
    fn default() -> Self {
        Self::Idle { paused: false }
    }
}

impl Playback {
    /// État d'un titre qui vient d'être chargé dans la sortie audio.
    fn loaded(paused: bool) -> Self {
        if paused { Self::Paused } else { Self::Playing }
    }

    /// Intention de pause de l'utilisateur.
    fn paused(self) -> bool {
        match self {
            Self::Idle { paused } | Self::Loading { paused, .. } | Self::Ended { paused } => paused,
            Self::Playing => false,
            Self::Paused => true,
        }
    }

    /// Un titre est chargé dans la sortie audio.
    fn has_source(self) -> bool {
        matches!(self, Self::Playing | Self::Paused)
    }

    fn is_loading(self) -> bool {
        matches!(self, Self::Loading { .. })
    }

    /// Le même état, avec l'intention de pause `paused`.
    fn with_paused(self, paused: bool) -> Self {
        match self {
            Self::Idle { .. } => Self::Idle { paused },
            Self::Loading { generation, .. } => Self::Loading { generation, paused },
            Self::Ended { .. } => Self::Ended { paused },
            Self::Playing | Self::Paused => Self::loaded(paused),
        }
    }
}

/// Titre joué pendant son téléchargement.
struct Stream {
    audio: Arc<AudioBuffer>,
    /// Octets pris par le décodeur.
    read: Arc<AtomicU64>,
    wait: Wait,
    /// Le résultat du téléchargement n'est pas encore arrivé.
    downloading: bool,
}

/// Ce que la sortie audio, suspendue, attend du téléchargement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Wait {
    Nothing,
    /// Assez d'avance pour reprendre.
    Data,
    /// La partie du titre où l'utilisateur s'est déplacé.
    Position(Duration),
}

/// Téléchargement du titre suivant.
struct Prefetch {
    video_id: String,
    task: AbortHandle,
    /// Présent dès que le titre peut être joué.
    playable: Option<Arc<AudioBuffer>>,
}

struct Controller {
    rx: Receiver<Command>,
    tx: Sender<Command>,
    rt: tokio::runtime::Handle,
    _device: Option<rodio::MixerDeviceSink>,
    player: rodio::Player,
    scope: Arc<scope::Scope>,
    queue: Queue,
    state: SharedState,
    config: Config,
    config_dirty: Option<Instant>,
    data_dir: PathBuf,
    notify: Box<dyn Fn() + Send>,
    media: Vec<Sender<MediaUpdate>>,
    last_media: Option<MediaUpdate>,
    api: Option<Api>,
    fetcher: AudioFetcher,
    /// Titres complets seulement.
    cache: Vec<(String, Arc<AudioBuffer>)>,
    /// Tâche qui télécharge le titre courant.
    load_task: Option<AbortHandle>,
    /// Titre en cours de préchargement. Si on passe à ce titre entre-temps, ce
    /// téléchargement devient le sien (`load_task` reste vide).
    prefetching: Option<Prefetch>,
    /// Présent si le titre en cours a été lancé avant la fin de son téléchargement.
    stream: Option<Stream>,
    /// Préchargements échoués depuis le début du titre en cours : pas réessayés.
    prefetch_failed: Vec<String>,
    /// Dernier numéro attribué à un chargement : invalide les réponses des
    /// titres abandonnés.
    generation: u64,
    playback: Playback,
    duration: Option<Duration>,
    /// Une demande de radio est en cours (indépendant de l'état de lecture).
    radio_pending: bool,
    /// Change quand la file est remplacée ou vidée : invalide la réponse de la
    /// radio demandée pour l'ancienne file.
    queue_id: u64,
    consecutive_errors: u32,
    error: Option<String>,
    queue_version: u64,
    source: Option<Collection>,
    /// Titre et position où le reprendre quand il sera chargé (session
    /// restaurée, pas encore relancée).
    resume_at: Option<(String, Duration)>,
    /// La session a changé depuis son dernier enregistrement.
    session_dirty: bool,
    session_saved: Instant,
    sleep: SleepTimer,
}

/// Message affiché quand le lecteur s'est arrêté sur une erreur imprévue.
pub const CRASHED: &str = "Le lecteur s'est arrêté, relance l'app.";

const CACHE_SIZE: usize = 3;
/// Attente avant de télécharger quand le titre précédent n'a pas eu le temps de
/// charger : en enchaînant les « Suivant », seul le dernier titre est demandé.
const SKIP_DELAY: Duration = Duration::from_millis(200);
/// Intervalle d'enregistrement de la session.
const SESSION_SAVE_EVERY: Duration = Duration::from_secs(15);
const MAX_CONSECUTIVE_ERRORS: u32 = 3;
/// Avance sous laquelle la lecture est suspendue : environ 1 s en qualité
/// haute, bien plus que l'intervalle entre deux vérifications.
const LOW_AHEAD: u64 = 16 * 1024;

impl Controller {
    fn new(
        args: SpawnArgs,
        tx: Sender<Command>,
        rx: Receiver<Command>,
        state: SharedState,
        media: Vec<Sender<MediaUpdate>>,
    ) -> Self {
        let (device, player, error) = match rodio::DeviceSinkBuilder::open_default_sink() {
            Ok(mut device) => {
                device.log_on_drop(false);
                let player = rodio::Player::connect_new(device.mixer());
                (Some(device), player, None)
            }
            Err(e) => {
                log::error!("Pas de sortie audio : {e}");
                let (player, _out) = rodio::Player::new();
                (None, player, Some(format!("Aucune sortie audio disponible : {e}")))
            }
        };
        Self { _device: device, error, ..Self::with_player(args, tx, rx, state, media, player) }
    }

    /// Contrôleur sans périphérique audio, sur la sortie `player`.
    fn with_player(
        args: SpawnArgs,
        tx: Sender<Command>,
        rx: Receiver<Command>,
        state: SharedState,
        media: Vec<Sender<MediaUpdate>>,
        player: rodio::Player,
    ) -> Self {
        player.set_volume(volume_gain(args.config.volume) as _);
        let mut queue = Queue::default();
        queue.repeat = args.config.repeat;
        queue.set_shuffle(args.config.shuffle);
        Self {
            rx,
            tx,
            rt: args.rt,
            _device: None,
            player,
            scope: Arc::default(),
            queue,
            state,
            fetcher: fetcher_from(&args.config, None),
            config: args.config,
            config_dirty: None,
            data_dir: args.data_dir,
            notify: args.notify,
            media,
            last_media: None,
            api: None,
            cache: Vec::new(),
            load_task: None,
            prefetching: None,
            stream: None,
            prefetch_failed: Vec::new(),
            generation: 0,
            playback: Playback::default(),
            duration: None,
            radio_pending: false,
            queue_id: 0,
            consecutive_errors: 0,
            error: None,
            queue_version: 0,
            source: None,
            resume_at: None,
            session_dirty: false,
            session_saved: Instant::now(),
            sleep: SleepTimer::default(),
        }
    }

    fn run(&mut self) {
        loop {
            match self.rx.recv_timeout(Duration::from_millis(200)) {
                Ok(cmd @ (Command::Quit | Command::QuitAndRun(_))) => {
                    self.config.save(&self.data_dir);
                    self.save_session();
                    quit(cmd);
                }
                Ok(cmd) => {
                    let internal = matches!(cmd, Command::Prefetched { .. });
                    self.handle(cmd);
                    self.session_dirty |= !internal;
                    self.publish();
                }
                Err(crossbeam_channel::RecvTimeoutError::Timeout) => self.tick(),
                Err(crossbeam_channel::RecvTimeoutError::Disconnected) => return,
            }
        }
    }

    /// Après une erreur imprévue : plus de lecture, il ne reste qu'à le dire et
    /// à pouvoir quitter. La session n'est pas enregistrée, la file est douteuse.
    fn run_crashed(&mut self) {
        log::error!("Le lecteur s'est arrêté sur une erreur imprévue.");
        self.player.stop();
        self.cancel_downloads();
        self.report_crash();
        while let Ok(cmd) = self.rx.recv() {
            if matches!(cmd, Command::Quit | Command::QuitAndRun(_)) {
                quit(cmd);
            }
            self.report_crash();
        }
    }

    fn report_crash(&mut self) {
        {
            let mut s = self.state.lock().unwrap_or_else(|p| p.into_inner());
            (s.playing, s.loading, s.radio_loading, s.sleep) = (false, false, false, None);
            s.error = Some(CRASHED.into());
            s.crashed += 1;
        }
        self.state.clear_poison();
        (self.notify)();
    }

    /// Un seul `match`, sans cas par défaut : le compilateur signale une
    /// commande oubliée.
    fn handle(&mut self, cmd: Command) {
        match cmd {
            // File d'attente
            Command::PlayList { tracks, start } => {
                self.queue.set(tracks, start);
                self.forget_radio();
                self.queue_changed();
                self.consecutive_errors = 0;
                self.start_current(false);
            }
            Command::Enqueue(tracks) => self.add_to_queue(|queue| queue.append(tracks)),
            Command::PlayNext(track) => self.add_to_queue(|queue| queue.insert_next(track)),
            Command::Jump(i) => {
                if self.queue.jump(i).is_some() {
                    self.consecutive_errors = 0;
                    self.start_current(false);
                }
            }
            Command::Remove(i) => self.remove(i),
            Command::Move { from, to } => {
                if from != to && self.queue.move_item(from, to) {
                    self.queue_changed();
                }
            }
            Command::Restore(session) => self.restore(session),
            Command::SetSource(source) => self.source = source,
            Command::ClearQueue => {
                self.source = None;
                self.queue.clear();
                self.forget_radio();
                self.queue_changed();
                self.stop();
            }
            // Transport : lecture, pause, déplacement, volume
            Command::Toggle => {
                if self.playback == Playback::Playing {
                    self.pause();
                } else {
                    self.play();
                }
            }
            Command::Play => self.play(),
            Command::Pause => self.pause(),
            Command::Next => {
                self.consecutive_errors = 0;
                self.advance(true);
            }
            Command::Prev => {
                if self.playback.has_source() && self.position() > Duration::from_secs(3) {
                    self.seek(Duration::ZERO);
                } else if self.queue.prev().is_some() {
                    self.start_current(self.playback.paused());
                }
            }
            Command::Seek(pos) => self.seek(pos),
            Command::SeekBy(delta) => {
                let pos = self.position().as_secs_f64() + delta;
                self.seek(Duration::from_secs_f64(pos.max(0.0)));
            }
            Command::SetVolume(v) => {
                let v = v.clamp(0.0, 1.0);
                self.config.volume = v;
                self.apply_volume(1.0);
                self.mark_config_dirty();
            }
            // Réglages et session
            Command::SetShuffle(on) => {
                self.queue.set_shuffle(on);
                self.config.shuffle = on;
                self.queue_changed();
                self.mark_config_dirty();
            }
            Command::CycleRepeat => {
                self.queue.repeat = self.queue.repeat.cycle();
                self.config.repeat = self.queue.repeat;
                self.mark_config_dirty();
            }
            Command::SetRadio(on) => {
                self.config.radio = on;
                self.mark_config_dirty();
                self.maybe_load_radio();
            }
            // L'hologramme et l'avatar occupent la même scène : l'un éteint l'autre.
            Command::SetHologram(on) => {
                self.config.hologram = on;
                self.config.avatar &= !on;
                self.mark_config_dirty();
            }
            Command::SetAvatar(on) => {
                self.config.avatar = on;
                self.config.hologram &= !on;
                self.mark_config_dirty();
            }
            Command::SetAvatarLook(look) => {
                self.config.avatar_look = look;
                self.mark_config_dirty();
            }
            Command::SetAvatarDance(dance) => {
                self.config.avatar_dance = dance;
                self.mark_config_dirty();
            }
            Command::SetSidebarCollapsed(on) => {
                self.config.sidebar_collapsed = on;
                self.mark_config_dirty();
            }
            Command::SetConfig(cfg) => {
                self.fetcher = fetcher_from(&cfg, self.fetcher.cookies.clone());
                self.queue.repeat = cfg.repeat;
                self.config = cfg;
                self.apply_volume(1.0);
                self.config.save(&self.data_dir);
            }
            Command::SetApi(session) => {
                let (api, cookies) = session.map(|(a, c)| (Some(a), Some(c))).unwrap_or((None, None));
                self.fetcher.cookies = cookies;
                self.api = api;
                self.maybe_load_radio();
            }
            Command::SetSleepTimer(mode) => self.set_sleep_timer(mode),
            // Traitées par `run`.
            Command::Quit | Command::QuitAndRun(_) => {}
            // Résultats des tâches asynchrones
            Command::Playable { video_id, audio } => self.on_playable(video_id, audio),
            Command::Loaded { generation, video_id, result } => self.on_loaded(generation, video_id, result),
            Command::Prefetched { video_id, result } => self.on_prefetched(video_id, result),
            Command::RadioLoaded { queue_id, result } => self.on_radio_loaded(queue_id, result),
        }
        self.step_stream();
        self.prefetch_next();
    }

    /// Ajoute des titres avec `add` ; une file vide démarre.
    fn add_to_queue(&mut self, add: impl FnOnce(&mut Queue)) {
        let was_empty = self.queue.is_empty();
        add(&mut self.queue);
        self.queue_changed();
        if was_empty {
            self.queue.jump(0);
            self.start_current(self.playback.paused());
        }
    }

    fn remove(&mut self, i: usize) {
        let was_current = self.queue.remove(i);
        if self.queue.is_empty() {
            self.forget_radio();
        }
        self.queue_changed();
        if was_current {
            if self.queue.current().is_some() {
                self.start_current(self.playback.paused());
            } else {
                self.stop();
            }
        }
    }

    fn restore(&mut self, session: Session) {
        if !self.queue.is_empty() || session.tracks.is_empty() {
            return;
        }
        let position = session.position();
        self.queue.restore(session.tracks, session.index);
        self.queue_changed();
        self.source = session.source;
        self.playback = Playback::Idle { paused: true };
        let Some(track) = self.queue.current() else { return };
        self.duration = track.duration.map(Duration::from_secs);
        self.resume_at = Some((track.video_id.clone(), position));
    }

    fn play(&mut self) {
        match self.playback {
            p if p.has_source() => {
                self.playback = Playback::Playing;
                self.apply_pause();
            }
            Playback::Idle { .. } | Playback::Ended { .. } if self.queue.current().is_some() => {
                self.start_current(false);
            }
            p => self.playback = p.with_paused(false),
        }
    }

    fn pause(&mut self) {
        self.playback = self.playback.with_paused(true);
        self.apply_pause();
    }

    /// Met la sortie audio en pause si l'utilisateur ou le téléchargement le demande.
    fn apply_pause(&self) {
        if self.playback.paused() || self.waiting() {
            self.player.pause();
        } else {
            self.player.play();
        }
    }

    /// Le titre est lancé, mais suspendu en attendant la suite du téléchargement.
    fn waiting(&self) -> bool {
        self.stream.as_ref().is_some_and(|s| s.wait != Wait::Nothing)
    }

    /// Suspend la lecture quand l'avance du téléchargement s'épuise, la reprend
    /// quand elle est revenue, et termine un déplacement en attente.
    fn step_stream(&mut self) {
        let Some(stream) = &mut self.stream else { return };
        let ahead = stream.audio.ahead(&stream.read);
        match stream.wait {
            Wait::Nothing if ahead.is_some_and(|n| n < LOW_AHEAD) => stream.wait = Wait::Data,
            Wait::Data if ahead.is_none_or(|n| n >= START_AHEAD) => stream.wait = Wait::Nothing,
            Wait::Position(pos) if stream.audio.covers(pos) => {
                let audio = stream.audio.clone();
                if let Err(e) = self.open(audio, pos) {
                    self.fail(e);
                }
                return;
            }
            _ => return,
        }
        self.apply_pause();
    }

    /// Place `audio` à `pos` dans la sortie audio, à la place du son en cours.
    /// Une partie pas encore reçue est attendue, sortie suspendue.
    fn open(&mut self, audio: Arc<AudioBuffer>, pos: Duration) -> Result<(), String> {
        let (decoder, read) =
            buffer::open(&audio).map_err(|e| format!("Format audio non pris en charge : {e}"))?;
        if let Some(d) = decoder.total_duration() {
            self.duration = Some(d);
        }
        let downloading = self.receiving();
        let covered = audio.covers(pos);
        let wait = if covered { Wait::Nothing } else { Wait::Position(pos) };
        self.stream = read.map(|read| Stream { audio, read, wait, downloading });
        self.player.clear();
        self.player.append(scope::Tap::new(decoder, self.scope.clone()));
        if covered
            && !pos.is_zero()
            && let Err(e) = self.player.try_seek(pos)
        {
            log::warn!("Déplacement impossible à {pos:?} : {e}");
        }
        self.apply_pause();
        Ok(())
    }

    fn seek(&mut self, pos: Duration) {
        if let Some(stream) = &mut self.stream {
            // Son décodeur ne sait qu'avancer : `step_stream` en ouvre un autre.
            stream.wait = Wait::Position(pos);
            self.apply_pause();
            self.step_stream();
        } else if self.playback.has_source() {
            if let Err(e) = self.player.try_seek(pos) {
                log::warn!("Seek impossible : {e}");
            }
        } else if let Some((id, at)) = &mut self.resume_at
            && self.queue.current().is_some_and(|t| t.video_id == *id)
        {
            // Titre restauré pas encore chargé : on déplace le point de reprise.
            *at = pos;
        }
    }

    /// Position dans le titre courant, y compris un point de reprise.
    fn position(&self) -> Duration {
        if let Some(Stream { wait: Wait::Position(pos), .. }) = self.stream {
            return pos;
        }
        if self.playback.has_source() {
            return self.player.get_pos();
        }
        match (&self.resume_at, self.queue.current()) {
            (Some((id, at)), Some(t)) if t.video_id == *id => *at,
            _ => Duration::ZERO,
        }
    }

    fn save_session(&mut self) {
        let session = Session {
            tracks: self.queue.tracks().to_vec(),
            index: self.queue.current_index().unwrap_or(0),
            position: self.position().as_secs_f64(),
            source: self.source.clone(),
        };
        session.save(&self.data_dir);
        self.session_dirty = false;
        self.session_saved = Instant::now();
    }

    fn tick(&mut self) {
        self.step_sleep_timer();
        let was_waiting = self.waiting();
        self.step_stream();
        if self.waiting() != was_waiting {
            self.publish();
        }
        if self.playback.has_source() && self.player.empty() {
            self.on_track_end();
            self.publish();
        } else if self.playback == Playback::Playing || self.sleep.is_active() {
            // Seul le temps avance : l'interface se redessine à son rythme.
            self.update_state();
        }
        if let Some(t) = self.config_dirty
            && t.elapsed() > Duration::from_secs(2)
        {
            self.config.save(&self.data_dir);
            self.config_dirty = None;
        }
        let playing = self.playback == Playback::Playing;
        if (self.session_dirty || playing) && self.session_saved.elapsed() > SESSION_SAVE_EVERY {
            self.save_session();
        }
    }

    /// Fin naturelle du titre : passe au suivant, en pause si la minuterie
    /// « fin du titre » était armée.
    fn on_track_end(&mut self) {
        if self.sleep.take_end_of_track() {
            self.playback = self.playback.with_paused(true);
            self.player.pause();
        }
        self.advance(false);
    }

    /// Arme ou annule la minuterie de sommeil ; rétablit le volume si un
    /// fondu était en cours.
    fn set_sleep_timer(&mut self, mode: Option<SleepMode>) {
        let now = Instant::now();
        if self.sleep.is_fading(now) {
            self.apply_volume(1.0);
        }
        self.sleep.set(mode, now);
    }

    /// Fait avancer la minuterie : fondu du volume, puis pause.
    fn step_sleep_timer(&mut self) {
        let playing = self.playback == Playback::Playing;
        match self.sleep.step(Instant::now(), playing) {
            SleepStep::Wait => {}
            SleepStep::Fade(factor) => self.apply_volume(factor),
            SleepStep::Pause => {
                self.pause();
                self.apply_volume(1.0);
                self.session_dirty = true;
                self.publish();
            }
        }
    }

    /// Règle la sortie audio sur le volume choisi, multiplié par `factor` (fondu).
    fn apply_volume(&self, factor: f32) {
        self.player.set_volume(volume_gain(self.config.volume * factor) as _);
    }

    fn mark_config_dirty(&mut self) {
        self.config_dirty = Some(Instant::now());
    }

    fn queue_changed(&mut self) {
        self.queue_version += 1;
        if let Playback::Ended { paused } = self.playback {
            self.playback = Playback::Idle { paused };
        }
    }

    fn advance(&mut self, manual: bool) {
        if self.queue.next(manual).is_some() {
            self.start_current(self.playback.paused());
        } else {
            // Plus rien à jouer : la radio peut encore compléter la file.
            self.stop();
            self.playback = Playback::Ended { paused: self.playback.paused() };
            self.maybe_load_radio();
        }
    }

    /// Arrête les téléchargements devenus inutiles (yt-dlp compris). Ces tâches
    /// n'enverront pas de résultat : leur état est remis à zéro ici.
    fn cancel_downloads(&mut self) {
        self.generation += 1;
        if let Some(task) = self.load_task.take() {
            task.abort();
        }
        if let Some(prefetch) = self.prefetching.take() {
            prefetch.task.abort();
        }
    }

    /// Vide la sortie audio et abandonne les téléchargements en cours.
    fn stop(&mut self) {
        self.cancel_downloads();
        self.stream = None;
        self.player.clear();
        self.playback = Playback::Idle { paused: self.playback.paused() };
        self.duration = None;
    }

    /// Lance le titre courant, en pause si `paused`.
    fn start_current(&mut self, paused: bool) {
        let skipping = self.playback.is_loading();
        let current = self.queue.current().map(|t| t.video_id.as_str());
        let prefetch = self.prefetching.take_if(|p| Some(p.video_id.as_str()) == current);
        self.cancel_downloads();
        self.prefetch_failed.clear();
        self.stream = None;
        self.player.clear();
        self.playback = Playback::Idle { paused };
        self.error = None;
        let Some(track) = self.queue.current().cloned() else {
            return;
        };
        self.duration = track.duration.map(Duration::from_secs);
        if let Some(data) = self.cache_get(&track.video_id) {
            self.play_audio(&track, data);
            return;
        }
        self.playback = Playback::Loading { generation: self.generation, paused };
        if let Some(mut prefetch) = prefetch {
            // Déjà en téléchargement : on le joue s'il est assez avancé, sinon
            // on attend `Playable` ou `Prefetched`.
            let playable = prefetch.playable.take();
            self.prefetching = Some(prefetch);
            if let Some(audio) = playable {
                self.play_audio(&track, audio);
            }
            return;
        }
        let (tx, fetcher, generation, notify_id) =
            (self.tx.clone(), self.fetcher.clone(), self.generation, track.video_id.clone());
        let on_playable = self.on_playable_sender(&track.video_id);
        let task = self.rt.spawn(async move {
            if skipping {
                tokio::time::sleep(SKIP_DELAY).await;
            }
            let result = fetcher.fetch(&notify_id, &on_playable).await.map_err(Error::other);
            let _ = tx.send(Command::Loaded { generation, video_id: notify_id, result });
        });
        self.load_task = Some(task.abort_handle());
    }

    fn on_playable_sender(&self, video_id: &str) -> OnPlayable {
        let (tx, video_id) = (self.tx.clone(), video_id.to_owned());
        Arc::new(move |audio| {
            let _ = tx.send(Command::Playable { video_id: video_id.clone(), audio });
        })
    }

    /// Le téléchargement du titre courant n'a pas encore donné son résultat.
    /// Aucun préchargement ne démarre pendant ce temps.
    fn receiving(&self) -> bool {
        self.playback.is_loading() || self.stream.as_ref().is_some_and(|s| s.downloading)
    }

    fn on_playable(&mut self, video_id: String, audio: Arc<AudioBuffer>) {
        if !self.receiving() {
            if let Some(prefetch) = self.prefetching.as_mut().filter(|p| p.video_id == video_id) {
                prefetch.playable = Some(audio);
            }
            return;
        }
        let Some(track) = self.queue.current().filter(|t| t.video_id == video_id).cloned() else { return };
        if self.stream.is_none() {
            self.play_audio(&track, audio);
        } else if let Err(e) = self.open(audio, self.position()) {
            // Le téléchargement précédent a échoué en route, celui-ci le remplace.
            self.fail(e);
        }
    }

    fn on_loaded(&mut self, generation: u64, video_id: String, result: Result<Arc<AudioBuffer>, Error>) {
        if generation != self.generation || !self.receiving() {
            // Titre abandonné juste après la fin de son téléchargement : on le
            // garde quand même en cache.
            if let Ok(data) = result {
                self.cache_insert(video_id, data);
            }
            return;
        }
        if let (Some(stream), Ok(audio)) = (&mut self.stream, &result) {
            stream.downloading = false;
            let replaced = !Arc::ptr_eq(&stream.audio, audio);
            self.cache_insert(video_id, audio.clone());
            if replaced && let Err(e) = self.open(audio.clone(), self.position()) {
                self.fail(e);
            }
            return;
        }
        self.playback = Playback::Idle { paused: self.playback.paused() };
        match result {
            Ok(data) => {
                self.cache_insert(video_id, data.clone());
                if let Some(track) = self.queue.current().cloned() {
                    self.play_audio(&track, data);
                }
            }
            Err(e) => {
                log::error!("Lecture impossible de {video_id} : {e}");
                self.fail(format!("Titre indisponible : {e}"));
            }
        }
    }

    fn on_prefetched(&mut self, video_id: String, result: Result<Arc<AudioBuffer>, Error>) {
        let expected = self.prefetching.take_if(|p| p.video_id == video_id).is_some();
        // On est passé à ce titre pendant son préchargement.
        if expected && self.receiving() {
            self.on_loaded(self.generation, video_id, result);
            return;
        }
        match result {
            Ok(data) => self.cache_insert(video_id, data),
            Err(e) => {
                log::warn!("Préchargement impossible de {video_id} : {e}");
                self.prefetch_failed.push(video_id);
            }
        }
        // La file a pu changer pendant ce préchargement.
        self.prefetch_next();
    }

    /// La file n'est plus la même : la radio demandée pour l'ancienne sera
    /// ignorée, et la nouvelle peut demander la sienne.
    fn forget_radio(&mut self) {
        self.queue_id += 1;
        self.radio_pending = false;
    }

    fn on_radio_loaded(&mut self, queue_id: u64, result: Result<Vec<Track>, Error>) {
        if queue_id != self.queue_id {
            return;
        }
        self.radio_pending = false;
        match result {
            Ok(tracks) => {
                let known: std::collections::HashSet<String> =
                    self.queue.tracks().iter().map(|t| t.video_id.clone()).collect();
                let fresh: Vec<Track> = tracks.into_iter().filter(|t| !known.contains(&t.video_id)).collect();
                if !fresh.is_empty() {
                    self.queue.append(fresh);
                    self.queue_changed();
                    self.prefetch_next();
                }
            }
            Err(e) => log::warn!("Radio indisponible : {e}"),
        }
    }

    fn fail(&mut self, msg: String) {
        self.error = Some(msg);
        self.consecutive_errors += 1;
        if self.consecutive_errors < MAX_CONSECUTIVE_ERRORS {
            self.advance(true);
        } else {
            self.stop();
            self.playback = Playback::Idle { paused: true };
        }
    }

    /// Commence le titre `track`, complet ou encore en téléchargement.
    fn play_audio(&mut self, track: &Track, audio: Arc<AudioBuffer>) {
        // Reprise d'une session : on se replace là où elle s'était arrêtée.
        let resume = self.resume_at.take().filter(|(id, _)| *id == track.video_id);
        if let Err(e) = self.open(audio, resume.map_or(Duration::ZERO, |(_, at)| at)) {
            self.fail(e);
            return;
        }
        self.playback = Playback::loaded(self.playback.paused());
        self.consecutive_errors = 0;
        self.prefetch_next();
        self.maybe_load_radio();
        if self.config.send_history
            && let Some(api) = self.api.clone()
        {
            let id = track.video_id.clone();
            self.rt.spawn(async move {
                if let Err(e) = api.add_history(&id).await {
                    log::debug!("Historique non envoyé : {e:#}");
                }
            });
        }
    }

    /// Précharge le titre suivant, un seul à la fois. Sans effet s'il est déjà
    /// prêt ou a échoué : peut être appelé après tout changement.
    fn prefetch_next(&mut self) {
        // Le titre en cours passe d'abord, et une session restaurée ne
        // télécharge rien avant « Lecture ».
        if self.prefetching.is_some() || self.receiving() || self.resume_at.is_some() {
            return;
        }
        let Some(next) = self.queue.peek_next() else { return };
        let id = next.video_id.clone();
        if self.cache.iter().any(|(k, _)| *k == id) || self.prefetch_failed.contains(&id) {
            return;
        }
        let (tx, fetcher, video_id) = (self.tx.clone(), self.fetcher.clone(), id.clone());
        let on_playable = self.on_playable_sender(&id);
        let task = self.rt.spawn(async move {
            let result = fetcher.fetch(&video_id, &on_playable).await.map_err(Error::other);
            let _ = tx.send(Command::Prefetched { video_id, result });
        });
        self.prefetching = Some(Prefetch { video_id: id, task: task.abort_handle(), playable: None });
    }

    fn maybe_load_radio(&mut self) {
        if !self.config.radio || self.radio_pending || self.queue.remaining() > 1 {
            return;
        }
        let (Some(api), Some(seed)) = (self.api.clone(), self.queue.current().cloned()) else {
            return;
        };
        self.radio_pending = true;
        let (tx, queue_id) = (self.tx.clone(), self.queue_id);
        self.rt.spawn(async move {
            let result = api.radio(&seed.video_id).await;
            let _ = tx.send(Command::RadioLoaded { queue_id, result });
        });
    }

    fn cache_get(&mut self, id: &str) -> Option<Arc<AudioBuffer>> {
        self.cache.iter().find(|(k, _)| k == id).map(|(_, v)| v.clone())
    }

    fn cache_insert(&mut self, id: String, data: Arc<AudioBuffer>) {
        self.cache.retain(|(k, _)| *k != id);
        self.cache.push((id, data));
        while self.cache.len() > CACHE_SIZE {
            self.cache.remove(0);
        }
    }

    /// Publie l'état et réveille l'interface, en dernier : sur macOS, c'est elle
    /// qui transmet les infos aux contrôles média.
    fn publish(&mut self) {
        self.update_state();
        (self.notify)();
    }

    /// Met à jour l'état lu par l'interface et les contrôles média, sans la réveiller.
    fn update_state(&mut self) {
        let playing = self.playback == Playback::Playing;
        let position = self.position();
        {
            let mut s = self.state.lock().unwrap_or_else(|p| p.into_inner());
            if s.queue_version != self.queue_version {
                s.queue = self.queue.tracks().to_vec();
                s.queue_version = self.queue_version;
            }
            s.current = self.queue.current_index();
            s.playing = playing;
            s.loading = self.playback.is_loading() || self.waiting();
            s.position = position;
            s.duration = self.duration;
            s.config = self.config.clone();
            s.config.shuffle = self.queue.shuffle();
            s.config.repeat = self.queue.repeat;
            s.radio_loading = self.radio_pending;
            s.error = self.error.clone();
            s.source = self.source.clone();
            let track_left = self.duration.map(|d| d.saturating_sub(position));
            s.sleep = self.sleep.status(Instant::now(), track_left);
        }

        let track = self.queue.current();
        let update = MediaUpdate {
            video_id: track.map(|t| t.video_id.clone()).unwrap_or_default(),
            title: track.map(|t| t.title.clone()).unwrap_or_default(),
            artist: track.map(|t| t.artist.clone()).unwrap_or_default(),
            album: track.and_then(|t| t.album.clone()).unwrap_or_default(),
            cover_url: track
                .and_then(|t| t.thumbnail.as_deref())
                .map(|u| crate::api::resize_google_thumb(u, 544)),
            duration: self.duration,
            position,
            playing,
            has_track: track.is_some(),
        };
        // On évite de solliciter le système à chaque tick : seulement si autre
        // chose que la position a changé, ou si la position a sauté (seek).
        let significant = match &self.last_media {
            None => true,
            Some(last) => {
                let expected = last.position;
                let jumped = position.abs_diff(expected) > Duration::from_secs(5);
                MediaUpdate { position: Duration::ZERO, ..last.clone() }
                    != MediaUpdate { position: Duration::ZERO, ..update.clone() }
                    || jumped
            }
        };
        if significant {
            self.media.retain(|s| s.send(update.clone()).is_ok());
            self.last_media = Some(update);
        } else if let Some(last) = &mut self.last_media {
            last.position = position;
        }
    }
}

/// Quitte l'application, en lançant la nouvelle version si `cmd` le demande.
fn quit(cmd: Command) -> ! {
    if let Command::QuitAndRun(relaunch) = cmd
        && let Err(e) = relaunch.spawn()
    {
        log::error!("Relance après la mise à jour impossible : {e}");
    }
    std::process::exit(0);
}

/// Gain à appliquer au son pour une position `volume` du curseur (0 à 1).
/// L'oreille n'est pas linéaire : le cube rend les pas du curseur à peu près
/// réguliers à l'écoute, sans changer 0 (muet) ni 1 (son d'origine).
fn volume_gain(volume: f32) -> f32 {
    volume.clamp(0.0, 1.0).powi(3)
}

fn fetcher_from(cfg: &Config, cookies: Option<String>) -> AudioFetcher {
    AudioFetcher {
        cookies,
        po_token: Some(cfg.po_token.clone()).filter(|t| !t.is_empty()),
        use_ytdlp: cfg.use_ytdlp,
        quality: cfg.audio_quality,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stream::buffer::{AudioWriter, sample};

    /// Contrôleur sans audio ni réseau : les tâches lancées sur `rt` ne
    /// s'exécutent jamais (le runtime n'est jamais piloté).
    struct Harness {
        c: Controller,
        _rt: tokio::runtime::Runtime,
    }

    impl std::ops::Deref for Harness {
        type Target = Controller;
        fn deref(&self) -> &Controller {
            &self.c
        }
    }

    impl std::ops::DerefMut for Harness {
        fn deref_mut(&mut self) -> &mut Controller {
            &mut self.c
        }
    }

    fn harness() -> Harness {
        let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
        let (tx, rx) = crossbeam_channel::unbounded();
        let args = SpawnArgs {
            rt: rt.handle().clone(),
            config: Config::default(),
            data_dir: std::env::temp_dir(),
            notify: Box::new(|| {}),
        };
        let (player, _out) = rodio::Player::new();
        let state = Arc::new(Mutex::new(PlayerState::default()));
        Harness { c: Controller::with_player(args, tx, rx, state, Vec::new(), player), _rt: rt }
    }

    fn t(id: &str) -> Track {
        Track {
            video_id: id.into(),
            title: id.into(),
            artist: String::new(),
            album: None,
            duration: None,
            thumbnail: None,
            artist_id: None,
            album_id: None,
            entry_id: None,
        }
    }

    fn tracks(ids: &[&str]) -> Vec<Track> {
        ids.iter().map(|id| t(id)).collect()
    }

    fn play_list(h: &mut Harness, ids: &[&str]) {
        h.handle(Command::PlayList { tracks: tracks(ids), start: 0 });
    }

    /// Simule la réponse du téléchargement en cours.
    fn load_result(h: &mut Harness, result: Result<Arc<AudioBuffer>, Error>) {
        let Playback::Loading { generation, .. } = h.playback else {
            panic!("aucun chargement en cours : {:?}", h.playback);
        };
        let video_id = h.queue.current().unwrap().video_id.clone();
        h.handle(Command::Loaded { generation, video_id, result });
    }

    fn current_id(h: &Harness) -> Option<&str> {
        h.queue.current().map(|t| t.video_id.as_str())
    }

    #[test]
    fn playback_helpers() {
        let loading = Playback::Loading { generation: 4, paused: false };
        assert!(loading.is_loading());
        assert_eq!(loading.with_paused(true), Playback::Loading { generation: 4, paused: true });
        assert_eq!(Playback::Playing.with_paused(true), Playback::Paused);
        assert_eq!(Playback::Paused.with_paused(false), Playback::Playing);
        assert_eq!(Playback::Ended { paused: false }.with_paused(true), Playback::Ended { paused: true });
        assert!(Playback::Paused.paused() && !Playback::Playing.paused());
        assert!(Playback::Playing.has_source() && Playback::Paused.has_source());
        assert!(!Playback::Idle { paused: false }.has_source() && !loading.has_source());
        assert_eq!(Playback::loaded(true), Playback::Paused);
        assert_eq!(Playback::loaded(false), Playback::Playing);
    }

    #[test]
    fn play_list_starts_loading() {
        let mut h = harness();
        assert_eq!(h.playback, Playback::Idle { paused: false });
        play_list(&mut h, &["a", "b"]);
        assert_eq!(h.playback, Playback::Loading { generation: h.generation, paused: false });
        assert_eq!(current_id(&h), Some("a"));
        h.publish();
        let s = h.state.lock().unwrap().clone();
        assert!(s.loading && !s.playing);
        assert_eq!(s.queue.len(), 2);
    }

    #[test]
    fn pause_while_loading_is_kept_then_toggled() {
        let mut h = harness();
        play_list(&mut h, &["a"]);
        h.handle(Command::Pause);
        assert!(matches!(h.playback, Playback::Loading { paused: true, .. }));
        h.handle(Command::Toggle);
        assert!(matches!(h.playback, Playback::Loading { paused: false, .. }));
    }

    #[test]
    fn next_keeps_pause_but_play_list_resets_it() {
        let mut h = harness();
        play_list(&mut h, &["a", "b"]);
        h.handle(Command::Pause);
        h.handle(Command::Next);
        assert_eq!(current_id(&h), Some("b"));
        assert!(matches!(h.playback, Playback::Loading { paused: true, .. }));
        play_list(&mut h, &["c"]);
        assert!(matches!(h.playback, Playback::Loading { paused: false, .. }));
    }

    #[test]
    fn toggle_after_end_restarts_last_track() {
        let mut h = harness();
        play_list(&mut h, &["a"]);
        h.handle(Command::Next);
        assert_eq!(h.playback, Playback::Ended { paused: false });
        assert_eq!(current_id(&h), Some("a"));
        h.handle(Command::Toggle);
        assert!(matches!(h.playback, Playback::Loading { paused: false, .. }));
    }

    #[test]
    fn sleep_timer_end_of_track_pauses_the_next_track() {
        let mut h = harness();
        play_list(&mut h, &["a", "b", "c"]);
        h.playback = Playback::Playing;
        h.handle(Command::SetSleepTimer(Some(SleepMode::EndOfTrack)));
        h.on_track_end();
        assert_eq!(current_id(&h), Some("b"));
        assert!(matches!(h.playback, Playback::Loading { paused: true, .. }));
        assert!(!h.sleep.is_active());
        // Minuterie terminée : la fin de titre suivante enchaîne normalement.
        h.playback = Playback::Playing;
        h.on_track_end();
        assert_eq!(current_id(&h), Some("c"));
        assert!(matches!(h.playback, Playback::Loading { paused: false, .. }));
    }

    #[test]
    fn sleep_timer_is_published_and_cancellable() {
        let mut h = harness();
        h.handle(Command::SetSleepTimer(Some(SleepMode::After(Duration::from_secs(15 * 60)))));
        h.publish();
        let status = h.state.lock().unwrap().sleep.expect("minuterie publiée");
        assert!(!status.end_of_track && !status.fading);
        assert!(status.remaining.unwrap() <= Duration::from_secs(15 * 60));
        h.handle(Command::SetSleepTimer(None));
        h.publish();
        assert_eq!(h.state.lock().unwrap().sleep, None);
    }

    #[test]
    fn passing_time_does_not_wake_the_interface() {
        let mut h = harness();
        let wakes = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let count = wakes.clone();
        h.notify = Box::new(move || {
            count.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        });
        play_list(&mut h, &["a", "b"]);
        h.player.append(rodio::source::Zero::new(
            std::num::NonZero::new(2).unwrap(),
            std::num::NonZero::new(44_100).unwrap(),
        ));
        h.playback = Playback::Playing;
        for _ in 0..5 {
            h.tick();
        }
        assert!(h.state.lock().unwrap().playing, "état tenu à jour");
        assert_eq!(wakes.load(std::sync::atomic::Ordering::Relaxed), 0);
        // Fin du titre : le suivant doit s'afficher tout de suite.
        h.player = rodio::Player::new().0;
        h.tick();
        assert_eq!(current_id(&h), Some("b"));
        assert_eq!(wakes.load(std::sync::atomic::Ordering::Relaxed), 1);
    }

    #[test]
    fn crashed_player_reports_every_lost_command() {
        let mut h = harness();
        h.state.lock().unwrap().playing = true;
        // La boucle s'arrête quand plus personne ne peut envoyer de commande.
        let (tx, rx) = crossbeam_channel::unbounded();
        h.rx = rx;
        tx.send(Command::Toggle).unwrap();
        drop(tx);
        h.run_crashed();
        let s = h.state.lock().unwrap();
        assert!(!s.playing);
        assert_eq!((s.crashed, s.error.as_deref()), (2, Some(CRASHED)));
    }

    #[test]
    fn volume_curve_keeps_both_ends() {
        assert_eq!(volume_gain(0.0), 0.0);
        assert_eq!(volume_gain(1.0), 1.0);
        assert!((volume_gain(0.5) - 0.125).abs() < 1e-6);
        let gains: Vec<f32> = (0..=20).map(|i| volume_gain(i as f32 / 20.0)).collect();
        assert!(gains.is_sorted_by(|a, b| a < b));
    }

    #[test]
    fn every_volume_change_goes_through_the_curve() {
        let mut h = harness();
        let output = |h: &Harness, gain: f32| assert!((h.player.volume() - gain).abs() < 1e-6);
        output(&h, volume_gain(Config::default().volume));
        h.handle(Command::SetVolume(0.5));
        output(&h, 0.125);
        // La config garde la position du curseur, pas le gain.
        assert_eq!(h.config.volume, 0.5);
        h.apply_volume(0.5);
        output(&h, volume_gain(0.25));
        h.handle(Command::SetVolume(0.0));
        output(&h, 0.0);
    }

    #[test]
    fn play_with_empty_queue_only_clears_pause() {
        let mut h = harness();
        h.handle(Command::Pause);
        assert_eq!(h.playback, Playback::Idle { paused: true });
        h.handle(Command::Play);
        assert_eq!(h.playback, Playback::Idle { paused: false });
    }

    #[test]
    fn stale_load_is_ignored_but_cached() {
        let mut h = harness();
        play_list(&mut h, &["a", "b"]);
        let stale = h.generation;
        h.handle(Command::Next);
        let expected = Playback::Loading { generation: h.generation, paused: false };
        assert_eq!(h.playback, expected);
        h.handle(Command::Loaded {
            generation: stale,
            video_id: "a".into(),
            result: Ok(AudioBuffer::complete(vec![1])),
        });
        assert_eq!(h.playback, expected);
        assert!(h.cache.iter().any(|(k, _)| k == "a"));
        // Une erreur périmée ne compte pas non plus.
        h.handle(Command::Loaded { generation: stale, video_id: "a".into(), result: Err(Error::other("x")) });
        assert_eq!(h.playback, expected);
        assert_eq!(h.consecutive_errors, 0);
    }

    fn prefetch(video_id: &str, task: AbortHandle) -> Prefetch {
        Prefetch { video_id: video_id.into(), task, playable: None }
    }

    /// Remplace les téléchargements en cours par deux tâches sans fin, lancées
    /// sur `rt` (celles de `h` ne doivent pas s'exécuter : elles iraient sur le réseau).
    fn fake_downloads(
        h: &mut Harness,
        rt: &tokio::runtime::Runtime,
        prefetched: &str,
    ) -> [tokio::task::JoinHandle<()>; 2] {
        let tasks = [rt.spawn(std::future::pending()), rt.spawn(std::future::pending())];
        h.load_task = Some(tasks[0].abort_handle());
        h.prefetching = Some(prefetch(prefetched, tasks[1].abort_handle()));
        tasks
    }

    #[test]
    fn abandoned_downloads_are_cancelled() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_time().build().unwrap();
        let commands: [fn() -> Command; 4] = [
            || Command::Next,
            || Command::Jump(2),
            || Command::PlayList { tracks: tracks(&["x"]), start: 0 },
            || Command::ClearQueue,
        ];
        for command in commands {
            let mut h = harness();
            play_list(&mut h, &["a", "b", "c"]);
            // Un titre auquel aucune de ces commandes ne mène.
            let tasks = fake_downloads(&mut h, &rt, "z");
            h.handle(command());
            // Sans remise à zéro, plus aucun titre ne serait préchargé.
            assert!(h.prefetching.is_none());
            assert_eq!(h.load_task.is_some(), h.playback.is_loading());
            for task in tasks {
                let end = rt.block_on(async { tokio::time::timeout(Duration::from_secs(5), task).await });
                assert!(end.expect("tâche encore en cours").unwrap_err().is_cancelled());
            }
            h.handle(Command::ClearQueue);
            playing(&mut h, &["a", "b"]);
            assert_eq!(prefetching(&h), Some("b"));
        }
    }

    fn prefetching(h: &Harness) -> Option<&str> {
        h.prefetching.as_ref().map(|p| p.video_id.as_str())
    }

    /// Simule la lecture du premier titre de `ids`, le suivant en préchargement.
    fn playing(h: &mut Harness, ids: &[&str]) {
        play_list(h, ids);
        h.load_task = None;
        h.playback = Playback::Playing;
        h.cache_insert(ids[0].into(), AudioBuffer::complete(vec![]));
        h.prefetch_next();
    }

    /// Simule la fin du préchargement en cours.
    fn prefetched(h: &mut Harness, result: Result<Arc<AudioBuffer>, Error>) {
        let video_id = prefetching(h).expect("aucun préchargement en cours").to_owned();
        h.handle(Command::Prefetched { video_id, result });
    }

    #[test]
    fn every_queue_change_prefetches_the_new_next_track() {
        // Chaque commande reçoit le numéro de la file en cours.
        type Case = (fn(u64) -> Command, &'static str);
        let commands: [Case; 4] = [
            (|_| Command::PlayNext(t("x")), "x"),
            (|_| Command::Remove(1), "c"),
            (|_| Command::Move { from: 2, to: 1 }, "c"),
            (|queue_id| Command::RadioLoaded { queue_id, result: Ok(tracks(&["r"])) }, "b"),
        ];
        for (command, next) in commands {
            // Préchargement de « b » terminé : le nouveau suivant part tout de suite.
            let mut h = harness();
            playing(&mut h, &["a", "b", "c"]);
            prefetched(&mut h, Ok(AudioBuffer::complete(vec![])));
            assert_eq!(prefetching(&h), None);
            let cmd = command(h.queue_id);
            h.handle(cmd);
            assert_eq!(prefetching(&h), Some(next).filter(|n| *n != "b"));

            // Encore en cours : il se termine, puis laisse la place.
            let mut h = harness();
            playing(&mut h, &["a", "b", "c"]);
            let cmd = command(h.queue_id);
            h.handle(cmd);
            assert_eq!(prefetching(&h), Some("b"));
            prefetched(&mut h, Ok(AudioBuffer::complete(vec![])));
            assert_eq!(prefetching(&h), Some(next).filter(|n| *n != "b"));
        }
    }

    #[test]
    fn enqueue_after_the_last_track_prefetches_it() {
        let mut h = harness();
        playing(&mut h, &["a"]);
        assert_eq!(prefetching(&h), None);
        h.handle(Command::Enqueue(tracks(&["b", "c"])));
        assert_eq!(prefetching(&h), Some("b"));
    }

    #[test]
    fn repeat_all_prefetches_the_first_track_from_the_last_one() {
        let mut h = harness();
        playing(&mut h, &["a", "b"]);
        h.cache.clear();
        h.cancel_downloads();
        h.queue.jump(1);
        h.handle(Command::SetRadio(false));
        assert_eq!(prefetching(&h), None);
        h.handle(Command::CycleRepeat);
        assert_eq!(h.queue.repeat, queue::Repeat::All);
        assert_eq!(prefetching(&h), Some("a"));
        // File d'un seul titre : il est déjà là.
        let mut h = harness();
        playing(&mut h, &["a"]);
        h.handle(Command::CycleRepeat);
        assert_eq!(prefetching(&h), None);
    }

    #[test]
    fn hologram_and_avatar_take_turns() {
        let mut h = harness();
        h.handle(Command::SetAvatar(true));
        h.handle(Command::SetHologram(true));
        assert!(h.config.hologram && !h.config.avatar);
        h.handle(Command::SetAvatar(true));
        assert!(h.config.avatar && !h.config.hologram);
        h.handle(Command::SetAvatar(false));
        assert!(!h.config.avatar && !h.config.hologram);
    }

    #[test]
    fn next_waits_for_the_prefetch_already_running() {
        let mut h = harness();
        playing(&mut h, &["a", "b", "c"]);
        let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
        let task = rt.spawn(std::future::pending::<()>());
        h.prefetching = Some(prefetch("b", task.abort_handle()));
        h.handle(Command::Next);
        assert_eq!(current_id(&h), Some("b"));
        assert!(h.playback.is_loading());
        // Un seul téléchargement, celui du préchargement, et il continue.
        assert!(h.load_task.is_none());
        assert_eq!(prefetching(&h), Some("b"));
        rt.block_on(tokio::task::yield_now());
        assert!(!task.is_finished());
        // Son résultat est joué (ici illisible, donc compté comme une erreur).
        prefetched(&mut h, Ok(AudioBuffer::complete(vec![0; 64])));
        assert!(h.cache.iter().any(|(k, _)| k == "b"));
        assert_eq!(h.consecutive_errors, 1);
        assert_eq!(current_id(&h), Some("c"));
    }

    #[test]
    fn skipping_past_a_running_prefetch_cancels_it() {
        let mut h = harness();
        playing(&mut h, &["a", "b", "c"]);
        let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
        let task = rt.spawn(std::future::pending::<()>());
        h.prefetching = Some(prefetch("b", task.abort_handle()));
        h.handle(Command::Next);
        h.handle(Command::Next);
        assert_eq!(current_id(&h), Some("c"));
        assert!(h.load_task.is_some() && h.prefetching.is_none());
        assert!(rt.block_on(task).unwrap_err().is_cancelled());
        // Une réponse partie juste avant l'annulation ne remplace pas « c ».
        h.handle(Command::Prefetched { video_id: "b".into(), result: Err(Error::other("x")) });
        assert_eq!(current_id(&h), Some("c"));
        assert!(h.playback.is_loading());
        assert_eq!(h.consecutive_errors, 0);
    }

    #[test]
    fn failed_prefetch_is_not_retried_until_the_track_changes() {
        let mut h = harness();
        playing(&mut h, &["a", "b", "c"]);
        prefetched(&mut h, Err(Error::other("indisponible")));
        assert_eq!(prefetching(&h), None);
        // La lecture en cours continue, et changer la file ne le relance pas.
        assert_eq!(h.playback, Playback::Playing);
        h.handle(Command::Enqueue(tracks(&["d"])));
        assert_eq!(prefetching(&h), None);
        h.handle(Command::PlayNext(t("x")));
        prefetched(&mut h, Err(Error::other("indisponible")));
        h.handle(Command::Remove(1));
        assert_eq!(prefetching(&h), None);
        // Le moment venu, « b » a droit à un vrai chargement.
        h.handle(Command::Next);
        assert_eq!(current_id(&h), Some("b"));
        assert!(h.playback.is_loading() && h.load_task.is_some());
        assert!(h.prefetch_failed.is_empty());
    }

    #[test]
    fn restored_session_prefetches_nothing() {
        let mut h = harness();
        h.handle(Command::Restore(session(&["a", "b"], 0, 0.0)));
        h.handle(Command::PlayNext(t("x")));
        h.handle(Command::SetShuffle(true));
        assert_eq!(prefetching(&h), None);
    }

    #[test]
    fn queue_edits_keep_the_current_download() {
        let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
        let mut h = harness();
        play_list(&mut h, &["a", "b", "c"]);
        let tasks = fake_downloads(&mut h, &rt, "b");
        h.handle(Command::Pause);
        h.handle(Command::Enqueue(tracks(&["d"])));
        h.handle(Command::Remove(3));
        rt.block_on(tokio::task::yield_now());
        assert!(tasks.iter().all(|t| !t.is_finished()));
        assert!(h.load_task.is_some() && h.prefetching.is_some());
    }

    #[test]
    fn load_error_skips_to_next_track() {
        let mut h = harness();
        play_list(&mut h, &["a", "b", "c"]);
        load_result(&mut h, Err(Error::other("indisponible")));
        assert_eq!(current_id(&h), Some("b"));
        assert!(h.playback.is_loading());
        assert_eq!(h.consecutive_errors, 1);
    }

    #[test]
    fn undecodable_audio_counts_as_error() {
        let mut h = harness();
        play_list(&mut h, &["a", "b"]);
        load_result(&mut h, Ok(AudioBuffer::complete(vec![0; 64])));
        assert_eq!(current_id(&h), Some("b"));
        assert!(h.playback.is_loading());
        assert_eq!(h.consecutive_errors, 1);
    }

    #[test]
    fn gives_up_after_max_consecutive_errors() {
        let mut h = harness();
        play_list(&mut h, &["a", "b", "c", "d"]);
        for _ in 0..MAX_CONSECUTIVE_ERRORS {
            load_result(&mut h, Err(Error::other("indisponible")));
        }
        assert_eq!(h.playback, Playback::Idle { paused: true });
        assert_eq!(current_id(&h), Some("c"));
        assert!(h.error.is_some());
        // « Suivant » repart, en gardant la pause.
        h.handle(Command::Next);
        assert_eq!(h.consecutive_errors, 0);
        assert!(matches!(h.playback, Playback::Loading { paused: true, .. }));
    }

    #[test]
    fn end_of_queue_then_queue_change() {
        let mut h = harness();
        play_list(&mut h, &["a"]);
        h.handle(Command::Next);
        assert_eq!(h.playback, Playback::Ended { paused: false });
        h.handle(Command::Enqueue(tracks(&["b"])));
        assert_eq!(h.playback, Playback::Idle { paused: false });
    }

    #[test]
    fn clear_queue_abandons_loading() {
        let mut h = harness();
        play_list(&mut h, &["a"]);
        let generation = h.generation;
        h.handle(Command::ClearQueue);
        assert_eq!(h.playback, Playback::Idle { paused: false });
        h.handle(Command::Loaded { generation, video_id: "a".into(), result: Err(Error::other("x")) });
        assert_eq!(h.playback, Playback::Idle { paused: false });
        assert_eq!(h.consecutive_errors, 0);
    }

    #[test]
    fn removing_current_track_loads_the_next_one() {
        let mut h = harness();
        play_list(&mut h, &["a", "b"]);
        h.handle(Command::Pause);
        h.handle(Command::Remove(0));
        assert_eq!(current_id(&h), Some("b"));
        assert!(matches!(h.playback, Playback::Loading { paused: true, .. }));
        h.handle(Command::Remove(0));
        assert_eq!(h.playback, Playback::Idle { paused: true });
    }

    #[test]
    fn enqueue_into_empty_queue_starts_playback() {
        let mut h = harness();
        h.handle(Command::Enqueue(tracks(&["a", "b"])));
        assert_eq!(current_id(&h), Some("a"));
        assert!(h.playback.is_loading());
    }

    fn session(ids: &[&str], index: usize, position: f64) -> Session {
        Session { tracks: tracks(ids), index, position, source: None }
    }

    #[test]
    fn restore_waits_paused_at_the_saved_position() {
        let mut h = harness();
        h.handle(Command::SetShuffle(true));
        h.handle(Command::Restore(session(&["a", "b", "c"], 1, 42.0)));
        // Ordre gardé malgré l'aléatoire, rien n'est téléchargé.
        let ids: Vec<&str> = h.queue.tracks().iter().map(|t| t.video_id.as_str()).collect();
        assert_eq!(ids, ["a", "b", "c"]);
        assert_eq!(current_id(&h), Some("b"));
        assert_eq!(h.playback, Playback::Idle { paused: true });
        assert_eq!(h.position(), Duration::from_secs(42));
        h.publish();
        let s = h.state.lock().unwrap().clone();
        assert!(!s.playing && !s.loading);
        assert_eq!(s.position, Duration::from_secs(42));

        // Déplacer le curseur avant la lecture déplace le point de reprise.
        h.handle(Command::Seek(Duration::from_secs(10)));
        assert_eq!(h.position(), Duration::from_secs(10));
        h.handle(Command::Toggle);
        assert!(matches!(h.playback, Playback::Loading { paused: false, .. }));
        assert_eq!(current_id(&h), Some("b"));
    }

    #[test]
    fn resume_point_is_dropped_for_another_track() {
        let mut h = harness();
        h.handle(Command::Restore(session(&["a", "b"], 0, 30.0)));
        h.handle(Command::Next);
        assert_eq!(current_id(&h), Some("b"));
        assert_eq!(h.position(), Duration::ZERO);
    }

    #[test]
    fn restore_never_replaces_a_queue() {
        let mut h = harness();
        play_list(&mut h, &["x"]);
        h.handle(Command::Restore(session(&["a", "b"], 0, 0.0)));
        assert_eq!(current_id(&h), Some("x"));
        assert_eq!(h.queue.tracks().len(), 1);
    }

    fn queue_ids(h: &Harness) -> Vec<&str> {
        h.queue.tracks().iter().map(|t| t.video_id.as_str()).collect()
    }

    /// Simule l'envoi d'une demande de radio.
    fn request_radio(h: &mut Harness) -> u64 {
        h.radio_pending = true;
        h.queue_id
    }

    fn radio_result(h: &mut Harness, queue_id: u64, ids: &[&str]) {
        h.handle(Command::RadioLoaded { queue_id, result: Ok(tracks(ids)) });
    }

    #[test]
    fn radio_completes_the_queue_that_asked_for_it() {
        let mut h = harness();
        play_list(&mut h, &["a", "b"]);
        let id = request_radio(&mut h);
        // Modifier la file sans la remplacer ne périme pas la demande.
        h.handle(Command::Enqueue(tracks(&["c"])));
        h.handle(Command::Remove(1));
        h.handle(Command::Next);
        assert!(h.radio_pending);
        radio_result(&mut h, id, &["a", "r"]);
        assert_eq!(queue_ids(&h), ["a", "c", "r"]);
        assert!(!h.radio_pending);
    }

    #[test]
    fn late_radio_is_ignored_once_the_queue_is_replaced() {
        let mut h = harness();
        play_list(&mut h, &["a"]);
        let old = request_radio(&mut h);
        play_list(&mut h, &["x"]);
        // La nouvelle file peut demander sa propre radio.
        assert!(!h.radio_pending);
        let new = request_radio(&mut h);
        radio_result(&mut h, old, &["r1"]);
        assert_eq!(queue_ids(&h), ["x"]);
        assert!(h.radio_pending, "la demande de la nouvelle file reste en cours");
        radio_result(&mut h, new, &["r2"]);
        assert_eq!(queue_ids(&h), ["x", "r2"]);
    }

    #[test]
    fn late_radio_does_not_refill_an_emptied_queue() {
        for empty in [Command::ClearQueue, Command::Remove(0)] {
            let mut h = harness();
            play_list(&mut h, &["a"]);
            let old = request_radio(&mut h);
            h.handle(empty);
            radio_result(&mut h, old, &["r"]);
            assert!(h.queue.is_empty());
            assert!(!h.radio_pending);
        }
    }

    #[test]
    fn source_is_kept_until_the_queue_is_cleared() {
        let mut h = harness();
        let source = Collection::Playlist(crate::api::PlaylistInfo {
            id: "PL".into(),
            title: "Playlist".into(),
            subtitle: String::new(),
            thumbnail: None,
        });
        h.handle(Command::SetSource(Some(source.clone())));
        play_list(&mut h, &["a"]);
        h.publish();
        assert_eq!(h.state.lock().unwrap().source, Some(source));
        h.handle(Command::ClearQueue);
        h.publish();
        assert_eq!(h.state.lock().unwrap().source, None);
    }

    #[test]
    fn cache_keeps_the_most_recent_tracks() {
        let mut h = harness();
        for id in ["a", "b", "c", "d"] {
            h.handle(Command::Prefetched { video_id: id.into(), result: Ok(AudioBuffer::complete(vec![])) });
        }
        let ids: Vec<&str> = h.cache.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(ids, ["b", "c", "d"]);
        assert_eq!(h.cache.len(), CACHE_SIZE);
    }

    /// Sortie audio simulée, environ dix fois plus rapide que le temps réel.
    fn with_output(h: &mut Harness) {
        let (player, mut out) = rodio::Player::new();
        h.player = player;
        std::thread::spawn(move || {
            while out.by_ref().take(882).count() > 0 {
                std::thread::sleep(Duration::from_millis(1));
            }
        });
    }

    /// Échoue si la position n'avance plus, pas si la machine est lente.
    fn tick_until(h: &mut Harness, what: &str, done: impl Fn(&Harness) -> bool) {
        let mut last = (h.position(), Instant::now());
        while !done(h) {
            if h.position() != last.0 {
                last = (h.position(), Instant::now());
            }
            assert!(last.1.elapsed() < Duration::from_secs(10), "{what}");
            h.tick();
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    fn secs(segments: f64) -> Duration {
        Duration::from_secs_f64(segments * sample::SEGMENT_SECS)
    }

    /// Titre « a » lancé avec `received` octets reçus, « b » à la suite.
    fn streaming(received: usize) -> (Harness, AudioWriter) {
        let mut h = harness();
        with_output(&mut h);
        play_list(&mut h, &["a", "b"]);
        let writer = AudioWriter::new();
        assert!(writer.audio().push(&sample::file().0[..received]));
        h.handle(Command::Playable { video_id: "a".into(), audio: writer.audio() });
        (h, writer)
    }

    fn loaded(h: &mut Harness, result: Result<Arc<AudioBuffer>, Error>) {
        let generation = h.generation;
        h.handle(Command::Loaded { generation, video_id: "a".into(), result });
    }

    #[test]
    fn plays_before_the_download_ends() {
        let (data, ends) = sample::file();
        let (mut h, writer) = streaming(ends[0]);
        assert_eq!(h.playback, Playback::Playing);
        tick_until(&mut h, "le son n'avance pas", |h| h.position() > Duration::from_secs(1));
        // Le titre en cours garde la connexion pour lui.
        assert_eq!(prefetching(&h), None);
        assert!(h.cache.is_empty());
        writer.audio().push(&data[ends[0]..]);
        // Près de la fin, pour ne pas écouter tout le titre.
        h.handle(Command::Seek(secs(3.5)));
        let before = h.position();
        loaded(&mut h, Ok(writer.finish()));
        assert!(h.position() >= before, "la lecture ne repart pas de zéro");
        assert!(h.cache.iter().any(|(k, _)| k == "a"));
        assert_eq!(prefetching(&h), Some("b"));
        tick_until(&mut h, "le titre ne finit pas", |h| current_id(h) == Some("b"));
    }

    #[test]
    fn slow_download_suspends_then_resumes_the_sound() {
        let (data, _) = sample::file();
        let start = START_AHEAD as usize;
        let (mut h, writer) = streaming(start);
        tick_until(&mut h, "jamais suspendu", |h| h.waiting());
        h.publish();
        assert!(h.state.lock().unwrap().loading && h.state.lock().unwrap().playing);
        std::thread::sleep(Duration::from_millis(30));
        let stopped = h.position();
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(h.position(), stopped, "l'attente ne compte pas dans la position");
        // Une pause demandée pendant l'attente est gardée.
        h.handle(Command::Pause);
        writer.audio().push(&data[start..]);
        h.tick();
        assert!(!h.waiting() && h.player.is_paused());
        h.handle(Command::Play);
        tick_until(&mut h, "le son ne reprend pas", |h| h.position() > stopped + Duration::from_secs(1));
    }

    #[test]
    fn seeking_waits_for_a_part_not_received_yet() {
        let (data, ends) = sample::file();
        let (mut h, writer) = streaming(ends[1]);
        h.handle(Command::Pause);
        h.handle(Command::Seek(secs(2.5)));
        assert!(h.waiting());
        assert_eq!(h.position(), secs(2.5));
        writer.audio().push(&data[ends[1]..ends[2]]);
        h.tick();
        assert!(!h.waiting());
        assert!(h.position().abs_diff(secs(2.5)) < Duration::from_millis(100));
        // En arrière, dans une partie déjà lue.
        h.handle(Command::Seek(secs(0.2)));
        assert!(!h.waiting());
        assert!(h.position().abs_diff(secs(0.2)) < Duration::from_millis(100));
        // Tout reçu : le décodeur suivant va dans les deux sens.
        writer.audio().push(&data[ends[2]..]);
        loaded(&mut h, Ok(writer.finish()));
        h.handle(Command::Seek(secs(3.5)));
        assert!(h.stream.is_none());
        h.handle(Command::Seek(secs(1.5)));
        assert!(h.position().abs_diff(secs(1.5)) < Duration::from_millis(100));
    }

    #[test]
    fn a_new_attempt_replaces_an_interrupted_one_at_the_same_place() {
        let (data, ends) = sample::file();
        for signalled in [true, false] {
            let (mut h, writer) = streaming(ends[2]);
            h.handle(Command::Pause);
            h.handle(Command::Seek(secs(3.5)));
            drop(writer);
            let retry = AudioWriter::new();
            retry.audio().push(&data);
            if signalled {
                h.handle(Command::Playable { video_id: "a".into(), audio: retry.audio() });
            }
            loaded(&mut h, Ok(retry.finish()));
            assert!(h.position().abs_diff(secs(3.5)) < Duration::from_millis(100));
            h.handle(Command::Play);
            tick_until(&mut h, "bloqué sur l'ancien essai", |h| current_id(h) == Some("b"));
        }
    }

    #[test]
    fn a_download_failing_midway_skips_to_the_next_track() {
        let (mut h, writer) = streaming(sample::file().1[0]);
        drop(writer);
        loaded(&mut h, Err(Error::other("coupure")));
        assert_eq!(current_id(&h), Some("b"));
        assert!(h.playback.is_loading() && h.error.is_none());
        assert_eq!(h.consecutive_errors, 1);
    }

    #[test]
    fn next_plays_a_prefetch_still_downloading() {
        let (data, ends) = sample::file();
        let mut h = harness();
        with_output(&mut h);
        playing(&mut h, &["a", "b"]);
        let writer = AudioWriter::new();
        writer.audio().push(&data[..ends[0]]);
        h.handle(Command::Playable { video_id: "b".into(), audio: writer.audio() });
        assert_eq!(current_id(&h), Some("a"));
        h.handle(Command::Next);
        assert_eq!((current_id(&h), h.playback), (Some("b"), Playback::Playing));
        // Son échec compte pour le titre en cours, pas comme un préchargement.
        prefetched(&mut h, Err(Error::other("coupure")));
        assert_eq!(h.consecutive_errors, 1);
    }

    #[test]
    fn late_playable_of_another_track_is_ignored() {
        let mut h = harness();
        play_list(&mut h, &["a", "b"]);
        let writer = AudioWriter::new();
        writer.audio().push(&sample::file().0);
        h.handle(Command::Playable { video_id: "z".into(), audio: writer.audio() });
        assert!(h.playback.is_loading() && h.stream.is_none());
    }

    /// Vrai titre, vraie sortie audio (muette) : la lecture commence avant la
    /// fin du téléchargement, et on peut se déplacer pendant celui-ci.
    /// `cargo test real_progressive -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn real_progressive_playback() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let mut config = Config::default();
        config.volume = 0.0;
        let args = SpawnArgs {
            rt: rt.handle().clone(),
            config,
            data_dir: std::env::temp_dir(),
            notify: Box::new(|| {}),
        };
        let player = spawn(args, Vec::new());
        let start = Instant::now();
        let wait = |what: &str, done: &dyn Fn(&PlayerState) -> bool| {
            let asked = Instant::now();
            loop {
                let s = player.state.lock().unwrap().clone();
                assert_eq!(s.error, None);
                if done(&s) {
                    println!("{:6.2} s  {what} (position {:.1?})", start.elapsed().as_secs_f32(), s.position);
                    return;
                }
                assert!(asked.elapsed() < Duration::from_secs(40), "{what}");
                std::thread::sleep(Duration::from_millis(10));
            }
        };
        let secs = Duration::from_secs;
        player.send(Command::PlayList { tracks: tracks(&["dQw4w9WgXcQ"]), start: 0 });
        wait("premier son", &|s| s.playing && !s.loading && s.position > Duration::ZERO);
        player.send(Command::Seek(secs(200)));
        wait("déplacement demandé à 200 s", &|s| s.position >= secs(200));
        wait("son à 200 s", &|s| !s.loading && s.position > secs(201));
        player.send(Command::Seek(secs(5)));
        wait("son à 5 s", &|s| !s.loading && s.position > secs(6) && s.position < secs(20));
    }
}
