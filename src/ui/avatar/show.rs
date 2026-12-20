//! Les chorégraphies : des phrases comptées, reprises en miroir, avec des
//! accents, des arrêts et des placements à trois.

use super::pose::{Pose, up, wrap};
use super::space::{ease, lerp};
use super::steps::{Step, pop};
use std::f32::consts::PI;

pub const CREW: usize = 3;

pub use crate::avatar::Style;
use Style::{Afro, Calm, Classical, Electro, HipHop, Latin, Pop, Rock, Swing, World};

impl Style {
    pub const ALL: [Self; 10] = [Pop, Electro, HipHop, Rock, Latin, Afro, Swing, World, Classical, Calm];

    pub fn name(self) -> &'static str {
        match self {
            Pop => "Pop",
            Electro => "Électro",
            HipHop => "Hip-hop",
            Rock => "Rock",
            Latin => "Latino",
            Afro => "Afro",
            Swing => "Swing",
            World => "Danses du monde",
            Classical => "Classique",
            Calm => "Tout en douceur",
        }
    }
}

/// Ambiance d'un titre, devinée au tempo et aux basses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mood {
    Calm,
    Slow,
    Steady,
    Fast,
}

impl Mood {
    pub fn styles(self) -> &'static [Style] {
        match self {
            Self::Calm => &[Calm, Classical],
            Self::Slow => &[HipHop, Afro, Latin, Pop],
            Self::Steady => &[Pop, Latin, Afro, World, HipHop],
            Self::Fast => &[Electro, Rock, Swing, World, Pop],
        }
    }
}

/// Places au sol des trois danseurs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    Line,
    V,
    /// V pointe vers le fond.
    Inverse,
    Diagonal,
    /// L'un derrière l'autre.
    File,
    Tight,
    Wide,
    /// Toute la scène, le soliste devant.
    Stage,
    Circle,
}

impl Form {
    /// Les places où l'on peut se ranger pour une phrase.
    pub const PLACES: [Self; 8] = [
        Self::Line,
        Self::V,
        Self::Inverse,
        Self::Diagonal,
        Self::File,
        Self::Tight,
        Self::Wide,
        Self::Circle,
    ];

    /// Place du danseur `i` : à droite, puis vers la salle.
    fn at(self, i: usize, b: f32) -> [f32; 2] {
        let spots = match self {
            Self::Line => [[0.0, 0.0], [-1.15, 0.0], [1.15, 0.0]],
            Self::V => [[0.0, 0.55], [-1.05, -0.35], [1.05, -0.35]],
            Self::Inverse => [[0.0, -0.65], [-0.95, 0.35], [0.95, 0.35]],
            Self::Diagonal => [[0.0, 0.0], [-1.05, -0.6], [1.05, 0.6]],
            Self::File => [[0.0, 0.75], [-0.5, -0.15], [0.5, -0.75]],
            Self::Tight => [[0.0, 0.4], [-0.8, -0.25], [0.8, -0.25]],
            Self::Wide => [[0.0, 0.3], [-1.4, -0.1], [1.4, -0.1]],
            Self::Stage => [[0.0, 0.75], [-1.4, -0.7], [1.4, -0.7]],
            Self::Circle => {
                let a = b * PI / 8.0 + i as f32 * 2.0 * PI / 3.0;
                return [0.95 * a.sin(), 0.8 * a.cos()];
            }
        };
        spots[i]
    }
}

#[derive(Clone, Copy)]
pub(super) enum Moves {
    /// Jambes et buste du premier pas, bras et tête du second.
    Steps(&'static Step, Option<&'static Step>),
    Hold(Pose),
}

/// Un tableau : un pas, pendant `beats` temps.
#[derive(Clone)]
pub struct Block {
    pub name: String,
    pub at: f32,
    pub beats: f32,
    pub(super) moves: Moves,
    pub mirror: bool,
    /// Les deux danseurs des côtés en miroir l'un de l'autre.
    pub facing: bool,
    /// Chacun part un temps après le précédent.
    pub cascade: bool,
    /// Solo au centre.
    pub solo: bool,
    /// Un tour sur soi-même à la fin.
    pub turn: bool,
    /// Dansé plus près du sol.
    pub low: bool,
    /// Deux fois plus lent.
    pub slow: bool,
    pub form: Form,
    /// Temps pour passer du tableau précédent à celui-ci.
    pub(super) blend: f32,
}

#[derive(Clone)]
pub struct Show {
    pub name: String,
    pub style: Style,
    pub blocks: Vec<Block>,
    pub beats: f32,
}

impl Show {
    /// Les tableaux bout à bout, dans l'ordre.
    pub fn new(name: String, style: Style, mut blocks: Vec<Block>) -> Self {
        let mut at = 0.0;
        for b in &mut blocks {
            b.at = at;
            at += b.beats;
        }
        Self { name, style, blocks, beats: at }
    }

    pub fn suits(&self, mood: Mood) -> bool {
        mood.styles().contains(&self.style)
    }

    /// Numéro du tableau dansé au temps `b`.
    pub fn block(&self, b: f32) -> usize {
        let t = wrap(b, self.beats);
        self.blocks.iter().rposition(|k| k.at <= t).unwrap_or(0)
    }

    fn around(&self, b: f32) -> (&Block, &Block, f32) {
        let i = self.block(b);
        let before = (i + self.blocks.len() - 1) % self.blocks.len();
        (&self.blocks[i], &self.blocks[before], wrap(b, self.beats) - self.blocks[i].at)
    }

    /// Pose du danseur `i` (0 : au centre).
    pub fn pose(&self, b: f32, i: usize) -> Pose {
        let (now, before, t) = self.around(b);
        let wait = lerp(before.wait(i), now.wait(i), ease(t / now.beats.min(4.0)));
        // Personne n'est exactement en même temps que son voisin.
        let b = b - wait - [0.0, 0.03, -0.025][i];
        let (now, before, t) = self.around(b);
        let pose = now.pose(t, i);
        if t >= now.blend {
            return pose;
        }
        let mut from = before.pose(before.beats + t, i);
        from.gy += 2.0 * PI * ((pose.gy - from.gy) / (2.0 * PI)).round();
        from.mix(&pose, ease(t / now.blend))
    }

    /// Place au sol du danseur `i`.
    pub fn spot(&self, b: f32, i: usize) -> [f32; 2] {
        let (now, before, t) = self.around(b);
        let (p, q, e) = (before.form.at(i, b), now.form.at(i, b), ease(t / now.beats.min(3.0)));
        [lerp(p[0], q[0], e), lerp(p[1], q[1], e)]
    }
}

impl Block {
    fn new(name: String, beats: u32, moves: Moves, blend: f32, form: Form) -> Self {
        Self {
            name,
            at: 0.0,
            beats: beats as f32,
            moves,
            mirror: false,
            facing: false,
            cascade: false,
            solo: false,
            turn: false,
            low: false,
            slow: false,
            form,
            blend,
        }
    }

    /// Jambes et buste de `legs`, bras et tête de `arms`.
    pub fn steps(legs: &'static Step, arms: Option<&'static Step>, beats: u32, form: Form) -> Self {
        let name = match arms {
            Some(arms) => format!("{} + {}", legs.name, arms.name.to_lowercase()),
            None => legs.name.to_owned(),
        };
        Self::new(name, beats, Moves::Steps(legs, arms), legs.blend, form)
    }

    /// Une pose tenue.
    pub fn hold(pose: Pose, beats: u32, form: Form) -> Self {
        Self::new("Pose".to_owned(), beats, Moves::Hold(pose), 0.6, form)
    }

    /// Pose tenue plutôt que pas dansé.
    pub fn held(&self) -> bool {
        matches!(self.moves, Moves::Hold(_))
    }

    /// Retard du danseur `i`, en battements.
    fn wait(&self, i: usize) -> f32 {
        if self.cascade { [1.0, 0.0, 2.0][i] * (self.beats / 4.0).min(1.0) } else { 0.0 }
    }

    fn pose(&self, t: f32, i: usize) -> Pose {
        let mut pose = match self.moves {
            _ if self.solo && i > 0 => {
                let side = Pose {
                    lx: 0.15,
                    ly: -0.7,
                    lz: 0.15,
                    rx: 0.15,
                    ry: -0.7,
                    rz: 0.15,
                    ..pop::GROOVE.at(t * 0.5 + i as f32)
                };
                Pose { y: 0.08 + 0.05 * super::pose::h(t), ..side }
            }
            Moves::Hold(p) => Pose {
                y: p.y + 0.012 * (t * 2.0).sin() + 0.05 * (-t.max(0.0) * 2.5).exp(),
                np: p.np + 0.03 * (t * 1.5).sin(),
                ..p
            },
            Moves::Steps(legs, arms) => {
                let t = if self.slow { t * 0.5 } else { t };
                let p = legs.at(t);
                arms.map_or(p, |a| p.with_arms(&a.at(t)))
            }
        };
        if pose.inv == 0.0 && !(self.solo && i > 0) {
            if self.turn {
                pose.gy += 2.0 * PI * ease((t - self.beats + 2.0) / 2.0);
            }
            if self.low {
                pose.y += 0.09 * ease(t);
                pose.cp += 0.1 * ease(t);
            }
        }
        if self.mirror != (self.facing && i == 2) { pose.mirror() } else { pose }
    }
}

/// Petits pas pendant un changement de place, à la vitesse `v`.
pub fn walk(mut p: Pose, b: f32, v: f32) -> Pose {
    if v > 0.02 && p.inv == 0.0 {
        let k = (v * 0.6).min(0.14);
        p.ay = p.ay.max(k * up((2.0 * PI * b).sin()));
        p.by = p.by.max(k * up(-(2.0 * PI * b).sin()));
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dancers_move_without_jumps() {
        let moods = [Mood::Calm, Mood::Slow, Mood::Steady, Mood::Fast];
        let made = (0..24).map(|n| super::super::compose::compose(n, moods[n as usize % 4], None));
        for show in made {
            for i in 0..CREW {
                let (mut b, mut last) = (0.0, show.pose(0.0, i));
                while b < show.beats {
                    b += 0.02;
                    let p = show.pose(b, i);
                    assert!(p.values().iter().all(|v| v.is_finite()), "{} à {b}", show.name);
                    let gap = [p.x - last.x, p.y - last.y, p.lx - last.lx, p.ry - last.ry, p.gx - last.gx];
                    assert!(gap.iter().all(|g| g.abs() < 0.45), "{} saute à {b} : {gap:?}", show.name);
                    last = p;
                }
            }
        }
    }
}
