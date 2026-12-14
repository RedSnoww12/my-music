//! Minuterie de sommeil : met la lecture en pause après une durée choisie
//! ou à la fin du titre en cours. À l'échéance d'une durée, le volume baisse
//! progressivement pendant [`FADE`] avant la pause, pour ne pas couper net.
//!
//! La logique ne lit jamais l'horloge elle-même : l'instant courant est passé
//! en argument, ce qui la rend testable sans attendre.

use std::time::{Duration, Instant};

/// Durée du fondu de volume avant la pause.
pub const FADE: Duration = Duration::from_secs(6);

/// Durées proposées dans le menu, en minutes.
pub const PRESETS_MIN: [u64; 4] = [15, 30, 45, 60];

/// Échéance demandée par l'utilisateur.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SleepMode {
    /// Pause après cette durée.
    After(Duration),
    /// Pause quand le titre en cours se termine.
    EndOfTrack,
}

/// État publié pour l'interface.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SleepStatus {
    /// Temps restant avant la pause (`None` : fin du titre de durée inconnue).
    pub remaining: Option<Duration>,
    /// La minuterie attend la fin du titre en cours.
    pub end_of_track: bool,
    /// Le fondu de volume est en cours.
    pub fading: bool,
}

/// Ce que le lecteur doit faire après un pas de la minuterie.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SleepStep {
    /// Rien à changer.
    Wait,
    /// Appliquer ce facteur (0 à 1) au volume réglé.
    Fade(f32),
    /// Mettre en pause et rétablir le volume : la minuterie est terminée.
    Pause,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Kind {
    #[default]
    Off,
    Until(Instant),
    EndOfTrack,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SleepTimer {
    kind: Kind,
}

impl SleepTimer {
    /// Arme la minuterie (remplace la précédente) ou l'annule avec `None`.
    pub fn set(&mut self, mode: Option<SleepMode>, now: Instant) {
        self.kind = match mode {
            None => Kind::Off,
            Some(SleepMode::After(d)) => Kind::Until(now + d),
            Some(SleepMode::EndOfTrack) => Kind::EndOfTrack,
        };
    }

    pub fn is_active(&self) -> bool {
        self.kind != Kind::Off
    }

    /// Le fondu a commencé (échéance passée, pause pas encore faite).
    pub fn is_fading(&self, now: Instant) -> bool {
        matches!(self.kind, Kind::Until(deadline) if now >= deadline)
    }

    /// Avance la minuterie à `now`. Si la lecture est déjà en pause à
    /// l'échéance, inutile de faire un fondu : on termine aussitôt.
    pub fn step(&mut self, now: Instant, playing: bool) -> SleepStep {
        let Kind::Until(deadline) = self.kind else {
            return SleepStep::Wait;
        };
        if now < deadline {
            return SleepStep::Wait;
        }
        let elapsed = now - deadline;
        if !playing || elapsed >= FADE {
            self.kind = Kind::Off;
            return SleepStep::Pause;
        }
        SleepStep::Fade(1.0 - elapsed.as_secs_f32() / FADE.as_secs_f32())
    }

    /// Le titre en cours vient de se terminer seul : `true` si la lecture
    /// doit s'arrêter là (la minuterie est alors terminée).
    pub fn take_end_of_track(&mut self) -> bool {
        let end = self.kind == Kind::EndOfTrack;
        if end {
            self.kind = Kind::Off;
        }
        end
    }

    /// État pour l'interface ; `track_left` : temps restant du titre en cours.
    pub fn status(&self, now: Instant, track_left: Option<Duration>) -> Option<SleepStatus> {
        match self.kind {
            Kind::Off => None,
            Kind::Until(deadline) => Some(SleepStatus {
                remaining: Some(deadline.saturating_duration_since(now)),
                end_of_track: false,
                fading: now >= deadline,
            }),
            Kind::EndOfTrack => {
                Some(SleepStatus { remaining: track_left, end_of_track: true, fading: false })
            }
        }
    }
}

/// Temps restant au format court : « 14:05 », ou « 1:02:00 » au-delà d'une heure.
/// Arrondi à la seconde supérieure, pour n'afficher « 0:00 » qu'à l'échéance.
pub fn format_remaining(d: Duration) -> String {
    let secs = d.as_secs() + u64::from(d.subsec_nanos() > 0);
    let (h, m, s) = (secs / 3600, secs / 60 % 60, secs % 60);
    if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m}:{s:02}") }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: Duration = Duration::from_secs(60);

    fn armed(mode: SleepMode) -> (SleepTimer, Instant) {
        let now = Instant::now();
        let mut timer = SleepTimer::default();
        timer.set(Some(mode), now);
        (timer, now)
    }

    #[test]
    fn inactive_by_default() {
        let mut timer = SleepTimer::default();
        let now = Instant::now();
        assert!(!timer.is_active());
        assert_eq!(timer.status(now, None), None);
        assert_eq!(timer.step(now + 100 * MIN, true), SleepStep::Wait);
        assert!(!timer.take_end_of_track());
    }

    #[test]
    fn counts_down_until_the_deadline() {
        let (mut timer, t0) = armed(SleepMode::After(15 * MIN));
        let status = timer.status(t0 + 5 * MIN, None).unwrap();
        assert_eq!(status.remaining, Some(10 * MIN));
        assert!(!status.end_of_track && !status.fading);
        assert_eq!(timer.step(t0 + 5 * MIN, true), SleepStep::Wait);
        assert_eq!(timer.step(t0 + 15 * MIN - Duration::from_millis(1), true), SleepStep::Wait);
        assert!(timer.is_active());
    }

    #[test]
    fn fades_then_pauses() {
        let (mut timer, t0) = armed(SleepMode::After(MIN));
        let deadline = t0 + MIN;
        assert_eq!(timer.step(deadline, true), SleepStep::Fade(1.0));
        assert!(timer.is_fading(deadline));
        let SleepStep::Fade(half) = timer.step(deadline + FADE / 2, true) else {
            panic!("fondu attendu");
        };
        assert!((half - 0.5).abs() < 1e-3);
        let status = timer.status(deadline + FADE / 2, None).unwrap();
        assert!(status.fading);
        assert_eq!(status.remaining, Some(Duration::ZERO));
        assert_eq!(timer.step(deadline + FADE, true), SleepStep::Pause);
        assert!(!timer.is_active());
        // Une seule pause : ensuite, plus rien.
        assert_eq!(timer.step(deadline + 2 * FADE, true), SleepStep::Wait);
    }

    #[test]
    fn late_tick_pauses_without_fading() {
        let (mut timer, t0) = armed(SleepMode::After(MIN));
        assert_eq!(timer.step(t0 + 10 * MIN, true), SleepStep::Pause);
    }

    #[test]
    fn already_paused_at_the_deadline_ends_at_once() {
        let (mut timer, t0) = armed(SleepMode::After(MIN));
        assert_eq!(timer.step(t0 + MIN, false), SleepStep::Pause);
        assert!(!timer.is_active());
    }

    #[test]
    fn cancel_and_replace() {
        let (mut timer, t0) = armed(SleepMode::After(MIN));
        timer.set(Some(SleepMode::After(30 * MIN)), t0 + MIN / 2);
        assert_eq!(timer.step(t0 + 2 * MIN, true), SleepStep::Wait);
        assert_eq!(timer.status(t0 + MIN / 2, None).unwrap().remaining, Some(30 * MIN));
        timer.set(None, t0);
        assert!(!timer.is_active());
        assert_eq!(timer.step(t0 + 60 * MIN, true), SleepStep::Wait);
    }

    #[test]
    fn end_of_track_waits_for_the_track() {
        let (mut timer, t0) = armed(SleepMode::EndOfTrack);
        // Le temps ne compte pas : seule la fin du titre déclenche la pause.
        assert_eq!(timer.step(t0 + 600 * MIN, true), SleepStep::Wait);
        let left = Duration::from_secs(42);
        let status = timer.status(t0, Some(left)).unwrap();
        assert_eq!(status, SleepStatus { remaining: Some(left), end_of_track: true, fading: false });
        assert!(timer.take_end_of_track());
        assert!(!timer.is_active());
        assert!(!timer.take_end_of_track());
    }

    #[test]
    fn duration_timer_ignores_track_ends() {
        let (mut timer, _) = armed(SleepMode::After(MIN));
        assert!(!timer.take_end_of_track());
        assert!(timer.is_active());
    }

    #[test]
    fn formats_remaining_time() {
        assert_eq!(format_remaining(Duration::ZERO), "0:00");
        assert_eq!(format_remaining(Duration::from_millis(200)), "0:01");
        assert_eq!(format_remaining(Duration::from_secs(59)), "0:59");
        assert_eq!(format_remaining(15 * MIN), "15:00");
        assert_eq!(format_remaining(Duration::from_secs(14 * 60 + 5) - Duration::from_millis(1)), "14:05");
        assert_eq!(format_remaining(62 * MIN), "1:02:00");
    }
}
