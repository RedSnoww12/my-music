//! Compose une chorégraphie propre à chaque titre : intro, couplets, refrain
//! repris, solo et final. Les pas viennent des chorégraphies écrites à la main
//! (`show`) ; l'ordre, les bras, les tours et les places changent à chaque fois.

use super::show::{Mood, SCORES, Show, Style};

/// Petit hasard, toujours le même pour un même titre.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 16) % n.max(1) as u64) as usize
    }
    fn pick<'a>(&mut self, all: &[&'a str]) -> &'a str {
        all[self.roll(all.len())]
    }
}

/// Nombre tiré d'un texte, pour lancer le hasard.
pub fn seed(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

/// Pas au sol : réservés aux solos, jamais mélangés.
const FLOOR: [&str; 7] = ["headspin", "windmill", "freeze", "backspin", "sixstep", "piedsol", "kazatchok"];
const FORMS: [&str; 7] = ["ligne", "v", "inverse", "diag", "file", "serre", "large"];

/// Bras qui vont sur presque tous les pas d'un style.
fn arms(style: Style) -> &'static [&'static str] {
    match style {
        Style::Pop => &["claps", "snap", "disco", "lasso", "coeur", "vogue"],
        Style::Electro => &["rave", "pompe", "tecktonik", "shapes"],
        Style::HipHop => &["signe", "claps", "popping", "cabbage", "lasso"],
        Style::Rock => &["cornes", "guitare", "batterie", "claps"],
        Style::Latin => &["lasso", "claps", "flamenco", "salsa"],
        Style::Afro => &["claps", "azonto", "signe", "shaku"],
        Style::Swing => &["mainsfolles", "snap", "claps", "charleston"],
        Style::World => &["bhangra", "claps", "bollywood", "orientale"],
        Style::Classical | Style::Calm => &[],
    }
}

struct Word {
    id: &'static str,
    beats: u32,
    energy: i32,
}

struct Writer {
    dice: Dice,
    words: Vec<Word>,
    used: Vec<&'static str>,
    arms: Vec<&'static str>,
    form: &'static str,
}

impl Writer {
    /// Un pas pas encore dansé, le plus proche de l'énergie voulue.
    fn step(&mut self, energy: i32, solo: bool) -> (&'static str, u32) {
        let left = |w: &&Word, used: &[&str]| !used.contains(&w.id) && (solo || !FLOOR.contains(&w.id));
        if !self.words.iter().any(|w| left(&w, &self.used)) {
            self.used.clear();
        }
        let from = self.dice.roll(self.words.len());
        let around = self.words[from..].iter().chain(&self.words[..from]);
        let best = around.filter(|w| left(w, &self.used)).min_by_key(|w| (w.energy - energy).abs());
        let (id, beats) = best.map_or(("groove", 8), |w| (w.id, w.beats));
        self.used.push(id);
        (id, beats)
    }

    /// Une autre place que la précédente.
    fn place(&mut self) -> &'static str {
        let others: Vec<_> = FORMS.into_iter().filter(|f| *f != self.form).collect();
        self.form = self.dice.pick(&others);
        self.form
    }

    /// Seize temps sur un même pas, jamais deux fois à l'identique.
    fn phrase(&mut self, energy: i32) -> String {
        let (id, beats) = self.step(energy, false);
        let form = self.place();
        // Pas à trois temps, ou longue phrase déjà écrite : on n'y touche pas.
        if beats % 8 != 0 && beats < 12 {
            return format!("{id} {beats} {form} | {id} {beats} m");
        }
        if beats > 8 {
            let way = self.dice.pick(&["", "m", "o"]);
            return format!("{id} {beats} {way} {form}");
        }
        let others: Vec<_> = self.arms.iter().copied().filter(|a| *a != id).collect();
        if others.is_empty() {
            let end = self.dice.pick(&["m", "c", "o", "m t"]);
            return format!("{id} 8 {form} | {id} 8 {end}");
        }
        let (a, b) = (self.dice.pick(&others), self.place());
        match self.dice.roll(6) {
            0 => format!("{id} 4 {form} | {id} 4 m | {id}+{a} 8 {b}"),
            1 => format!("{id} 8 c {form} | {id}+{a} 4 | {id} 4 m t"),
            2 => format!("{id}+{a} 4 bas {form} | {id} 4 | {id} 8 o {b}"),
            3 => format!("{id} 6 {form} | {id} 2 t | {id} 4 m {b} | {id}+{a} 4 bas"),
            4 => format!("{id} 4 ½ {form} | {id} 4 | {id}+{a} 4 o {b} | {id} 4 t"),
            _ => format!("{id} 8 {form} | {id}+{a} 8 m {b}"),
        }
    }

    fn solo(&mut self) -> String {
        let ((a, n), (b, m)) = (self.step(3, true), self.step(2, true));
        format!("{a} {} s scene | {b} {} s", n.max(8), m.max(8))
    }

    /// Arrêt sur une ou deux poses, en bloc ou l'un après l'autre.
    fn stop(&mut self) -> String {
        const HELD: [&str; 8] = ["etoile", "ciel", "croises", "hanche", "bras", "regard", "baisse", "coeur"];
        let (a, b) = (self.dice.pick(&HELD), self.dice.pick(&HELD));
        if self.dice.roll(2) == 0 { format!("!{a} 4 c") } else { format!("!{a} 2 | !{b} 2") }
    }
}

/// Chorégraphie pour une ambiance, ou pour un style choisi : toujours la même pour un même `seed`.
pub fn compose(seed: u64, mood: Mood, style: Option<Style>) -> Show {
    // Quelques tours à vide : deux nombres voisins donnent des suites différentes.
    let mut dice = Dice(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
    (0..4).for_each(|_| _ = dice.roll(2));
    let styles = style.as_ref().map_or(mood.styles(), std::slice::from_ref);
    let main = styles[dice.roll(styles.len())];
    let guests: Vec<Style> = styles.iter().copied().filter(|s| *s != main && mood != Mood::Calm).collect();
    let guest = if guests.is_empty() { main } else { guests[dice.roll(guests.len())] };

    let mut words: Vec<Word> = Vec::new();
    let scores = SCORES.iter().filter(|s| s.1 == main || s.1 == guest);
    for part in scores.flat_map(|s| s.2.split('|')) {
        let mut parts = part.split_whitespace();
        let id = parts.next().unwrap_or("!").split('+').next().unwrap_or("!");
        let beats = parts.next().and_then(|n| n.parse().ok()).unwrap_or(8);
        let energy = parts.find_map(|w| w.strip_prefix('e')?.parse().ok()).unwrap_or(1);
        if id.starts_with('!') {
            continue;
        }
        match words.iter_mut().find(|w| w.id == id) {
            Some(w) => w.energy = w.energy.max(energy),
            None => words.push(Word { id, beats: if beats == 4 { 8 } else { beats }, energy }),
        }
    }
    let arms = [arms(main), arms(guest)].concat();
    let mut w = Writer { dice, words, used: Vec::new(), arms, form: "" };

    let (hook, answer) = (w.phrase(3), w.phrase(3));
    let score = [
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
        "!etoile 4".to_owned(),
    ]
    .join(" | ");
    let name = if main == guest {
        main.name().to_owned()
    } else {
        format!("{} et {}", main.name(), guest.name().to_lowercase())
    };
    Show::read(&name, main, &score).unwrap_or_else(|| super::show::SHOWS[0].clone())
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
}
