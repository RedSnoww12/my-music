//! Compose une chorégraphie propre à chaque titre : intro, couplets, refrain
//! repris, solo et final. Les pas viennent des styles de l'ambiance ; l'ordre,
//! les bras, les tours et les places changent à chaque fois.

use super::show::{Block, Form, Mood, Show, Style};
use super::steps::{self, Step, afro, electro, hiphop, latin, pop, rock, swing, world};

/// Petit hasard, toujours le même pour un même titre.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 16) % n.max(1) as u64) as usize
    }
    fn pick<T: Copy>(&mut self, all: &[T]) -> T {
        all[self.roll(all.len())]
    }
}

/// Nombre tiré d'un texte, pour lancer le hasard.
pub fn seed(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

/// Bras qui vont sur presque tous les pas d'un style.
fn arms(style: Style) -> &'static [&'static Step] {
    match style {
        Style::Pop => &[&pop::CLAPS, &pop::SNAP, &pop::DISCO, &pop::LASSO, &pop::COEUR, &pop::VOGUE],
        Style::Electro => &[&electro::RAVE, &electro::POMPE, &electro::TECKTONIK, &electro::SHAPES],
        Style::HipHop => &[&hiphop::SIGNE, &pop::CLAPS, &hiphop::POPPING, &hiphop::CABBAGE, &pop::LASSO],
        Style::Rock => &[&rock::CORNES, &rock::GUITARE, &rock::BATTERIE, &pop::CLAPS],
        Style::Latin => &[&pop::LASSO, &pop::CLAPS, &latin::FLAMENCO, &latin::SALSA],
        Style::Afro => &[&pop::CLAPS, &afro::AZONTO, &hiphop::SIGNE, &afro::SHAKU],
        Style::Swing => &[&swing::MAINSFOLLES, &pop::SNAP, &pop::CLAPS, &swing::CHARLESTON],
        Style::World => &[&world::BHANGRA, &pop::CLAPS, &world::BOLLYWOOD, &world::ORIENTALE],
        Style::Classical | Style::Calm => &[],
    }
}

/// Ce qui change d'une phrase à l'autre.
#[derive(Clone, Copy)]
enum Way {
    Mirror,
    Cascade,
    Facing,
    MirrorTurn,
}

struct Writer {
    dice: Dice,
    words: Vec<&'static Step>,
    used: Vec<&'static str>,
    arms: Vec<&'static Step>,
    form: Form,
}

impl Writer {
    /// Un pas pas encore dansé, le plus proche de l'énergie voulue.
    fn step(&mut self, energy: i32, solo: bool) -> &'static Step {
        let left = |w: &Step, used: &[&str]| !used.contains(&w.name) && (solo || !w.floor);
        if !self.words.iter().any(|w| left(w, &self.used)) {
            self.used.clear();
        }
        let from = self.dice.roll(self.words.len());
        let around = self.words[from..].iter().chain(&self.words[..from]);
        let best = around.filter(|w| left(w, &self.used)).min_by_key(|w| (w.energy - energy).abs());
        let step = best.copied().unwrap_or(&pop::GROOVE);
        self.used.push(step.name);
        step
    }

    /// Une autre place que la précédente.
    fn place(&mut self) -> Form {
        let others: Vec<_> = Form::PLACES.into_iter().filter(|f| *f != self.form).collect();
        self.form = self.dice.pick(&others);
        self.form
    }

    fn block(&self, step: &'static Step, arms: Option<&'static Step>, beats: u32) -> Block {
        Block::steps(step, arms, beats, self.form)
    }

    /// Seize temps sur un même pas, jamais deux fois à l'identique.
    fn phrase(&mut self, energy: i32) -> Vec<Block> {
        let id = self.step(energy, false);
        let beats = id.beats;
        self.place();
        // Pas à trois temps, ou longue phrase déjà écrite : on n'y touche pas.
        if !beats.is_multiple_of(8) && beats < 12 {
            let back = Block { mirror: true, ..self.block(id, None, beats) };
            return vec![self.block(id, None, beats), back];
        }
        if beats > 8 {
            let way = self.dice.roll(3);
            return vec![Block { mirror: way == 1, facing: way == 2, ..self.block(id, None, beats) }];
        }
        let others: Vec<_> = self.arms.iter().copied().filter(|a| a.name != id.name).collect();
        if others.is_empty() {
            let way = self.dice.pick(&[Way::Mirror, Way::Cascade, Way::Facing, Way::MirrorTurn]);
            let end = Block {
                mirror: matches!(way, Way::Mirror | Way::MirrorTurn),
                cascade: matches!(way, Way::Cascade),
                facing: matches!(way, Way::Facing),
                turn: matches!(way, Way::MirrorTurn),
                ..self.block(id, None, 8)
            };
            return vec![self.block(id, None, 8), end];
        }
        let a = self.dice.pick(&others);
        let form = self.form;
        let then = self.place();
        let at =
            |w: &Self, arms: Option<&'static Step>, beats, form| Block { form, ..w.block(id, arms, beats) };
        match self.dice.roll(6) {
            0 => vec![
                at(self, None, 4, form),
                Block { mirror: true, ..at(self, None, 4, form) },
                at(self, Some(a), 8, then),
            ],
            1 => vec![
                Block { cascade: true, ..at(self, None, 8, form) },
                at(self, Some(a), 4, form),
                Block { mirror: true, turn: true, ..at(self, None, 4, form) },
            ],
            2 => vec![
                Block { low: true, ..at(self, Some(a), 4, form) },
                at(self, None, 4, form),
                Block { facing: true, ..at(self, None, 8, then) },
            ],
            3 => vec![
                at(self, None, 6, form),
                Block { turn: true, ..at(self, None, 2, form) },
                Block { mirror: true, ..at(self, None, 4, then) },
                Block { low: true, ..at(self, Some(a), 4, then) },
            ],
            4 => vec![
                Block { slow: true, ..at(self, None, 4, form) },
                at(self, None, 4, form),
                Block { facing: true, ..at(self, Some(a), 4, then) },
                Block { turn: true, ..at(self, None, 4, then) },
            ],
            _ => vec![at(self, None, 8, form), Block { mirror: true, ..at(self, Some(a), 8, then) }],
        }
    }

    fn solo(&mut self) -> Vec<Block> {
        let (a, b) = (self.step(3, true), self.step(2, true));
        self.form = Form::Stage;
        let solo =
            |s: &'static Step| Block { solo: true, ..Block::steps(s, None, s.beats.max(8), Form::Stage) };
        vec![solo(a), solo(b)]
    }

    /// Arrêt sur une ou deux poses, en bloc ou l'un après l'autre.
    fn stop(&mut self) -> Vec<Block> {
        let (a, b) = (self.dice.pick(&steps::holds::ALL), self.dice.pick(&steps::holds::ALL));
        if self.dice.roll(2) == 0 {
            vec![Block { cascade: true, ..Block::hold(a, 4, self.form) }]
        } else {
            vec![Block::hold(a, 2, self.form), Block::hold(b, 2, self.form)]
        }
    }
}

/// Chorégraphie pour une ambiance, ou pour un style choisi : toujours la même
/// pour un même `seed`.
pub fn compose(seed: u64, mood: Mood, style: Option<Style>) -> Show {
    // Quelques tours à vide : deux nombres voisins donnent des suites différentes.
    let mut dice = Dice(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
    (0..4).for_each(|_| _ = dice.roll(2));
    let styles = style.as_ref().map_or(mood.styles(), std::slice::from_ref);
    let main = styles[dice.roll(styles.len())];
    let guests: Vec<Style> = styles.iter().copied().filter(|s| *s != main).collect();
    let guest = if guests.is_empty() { main } else { guests[dice.roll(guests.len())] };

    let mut words: Vec<&'static Step> = steps::of(main).iter().collect();
    if guest != main {
        words.extend(steps::of(guest));
    }
    let arms = [arms(main), arms(guest)].concat();
    let mut w = Writer { dice, words, used: Vec::new(), arms, form: Form::Line };

    let (hook, answer) = (w.phrase(3), w.phrase(3));
    let parts = [
        w.stop(),
        w.phrase(1),
        w.phrase(2),
        w.phrase(2),
        w.stop(),
        hook.clone(),
        answer.clone(),
        w.solo(),
        w.phrase(2),
        w.phrase(1),
        // Refrain repris, avec une autre réponse au milieu.
        hook.clone(),
        w.phrase(3),
        w.stop(),
        w.phrase(2),
        hook,
        answer,
        vec![Block::hold(steps::holds::STAR, 4, w.form)],
    ];
    let name = if main == guest {
        main.name().to_owned()
    } else {
        format!("{} et {}", main.name(), guest.name().to_lowercase())
    };
    Show::new(name, main, parts.concat())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_song_gets_its_own_dance() {
        let names = |s: &Show| s.blocks.iter().map(|b| b.name.clone()).collect::<Vec<_>>();
        for mood in [Mood::Calm, Mood::Slow, Mood::Steady, Mood::Fast] {
            let all: Vec<_> =
                (0..40).map(|i| names(&compose(seed(&format!("titre {i}")), mood, None))).collect();
            assert_eq!(all[7], names(&compose(seed("titre 7"), mood, None)), "même titre, même danse");
            let mut unique = all.clone();
            unique.sort();
            unique.dedup();
            assert!(unique.len() >= 38, "{mood:?} : {} danses sur 40", unique.len());
            for dance in all {
                let mut steps = dance.clone();
                steps.sort();
                steps.dedup();
                assert!(steps.len() >= 10, "{mood:?} : {dance:?}");
            }
        }
    }

    #[test]
    fn every_style_has_steps_and_arms() {
        for style in Style::ALL {
            let all = steps::of(style);
            assert!(all.iter().filter(|s| !s.floor).count() >= 6, "{style:?}");
            assert!(arms(style).iter().all(|a| !a.floor), "{style:?}");
        }
    }
}
