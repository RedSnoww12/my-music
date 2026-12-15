//! Écoute du son joué, pour l'hologramme de « En lecture » : le thread audio
//! recopie les derniers échantillons, l'interface les analyse quand elle
//! dessine. Personne n'attend : ni verrou, ni allocation côté audio. Quand
//! l'hologramme n'est pas affiché, il ne reste qu'un test par échantillon.

use rodio::{ChannelCount, Sample, SampleRate, Source};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::Relaxed};
use std::time::Duration;

/// Échantillons gardés : environ 90 ms à 44,1 kHz.
pub const LEN: usize = 4096;

/// Derniers échantillons joués (voies mélangées, avant le volume).
pub struct Scope {
    on: AtomicBool,
    rate: AtomicU32,
    /// Nombre d'échantillons écrits depuis le début.
    written: AtomicUsize,
    ring: Box<[AtomicU32]>,
}

impl Default for Scope {
    fn default() -> Self {
        Self {
            on: AtomicBool::new(false),
            rate: AtomicU32::new(44_100),
            written: AtomicUsize::new(0),
            ring: (0..LEN).map(|_| AtomicU32::new(0)).collect(),
        }
    }
}

impl Scope {
    /// N'écoute que pendant que l'hologramme est à l'écran.
    pub fn listen(&self, on: bool) {
        self.on.store(on, Relaxed);
    }

    /// Nombre d'échantillons reçus : n'avance plus quand le son s'arrête.
    pub fn written(&self) -> usize {
        self.written.load(Relaxed)
    }

    pub fn rate(&self) -> f32 {
        self.rate.load(Relaxed) as f32
    }

    /// Copie les échantillons dans `out`, du plus ancien au plus récent. Un
    /// échantillon écrit pendant la copie peut être en avance : c'est sans
    /// effet visible.
    pub fn read(&self, out: &mut [f32; LEN]) {
        let start = self.written();
        for (i, v) in out.iter_mut().enumerate() {
            *v = f32::from_bits(self.ring[start.wrapping_add(i) % LEN].load(Relaxed));
        }
    }

    fn push(&self, v: f32) {
        // Un seul titre joue à la fois : il n'y a qu'un thread qui écrit.
        let at = self.written.load(Relaxed);
        self.ring[at % LEN].store(v.to_bits(), Relaxed);
        self.written.store(at.wrapping_add(1), Relaxed);
    }
}

/// Source audio qui passe par [`Scope`] sans changer le son.
pub struct Tap<S> {
    inner: S,
    scope: Arc<Scope>,
    sum: f32,
    /// Voies déjà additionnées pour l'instant en cours.
    seen: u16,
}

impl<S: Source> Tap<S> {
    pub fn new(inner: S, scope: Arc<Scope>) -> Self {
        scope.rate.store(inner.sample_rate().get(), Relaxed);
        Self { inner, scope, sum: 0.0, seen: 0 }
    }
}

impl<S: Source> Iterator for Tap<S> {
    type Item = Sample;

    #[inline]
    fn next(&mut self) -> Option<Sample> {
        let v = self.inner.next()?;
        if self.scope.on.load(Relaxed) {
            self.sum += v;
            self.seen += 1;
            let channels = self.inner.channels().get();
            if self.seen >= channels {
                self.scope.push(self.sum / f32::from(channels));
                self.sum = 0.0;
                self.seen = 0;
            }
        }
        Some(v)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }
}

impl<S: Source> Source for Tap<S> {
    fn current_span_len(&self) -> Option<usize> {
        self.inner.current_span_len()
    }
    fn channels(&self) -> ChannelCount {
        self.inner.channels()
    }
    fn sample_rate(&self) -> SampleRate {
        self.inner.sample_rate()
    }
    fn total_duration(&self) -> Option<Duration> {
        self.inner.total_duration()
    }
    fn try_seek(&mut self, pos: Duration) -> Result<(), rodio::source::SeekError> {
        self.inner.try_seek(pos)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rodio::buffer::SamplesBuffer;
    use std::num::NonZero;

    fn stereo(samples: Vec<f32>) -> SamplesBuffer {
        SamplesBuffer::new(NonZero::new(2).unwrap(), NonZero::new(48_000).unwrap(), samples)
    }

    #[test]
    fn tap_keeps_the_sound_and_mixes_channels() {
        let scope = Arc::new(Scope::default());
        scope.listen(true);
        let input = vec![1.0, 0.0, 0.5, 0.5, -1.0, 0.0];
        let out: Vec<f32> = Tap::new(stereo(input.clone()), scope.clone()).collect();
        assert_eq!(out, input);
        assert_eq!((scope.written(), scope.rate()), (3, 48_000.0));
        let mut got = [0.0; LEN];
        scope.read(&mut got);
        assert_eq!(got[LEN - 3..], [0.5, 0.5, -0.5]);
    }

    #[test]
    fn tap_records_nothing_when_nobody_listens() {
        let scope = Arc::new(Scope::default());
        assert_eq!(Tap::new(stereo(vec![1.0; 10]), scope.clone()).count(), 10);
        assert_eq!(scope.written(), 0);
    }
}
