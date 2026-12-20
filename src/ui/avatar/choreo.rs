//! Le chorégraphe : écoute le tempo, choisit la danse de chaque titre et dit
//! quelle pose chaque danseur doit prendre. Rien de dessiné ici.

use super::beat::Beat;
use super::compose;
use super::pose::{Pose, REST};
use super::show::{self, CREW, Mood, Show};
use super::space::{ease, lerp};
use crate::avatar::Dance;
use std::f32::consts::TAU;

pub struct Choreographer {
    beat: Beat,
    pub show: Show,
    pub dance: Dance,
    /// Titre en cours, et nombre de chorégraphies déjà dansées dessus.
    track: Option<String>,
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
    pub amount: f32,
    /// Éclat des projecteurs sur une pose tenue.
    pub spot: f32,
    pub clock: f32,
}

impl Default for Choreographer {
    fn default() -> Self {
        Self {
            beat: Beat::default(),
            show: compose::compose(0, Mood::Steady, None),
            dance: Dance::default(),
            track: None,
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
            clock: 0.0,
        }
    }
}

impl Choreographer {
    /// Le titre en cours : un nouveau fait oublier le tempo du précédent.
    pub fn track(&mut self, id: Option<&String>) {
        if self.track.as_ref() != id {
            self.track = id.cloned();
            self.beat.forget();
            self.odd = 0;
            (self.seed, self.round) = (id.map_or(0, |id| compose::seed(id)), 0);
            self.fresh = Some(0.0);
        }
    }

    /// Avance de `dt` secondes, avec le volume entendu et un coup de grosse
    /// caisse ou non. Renvoie `false` quand plus rien ne change.
    pub fn step(&mut self, dt: f32, playing: bool, kick: bool, level: f32) -> bool {
        self.loud += (level - self.loud) * (1.0 - (-dt * 1.5).exp());
        self.usual += (level - self.usual) * (1.0 - (-dt * 0.08).exp());
        self.amount = (self.amount + if playing { dt * 2.5 } else { -dt * 2.5 }).clamp(0.0, 1.0);
        self.spot = (self.spot - dt * 1.6).max(0.0);
        if playing {
            self.clock = (self.clock + dt) % 3600.0;
            self.beat.update(dt, kick);
            self.fresh = self.fresh.map(|t| t + dt);
            self.advance();
        }
        playing || self.amount > 0.0 || self.spot > 0.0
    }

    /// Battements comptés depuis le début du titre.
    pub fn count(&self) -> f32 {
        self.beat.count
    }

    /// Place au sol du danseur `i`.
    pub fn place(&self, i: usize) -> [f32; 2] {
        if self.dance.trio { self.show.spot(self.time(), i).map(|p| p * 0.94) } else { [0.0; 2] }
    }

    /// Change de réglages de danse : un autre style change la chorégraphie.
    pub fn apply(&mut self, dance: Dance) {
        let style = dance.style != self.dance.style;
        self.dance = dance;
        if style {
            self.next_show(self.mood());
        }
    }

    pub fn mood(&self) -> Mood {
        let bpm = self.beat.rate * 60.0;
        match self.beat.heard() {
            0..=4 => Mood::Calm,
            _ if bpm < 98.0 => Mood::Slow,
            _ if bpm < 126.0 => Mood::Steady,
            _ => Mood::Fast,
        }
    }

    /// Temps écoulé dans la chorégraphie, en battements.
    pub fn time(&self) -> f32 {
        self.beat.count - self.since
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

    pub fn next_show(&mut self, mood: Mood) {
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
        let (show, b) = (&self.show, self.time());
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

    pub fn goal(&self, i: usize) -> Pose {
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

    pub fn hop(&self) -> f32 {
        self.amount * (-self.beat.count.fract() * 4.0).exp()
    }
}
