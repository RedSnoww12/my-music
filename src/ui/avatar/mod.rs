//! Avatar 3D qui danse au rythme du titre (essai) : seul au coin des pages, à
//! trois sur une scène dans « En lecture ».
//!
//! Les corps sont recalculés à chaque image au processeur (`figure`, `head`),
//! puis dessinés dans une image (`render`). L'apparence se choisit (`panel`) ;
//! les chorégraphies sont des fonctions du temps (`show`, `steps`), calées sur
//! le tempo entendu (`beat`). En pause, plus rien n'est redessiné.

mod beat;
mod compose;
mod figure;
mod head;
pub mod look;
pub mod panel;
mod pose;
mod render;
mod shape;
mod show;
mod space;
mod stage;
mod steps;

use super::PlayerView;
use super::hologram::{self, sound::Sound};
use super::kit;
use super::now_playing;
use super::theme::{self, size, weight};
use crate::app::{Action, App};
use crate::player::scope::Scope;
use beat::Beat;
use egui::{Color32, Rect, Sense, Ui, Vec2, pos2, vec2};
use figure::Figure;
use look::{Dance, Look, Render};
use panel::Panel;
use pose::{Pose, REST, STILL};
use render::{Camera, Shot};
use show::{CREW, Mood, Show};
use space::{V3, ease, lerp, v};
use std::f32::consts::{PI, TAU};
use std::time::{Duration, Instant};

/// Délai entre deux images : 60 par seconde sur scène, où les gestes se voient
/// en grand, et 30 au coin des pages.
const FRAME: Duration = Duration::from_millis(33);
const STAGE_FRAME: Duration = Duration::from_millis(16);
/// Place prise au coin de la page.
const SIZE: Vec2 = vec2(170.0, 216.0);

/// Un danseur : chaque articulation, sa vitesse, et sa place au sol.
struct Dancer {
    pose: Pose,
    speed: Pose,
    at: [f32; 2],
    /// Créé quand on le voit : un danseur de moins, c'est de la mémoire en moins.
    figure: Option<Figure>,
}

pub struct Avatar {
    sound: Sound,
    beat: Beat,
    crew: [Dancer; CREW],
    show: Show,
    /// Titre en cours, et nombre de chorégraphies déjà dansées dessus.
    seed: u64,
    round: u64,
    /// Secondes depuis le début du titre, tant que sa danse n'est pas choisie.
    fresh: Option<f32>,
    /// Volume du moment et volume habituel : l'ampleur des gestes en dépend.
    loud: f32,
    usual: f32,
    /// Battement où la chorégraphie a commencé.
    since: f32,
    /// Poses quittées au dernier changement de chorégraphie.
    from: Option<[Pose; CREW]>,
    block: usize,
    /// Tableaux de suite où la danse ne va pas avec ce qu'on entend.
    odd: usize,
    /// 0 à l'arrêt, 1 en pleine danse.
    amount: f32,
    spot: f32,
    yaw: f32,
    clock: f32,
    track: Option<String>,
    last: Option<Instant>,
    /// Durée de la dernière image, en secondes.
    dt: f32,
    /// Podium et cadrage, qui s'élargissent quand le trio arrive.
    wide: f32,
    pub look: Look,
    pub dance: Dance,
    /// Les choix enregistrés ont été lus.
    ready: bool,
    pub panel: Panel,
    /// Temps passé à dessiner une image : sur une machine lente, on en dessine
    /// moins, pour ne jamais prendre plus de la moitié d'un cœur.
    cost: Duration,
    scratch: render::Scratch,
    texture: Option<egui::TextureHandle>,
}

impl Default for Avatar {
    fn default() -> Self {
        let dancer = |_| Dancer { pose: REST, speed: STILL, at: [0.0; 2], figure: None };
        Self {
            sound: Sound::default(),
            beat: Beat::default(),
            crew: std::array::from_fn(dancer),
            show: compose::compose(0, Mood::Steady, None),
            seed: 0,
            round: 0,
            fresh: None,
            loud: 0.0,
            usual: 0.0,
            since: 0.0,
            from: None,
            block: 0,
            odd: 0,
            amount: 0.0,
            spot: 0.0,
            yaw: 0.25,
            clock: 0.0,
            track: None,
            last: None,
            dt: 0.0,
            wide: 1.0,
            look: Look::default(),
            dance: Dance::default(),
            ready: false,
            panel: Panel::default(),
            cost: Duration::ZERO,
            scratch: render::Scratch::default(),
            texture: None,
        }
    }
}

impl Avatar {
    fn mood(&self) -> Mood {
        let bpm = self.beat.rate * 60.0;
        match self.beat.heard() {
            0..=4 => Mood::Calm,
            _ if bpm < 98.0 => Mood::Slow,
            _ if bpm < 126.0 => Mood::Steady,
            _ => Mood::Fast,
        }
    }

    fn show(&self) -> &Show {
        &self.show
    }

    /// Temps écoulé dans la chorégraphie, en battements.
    fn time(&self) -> f32 {
        self.beat.count - self.since
    }

    /// Suit le son depuis l'image précédente, et demande la suivante tant que
    /// quelque chose bouge.
    fn listen(&mut self, ui: &Ui, scope: &Scope, pv: &PlayerView, every: Duration) {
        if !self.ready {
            (self.look, self.dance, self.ready) = (pv.config.avatar_look, pv.config.avatar_dance, true);
        }
        let now = Instant::now();
        let dt = self.last.map_or(0.016, |t| (now - t).as_secs_f32()).min(0.1);
        self.last = Some(now);
        self.dt = dt.min(0.06);
        let playing = pv.playing && !pv.loading;
        let id = pv.current.as_ref().map(|t| &t.video_id);
        if self.track.as_ref() != id {
            // Nouveau titre : on oublie le tempo du précédent.
            self.track = id.cloned();
            self.beat.forget();
            self.odd = 0;
            (self.seed, self.round) = (id.map_or(0, |id| compose::seed(id)), 0);
            self.fresh = Some(0.0);
        }
        self.sound.update(scope, playing, dt);
        let now = self.sound.rays.iter().sum::<f32>().sqrt();
        self.loud += (now - self.loud) * (1.0 - (-dt * 1.5).exp());
        self.usual += (now - self.usual) * (1.0 - (-dt * 0.08).exp());
        let moving = self.step(dt, playing, self.sound.kicked());
        let hidden =
            ui.input(|i| i.viewport().minimized == Some(true) || i.viewport().occluded == Some(true));
        if moving && !hidden {
            ui.ctx().request_repaint_after(every.max(self.cost * 2));
        }
    }

    /// Avance de `dt` secondes. Renvoie `false` quand plus rien ne bouge.
    fn step(&mut self, dt: f32, playing: bool, kick: bool) -> bool {
        self.amount = (self.amount + if playing { dt * 2.5 } else { -dt * 2.5 }).clamp(0.0, 1.0);
        self.spot = (self.spot - dt * 1.6).max(0.0);
        if playing {
            self.clock = (self.clock + dt) % 3600.0;
            self.beat.update(dt, kick);
            self.fresh = self.fresh.map(|t| t + dt);
            self.advance();
        }
        let wide = if self.dance.trio { 1.0 } else { 0.0 };
        self.wide += (wide - self.wide) * (1.0 - (-dt * 5.0).exp());
        let mut moving = playing || self.amount > 0.0 || self.spot > 0.0 || (wide - self.wide).abs() > 0.004;
        let soft = self.dance.soft;
        for i in 0..CREW {
            let goal = self.goal(i);
            let spot = self.show().spot(self.time(), i);
            let to = if self.dance.trio { spot.map(|p| p * 0.94) } else { [0.0; 2] };
            let d = &mut self.crew[i];
            d.follow(&goal, dt, soft);
            for (p, to) in d.at.iter_mut().zip(to) {
                *p += (to - *p) * (1.0 - (-dt * 9.0).exp());
                moving |= (to - *p).abs() > 0.004;
            }
            moving |= d.speed.values().iter().any(|v| v.abs() > 0.01);
        }
        moving
    }

    /// Passe au tableau suivant, et change de chorégraphie à la fin, ou plus
    /// tôt si elle ne va pas avec ce qu'on entend.
    fn advance(&mut self) {
        let mood = self.mood();
        // Nouveau titre : sa danse commence dès que son tempo est connu.
        let ready = self.fresh.is_some_and(|t| t > 7.0 || (t > 2.5 && self.beat.heard() > 6));
        let show = &self.show;
        if ready || self.time() >= show.beats {
            self.next_show(mood);
            return;
        }
        let block = show.block(self.time());
        if block == self.block {
            return;
        }
        self.block = block;
        if show.blocks[block].held() {
            self.spot = 1.0;
        }
        self.odd = if self.dance.style.is_some() || show.suits(mood) { 0 } else { self.odd + 1 };
        if self.odd >= 2 {
            self.next_show(mood);
        }
    }

    fn next_show(&mut self, mood: Mood) {
        self.from = Some(std::array::from_fn(|i| self.wanted(i)));
        self.show = compose::compose(self.seed.wrapping_add(self.round), mood, self.dance.style);
        self.round += 1;
        self.fresh = None;
        (self.since, self.block, self.odd) = (self.beat.count.floor(), 0, 0);
        log::debug!("avatar : {} ({mood:?}, {:.0} bpm)", self.show.name, self.beat.rate * 60.0);
    }

    /// Pose demandée par la chorégraphie, un peu en avance pour compenser
    /// l'élan des ressorts.
    fn wanted(&self, i: usize) -> Pose {
        let (show, b) = (self.show(), self.time());
        let (p, q) = (show.spot(b + 0.15, i), show.spot(b - 0.15, i));
        let lead = lerp(0.02, 0.11, self.dance.soft) * self.beat.rate;
        let pose = show.pose(b + lead, i);
        show::walk(pose, b, (p[0] - q[0]).hypot(p[1] - q[1]))
            .bigger([1.0, 1.08, 0.94][i] * self.drive(), self.dance.soft)
    }

    /// Ampleur des gestes : retenue dans un passage doux, grande dans un fort.
    fn drive(&self) -> f32 {
        if self.usual < 1e-3 { 1.0 } else { (0.55 + 0.45 * self.loud / self.usual).clamp(0.72, 1.18) }
    }

    /// Ce qu'un vrai corps ajoute : souffle, regard, petites différences.
    fn alive(&self, mut p: Pose, i: usize) -> Pose {
        if p.inv != 0.0 {
            return p;
        }
        let (t, k) = (self.clock, i as f32 * 2.1);
        let drift = |speed: f32, at: f32| {
            (0.6 * (t * speed + k + at).sin() + 0.4 * (t * speed * 1.7 + k * 1.3 + at).sin()) * self.amount
        };
        p.ny += 0.12 * drift(0.7, 0.0);
        p.nr += 0.05 * drift(0.9, 1.0);
        p.np += 0.03 * drift(0.6, 2.0);
        p.cp += 0.015 * drift(1.9, 0.5);
        p.cr += 0.025 * drift(0.8, 3.0);
        p.x += 0.012 * drift(0.6, 4.0);
        // Chacun a ses bras : plus haut, plus ouverts ou plus près du corps.
        let (wide, high) = [(1.0, 1.0), (1.1, 1.06), (0.9, 0.94)][i];
        let big = self.drive().min(1.0);
        for (x, y, z, at) in [(&mut p.lx, &mut p.ly, &mut p.lz, 0.0), (&mut p.rx, &mut p.ry, &mut p.rz, 2.5)]
        {
            *x = *x * wide + 0.03 * drift(1.1, at);
            *y = if *y > 0.0 { *y * high * big } else { *y } + 0.03 * drift(0.9, at + 1.0);
            *z += 0.03 * drift(1.0, at + 2.0);
        }
        p
    }

    fn goal(&self, i: usize) -> Pose {
        const BLEND: f32 = 1.5;
        let mut goal = self.alive(self.wanted(i), i);
        if let Some(from) = &self.from
            && self.time() < BLEND
        {
            let mut from = from[i];
            from.gy += TAU * ((goal.gy - from.gy) / TAU).round();
            goal = from.mix(&goal, ease(self.time() / BLEND));
        }
        // À l'arrêt, chacun se tient un peu à sa façon.
        let k = i as f32;
        let idle = Pose {
            gy: TAU * (goal.gy / TAU).round(),
            ny: 0.1 * (k * 2.0).sin(),
            nr: 0.05 * (k + 0.4).sin(),
            ..REST
        };
        idle.mix(&goal, ease(self.amount))
    }

    fn hop(&self) -> f32 {
        self.amount * (-self.beat.count.fract() * 4.0).exp()
    }

    /// L'avatar est désactivé : on rend toute sa mémoire.
    pub fn leave(&mut self) {
        if self.ready {
            *self = Self::default();
        }
    }

    /// Refait les corps après un changement d'apparence.
    pub fn dress(&mut self) {
        self.crew.iter_mut().for_each(|d| d.figure = None);
    }

    /// Prend en compte un réglage de danse.
    pub fn restyle(&mut self, style: bool) {
        if style {
            self.next_show(self.mood());
        }
        if !self.dance.trio {
            self.crew.iter_mut().skip(1).for_each(|d| d.figure = None);
        }
    }

    /// Met en place les `n` premiers danseurs, leurs ombres, puis les dessine.
    fn paint(&mut self, p: &egui::Painter, n: usize, places: &[V3], shot: &Shot) {
        let start = Instant::now();
        let (hop, looks) = (self.amount * 0.45 + 0.55 * self.hop(), self.look.crew());
        for (i, d) in self.crew.iter_mut().enumerate().take(n) {
            let figure = d.figure.get_or_insert_with(|| Figure::new(looks[i]));
            figure.light(shot.color);
            figure.pose(&d.pose, &d.speed, (self.clock + i as f32 * 1.3, self.dt), hop);
            let pose = &d.pose;
            let r = (1.25 - pose.j * 1.2 + pose.gp.abs() * 0.6).clamp(0.6, 2.2) * 0.5;
            let under = places[i] + v(pose.gx + pose.x * 0.5, 0.0, pose.gz);
            p.add(stage::shadow(&shot.cam, under, r, 0.6));
        }
        self.dt = 0.0;
        let all: Vec<_> = self
            .crew
            .iter()
            .take(n)
            .zip(places)
            .filter_map(|(d, at)| Some((d.figure.as_ref()?, *at)))
            .collect();
        let Some((rect, image)) = render::shoot(&all, shot, &mut self.scratch) else { return };
        self.cost = (self.cost * 9 + start.elapsed()) / 10;
        let smooth = match shot.render {
            Render::Pixel => egui::TextureOptions::NEAREST,
            _ => egui::TextureOptions::LINEAR,
        };
        let texture = match &mut self.texture {
            Some(t) => {
                t.set(image, smooth);
                t
            }
            none => none.insert(p.ctx().load_texture("avatar", image, smooth)),
        };
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        p.image(texture.id(), rect, uv, Color32::WHITE);
    }

    fn shot(&self, ctx: &egui::Context, cam: Camera, color: Color32, clip: Rect) -> Shot {
        let fine = self.look.render != Render::Pixel;
        let dense = if fine { ctx.pixels_per_point() } else { 0.26 };
        let color = [color.r(), color.g(), color.b()].map(f32::from);
        Shot { cam, dense, fine, render: self.look.render, color, clip }
    }

    /// La scène entière : fond, podium, projecteurs et danseurs.
    fn paint_stage(&mut self, p: &egui::Painter, rect: Rect, color: Color32, soft: f32) {
        let n = if self.dance.trio { CREW } else { 1 };
        let tall = self.crew[0].figure.get_or_insert_with(|| Figure::new(self.look)).size;
        let cam = camera(rect, (tall, self.wide), self.yaw, soft);
        let lights = stage::Lights {
            color,
            beat: self.beat.count,
            hop: self.hop(),
            amount: self.amount,
            spot: self.spot,
            wide: 1.0 + 0.75 * self.wide,
        };
        p.add(stage::floor(&cam, lights));
        let places = self.crew.each_ref().map(|d| v(d.at[0], 0.0, d.at[1]));
        let shot = self.shot(p.ctx(), cam, color, p.clip_rect());
        self.paint(p, n, &places, &shot);
    }
}

impl Dancer {
    /// Chaque articulation suit la danse avec un peu de retard et d'élan.
    fn follow(&mut self, goal: &Pose, dt: f32, soft: f32) {
        let steps = (dt / 0.0075).ceil().max(1.0);
        let e = dt / steps;
        // Tours complets : on prend le plus court chemin.
        self.pose.gy += TAU * ((goal.gy - self.pose.gy) / TAU).round();
        self.pose.gr += TAU * ((goal.gr - self.pose.gr) / TAU).round();
        let joints = self.pose.channels().into_iter().zip(self.speed.channels()).zip(goal.values());
        for (((p, v), to), (quick, ground)) in joints.zip(pose::SPRINGS) {
            let stiff = lerp(49.0, 15.0, soft) * quick;
            let damp = if ground { 1.0 } else { 1.0 - soft * 0.437 };
            for _ in 0..steps as usize {
                *v += ((to - *p) * stiff * stiff - 2.0 * damp * stiff * *v) * e;
                *p += *v * e;
            }
        }
    }
}

/// Caméra de la scène : les danseurs, hauts de `tall`, tiennent dans `rect`.
/// `trio` va de 0 (un danseur) à 1 (trois).
fn camera(rect: Rect, (tall, trio): (f32, f32), yaw: f32, soft: f32) -> Camera {
    const LENS: f32 = PI / 12.0;
    let ratio = rect.width() / rect.height().max(1.0);
    let span = tall * 1.5 * lerp(1.0, 1.25, trio) * (lerp(0.95, 1.45, trio) / ratio).max(1.0);
    Camera {
        center: rect.center(),
        target: v(0.0, tall * 0.4, 0.0),
        scale: rect.height() / span,
        far: span / 2.0 / LENS.tan() * 1.02,
        yaw,
        pitch: 0.2,
        soft,
    }
}

fn one_pixel(ui: &Ui) -> f32 {
    1.2 / ui.ctx().pixels_per_point()
}

/// Dessine un danseur au bas à droite de `page`, s'il y a la place. Il ne prend
/// pas la souris : la liste dessous reste utilisable.
pub fn draw(app: &mut App, ui: &Ui, page: Rect, pv: &PlayerView) {
    if page.width() < SIZE.x * 2.5 || page.height() < SIZE.y * 1.4 {
        return;
    }
    let avatar = &mut app.avatar;
    avatar.listen(ui, &app.player.scope, pv, FRAME);
    let rect = Rect::from_min_size(page.max - SIZE - vec2(22.0, 2.0), SIZE);
    let tall = avatar.crew[0].figure.get_or_insert_with(|| Figure::new(avatar.look)).size;
    let scale = rect.height() / (tall * 1.17);
    let cam = Camera {
        center: pos2(rect.center().x, rect.bottom() - 0.1 * scale),
        target: V3::default(),
        scale,
        far: 7.0,
        yaw: -0.22,
        pitch: 0.14,
        soft: one_pixel(ui),
    };
    // Les deux autres ne dansent que sur scène.
    avatar.crew.iter_mut().skip(1).for_each(|d| d.figure = None);
    avatar.panel.close();
    let shot = avatar.shot(ui.ctx(), cam, theme::ACCENT, page);
    avatar.paint(&ui.painter().with_clip_rect(page), 1, &[V3::default()], &shot);
}

/// « En lecture » avec l'avatar : trois danseurs sur scène, et les commandes.
pub fn draw_stage(app: &mut App, ui: &mut Ui, rect: Rect, pv: &PlayerView, actions: &mut Vec<Action>) {
    app.avatar.listen(ui, &app.player.scope, pv, STAGE_FRAME);
    let target = now_playing::tint(app, pv).map_or(theme::ACCENT, vivid);
    let color = super::animate_color(ui.ctx(), egui::Id::unique("avatar_stage_color"), target);
    let deck = rect.with_min_y(rect.bottom() - hologram::BLOCK_H - 8.0);
    // Glisser tourne autour des danseurs.
    let area = rect.with_min_y(rect.top() + now_playing::TOP_H).with_max_y(deck.top());
    let r = ui.interact(area, ui.scope_id().with("avatar_stage"), Sense::DRAG);
    if r.dragged() {
        app.avatar.yaw = (app.avatar.yaw - r.drag_delta().x * 0.01) % TAU;
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    } else if r.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
    }
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    painter.add(stage::backdrop(rect, color));
    let scene = rect.with_min_y(rect.top() + 24.0).with_max_y(rect.bottom() - 70.0);
    app.avatar.paint_stage(&painter, scene, color, one_pixel(ui));
    fade(&painter, deck);
    caption(&painter, rect, &app.avatar, color);
    let w = (rect.width() - 48.0).min(460.0);
    let block = Rect::from_min_size(pos2(rect.center().x - w / 2.0, deck.top()), vec2(w, hologram::BLOCK_H));
    hologram::info(app, ui, block, pv, actions);
}

/// Assombrit le bas de la scène, sous le titre et les commandes.
fn fade(p: &egui::Painter, deck: Rect) {
    let (mut mesh, dark) = (egui::epaint::Mesh::default(), Color32::from_rgb(5, 4, 10));
    for (y, k) in [(deck.top() - 30.0, 0.0), (deck.top() + 45.0, 0.8), (deck.bottom(), 1.0)] {
        for x in [deck.left(), deck.right()] {
            mesh.colored_vertex(pos2(x, y), dark.gamma_multiply(k));
        }
    }
    for i in [0, 2] {
        mesh.add_triangle(i, i + 1, i + 2);
        mesh.add_triangle(i + 1, i + 2, i + 3);
    }
    p.add(mesh);
}

/// Nom du pas et de la chorégraphie, compte des temps et avancée.
fn caption(p: &egui::Painter, rect: Rect, avatar: &Avatar, color: Color32) {
    const GAP: f32 = 3.0;
    let (show, time) = (avatar.show(), avatar.time());
    let (n, top) = (show.block(time), rect.top() + now_playing::TOP_H);
    let block = &show.blocks[n];
    let (left, right) = (rect.left() + 26.0, rect.right() - 26.0);
    let line = |text: &str, s: f32, w: f32, c: Color32| kit::line(p, text, s, w, c, right - left - 70.0);
    let name = line(&block.name, 20.0, weight::BOLD, Color32::WHITE);
    let h = name.size().y;
    p.galley(pos2(left, top), name, Color32::WHITE);
    let text = format!("{}, {} sur {}", show.name, n + 1, show.blocks.len());
    let soft = Color32::from_rgb(216, 210, 230);
    p.galley(pos2(left, top + h), line(&text, size::BODY, weight::REGULAR, soft), soft);
    let count = ((pose::wrap(time, show.beats) - block.at).max(0.0) as u32 % 8 + 1).to_string();
    let g = line(&count, 38.0, weight::BOLD, color);
    p.galley(pos2(right - g.size().x, top - 6.0), g, color);

    let y = top + h + 26.0;
    let unit = (right - left - GAP * (show.blocks.len() - 1) as f32) / show.beats;
    let mut x = left;
    for (i, b) in show.blocks.iter().enumerate() {
        let r = Rect::from_min_size(pos2(x, y), vec2(b.beats * unit, 4.0));
        let c = match i.cmp(&n) {
            std::cmp::Ordering::Less => Color32::from_white_alpha(130),
            std::cmp::Ordering::Equal => color,
            std::cmp::Ordering::Greater => Color32::from_white_alpha(50),
        };
        p.rect_filled(r, 2.0, c);
        x = r.right() + GAP;
    }
}

/// Couleur de la pochette, assez vive pour éclairer une scène.
fn vivid(c: Color32) -> Color32 {
    let mut hsva = egui::ecolor::Hsva::from(c);
    if hsva.s < 0.12 {
        return theme::ACCENT;
    }
    (hsva.s, hsva.v) = (lerp(hsva.s, 0.8, 0.6), 1.0);
    Color32::from(hsva)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(avatar: &mut Avatar, seconds: f32, bpm: f32, playing: bool) -> bool {
        let (dt, mut t, mut moving) = (1.0 / 30.0, 0.0_f32, true);
        while t < seconds {
            let before = (t * bpm / 60.0).floor();
            t += dt;
            moving = avatar.step(dt, playing, (t * bpm / 60.0).floor() > before);
        }
        moving
    }

    #[test]
    fn rests_when_the_music_stops() {
        let mut avatar = Avatar::default();
        assert!(run(&mut avatar, 12.0, 120.0, true));
        assert!(!run(&mut avatar, 4.0, 120.0, false), "en pause, plus rien à redessiner");
    }

    #[test]
    fn gives_its_memory_back_when_turned_off() {
        let mut avatar = Avatar { ready: true, ..Avatar::default() };
        let figure = avatar.crew[0].figure.insert(Figure::new(Look::default()));
        look_at(figure, &REST, &mut avatar.scratch);
        assert!(avatar.scratch.size() > 0);
        avatar.leave();
        assert!(!avatar.ready && avatar.texture.is_none());
        assert!(avatar.crew.iter().all(|d| d.figure.is_none()));
        assert_eq!(avatar.scratch.size(), 0);
    }

    #[test]
    fn picks_shows_for_the_mood() {
        for (bpm, mood) in [(84.0, Mood::Slow), (112.0, Mood::Steady), (140.0, Mood::Fast)] {
            let mut avatar = Avatar::default();
            run(&mut avatar, 40.0, bpm, true);
            assert_eq!(avatar.mood(), mood, "{bpm}");
            assert!(avatar.show().suits(mood), "{bpm} : {}", avatar.show.name);
        }
    }

    /// Pose puis dessine un danseur ; rend la part de l'image qu'il occupe.
    fn look_at(figure: &mut Figure, pose: &Pose, tmp: &mut render::Scratch) -> f32 {
        figure.pose(pose, &STILL, (1.0, 0.03), 0.5);
        let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(300.0, 300.0));
        let cam = camera(rect, (figure.size, 0.0), 0.25, 1.0);
        let shot =
            Shot { cam, dense: 1.0, fine: true, render: figure.look.render, color: [200.0; 3], clip: rect };
        let s = &figure.shape;
        assert!(s.loc.iter().chain(&s.nor).all(|p| p.x.is_finite() && p.y.is_finite() && p.z.is_finite()));
        let (_, image) = render::shoot(&[(figure, V3::default())], &shot, tmp).unwrap();
        image.pixels().iter().filter(|c| c.a() > 0).count() as f32 / 90_000.0
    }

    #[test]
    fn every_pose_is_drawable() {
        let (mut figure, mut tmp) = (Figure::new(Look::default()), render::Scratch::default());
        for style in show::Style::ALL {
            for step in steps::of(style) {
                for b in [0.3, 2.7, 5.1] {
                    let seen = look_at(&mut figure, &step.at(b), &mut tmp);
                    assert!(seen > 0.04, "{} à {b} : {seen}", step.name);
                }
            }
        }
        for pose in steps::holds::ALL {
            assert!(look_at(&mut figure, &pose, &mut tmp) > 0.04);
        }
    }

    #[test]
    fn every_look_is_drawable() {
        let (mut tmp, mut n) = (render::Scratch::default(), 1_usize);
        let (start, mut look) = (Look::default(), Look::default());
        for (render, _) in Render::CHOICES {
            for (hair, _) in look::Hair::CHOICES {
                for _ in 0..4 {
                    look = Look { hair: *hair, render: *render, ..start }.random(|max| {
                        n = n * 48_271 % 2_147_483_647;
                        n % max
                    });
                    look.hair = *hair;
                    let mut figure = Figure::new(look);
                    assert!(figure.shape.mats.len() * CREW < 256, "trop de matières");
                    let seen = look_at(&mut figure, &steps::pop::DISCO.at(2.3), &mut tmp);
                    assert!(seen > 0.03, "{look:?} : {seen}");
                }
            }
        }
        let back: Look = serde_json::from_str(&serde_json::to_string(&look).unwrap()).unwrap();
        assert_eq!(back, look);
    }
}
