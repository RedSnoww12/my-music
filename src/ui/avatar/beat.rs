//! Suit le tempo du titre à partir des coups de grosse caisse entendus.

use std::f32::consts::TAU;

/// Coups gardés pour estimer le tempo.
const KEPT: usize = 24;
/// Au-delà, un coup ne compte plus, en secondes.
const OLD: f32 = 10.0;

pub struct Beat {
    /// Battements depuis le début : la partie entière compte, le reste est la phase.
    pub count: f32,
    /// Battements par seconde.
    pub rate: f32,
    /// Âge de chaque coup, en secondes.
    kicks: Vec<f32>,
}

impl Default for Beat {
    fn default() -> Self {
        Self { count: 0.0, rate: 1.9, kicks: Vec::new() }
    }
}

impl Beat {
    /// Avance de `dt` secondes ; `kick` : un coup vient d'être entendu.
    pub fn update(&mut self, dt: f32, kick: bool) {
        self.kicks.iter_mut().for_each(|age| *age += dt);
        self.kicks.retain(|age| *age < OLD);
        self.count += dt * self.rate;
        if !kick {
            return;
        }
        if self.kicks.len() == KEPT {
            self.kicks.remove(0);
        }
        self.kicks.push(0.0);
        if self.kicks.len() < 5 {
            return;
        }
        let (mut best, mut rate) = (self.score(self.rate).0 * 1.12, self.rate);
        for bpm in 72..=164 {
            let r = bpm as f32 / 60.0;
            let score = self.score(r).0;
            if score > best {
                (best, rate) = (score, r);
            }
        }
        self.rate = rate;
        // Recale doucement le pas sur le coup.
        let gap = (self.score(rate).1 - self.count).rem_euclid(1.0);
        let gap = if gap > 0.5 { gap - 1.0 } else { gap };
        self.count = (self.count + gap * 0.35).max(0.0);
    }

    /// Oublie le tempo, sans casser le mouvement en cours.
    pub fn forget(&mut self) {
        self.kicks.clear();
        self.rate = Self::default().rate;
    }

    /// Coups entendus ces dernières secondes.
    pub fn heard(&self) -> usize {
        self.kicks.len()
    }

    /// Accord entre les coups et un tempo, et phase actuelle qui va avec.
    fn score(&self, rate: f32) -> (f32, f32) {
        let (mut x, mut y) = (0.0, 0.0);
        for age in &self.kicks {
            let w = 1.0 - age / OLD;
            let (s, c) = (age * rate * TAU).sin_cos();
            (x, y) = (x + c * w, y + s * w);
        }
        // Entre un tempo et son double, on préfère le plus proche de 115.
        let usual = (-(rate / 1.92).log2().powi(2) * 0.9).exp();
        ((x * x + y * y).sqrt() * (0.55 + 0.45 * usual), y.atan2(x) / TAU)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Joue des coups réguliers à 30 images par seconde.
    fn listen(bpm: f32, seconds: f32) -> (Beat, f32) {
        let (mut beat, dt, mut t) = (Beat::default(), 1.0 / 30.0, 0.0_f32);
        while t < seconds {
            let before = (t * bpm / 60.0).floor();
            t += dt;
            beat.update(dt, (t * bpm / 60.0).floor() > before);
        }
        (beat, t * bpm / 60.0)
    }

    #[test]
    fn finds_the_tempo_and_lands_on_the_beat() {
        for bpm in [84.0, 100.0, 120.0, 128.0, 145.0] {
            let (beat, real) = listen(bpm, 20.0);
            assert!((beat.rate * 60.0 - bpm).abs() < 2.5, "{bpm} : {}", beat.rate * 60.0);
            let off = (beat.count - real).rem_euclid(1.0);
            assert!(off.min(1.0 - off) < 0.15, "{bpm} : décalage {off}");
        }
    }

    #[test]
    fn keeps_moving_without_any_kick() {
        let mut beat = Beat::default();
        (0..60).for_each(|_| beat.update(0.05, false));
        assert!(beat.count > 3.0 && beat.heard() == 0);
    }
}
