//! Du son joué aux mouvements de la scène : membrane, ligne lumineuse,
//! rayons et cercles au sol. Rien n'est dessiné ici.

use crate::player::scope::{LEN, Scope};
use std::f32::consts::{PI, SQRT_2, TAU};

/// Nombre de points de la ligne lumineuse.
pub const LINE: usize = 90;
/// Nombre de rayons dans le faisceau.
pub const RAYS: usize = 14;
/// Durée d'un cercle qui part sur le sol, en secondes.
pub const WAVE: f32 = 1.5;

/// Souffle du halo gardé un instant, 60 fois par seconde : il s'en sert pour
/// faire partir une onde du centre.
const PAST: usize = 100;
/// Durée d'un souffle du halo, en secondes. Plus long qu'un battement : le
/// halo ondule lentement au lieu de clignoter à chaque coup de basse.
const BREATH: f32 = 2.2;

pub struct Sound {
    /// Position de la membrane : 0 au repos, 1 tout en haut.
    pub cone: f32,
    /// Forme du son, le long de la tranche du haut-parleur.
    pub line: [f32; LINE],
    pub line_peak: f32,
    /// Force des fréquences, des graves aux aigus.
    pub rays: [f32; RAYS],
    /// Âge de chaque cercle sur le sol, en secondes.
    pub waves: Vec<f32>,
    /// Basses les plus fortes entendues récemment : s'adapte à chaque titre.
    peak: f32,
    /// Temps écoulé depuis le début du souffle en cours, et sa force.
    breath: (f32, f32),
    /// Derniers instants du souffle, le plus récent d'abord.
    swell: [f32; PAST],
    /// Temps pas encore versé dans `swell`.
    rest: f32,
    since_kick: f32,
    written: usize,
    /// Temps passé sans nouvel échantillon.
    silent: f32,
}

impl Default for Sound {
    fn default() -> Self {
        Self {
            cone: 0.0,
            line: [0.0; LINE],
            line_peak: 0.1,
            rays: [0.0; RAYS],
            waves: Vec::new(),
            peak: 0.05,
            breath: (BREATH, 0.0),
            swell: [0.0; PAST],
            rest: 0.0,
            since_kick: 1.0,
            written: 0,
            silent: 1.0,
        }
    }
}

impl Sound {
    /// Avance de `dt` secondes.
    pub fn update(&mut self, scope: &Scope, playing: bool, dt: f32) {
        let written = scope.written();
        self.silent = if written == self.written { self.silent + dt } else { 0.0 };
        self.written = written;
        let heard = playing && self.silent < 0.15;

        let (mut force, mut shake) = (0.0, 0.0);
        let mut line = [0.0; LINE];
        let mut rays = [0.0; RAYS];
        if heard {
            let mut all = [0.0; LEN];
            scope.read(&mut all);
            let rate = scope.rate();
            let recent = &all[LEN - LINE * 22..];
            for (i, v) in line.iter_mut().enumerate() {
                *v = recent[i * 22..i * 22 + 12].iter().sum::<f32>() / 12.0;
            }
            for (i, v) in rays.iter_mut().enumerate() {
                *v = tone(&all[LEN / 2..], rate, 90.0 * 1.4_f32.powi(i as i32)).powi(2);
            }
            low_pass(&mut all, rate);
            low_pass(&mut all, rate);
            // Force des basses sur les 20 dernières millisecondes environ.
            let bass = &all[LEN - 1024..];
            let rms = (bass.iter().map(|v| v * v).sum::<f32>() / 1024.0).sqrt();
            self.peak = (self.peak * (1.0 - 0.09 * dt)).max(rms).max(0.01);
            force = (rms / self.peak).min(1.0).powf(1.5);
            // Un peu de l'onde elle-même, pour le tremblement.
            shake = (bass[1023] / self.peak / 1.5).clamp(-1.0, 1.0);
        }

        let (goal, before) = (force * 0.85 + shake * 0.2, self.cone);
        self.cone += (goal - self.cone) * ease(if goal > self.cone { 0.75 } else { 0.28 }, dt);
        self.since_kick += dt;
        self.waves.iter_mut().for_each(|age| *age += dt);
        self.waves.retain(|age| *age < WAVE);
        if self.cone - before > 0.16 && self.cone > 0.5 && self.since_kick > 0.22 {
            self.since_kick = 0.0;
            self.waves.push(0.0);
        }
        // Un souffle part sur un temps fort, une fois le précédent fini. Sans
        // temps fort, les basses d'un titre calme finissent par en lancer un.
        let late = self.breath.0 - BREATH;
        if late >= 0.0 && (self.since_kick == 0.0 || (late > 1.0 && force > 0.15)) {
            self.breath = (0.0, 0.6 + 0.4 * force);
        }
        self.rest += dt * 60.0;
        while self.rest >= 1.0 {
            self.rest -= 1.0;
            self.breath.0 += 1.0 / 60.0;
            let (age, strength) = self.breath;
            self.swell.copy_within(..PAST - 1, 1);
            self.swell[0] = strength * (PI * (age / BREATH).min(1.0)).sin().max(0.0).powi(2);
        }
        let k = ease(0.45, dt);
        for (v, to) in self.line.iter_mut().zip(line) {
            *v += (to - *v) * k;
        }
        let loud = self.line.iter().fold(0.04_f32, |m, v| m.max(v.abs()));
        self.line_peak = (self.line_peak * (1.0 - 0.24 * dt)).max(loud);
        for (v, to) in self.rays.iter_mut().zip(rays) {
            *v += (to - *v) * ease(if to > *v { 0.6 } else { 0.15 }, dt);
        }
    }

    /// Amplifie la ligne : un titre doux reste visible, un fort ne déborde pas.
    pub fn gain(&self) -> f32 {
        (0.35 + 0.65 * (self.line_peak * 4.0).min(1.0)) / self.line_peak
    }

    /// Souffle du halo il y a `ago` secondes, de 0 à 1.
    pub fn swell(&self, ago: f32) -> f32 {
        // `swell[0]` a déjà `rest` : on recule d'autant de moins.
        let i = (ago * 60.0 - self.rest).clamp(0.0, (PAST - 1) as f32);
        let (a, b) = (i as usize, (i as usize + 1).min(PAST - 1));
        egui::lerp(self.swell[a]..=self.swell[b], i.fract())
    }

    /// Plus rien ne bouge : inutile de redessiner.
    pub fn at_rest(&self) -> bool {
        self.cone.abs() < 0.004
            && self.waves.is_empty()
            && self.rays.iter().chain(&self.line).chain(&self.swell).all(|v| v.abs() < 0.004)
    }
}

/// Part du chemin parcourue en `dt` secondes, pour `k` en 1/60 s : même
/// mouvement quel que soit le nombre d'images par seconde.
fn ease(k: f32, dt: f32) -> f32 {
    1.0 - (1.0 - k).powf(dt * 60.0)
}

/// Garde les basses (filtre du second ordre, coupure à 110 Hz).
fn low_pass(samples: &mut [f32], rate: f32) {
    let (sin, cos) = (TAU * 110.0 / rate).sin_cos();
    let alpha = sin / SQRT_2;
    let a0 = 1.0 + alpha;
    let (b, a1, a2) = ((1.0 - cos) / 2.0 / a0, -2.0 * cos / a0, (1.0 - alpha) / a0);
    let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
    for v in samples {
        let x = *v;
        let y = b * (x + 2.0 * x1 + x2) - a1 * y1 - a2 * y2;
        (x2, x1, y2, y1) = (x1, x, y1, y);
        *v = y;
    }
}

/// Force de la fréquence `hz` dans `samples`, de 0 à 1 (algorithme de Goertzel).
fn tone(samples: &[f32], rate: f32, hz: f32) -> f32 {
    let k = 2.0 * (TAU * hz / rate).cos();
    let (mut s1, mut s2) = (0.0_f32, 0.0_f32);
    let n = samples.len() as f32;
    for (i, v) in samples.iter().enumerate() {
        // Fenêtre en triangle : évite les fuites d'une fréquence sur l'autre.
        let w = 1.0 - (2.0 * i as f32 / n - 1.0).abs();
        (s2, s1) = (s1, v * w + k * s1 - s2);
    }
    let level = (s1 * s1 + s2 * s2 - k * s1 * s2).max(0.0).sqrt() * 4.0 / n;
    // De -62 à -6 décibels.
    ((20.0 * level.max(1e-6).log10() + 62.0) / 56.0).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(hz: f32, amp: f32) -> [f32; LEN] {
        std::array::from_fn(|i| (i as f32 / 44_100.0 * hz * TAU).sin() * amp)
    }

    #[test]
    fn low_pass_keeps_only_the_bass() {
        let level = |hz| {
            let mut s = sine(hz, 1.0);
            low_pass(&mut s, 44_100.0);
            let end = &s[LEN / 2..];
            (end.iter().map(|v| v * v).sum::<f32>() / end.len() as f32).sqrt()
        };
        assert!(level(50.0) > 0.6);
        assert!(level(1000.0) < 0.02);
    }

    #[test]
    fn tone_finds_the_right_frequency() {
        let s = sine(440.0, 0.5);
        assert!(tone(&s, 44_100.0, 440.0) > 0.8);
        assert!(tone(&s, 44_100.0, 3000.0) < 0.3);
    }

    #[test]
    fn ease_does_not_depend_on_frame_rate() {
        let twice = 1.0 - (1.0 - ease(0.28, 1.0 / 60.0)).powi(2);
        assert!((twice - ease(0.28, 1.0 / 30.0)).abs() < 1e-5);
    }

    #[test]
    fn swell_travels_back_in_time() {
        let mut sound = Sound::default();
        sound.swell[0] = 1.0;
        for _ in 0..12 {
            sound.update(&Scope::default(), false, 1.0 / 60.0);
        }
        // Le coup d'il y a 0,2 s est maintenant plus loin du centre.
        assert!(sound.swell(0.2) > 0.9, "{}", sound.swell(0.2));
        assert!(sound.swell(0.0) < 0.4);
    }

    #[test]
    fn swell_is_smooth_at_any_frame_rate() {
        // Images irrégulières, qui ne tombent pas sur les 1/60 s de `swell`.
        let mut sound = Sound { breath: (0.0, 1.0), ..Sound::default() };
        let mut time = 0.0;
        for i in 0..150 {
            let dt = if i % 3 == 0 { 1.0 / 90.0 } else { 1.0 / 144.0 };
            sound.update(&Scope::default(), false, dt);
            time += dt;
            let ago = 0.3;
            if time > ago + 0.05 {
                let real = (PI * (time - ago) / BREATH).sin().powi(2);
                assert!((sound.swell(ago) - real).abs() < 0.002, "{} au lieu de {real}", sound.swell(ago));
            }
        }
    }

    #[test]
    fn membrane_rests_when_the_sound_stops() {
        let mut sound = Sound { cone: 1.0, waves: vec![0.0], ..Sound::default() };
        for _ in 0..240 {
            sound.update(&Scope::default(), false, 1.0 / 60.0);
        }
        assert!(sound.at_rest());
    }
}
