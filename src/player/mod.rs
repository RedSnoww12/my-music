//! Thread « contrôleur » : possède la sortie audio, la file d'attente et les
//! réglages de lecture. Il est indépendant de l'interface, ce qui permet aux
//! touches média et à l'icône système de fonctionner fenêtre cachée.
//!
//! On lui parle avec des [`Command`] ; il publie son état dans un
//! [`SharedState`] lu par l'interface, et des [`MediaUpdate`] pour les
//! contrôles média du système.

pub mod queue;

use crate::api::{Api, Track};
use crate::config::Config;
use crate::stream::AudioFetcher;
use crossbeam_channel::{Receiver, Sender};
use queue::Queue;
use rodio::Source;
use std::io::Cursor;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Octets d'un titre téléchargé, partageables sans copie.
#[derive(Clone)]
struct AudioBytes(Arc<Vec<u8>>);
impl AsRef<[u8]> for AudioBytes {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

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
    Jump(usize),
    Remove(usize),
    ClearQueue,
    SetShuffle(bool),
    CycleRepeat,
    SetRadio(bool),
    SetConfig(Config),
    /// Session YouTube Music (API + cookies pour l'extraction audio).
    SetApi(Option<(Api, String)>),
    /// Enregistre la config et quitte l'application.
    Quit,
    // --- messages internes (résultats des tâches asynchrones)
    Loaded {
        generation: u64,
        video_id: String,
        result: Result<Arc<Vec<u8>>, String>,
    },
    Prefetched {
        video_id: String,
        data: Option<Arc<Vec<u8>>>,
    },
    RadioLoaded(Result<Vec<Track>, String>),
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
}

impl PlayerState {
    pub fn current_track(&self) -> Option<&Track> {
        self.current.and_then(|i| self.queue.get(i))
    }
}

pub type SharedState = Arc<Mutex<PlayerState>>;

/// Informations envoyées aux contrôles média du système (SMTC, MPRIS, macOS).
#[derive(Clone, Debug, PartialEq)]
pub struct MediaUpdate {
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
    let handle = PlayerHandle { tx: tx.clone(), state: state.clone() };
    std::thread::Builder::new()
        .name("player".into())
        .spawn(move || {
            let mut c = Controller::new(args, tx, rx, state, media_subscribers);
            c.run();
        })
        .expect("thread player");
    handle
}

struct Controller {
    rx: Receiver<Command>,
    tx: Sender<Command>,
    rt: tokio::runtime::Handle,
    _device: Option<rodio::MixerDeviceSink>,
    player: rodio::Player,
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
    cache: Vec<(String, Arc<Vec<u8>>)>,
    prefetching: Option<String>,
    generation: u64,
    loading: bool,
    has_source: bool,
    paused: bool,
    duration: Option<Duration>,
    radio_pending: bool,
    queue_ended: bool,
    consecutive_errors: u32,
    error: Option<String>,
    queue_version: u64,
}

const CACHE_SIZE: usize = 3;
const MAX_CONSECUTIVE_ERRORS: u32 = 3;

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
        player.set_volume(args.config.volume as _);
        let mut queue = Queue::default();
        queue.repeat = args.config.repeat;
        queue.set_shuffle(args.config.shuffle);
        Self {
            rx,
            tx,
            rt: args.rt,
            _device: device,
            player,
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
            prefetching: None,
            generation: 0,
            loading: false,
            has_source: false,
            paused: false,
            duration: None,
            radio_pending: false,
            queue_ended: false,
            consecutive_errors: 0,
            error,
            queue_version: 0,
        }
    }

    fn run(&mut self) {
        loop {
            match self.rx.recv_timeout(Duration::from_millis(200)) {
                Ok(Command::Quit) => {
                    self.config.save(&self.data_dir);
                    std::process::exit(0);
                }
                Ok(cmd) => {
                    self.handle(cmd);
                    self.publish();
                }
                Err(crossbeam_channel::RecvTimeoutError::Timeout) => self.tick(),
                Err(crossbeam_channel::RecvTimeoutError::Disconnected) => return,
            }
        }
    }

    fn handle(&mut self, cmd: Command) {
        match cmd {
            Command::PlayList { tracks, start } => {
                self.queue.set(tracks, start);
                self.queue_changed();
                self.paused = false;
                self.consecutive_errors = 0;
                self.start_current();
            }
            Command::Enqueue(tracks) => {
                let was_empty = self.queue.is_empty();
                self.queue.append(tracks);
                self.queue_changed();
                if was_empty {
                    self.queue.jump(0);
                    self.start_current();
                } else if self.queue_ended {
                    self.advance(false);
                }
            }
            Command::PlayNext(track) => {
                let was_empty = self.queue.is_empty();
                self.queue.insert_next(track);
                self.queue_changed();
                if was_empty {
                    self.queue.jump(0);
                    self.start_current();
                }
            }
            Command::Toggle => {
                if self.paused || !self.has_source {
                    self.handle(Command::Play)
                } else {
                    self.handle(Command::Pause)
                }
            }
            Command::Play => {
                self.paused = false;
                if self.has_source {
                    self.player.play();
                } else if !self.loading && self.queue.current().is_some() {
                    self.start_current();
                }
            }
            Command::Pause => {
                self.paused = true;
                self.player.pause();
            }
            Command::Next => {
                self.consecutive_errors = 0;
                self.advance(true);
            }
            Command::Prev => {
                if self.player.get_pos() > Duration::from_secs(3) && self.has_source {
                    let _ = self.player.try_seek(Duration::ZERO);
                } else if self.queue.prev().is_some() {
                    self.start_current();
                }
            }
            Command::Seek(pos) => {
                if self.has_source
                    && let Err(e) = self.player.try_seek(pos)
                {
                    log::warn!("Seek impossible : {e}");
                }
            }
            Command::SeekBy(delta) => {
                let pos = self.player.get_pos().as_secs_f64() + delta;
                self.handle(Command::Seek(Duration::from_secs_f64(pos.max(0.0))));
            }
            Command::SetVolume(v) => {
                let v = v.clamp(0.0, 1.0);
                self.player.set_volume(v as _);
                self.config.volume = v;
                self.mark_config_dirty();
            }
            Command::Jump(i) => {
                if self.queue.jump(i).is_some() {
                    self.paused = false;
                    self.consecutive_errors = 0;
                    self.start_current();
                }
            }
            Command::Remove(i) => {
                let was_current = self.queue.remove(i);
                self.queue_changed();
                if was_current {
                    if self.queue.current().is_some() {
                        self.start_current();
                    } else {
                        self.stop();
                    }
                }
            }
            Command::ClearQueue => {
                self.queue.clear();
                self.queue_changed();
                self.stop();
            }
            Command::SetShuffle(on) => {
                self.queue.set_shuffle(on);
                self.config.shuffle = on;
                self.queue_changed();
                self.mark_config_dirty();
                self.prefetch_next();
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
            Command::SetConfig(cfg) => {
                self.fetcher = fetcher_from(&cfg, self.fetcher.cookies.clone());
                self.player.set_volume(cfg.volume as _);
                self.queue.repeat = cfg.repeat;
                self.config = cfg;
                self.config.save(&self.data_dir);
            }
            Command::SetApi(session) => {
                let (api, cookies) = session.map(|(a, c)| (Some(a), Some(c))).unwrap_or((None, None));
                self.fetcher.cookies = cookies;
                self.api = api;
                self.maybe_load_radio();
            }
            Command::Quit => {}
            Command::Loaded { generation, video_id, result } => self.on_loaded(generation, video_id, result),
            Command::Prefetched { video_id, data } => {
                if self.prefetching.as_deref() == Some(video_id.as_str()) {
                    self.prefetching = None;
                }
                if let Some(data) = data {
                    self.cache_insert(video_id, data);
                }
            }
            Command::RadioLoaded(result) => {
                self.radio_pending = false;
                match result {
                    Ok(tracks) => {
                        let known: std::collections::HashSet<String> =
                            self.queue.tracks().iter().map(|t| t.video_id.clone()).collect();
                        let fresh: Vec<Track> =
                            tracks.into_iter().filter(|t| !known.contains(&t.video_id)).collect();
                        if !fresh.is_empty() {
                            self.queue.append(fresh);
                            self.queue_changed();
                            if self.queue_ended {
                                self.advance(false);
                            } else {
                                self.prefetch_next();
                            }
                        }
                    }
                    Err(e) => log::warn!("Radio indisponible : {e}"),
                }
            }
        }
    }

    fn tick(&mut self) {
        if self.has_source && self.player.empty() {
            // Fin du titre.
            self.has_source = false;
            self.advance(false);
            self.publish();
        } else if self.has_source && !self.paused {
            self.publish();
        }
        if let Some(t) = self.config_dirty
            && t.elapsed() > Duration::from_secs(2)
        {
            self.config.save(&self.data_dir);
            self.config_dirty = None;
        }
    }

    fn mark_config_dirty(&mut self) {
        self.config_dirty = Some(Instant::now());
    }

    fn queue_changed(&mut self) {
        self.queue_version += 1;
        self.queue_ended = false;
    }

    fn advance(&mut self, manual: bool) {
        if self.queue.next(manual).is_some() {
            self.queue_ended = false;
            self.start_current();
        } else {
            // Plus rien à jouer : la radio peut encore compléter la file.
            self.queue_ended = true;
            self.stop();
            self.maybe_load_radio();
        }
    }

    fn stop(&mut self) {
        self.generation += 1;
        self.player.clear();
        self.has_source = false;
        self.loading = false;
        self.duration = None;
    }

    fn start_current(&mut self) {
        self.generation += 1;
        self.player.clear();
        self.has_source = false;
        self.error = None;
        let Some(track) = self.queue.current().cloned() else {
            self.loading = false;
            return;
        };
        self.duration = track.duration.map(Duration::from_secs);
        if let Some(data) = self.cache_get(&track.video_id) {
            self.play_bytes(&track, data);
            return;
        }
        self.loading = true;
        let (tx, fetcher, generation, notify_id) =
            (self.tx.clone(), self.fetcher.clone(), self.generation, track.video_id.clone());
        self.rt.spawn(async move {
            let result = fetcher.fetch(&notify_id).await.map(Arc::new).map_err(|e| format!("{e:#}"));
            let _ = tx.send(Command::Loaded { generation, video_id: notify_id, result });
        });
    }

    fn on_loaded(&mut self, generation: u64, video_id: String, result: Result<Arc<Vec<u8>>, String>) {
        if generation != self.generation {
            // Réponse d'un titre abandonné : on la garde quand même en cache.
            if let Ok(data) = result {
                self.cache_insert(video_id, data);
            }
            return;
        }
        self.loading = false;
        match result {
            Ok(data) => {
                self.cache_insert(video_id, data.clone());
                if let Some(track) = self.queue.current().cloned() {
                    self.play_bytes(&track, data);
                }
            }
            Err(e) => {
                log::error!("Lecture impossible de {video_id} : {e}");
                self.fail(format!("Titre indisponible : {e}"));
            }
        }
    }

    fn fail(&mut self, msg: String) {
        self.error = Some(msg);
        self.consecutive_errors += 1;
        if self.consecutive_errors < MAX_CONSECUTIVE_ERRORS {
            self.advance(true);
        } else {
            self.stop();
            self.paused = true;
        }
    }

    fn play_bytes(&mut self, track: &Track, data: Arc<Vec<u8>>) {
        let decoder = match rodio::Decoder::try_from(Cursor::new(AudioBytes(data))) {
            Ok(d) => d,
            Err(e) => {
                self.fail(format!("Format audio non pris en charge : {e}"));
                return;
            }
        };
        if let Some(d) = decoder.total_duration() {
            self.duration = Some(d);
        }
        self.player.append(decoder);
        if self.paused {
            self.player.pause();
        } else {
            self.player.play();
        }
        self.has_source = true;
        self.loading = false;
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

    fn prefetch_next(&mut self) {
        let Some(i) = self.queue.current_index() else { return };
        let Some(next) = self.queue.tracks().get(i + 1) else { return };
        let id = next.video_id.clone();
        if self.prefetching.is_some() || self.cache.iter().any(|(k, _)| *k == id) {
            return;
        }
        self.prefetching = Some(id.clone());
        let (tx, fetcher) = (self.tx.clone(), self.fetcher.clone());
        self.rt.spawn(async move {
            let data = fetcher.fetch(&id).await.ok().map(Arc::new);
            let _ = tx.send(Command::Prefetched { video_id: id, data });
        });
    }

    fn maybe_load_radio(&mut self) {
        if !self.config.radio || self.radio_pending || self.queue.remaining() > 1 {
            return;
        }
        let (Some(api), Some(seed)) = (self.api.clone(), self.queue.current().cloned()) else {
            return;
        };
        self.radio_pending = true;
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let r = api.radio(&seed.video_id).await.map_err(|e| format!("{e:#}"));
            let _ = tx.send(Command::RadioLoaded(r));
        });
    }

    fn cache_get(&mut self, id: &str) -> Option<Arc<Vec<u8>>> {
        self.cache.iter().find(|(k, _)| k == id).map(|(_, v)| v.clone())
    }

    fn cache_insert(&mut self, id: String, data: Arc<Vec<u8>>) {
        self.cache.retain(|(k, _)| *k != id);
        self.cache.push((id, data));
        while self.cache.len() > CACHE_SIZE {
            self.cache.remove(0);
        }
    }

    /// Publie l'état pour l'interface et les contrôles média.
    fn publish(&mut self) {
        let playing = self.has_source && !self.paused;
        let position = if self.has_source { self.player.get_pos() } else { Duration::ZERO };
        {
            let mut s = self.state.lock().unwrap_or_else(|p| p.into_inner());
            if s.queue_version != self.queue_version {
                s.queue = self.queue.tracks().to_vec();
                s.queue_version = self.queue_version;
            }
            s.current = self.queue.current_index();
            s.playing = playing;
            s.loading = self.loading;
            s.position = position;
            s.duration = self.duration;
            s.config = self.config.clone();
            s.config.shuffle = self.queue.shuffle();
            s.config.repeat = self.queue.repeat;
            s.radio_loading = self.radio_pending;
            s.error = self.error.clone();
        }
        (self.notify)();

        let track = self.queue.current();
        let update = MediaUpdate {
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

fn fetcher_from(cfg: &Config, cookies: Option<String>) -> AudioFetcher {
    AudioFetcher {
        cookies,
        po_token: Some(cfg.po_token.clone()).filter(|t| !t.is_empty()),
        use_ytdlp: cfg.use_ytdlp,
    }
}
