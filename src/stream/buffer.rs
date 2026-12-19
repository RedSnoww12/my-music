//! Audio d'un titre, lisible pendant son téléchargement.
//!
//! Le décodeur tourne dans le thread de la sortie audio, qui ne doit jamais
//! attendre le réseau. Le lecteur surveille donc l'avance du téléchargement
//! ([`AudioBuffer::ahead`]) et met la sortie en pause avant d'en manquer ;
//! l'attente dans [`AudioReader`] n'est qu'un dernier recours.

use rodio::decoder::DecoderError;
use std::io::{self, Read, Seek, SeekFrom};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock};
use std::time::Duration;

/// Avance à avoir pour commencer à jouer, ou reprendre après une coupure :
/// environ 4 s en qualité haute.
pub const START_AHEAD: u64 = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Progress {
    Receiving,
    Complete,
    /// Téléchargement abandonné ou échoué : la suite n'arrivera pas.
    Interrupted,
}

struct State {
    data: Vec<u8>,
    progress: Progress,
}

pub struct AudioBuffer {
    state: Mutex<State>,
    changed: Condvar,
    /// Présent dès que le titre peut être joué sans attendre la fin.
    index: OnceLock<SegmentIndex>,
}

impl AudioBuffer {
    fn new(data: Vec<u8>, progress: Progress) -> Self {
        Self { state: Mutex::new(State { data, progress }), changed: Condvar::new(), index: OnceLock::new() }
    }

    #[cfg(test)]
    pub fn complete(data: Vec<u8>) -> Arc<Self> {
        Arc::new(Self::new(data, Progress::Complete))
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub fn len(&self) -> u64 {
        self.state().data.len() as u64
    }

    pub fn is_complete(&self) -> bool {
        self.state().progress == Progress::Complete
    }

    /// Ajoute des octets reçus. Vrai une seule fois : quand le titre devient
    /// jouable avant la fin.
    pub fn push(&self, bytes: &[u8]) -> bool {
        let mut state = self.state();
        state.data.extend_from_slice(bytes);
        self.changed.notify_all();
        if self.index.get().is_some() || (state.data.len() as u64) < START_AHEAD {
            return false;
        }
        SegmentIndex::parse(&state.data).is_some_and(|index| self.index.set(index).is_ok())
    }

    fn end(&self, progress: Progress) {
        let mut state = self.state();
        if state.progress == Progress::Receiving {
            state.data.shrink_to_fit();
            state.progress = progress;
        }
        self.changed.notify_all();
    }

    /// La partie du titre jouée à `pos` est-elle reçue ?
    pub fn covers(&self, pos: Duration) -> bool {
        self.is_complete() || self.index.get().is_some_and(|index| index.bytes_until(pos) <= self.len())
    }

    /// Octets reçus que le décodeur n'a pas encore pris, ou `None` quand tout
    /// est reçu : il ne manquera plus rien.
    pub fn ahead(&self, read: &AtomicU64) -> Option<u64> {
        let state = self.state();
        (state.progress != Progress::Complete)
            .then(|| (state.data.len() as u64).saturating_sub(read.load(Relaxed)))
    }
}

/// Côté téléchargement. Le détruire sans appeler [`AudioWriter::finish`]
/// (échec, annulation) marque l'audio comme interrompu.
pub struct AudioWriter(Arc<AudioBuffer>);

impl AudioWriter {
    pub fn new() -> Self {
        Self(Arc::new(AudioBuffer::new(Vec::new(), Progress::Receiving)))
    }

    pub fn audio(&self) -> Arc<AudioBuffer> {
        self.0.clone()
    }

    pub fn finish(self) -> Arc<AudioBuffer> {
        self.0.end(Progress::Complete);
        self.audio()
    }
}

impl Drop for AudioWriter {
    fn drop(&mut self) {
        self.0.end(Progress::Interrupted);
    }
}

pub type Decoder = rodio::Decoder<AudioReader>;

/// Ouvre un décodeur au début de `audio`.
///
/// Sur un audio incomplet, il ne sait qu'avancer : symphonia ne revient en
/// arrière que s'il peut parcourir tout le fichier à l'ouverture. Le compteur
/// rendu (octets lus) n'est présent que dans ce cas.
pub fn open(audio: &Arc<AudioBuffer>) -> Result<(Decoder, Option<Arc<AtomicU64>>), DecoderError> {
    let read = Arc::new(AtomicU64::new(0));
    let reader = AudioReader { audio: audio.clone(), read: read.clone() };
    let builder = rodio::Decoder::builder().with_data(reader);
    if audio.is_complete() {
        Ok((builder.with_byte_len(audio.len()).build()?, None))
    } else {
        Ok((builder.build()?, Some(read)))
    }
}

pub struct AudioReader {
    audio: Arc<AudioBuffer>,
    read: Arc<AtomicU64>,
}

impl Read for AudioReader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let pos = self.read.load(Relaxed);
        let at = usize::try_from(pos).map_err(io::Error::other)?;
        let mut state = self.audio.state();
        while state.data.len() <= at && state.progress == Progress::Receiving {
            state = self.audio.changed.wait(state).unwrap_or_else(|p| p.into_inner());
        }
        let rest = state.data.get(at..).unwrap_or_default();
        let n = rest.len().min(buf.len());
        buf[..n].copy_from_slice(&rest[..n]);
        self.read.store(pos + n as u64, Relaxed);
        Ok(n)
    }
}

impl Seek for AudioReader {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let pos = match to {
            SeekFrom::Start(pos) => Some(pos),
            SeekFrom::Current(delta) => self.read.load(Relaxed).checked_add_signed(delta),
            SeekFrom::End(delta) if self.audio.is_complete() => self.audio.len().checked_add_signed(delta),
            SeekFrom::End(_) => return Err(io::ErrorKind::Unsupported.into()),
        };
        let pos = pos.ok_or(io::ErrorKind::InvalidInput)?;
        self.read.store(pos, Relaxed);
        Ok(pos)
    }
}

/// Table `sidx` d'un MP4 fragmenté, placée avant le son dans les flux de
/// YouTube : où finit chaque segment, en octets et en temps.
struct SegmentIndex(Vec<Segment>);

struct Segment {
    end_byte: u64,
    end: Duration,
}

impl SegmentIndex {
    /// `None` si `data` n'est pas un MP4 fragmenté qui commence par ses tables.
    fn parse(data: &[u8]) -> Option<Self> {
        let (mut at, mut has_moov) = (0, false);
        loop {
            let size = usize::try_from(be_u32(data, at)?).ok().filter(|size| *size >= 8)?;
            let end = at.checked_add(size)?;
            match data.get(at + 4..at + 8)? {
                b"sidx" if has_moov => return Self::parse_sidx(data.get(at + 8..end)?, end as u64),
                b"moof" | b"mdat" => return None,
                name => has_moov |= name == b"moov",
            }
            at = end;
        }
    }

    /// `anchor` : fin de la boîte, d'où sont comptés les segments.
    fn parse_sidx(body: &[u8], anchor: u64) -> Option<Self> {
        let timescale = be_u32(body, 8).filter(|t| *t > 0)?;
        let (first_offset, refs_at) = match body.first()? {
            0 => (u64::from(be_u32(body, 16)?), 20),
            _ => (u64::from(be_u32(body, 20)?) << 32 | u64::from(be_u32(body, 24)?), 28),
        };
        let count = usize::from(u16::from_be_bytes(body.get(refs_at + 2..refs_at + 4)?.try_into().ok()?));
        let (mut byte, mut ticks) = (anchor.checked_add(first_offset)?, 0);
        let mut segments = Vec::with_capacity(count);
        for i in 0..count {
            let at = refs_at + 4 + i * 12;
            let size = be_u32(body, at)?;
            // Bit de poids fort : renvoi vers un autre `sidx`, jamais vu ici.
            if size >> 31 != 0 {
                return None;
            }
            byte = byte.checked_add(u64::from(size))?;
            ticks += u64::from(be_u32(body, at + 4)?);
            let end = Duration::from_secs_f64(ticks as f64 / f64::from(timescale));
            segments.push(Segment { end_byte: byte, end });
        }
        (!segments.is_empty()).then_some(Self(segments))
    }

    /// Octets à avoir reçus pour jouer à `pos`.
    fn bytes_until(&self, pos: Duration) -> u64 {
        let segment = self.0.iter().find(|s| pos < s.end).or(self.0.last());
        segment.map_or(u64::MAX, |s| s.end_byte)
    }
}

fn be_u32(data: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(data.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

/// MP4 fragmenté comme ceux de YouTube, pour les tests : du silence AAC.
#[cfg(test)]
pub mod sample {
    const RATE: u32 = 44_100;
    const FRAME: u32 = 1024;
    /// Taille d'une trame AAC à 128 kbit/s.
    const FRAME_BYTES: usize = 372;
    const FRAMES_PER_SEGMENT: u32 = 430;
    pub const SEGMENTS: u32 = 4;
    /// Durée d'un segment : un peu moins de 10 s.
    pub const SEGMENT_SECS: f64 = (FRAMES_PER_SEGMENT * FRAME) as f64 / RATE as f64;

    fn boxed(name: &[u8; 4], parts: &[&[u8]]) -> Vec<u8> {
        let body = parts.concat();
        [&(body.len() as u32 + 8).to_be_bytes()[..], name, &body].concat()
    }

    fn words(words: &[u32]) -> Vec<u8> {
        words.iter().flat_map(|w| w.to_be_bytes()).collect()
    }

    fn moov() -> Vec<u8> {
        let matrix = [0x1_0000, 0, 0, 0, 0x1_0000, 0, 0, 0, 0x4000_0000];
        let mvhd = [&[0, 0, 0, RATE, 0, 0x1_0000, 0x0100_0000, 0, 0][..], &matrix, &[0; 6], &[2]].concat();
        let tkhd = [&[7, 0, 0, 1, 0, 0, 0, 0, 0, 0x0100_0000][..], &matrix, &[0, 0]].concat();
        // AudioSpecificConfig : AAC-LC, 44,1 kHz, stéréo.
        let esds = [
            0, 0, 0, 0, 3, 25, 0, 0, 0, 4, 17, 0x40, 0x15, 0, 0, 0, 0, 1, 0xF4, 0, 0, 1, 0xF4, 0, 5, 2, 0x12,
            0x10, 6, 1, 2,
        ];
        let entry = words(&[0, 1, 0, 0, 0x0002_0010, 0, RATE << 16]);
        let mp4a = boxed(b"mp4a", &[&entry, &boxed(b"esds", &[&esds])]);
        let stbl = boxed(
            b"stbl",
            &[
                &boxed(b"stsd", &[&words(&[0, 1]), &mp4a]),
                &boxed(b"stts", &[&words(&[0, 0])]),
                &boxed(b"stsc", &[&words(&[0, 0])]),
                &boxed(b"stsz", &[&words(&[0, 0, 0])]),
                &boxed(b"stco", &[&words(&[0, 0])]),
            ],
        );
        let dref = boxed(b"dref", &[&words(&[0, 1]), &boxed(b"url ", &[&words(&[1])])]);
        let minf = boxed(b"minf", &[&boxed(b"smhd", &[&[0; 8]]), &boxed(b"dinf", &[&dref]), &stbl]);
        let hdlr = boxed(b"hdlr", &[&words(&[0, 0]), b"soun", &[0; 13]]);
        let mdhd = boxed(b"mdhd", &[&words(&[0, 0, 0, RATE, 0, 0x55C4_0000])]);
        let mdia = boxed(b"mdia", &[&mdhd, &hdlr, &minf]);
        let trak = boxed(b"trak", &[&boxed(b"tkhd", &[&words(&tkhd)]), &mdia]);
        let mvex = boxed(b"mvex", &[&boxed(b"trex", &[&words(&[0, 1, 1, FRAME, 0, 0])])]);
        boxed(b"moov", &[&boxed(b"mvhd", &[&words(&mvhd)]), &trak, &mvex])
    }

    fn segment(i: u32) -> Vec<u8> {
        let moof = |data_offset: u32| {
            let sizes = [FRAME_BYTES as u32; FRAMES_PER_SEGMENT as usize];
            let trun = [&[0x201, FRAMES_PER_SEGMENT, data_offset][..], &sizes].concat();
            let traf = boxed(
                b"traf",
                &[
                    &boxed(b"tfhd", &[&words(&[0x2_0000, 1])]),
                    &boxed(b"tfdt", &[&words(&[0, i * FRAMES_PER_SEGMENT * FRAME])]),
                    &boxed(b"trun", &[&words(&trun)]),
                ],
            );
            boxed(b"moof", &[&boxed(b"mfhd", &[&words(&[0, i + 1])]), &traf])
        };
        // Trame stéréo muette, complétée par des zéros que le décodeur ignore.
        let mut frame = vec![0x21, 0x10, 0x04, 0x60, 0x8C, 0x1C];
        frame.resize(FRAME_BYTES, 0);
        let moof = moof(moof(0).len() as u32 + 8);
        [moof, boxed(b"mdat", &[&frame.repeat(FRAMES_PER_SEGMENT as usize)])].concat()
    }

    /// Fichier complet, et la fin de chacun de ses segments en octets.
    pub fn file() -> (Vec<u8>, Vec<usize>) {
        let segments: Vec<Vec<u8>> = (0..SEGMENTS).map(segment).collect();
        let mut sidx = words(&[0, 1, RATE, 0, 0, SEGMENTS]);
        for s in &segments {
            sidx.extend(words(&[s.len() as u32, FRAMES_PER_SEGMENT * FRAME, 0x9000_0000]));
        }
        let ftyp = boxed(b"ftyp", &[b"dash\0\0\0\0iso6mp41"]);
        let mut data = [ftyp, moov(), boxed(b"sidx", &[&sidx])].concat();
        let mut ends = Vec::new();
        for s in segments {
            data.extend(s);
            ends.push(data.len());
        }
        (data, ends)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rodio::Source;

    fn secs(segments: f64) -> Duration {
        Duration::from_secs_f64(segments * sample::SEGMENT_SECS)
    }

    #[test]
    fn playable_once_enough_is_received() {
        let (data, _) = sample::file();
        let writer = AudioWriter::new();
        let audio = writer.audio();
        let start = START_AHEAD as usize;
        assert!(!audio.push(&data[..start - 1]));
        assert!(audio.push(&data[start - 1..start]));
        assert!(!audio.push(&data[start..]), "signalé une seule fois");
    }

    #[test]
    fn unknown_layouts_wait_for_the_end() {
        let junk = AudioWriter::new();
        assert!(!junk.audio().push(&vec![0; 2 * START_AHEAD as usize]));
        assert!(!junk.audio().covers(Duration::ZERO));
        // `sidx` absent : le son suit directement `moov`.
        let (data, _) = sample::file();
        let at = data.windows(4).position(|w| w == b"sidx").unwrap();
        let mut renamed = data.clone();
        renamed[at..at + 4].copy_from_slice(b"free");
        assert!(SegmentIndex::parse(&renamed).is_none());
        for cut in 0..at + 60 {
            assert!(SegmentIndex::parse(&data[..cut]).is_none(), "coupé à {cut}");
        }
    }

    #[test]
    fn covers_follows_the_received_segments() {
        let (data, ends) = sample::file();
        let writer = AudioWriter::new();
        let audio = writer.audio();
        audio.push(&data[..ends[1] - 1]);
        assert!(audio.covers(secs(0.5)) && !audio.covers(secs(1.5)));
        audio.push(&data[ends[1] - 1..ends[1]]);
        assert!(audio.covers(secs(1.5)) && !audio.covers(secs(2.5)));
        assert!(!audio.covers(secs(99.0)));
        writer.finish();
        assert!(audio.covers(secs(99.0)));
    }

    #[test]
    fn partial_audio_gives_the_same_sound_as_the_full_file() {
        let (data, ends) = sample::file();
        let (full, forward_only) = open(&AudioBuffer::complete(data.clone())).unwrap();
        assert!(forward_only.is_none());
        let expected = full.count();
        assert!(expected as f64 > 1.9 * 44_100.0 * f64::from(sample::SEGMENTS) * sample::SEGMENT_SECS);

        let writer = AudioWriter::new();
        let audio = writer.audio();
        audio.push(&data[..ends[0]]);
        let (partial, read) = open(&audio).unwrap();
        assert!(audio.ahead(&read.unwrap()).unwrap() > 0);
        let rest = data[ends[0]..].to_vec();
        let feed = std::thread::spawn(move || {
            for chunk in rest.chunks(10_000) {
                writer.audio().push(chunk);
                std::thread::yield_now();
            }
            writer.finish();
        });
        assert_eq!(partial.count(), expected);
        feed.join().unwrap();
    }

    #[test]
    fn partial_audio_seeks_forward_inside_what_is_received() {
        let (data, ends) = sample::file();
        let writer = AudioWriter::new();
        let audio = writer.audio();
        audio.push(&data[..ends[2]]);
        let (mut decoder, _) = open(&audio).unwrap();
        decoder.try_seek(secs(2.5)).unwrap();
        // Interrompu : le décodeur s'arrête au bout de ce qui est reçu.
        drop(writer);
        let left = decoder.count() as f64 / 2.0 / 44_100.0;
        assert!((left - 0.5 * sample::SEGMENT_SECS).abs() < 0.1, "reste {left} s");
    }

    #[test]
    fn an_abandoned_download_releases_the_reader() {
        let writer = AudioWriter::new();
        let mut reader = AudioReader { audio: writer.audio(), read: Arc::default() };
        let wait = std::thread::spawn(move || reader.read(&mut [0; 8]).unwrap());
        drop(writer);
        assert_eq!(wait.join().unwrap(), 0);
    }
}
