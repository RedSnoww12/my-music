//! Les chorégraphies : des phrases comptées, reprises en miroir, avec des
//! accents, des arrêts et des placements à trois.

use super::pose::{Pose, up, wrap};
use super::space::{ease, lerp};
use super::steps::{HOLDS, STEPS, Step};
use std::f32::consts::PI;
use std::sync::LazyLock;

pub const CREW: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Style {
    Pop,
    Electro,
    HipHop,
    Rock,
    Latin,
    Afro,
    Swing,
    World,
    Classical,
    Calm,
}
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

/// Places au sol : à droite, puis vers la salle.
#[derive(Clone, Copy)]
enum Form {
    Fixed([[f32; 2]; CREW]),
    Circle,
}

impl Form {
    fn named(name: &str) -> Option<Self> {
        Some(Self::Fixed(match name {
            "ligne" => [[0.0, 0.0], [-1.15, 0.0], [1.15, 0.0]],
            "v" => [[0.0, 0.55], [-1.05, -0.35], [1.05, -0.35]],
            "inverse" => [[0.0, -0.65], [-0.95, 0.35], [0.95, 0.35]],
            "diag" => [[0.0, 0.0], [-1.05, -0.6], [1.05, 0.6]],
            "file" => [[0.0, 0.75], [-0.5, -0.15], [0.5, -0.75]],
            "serre" => [[0.0, 0.4], [-0.8, -0.25], [0.8, -0.25]],
            "large" => [[0.0, 0.3], [-1.4, -0.1], [1.4, -0.1]],
            "scene" => [[0.0, 0.75], [-1.4, -0.7], [1.4, -0.7]],
            "cercle" => return Some(Self::Circle),
            _ => return None,
        }))
    }

    fn at(self, i: usize, b: f32) -> [f32; 2] {
        match self {
            Self::Fixed(spots) => spots[i],
            Self::Circle => {
                let a = b * PI / 8.0 + i as f32 * 2.0 * PI / 3.0;
                [0.95 * a.sin(), 0.8 * a.cos()]
            }
        }
    }
}

#[derive(Clone, Copy)]
enum Moves {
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
    moves: Moves,
    mirror: bool,
    /// Les deux danseurs des côtés en miroir l'un de l'autre.
    facing: bool,
    /// Chacun part un temps après le précédent.
    cascade: bool,
    /// Solo au centre.
    solo: bool,
    /// Un tour sur soi-même à la fin.
    turn: bool,
    /// Dansé plus près du sol.
    low: bool,
    speed: f32,
    form: Form,
    /// Temps pour passer du tableau précédent à celui-ci.
    blend: f32,
}

#[derive(Clone)]
pub struct Show {
    pub name: String,
    pub style: Style,
    pub blocks: Vec<Block>,
    pub beats: f32,
}

/// Les chorégraphies, lues une fois.
pub static SHOWS: LazyLock<Vec<Show>> = LazyLock::new(|| {
    SCORES.iter().filter_map(|(name, style, score)| Show::read(name, *style, score)).collect()
});

impl Show {
    pub fn read(name: &str, style: Style, score: &str) -> Option<Self> {
        let mut form = Form::named("ligne")?;
        let (mut blocks, mut at) = (Vec::new(), 0.0);
        for part in score.split('|') {
            let words: Vec<&str> = part.split_whitespace().collect();
            let (what, beats) = (*words.first()?, words.get(1)?.parse::<f32>().ok()?);
            let has = |w: &str| words[2..].contains(&w);
            if let Some(f) = words[2..].iter().find_map(|w| Form::named(w)) {
                form = f;
            }
            let find = |id: &str| STEPS.iter().find(|s| s.id == id);
            let (moves, name, blend) = if let Some(id) = what.strip_prefix('!') {
                let pose = HOLDS.iter().find(|h| h.0 == id)?.1;
                (Moves::Hold(pose), "Pose".to_owned(), 0.6)
            } else {
                let (a, b) = what.split_once('+').map_or((what, None), |(a, b)| (a, Some(b)));
                let (legs, arms) = (find(a)?, b.map(|b| find(b).ok_or(())).transpose().ok()?);
                let name = match arms {
                    Some(arms) => format!("{} + {}", legs.name, arms.name.to_lowercase()),
                    None => legs.name.to_owned(),
                };
                let blend = match a {
                    "headspin" | "windmill" | "freeze" | "backspin" => 2.0,
                    "sixstep" => 1.5,
                    _ => 0.9,
                };
                (Moves::Steps(legs, arms), name, blend)
            };
            blocks.push(Block {
                name,
                at,
                beats,
                moves,
                mirror: has("m"),
                facing: has("o"),
                cascade: has("c"),
                solo: has("s"),
                turn: has("t"),
                low: has("bas"),
                speed: if has("½") { 0.5 } else { 1.0 },
                form,
                blend,
            });
            at += beats;
        }
        (!blocks.is_empty()).then_some(Self { name: name.to_owned(), style, blocks, beats: at })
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
                    ..STEPS[0].at(t * 0.5 + i as f32)
                };
                Pose { y: 0.08 + 0.05 * super::pose::h(t), ..side }
            }
            Moves::Hold(p) => Pose {
                y: p.y + 0.012 * (t * 2.0).sin() + 0.05 * (-t.max(0.0) * 2.5).exp(),
                np: p.np + 0.03 * (t * 1.5).sin(),
                ..p
            },
            Moves::Steps(legs, arms) => {
                let p = legs.at(t * self.speed);
                arms.map_or(p, |a| p.with_arms(&a.at(t * self.speed)))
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

/// Tableaux : pas, temps, options. « a+b » : jambes de a, bras de b. « !x » :
/// pose tenue. t tour final, bas plus près du sol, m miroir, o côtés en miroir, c en cascade, ½ deux fois plus
/// lent, s solo au centre, puis le placement. `e0` à `e3` : énergie voulue.
pub const SCORES: &[(&str, Style, &str)] = &[
    (
        "Lumières de minuit",
        Pop,
        "!depart 4 serre e0 | !regard 4 e0 | snap 8 serre e1 | snap 8 m e1 | grapevine 8 ligne e2 | kpop 8 v e2 | kpop 8 m e2 | !etoile 2 c e1 | !hanche 2 e0 | !croises 4 c e0 | groove+claps 8 v e3 | disco 8 o e3 | coeur 8 large e3 | shimmy 8 s scene e1 | vogue 8 diag c e1 | kpop 8 v e3 | deuxtemps+claps 8 ligne e3 | grapevine+disco 8 e3 | fievre 4 serre e3 | !ciel 4 e0",
    ),
    (
        "Boule à facettes",
        Pop,
        "hanches 8 ligne e1 | hustle 8 e2 | hustle 8 m e2 | disco 8 diag e3 | fievre 8 c e2 | twist 8 v e2 | !bras 2 e0 | !ciel 2 e0 | hanches+lasso 4 e1 | disco 8 o v e3 | locomotion 8 file e2 | macarena 16 ligne e2 | bodyroll 8 s scene e1 | hustle+claps 8 v e3 | disco 8 e3 | !ciel 4 e0 | !coeur 4 e0",
    ),
    (
        "Montée, drop",
        Electro,
        "liquide 8 serre e0 | liquide 8 c e1 | drop 8 serre e1 | !baisse 4 e0 | !etoile 4 c e0 | shuffle 8 v e3 | shuffle 8 m e3 | shapes 8 o ligne e3 | etoile 4 e3 | tstep 8 diag e3 | tstep 8 m e3 | rave 4 large e3 | tecktonik 8 s scene e2 | drop 8 ½ serre e1 | !depart 4 e0 | jumpstyle 8 v e3 | shuffle+pompe 8 e3 | hardstyle 8 o e3 | !etoile 4 e0",
    ),
    (
        "Warehouse",
        Electro,
        "pompe 8 ligne e1 | hakken 8 e2 | hakken 8 m e2 | hardstyle 8 v e3 | jumpstyle 8 o e3 | !croises 4 c e0 | drop 4 e0 | shapes 8 diag e3 | shapes 8 m e3 | tecktonik 8 s scene e2 | liquide 8 c file e1 | jumpstyle 16 v e3 | hakken+rave 8 large e3 | !bras 4 e0",
    ),
    (
        "Cage d’escalier",
        HipHop,
        "!croises 4 serre e0 | bounce 4 e0 | bounce 8 serre e1 | smurf 8 ligne e2 | smurf 8 m e2 | cabbage 4 v e2 | roger 4 e2 | running 8 o e3 | lock 8 ligne e2 | !croises 2 e0 | !regard 2 e0 | dab 4 c e1 | toprock 8 s scene e3 | sixstep 8 s e3 | headspin 8 s e3 | !genou 4 s e0 | bounce+signe 4 v e1 | milly 8 e3 | whip 4 e3 | nae 4 e3 | running 8 v e3 | !croises 4 e0",
    ),
    (
        "Battle",
        HipHop,
        "toprock 8 ligne e1 | toprock 8 m e1 | popping 8 c v e2 | tutting 8 serre e2 | vague 8 c ligne e1 | robot 8 o e2 | krump 8 diag e3 | sixstep 8 s scene e3 | windmill 8 s e3 | freeze 8 s e1 | heeltoe 8 v e2 | moonwalk 8 e2 | shoot 8 ligne e3 | krump+signe 4 e3 | !bras 4 e0",
    ),
    (
        "Larsen",
        Rock,
        "!guitare 4 scene e0 | guitare 4 e1 | headbang 8 ligne e3 | guitare 8 v e3 | guitare 8 m e3 | cornes 8 c large e3 | pogo 8 e3 | batterie 8 file e2 | !baisse 4 e0 | moulin 8 s scene e3 | solo 8 s e2 | piedsol 8 v e3 | headbang+cornes 8 ligne e3 | helico 8 o e3 | pogo+cornes 4 e3 | !guitare 4 e0",
    ),
    (
        "Banane et blouson",
        Rock,
        "snap 8 serre e1 | rocknroll 12 ligne e3 | twist 8 v e2 | twist 8 m e2 | jive 8 o e3 | guitare 4 diag e3 | !ciel 4 c e0 | boogie 12 ligne e3 | solo 8 s scene e2 | rocknroll 12 v e3 | moulin 4 e3 | !guitare 4 e0",
    ),
    (
        "Calle Sol",
        Latin,
        "!regard 4 ligne e0 | bossa 4 e1 | salsa 16 ligne e2 | mambo 8 v e3 | mambo 8 m e3 | chacha 8 e2 | !hanche 2 c e0 | !bras 2 e0 | cumbia 4 e1 | samba 8 large e3 | salsa+lasso 8 o v e3 | rumba 8 s scene e1 | lambada 8 s e3 | merengue 8 cercle e2 | mambo+claps 8 ligne e3 | samba 4 v e3 | !etoile 4 e0",
    ),
    (
        "Nuit rouge",
        Latin,
        "!cambre 4 diag e0 | tango 8 ligne e1 | tango 8 m e1 | paso 8 v e2 | paso 8 o e3 | rumba 8 c e1 | flamenco 8 s scene e2 | bachata 16 ligne e2 | reggaeton 8 v e3 | reggaeton 8 m e3 | zouk 8 c serre e1 | paso 4 e3 | !cambre 4 e0",
    ),
    (
        "Soleil haut",
        Afro,
        "amapiano 8 serre e1 | afro 8 ligne e2 | afro 8 m e2 | azonto 8 v e2 | coupe 8 o e3 | shaku 8 ligne e2 | !croises 2 e0 | !ciel 2 e0 | zanku 4 e2 | zanku 8 v e3 | kuduro 8 diag e3 | ndombolo 8 s scene e2 | gwara 8 c e2 | afro+claps 8 ligne e3 | coupe 8 v e3 | !etoile 4 e0",
    ),
    (
        "Basse ronde",
        Afro,
        "skank 8 ligne e1 | skank 8 m e1 | dancehall 8 v e2 | gwara 8 c e2 | amapiano 8 file e2 | shaku 8 ligne e2 | dancehall 8 o e3 | kuduro 8 s scene e3 | !baisse 4 e0 | zanku 4 e1 | azonto 8 diag e3 | skank+claps 8 v e3 | !bras 4 e0",
    ),
    (
        "Parquet ciré",
        Swing,
        "snap 8 serre e1 | charleston 8 ligne e2 | charleston 8 m e2 | suzieq 8 v e2 | shorty 8 file e2 | mainsfolles 8 c large e1 | lindy 12 ligne e3 | !regard 4 c e0 | claquettes 8 s scene e1 | genoux 8 s e2 | boogie 12 v e3 | jive 8 o e3 | charleston+mainsfolles 8 ligne e3 | !etoile 4 e0",
    ),
    (
        "Claquettes sous la pluie",
        Swing,
        "claquettes 8 ligne e0 | claquettes 8 m e1 | camel 8 file e1 | charleston 8 o e2 | mainsfolles 8 large c e2 | suzieq 8 ligne e2 | suzieq 8 m e2 | claquettes 8 s scene e0 | lindy 12 v e3 | jive 8 e3 | claquettes+mainsfolles 8 ligne e3 | !salut 4 e0",
    ),
    (
        "Grand tour",
        World,
        "sirtaki 8 ½ ligne e0 | sirtaki 8 e1 | bollywood 8 v e2 | bollywood 8 m e2 | bhangra 8 large e3 | flamenco 8 s scene e1 | kazatchok 8 ligne e3 | irlandaise 8 e3 | hula 8 c e1 | haka 8 v e3 | tarentelle 8 cercle e3 | orientale 8 s scene e1 | cancan 16 ligne e3 | polka 8 v e3 | !etoile 4 e0",
    ),
    (
        "Fête au village",
        World,
        "andro 8 ligne e0 | andro 8 e1 | polka 8 cercle e2 | gigue 8 ligne e2 | hora 8 e2 | dabke 12 ligne e3 | country 16 v e2 | ginga 8 o diag e2 | odori 8 c e1 | kathak 8 s scene e2 | kazatchok 8 ligne e3 | bhangra+claps 8 v e3 | !salut 4 e0",
    ),
    (
        "Le bal",
        Classical,
        "reverence 12 ligne e0 | menuet 12 v e1 | valse 12 ligne e2 | valse 12 m e2 | ballet 6 c serre e1 | battement 6 ligne e2 | battement 6 m e2 | pirouette 12 s scene e2 | jete 12 s e3 | tournejete 12 large e3 | valse 12 v e3 | arabesque 12 c ligne e1 | reverence 12 e0",
    ),
    (
        "Lac de nuit",
        Classical,
        "ballet 12 serre c e0 | menuet 12 ligne e1 | arabesque 12 diag c e1 | battement 12 ligne o e2 | tournejete 6 large e2 | jete 12 v e3 | pirouette 12 ligne e2 | valse 12 cercle e3 | ballet 12 s scene e1 | !cambre 6 c e0 | reverence 12 ligne e0",
    ),
    (
        "Phare du large",
        Calm,
        "respire 8 serre e0 | balancier 8 ligne e1 | balancier 8 m e1 | plumes 8 c e1 | contemporain 8 v e2 | contemporain 8 m e2 | spirale 16 cercle e2 | taichi 8 file c e1 | slow 8 serre e1 | contemporain 8 s scene e2 | flotte 8 c large e2 | plumes 8 ligne e1 | respire 8 serre e0",
    ),
    (
        "Marée lente",
        Calm,
        "plumes 8 c ligne e0 | slow 8 e1 | taichi 16 diag e1 | flotte 8 v e2 | balancier 8 o e2 | spirale 16 large e2 | bodyroll 8 ½ c ligne e1 | contemporain 16 v e2 | respire 8 serre e0",
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_show_is_readable() {
        assert_eq!(SHOWS.len(), SCORES.len());
        for mood in [Mood::Calm, Mood::Slow, Mood::Steady, Mood::Fast] {
            assert!(SHOWS.iter().filter(|s| s.suits(mood)).count() >= 4, "{mood:?}");
        }
    }

    #[test]
    fn dancers_move_without_jumps() {
        let moods = [Mood::Calm, Mood::Slow, Mood::Steady, Mood::Fast];
        let made = (0..24).map(|n| super::super::compose::compose(n, moods[n as usize % 4], None));
        for show in SHOWS.iter().cloned().chain(made) {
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
