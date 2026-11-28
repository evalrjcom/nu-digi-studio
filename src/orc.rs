//! Voyetra Digital Orchestrator (`.orc`) audio-pool recovery.
//!
//! An ORC keeps every digital-audio take back to back in one WAVE `data`
//! chunk. Its private `voyl` chunk caches overview peaks: one big-endian
//! `(max, min)` i16 pair per `window` source frames (100 in shipped files).
//! The peak grid restarts on the first frame of each take, and page headers are
//! interleaved with the peaks. Pool peaks therefore reproduce the cache only at
//! the phase (`start % window`) of the take they belong to. A change of phase
//! marks a take boundary, and the take's final partial peak pins it to a frame.
//!
//! No decodable song position for a take has been identified in the format, so
//! each take is placed by aligning its pitch-class profile and onsets with the
//! sequence's MIDI notes. Takes are trimmed views of the pool (`ClipEdit`), so
//! projects keep referencing the original ORC and need no format change.

use crate::song::{Song, Tick};
use crate::wave::{Clip, ClipEdit, Wave};
use std::{
    collections::{HashMap, HashSet},
    ops::Range,
    sync::Arc,
};

const DEFAULT_WINDOW: usize = 100;
/// Near-silent peaks match everywhere, so they cannot identify a phase.
const LOUD: u16 = 256;
/// Probe every fourth peak position per phase; a take still gets ~50 votes a second.
const STRIDE: usize = 4;
/// A phase run needs this many votes to count as a take rather than a chance match.
const MIN_RUN_VOTES: u32 = 20;
/// Alignment grid for chroma matching and the finer onset refinement.
const HOP_MICROS: u64 = 50_000;
const ONSET_MICROS: u64 = 10_000;
/// The best alignment must beat the median shift by this ratio to be trusted.
const CONFIDENCE: f32 = 1.45;
/// Voyetra's default audio-track volume; mapped to unity gain.
const ORC_UNITY_VOLUME: u32 = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Take {
    pub frames: Range<u32>,
    pub start_micros: u64,
    pub aligned: bool,
}

/// Consecutive peaks per lookup key. Clipped or dense audio repeats single
/// peaks often, so four in a row keep chance matches negligible.
const KEY_PEAKS: usize = 4;
const KEY_BYTES: usize = KEY_PEAKS * 4;

struct PeakIndex<'a> {
    pcm: &'a [i16],
    cache: &'a [u8],
    window: usize,
    loud: HashSet<u128>,
    offsets: HashMap<u128, Vec<u32>>,
}

fn audible(peak: [u8; 4]) -> bool {
    i16::from_be_bytes([peak[0], peak[1]]).unsigned_abs() >= LOUD
        || i16::from_be_bytes([peak[2], peak[3]]).unsigned_abs() >= LOUD
}

impl<'a> PeakIndex<'a> {
    fn new(pcm: &'a [i16], cache: &'a [u8], window: usize) -> Self {
        let mut offsets: HashMap<u128, Vec<u32>> = HashMap::with_capacity(cache.len());
        for (offset, bytes) in cache.windows(KEY_BYTES).enumerate() {
            let key = u128::from_be_bytes(bytes.try_into().expect("key-sized window"));
            offsets.entry(key).or_default().push(offset as u32);
        }
        // Clipped or looped audio repeats whole peak runs at every phase. Only a
        // key that occurs once in the cache can identify where a take sits.
        let loud = offsets
            .iter()
            .map(|(&key, at)| (key, at.len()))
            .filter(|&(key, count)| {
                let bytes = key.to_be_bytes();
                let peaks: Vec<[u8; 4]> = bytes
                    .chunks_exact(4)
                    .map(|peak| peak.try_into().expect("4-byte peak"))
                    .collect();
                count == 1
                    && peaks.iter().all(|&peak| audible(peak))
                    && peaks.windows(2).any(|pair| pair[0] != pair[1])
            })
            .map(|(key, _)| key)
            .collect();
        Self {
            pcm,
            cache,
            window,
            loud,
            offsets,
        }
    }

    fn peak(&self, range: Range<usize>) -> [u8; 4] {
        let (high, low) = self.pcm[range]
            .iter()
            .fold((i16::MIN, i16::MAX), |(high, low), &v| {
                (high.max(v), low.min(v))
            });
        let [a, b] = high.to_be_bytes();
        let [c, d] = low.to_be_bytes();
        [a, b, c, d]
    }

    /// Peaks of `KEY_PEAKS - 1` full windows starting at `start`, then the range ending at `end`.
    fn key(&self, start: usize, end: usize) -> u128 {
        let w = self.window;
        let mut bytes = [0; KEY_BYTES];
        for (i, slot) in bytes.chunks_exact_mut(4).enumerate() {
            let from = start + i * w;
            let to = if i + 1 == KEY_PEAKS { end } else { from + w };
            slot.copy_from_slice(&self.peak(from..to));
        }
        u128::from_be_bytes(bytes)
    }

    /// `KEY_PEAKS` consecutive full peaks starting at `start` appear in the cache.
    fn hit(&self, start: usize) -> bool {
        let span = KEY_PEAKS * self.window;
        start + span <= self.pcm.len() && self.loud.contains(&self.key(start, start + span))
    }

    /// The old take's last full peaks followed by its partial final peak ending at `end`.
    fn closes_at(&self, end: usize, old_phase: usize) -> bool {
        let w = self.window;
        let lead = (KEY_PEAKS - 1) * w;
        if end <= old_phase + lead {
            return false;
        }
        let last = old_phase + (end - 1 - old_phase) / w * w;
        if last < lead || last >= end {
            return false;
        }
        // Silence matches anywhere, so the old take's last full peak must be audible.
        if !audible(self.peak(last - w..last)) {
            return false;
        }
        let Some(found) = self.offsets.get(&self.key(last - lead, end)) else {
            return false;
        };
        // Peaks of nearby phases often agree, and a partial window often keeps
        // its full window's extremes, so a match alone is common inside either
        // take. Only the real end is followed in the cache by a header rather
        // than by the next peak of the old grid or of the new one.
        let n = self.pcm.len();
        let continuations: Vec<[u8; 4]> = [end, last + w]
            .into_iter()
            .filter(|&from| from + w <= n)
            .map(|from| self.peak(from..from + w))
            .collect();
        found.iter().any(|&offset| {
            let after = offset as usize + KEY_BYTES;
            self.cache
                .get(after..after + 4)
                .is_none_or(|bytes| continuations.iter().all(|peak| bytes != peak))
        })
    }
}

fn pcm16(wave: &Wave) -> Vec<i16> {
    wave.samples
        .iter()
        .map(|frame| (frame[0] * 32768.0).round().clamp(-32768.0, 32767.0) as i16)
        .collect()
}

/// Returns dominant (phase, first bucket, last bucket, votes) runs across the pool.
fn phase_runs(index: &PeakIndex<'_>, bucket: usize) -> Vec<(usize, usize, usize, u32)> {
    let (n, w) = (index.pcm.len(), index.window);
    let buckets = n.div_ceil(bucket);
    let mut votes = vec![0_u32; buckets * w];
    for phase in 0..w {
        let mut start = phase;
        while start + KEY_PEAKS * w <= n {
            if index.hit(start) {
                votes[start / bucket * w + phase] += 1;
            }
            start += w * STRIDE;
        }
    }
    let mut runs: Vec<(usize, usize, usize, u32)> = Vec::new();
    for (b, row) in votes.chunks_exact(w).enumerate() {
        let Some((phase, &count)) = row
            .iter()
            .enumerate()
            .max_by_key(|&(phase, count)| (*count, std::cmp::Reverse(phase)))
        else {
            continue;
        };
        if count == 0 {
            continue;
        }
        match runs.last_mut() {
            Some(run) if run.0 == phase => {
                run.2 = b;
                run.3 += count;
            }
            _ => runs.push((phase, b, b, count)),
        }
    }
    // Drop chance matches, then merge the neighbours they separated.
    runs.retain(|run| run.3 >= MIN_RUN_VOTES);
    let mut merged: Vec<(usize, usize, usize, u32)> = Vec::with_capacity(runs.len());
    for run in runs {
        match merged.last_mut() {
            Some(last) if last.0 == run.0 => {
                last.2 = run.2;
                last.3 += run.3;
            }
            _ => merged.push(run),
        }
    }
    merged
}

/// Splits an ORC pool into its takes. Without a usable cache the pool is one take.
pub fn split_takes(wave: &Wave, cache: &[u8]) -> Vec<Range<u32>> {
    let whole = std::iter::once(0..wave.samples.len() as u32).collect::<Vec<_>>();
    if cache.len() < 64 || wave.samples.len() < 4 * DEFAULT_WINDOW {
        return whole;
    }
    let pcm = pcm16(wave);
    // The first page header ends with the frames-per-peak byte.
    let mut windows = vec![DEFAULT_WINDOW];
    if let Some(&w) = cache.get(9) {
        if (16..=255).contains(&w) && usize::from(w) != DEFAULT_WINDOW {
            windows.insert(0, usize::from(w));
        }
    }
    let bucket = (wave.rate as usize).max(1_000);
    let Some((index, runs)) = windows
        .into_iter()
        .map(|window| {
            let index = PeakIndex::new(&pcm, cache, window);
            let runs = phase_runs(&index, bucket);
            (index, runs)
        })
        .max_by_key(|(_, runs)| runs.iter().map(|run| run.3).sum::<u32>())
    else {
        return whole;
    };
    if runs.len() < 2 {
        return whole;
    }
    let (n, w) = (pcm.len(), index.window);
    let mut bounds = vec![0_usize];
    for pair in runs.windows(2) {
        let (old_phase, _, old_last, _) = pair[0];
        let (new_phase, new_first, _, _) = pair[1];
        // The boundary lies between the old run's last bucket and the new run's first.
        let low = old_last.saturating_sub(1) * bucket;
        let high = ((new_first + 1) * bucket).min(n);
        let candidates = || (new_phase..high).step_by(w).skip_while(move |&s| s <= low);
        // Only the true end of a take is followed in the cache by the next take's
        // header instead of the continuation peak.
        let start = candidates()
            .find(|&s| index.closes_at(s, old_phase))
            .or_else(|| candidates().find(|&s| s >= new_first * bucket));
        if let Some(start) = start {
            if start > *bounds.last().expect("nonempty") && start < n {
                bounds.push(start);
            }
        }
    }
    bounds.push(n);
    bounds
        .windows(2)
        .map(|pair| pair[0] as u32..pair[1] as u32)
        .collect()
}

/// Real radix-2 FFT magnitude spectrum, in place over `re`/`im`.
fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let angle = -2.0 * std::f32::consts::PI / len as f32;
        let (sin, cos) = angle.sin_cos();
        for chunk in (0..n).step_by(len) {
            let (mut wr, mut wi) = (1.0_f32, 0.0_f32);
            for k in 0..len / 2 {
                let (a, b) = (chunk + k, chunk + k + len / 2);
                let tr = re[b] * wr - im[b] * wi;
                let ti = re[b] * wi + im[b] * wr;
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
                (wr, wi) = (wr * cos - wi * sin, wr * sin + wi * cos);
            }
        }
        len <<= 1;
    }
}

fn normalize(frame: &mut [f32; 12]) {
    let norm = frame.iter().map(|v| v * v).sum::<f32>().sqrt();
    if norm > 1e-9 {
        frame.iter_mut().for_each(|v| *v /= norm);
    }
}

fn audio_chroma(wave: &Wave, frames: Range<u32>) -> Vec<[f32; 12]> {
    let rate = wave.rate as usize;
    let size = (rate * 18 / 100).next_power_of_two().clamp(1024, 16_384);
    let hop = (rate as u64 * HOP_MICROS / 1_000_000).max(1) as usize;
    let source = &wave.samples[frames.start as usize..frames.end as usize];
    let window: Vec<f32> = (0..size)
        .map(|i| 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / size as f32).cos())
        .collect();
    let classes: Vec<Option<usize>> = (0..size / 2)
        .map(|bin| {
            let hz = bin as f32 * rate as f32 / size as f32;
            (80.0..=2_000.0)
                .contains(&hz)
                .then(|| ((12.0 * (hz / 440.0).log2()).round() as i32 + 9).rem_euclid(12) as usize)
        })
        .collect();
    let (mut re, mut im) = (vec![0.0; size], vec![0.0; size]);
    let mut out = Vec::with_capacity(source.len() / hop + 1);
    let mut start = 0;
    while start < source.len() {
        let mut energy = 0.0;
        for i in 0..size {
            let s = source.get(start + i).map_or(0.0, |f| (f[0] + f[1]) * 0.5);
            energy += s * s;
            re[i] = s * window[i];
            im[i] = 0.0;
        }
        let mut chroma = [0.0; 12];
        if energy / size as f32 > 1e-7 {
            fft(&mut re, &mut im);
            for (bin, class) in classes.iter().enumerate() {
                if let Some(class) = class {
                    chroma[*class] += (re[bin] * re[bin] + im[bin] * im[bin]).sqrt();
                }
            }
            normalize(&mut chroma);
        }
        out.push(chroma);
        start += hop;
    }
    out
}

fn audio_onsets(wave: &Wave, frames: Range<u32>) -> Vec<f32> {
    let hop = (wave.rate as u64 * ONSET_MICROS / 1_000_000).max(1) as usize;
    let source = &wave.samples[frames.start as usize..frames.end as usize];
    let mut previous = 0.0_f32;
    source
        .chunks(hop)
        .map(|chunk| {
            let rms = (chunk.iter().map(|f| f[0] * f[0] + f[1] * f[1]).sum::<f32>()
                / (2 * chunk.len()) as f32)
                .sqrt();
            let level = (rms + 1e-4).ln();
            let rise = (level - previous).max(0.0);
            previous = level;
            rise
        })
        .collect()
}

/// Sounding MIDI notes as (start µs, end µs, key, drum).
fn midi_notes(song: &Song) -> Vec<(u64, u64, u8, bool)> {
    let timeline = song.timeline();
    let mut open = std::collections::HashMap::new();
    let mut notes = Vec::new();
    for packet in &timeline.packets {
        let [status, key, velocity] = packet.bytes;
        let channel = status & 15;
        let id = (packet.track, channel, key);
        match status & 0xf0 {
            0x90 if velocity > 0 => {
                open.insert(id, packet.micros);
            }
            0x80 | 0x90 => {
                if let Some(start) = open.remove(&id) {
                    notes.push((start, packet.micros.max(start), key, channel == 9));
                }
            }
            _ => {}
        }
    }
    notes
}

fn best_shift(take: &[[f32; 12]], song: &[[f32; 12]]) -> Option<(usize, f32, f32)> {
    let minimum = (take.len() / 4).max(1);
    let scores: Vec<f32> = (0..song.len().saturating_sub(minimum) + 1)
        .map(|shift| {
            let k = take.len().min(song.len() - shift);
            let dot: f32 = take[..k]
                .iter()
                .zip(&song[shift..shift + k])
                .map(|(a, b)| a.iter().zip(b).map(|(x, y)| x * y).sum::<f32>())
                .sum();
            // Frames past the song's end count as silence, so a late shift
            // cannot score well from a small overlap.
            dot / take.len().min(song.len()) as f32
        })
        .collect();
    let (shift, best) = scores
        .iter()
        .copied()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(&b.1))?;
    let mut sorted = scores;
    sorted.sort_by(f32::total_cmp);
    Some((shift, best, sorted[sorted.len() / 2]))
}

/// Estimates each take's song position from the MIDI it was played against.
pub fn estimate_starts(song: &Song, wave: &Wave, takes: &[Range<u32>]) -> Vec<Take> {
    let notes = midi_notes(song);
    let end = notes.iter().map(|n| n.1).max().unwrap_or(0);
    let first_note = notes.iter().map(|n| n.0).min().unwrap_or(0);
    let mut song_chroma = vec![[0.0_f32; 12]; (end / HOP_MICROS + 1) as usize];
    let mut song_onsets = vec![0.0_f32; (end / ONSET_MICROS + 2) as usize];
    for &(start, stop, key, drum) in &notes {
        song_onsets[(start / ONSET_MICROS) as usize] += 1.0;
        if !drum {
            for frame in
                &mut song_chroma[(start / HOP_MICROS) as usize..=(stop / HOP_MICROS) as usize]
            {
                frame[usize::from(key % 12)] += 1.0;
            }
        }
    }
    song_chroma.iter_mut().for_each(normalize);
    let estimates: Vec<Option<u64>> = takes
        .iter()
        .map(|frames| {
            if notes.is_empty() {
                return None;
            }
            let chroma = audio_chroma(wave, frames.clone());
            let (shift, best, median) = best_shift(&chroma, &song_chroma)?;
            if best <= 0.0 || best < median * CONFIDENCE {
                return None;
            }
            // Refine the 50 ms chroma grid with onsets inside ±100 ms.
            let onsets = audio_onsets(wave, frames.clone());
            let scale = (HOP_MICROS / ONSET_MICROS) as usize;
            let center = shift * scale;
            let span = onsets.len().min(6_000);
            let refined = (center.saturating_sub(10)..=center + 10)
                .filter(|&s| s < song_onsets.len())
                .max_by(|&a, &b| {
                    let score = |s: usize| -> f32 {
                        onsets[..span]
                            .iter()
                            .zip(song_onsets[s..].iter())
                            .map(|(x, y)| x * y)
                            .sum()
                    };
                    score(a).total_cmp(&score(b)).then(b.cmp(&a))
                })
                .unwrap_or(center);
            Some(refined as u64 * ONSET_MICROS)
        })
        .collect();
    let mut confident: Vec<u64> = estimates.iter().flatten().copied().collect();
    confident.sort_unstable();
    // Voyetra records takes from a shared punch-in, so an unaligned take follows the others.
    let fallback = confident
        .get(confident.len().saturating_sub(1) / 2)
        .copied()
        .unwrap_or(first_note);
    takes
        .iter()
        .zip(estimates)
        .map(|(frames, estimate)| Take {
            frames: frames.clone(),
            start_micros: estimate.unwrap_or(fallback),
            aligned: estimate.is_some(),
        })
        .collect()
}

fn apply_orc_mix(track: &crate::song::Track) {
    if let Some(volume) = track.orc_setting(0x08) {
        let gain = (u32::from(volume) * 100 / ORC_UNITY_VOLUME).min(127) as u8;
        let [bass, treble, _, _] = track.bus.get();
        track.bus.set(bass as i8 - 12, treble as i8 - 12, gain);
    }
    if let Some(pan) = track.orc_setting(0x09) {
        track.bus.set_pan(pan.min(127));
    }
}

/// Places every take of an ORC pool on its Voyetra audio lane and returns a status line.
pub fn arrange(song: &mut Song, wave: Arc<Wave>, cache: &[u8]) -> String {
    let ranges = split_takes(&wave, cache);
    let takes = estimate_starts(song, &wave, &ranges);
    let clock = song.tempo_clock();
    let mut lanes: Vec<usize> = song
        .tracks
        .iter()
        .enumerate()
        .filter(|(_, track)| track.is_orc_audio_lane())
        .map(|(index, _)| index)
        .collect();
    for (number, take) in takes.iter().enumerate() {
        let index = if number < lanes.len() {
            lanes[number]
        } else {
            song.add_track();
            let index = song.tracks.len() - 1;
            song.tracks[index].rename(&format!("ORC take {}", number + 1));
            lanes.push(index);
            index
        };
        let track = &mut song.tracks[index];
        apply_orc_mix(track);
        track.clips.push(Clip {
            start: clock(take.start_micros) as Tick,
            edit: ClipEdit {
                first: take.frames.start,
                last: take.frames.end,
                ..ClipEdit::full(&wave)
            },
            wave: wave.clone(),
        });
    }
    let aligned = takes.iter().filter(|take| take.aligned).count();
    match takes.len() {
        1 if aligned == 1 => "Opened MIDI and the ORC audio take, aligned to the music.".into(),
        1 => "Opened MIDI and the ORC audio take. Check its position in Track View.".into(),
        count if aligned == count => {
            format!("Opened MIDI and {count} ORC audio takes on their tracks, aligned to the music.")
        }
        count => format!(
            "Opened MIDI and {count} ORC audio takes on their tracks · {aligned} aligned to the music; drag the rest if needed."
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn noise(len: usize, seed: u32) -> Vec<i16> {
        // xorshift64* with a slowly varying envelope, like a played part.
        let mut state =
            0x9e37_79b9_7f4a_7c15_u64 ^ u64::from(seed).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        (0..len)
            .map(|i| {
                state ^= state >> 12;
                state ^= state << 25;
                state ^= state >> 27;
                let r = (state.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 48) as u16 as i16;
                let envelope = 0.35 + 0.3 * ((i as f32 / 700.0).sin() + 1.0);
                (f32::from(r) * envelope) as i16
            })
            .collect()
    }

    fn cache_for(takes: &[Vec<i16>]) -> Vec<u8> {
        let mut cache = vec![0, 0x0b, 0x10, 0x00, 0x8a, 0xe2, 0x10, 0x8d, 0x65, 0x64];
        for (number, take) in takes.iter().enumerate() {
            if number > 0 {
                cache.extend([0xe0, 0xb8, 0x3a, 0x8a, 0xe2, 0x10, 0x8d, 0x65, 0x64]);
            }
            for chunk in take.chunks(DEFAULT_WINDOW) {
                let high = *chunk.iter().max().unwrap();
                let low = *chunk.iter().min().unwrap();
                cache.extend(high.to_be_bytes());
                cache.extend(low.to_be_bytes());
            }
        }
        cache
    }

    fn wave_of(pcm: &[i16]) -> Wave {
        Wave {
            path: "pool.orc".into(),
            rate: 22_050,
            samples: pcm.iter().map(|&v| [f32::from(v) / 32768.0; 2]).collect(),
            peaks: Vec::new(),
        }
    }

    #[test]
    fn splits_pool_at_exact_take_boundaries_from_voyl_peak_phases() {
        let takes = [noise(60_123, 1), noise(47_389, 2), noise(31_007, 3)];
        let pcm: Vec<i16> = takes.concat();
        let wave = wave_of(&pcm);
        let ranges = split_takes(&wave, &cache_for(&takes));
        assert_eq!(ranges, vec![0..60_123, 60_123..107_512, 107_512..138_519]);
    }

    #[test]
    fn quiet_lead_in_still_closes_previous_take_on_its_partial_peak() {
        let mut second = vec![0_i16; 1_196];
        second.extend(noise(40_000, 9));
        let takes = [noise(50_089, 4), second];
        let wave = wave_of(&takes.concat());
        let ranges = split_takes(&wave, &cache_for(&takes));
        assert_eq!(ranges, vec![0..50_089, 50_089..91_285]);
    }

    #[test]
    fn missing_or_foreign_cache_keeps_one_take() {
        let pcm = noise(30_000, 5);
        let wave = wave_of(&pcm);
        assert_eq!(split_takes(&wave, &[]), vec![0..30_000]);
        assert_eq!(split_takes(&wave, &[7; 4096]), vec![0..30_000]);
    }

    #[test]
    fn fft_finds_a_pure_tone_bin() {
        let n = 1024;
        let mut re: Vec<f32> = (0..n)
            .map(|i| (2.0 * std::f32::consts::PI * 37.0 * i as f32 / n as f32).sin())
            .collect();
        let mut im = vec![0.0; n];
        fft(&mut re, &mut im);
        let peak = (0..n / 2)
            .max_by(|&a, &b| (re[a].hypot(im[a])).total_cmp(&re[b].hypot(im[b])))
            .unwrap();
        assert_eq!(peak, 37);
    }

    #[test]
    fn take_aligns_to_the_chord_progression_it_was_played_over() {
        // Four bars of distinct triads at 120 BPM, then a recorded take starting at bar 2.
        let mut song = Song::new();
        let chords = [[60, 64, 67], [62, 65, 69], [64, 67, 71], [65, 69, 72]];
        for (bar, chord) in chords.iter().cycle().take(12).enumerate() {
            let start = bar as Tick * 1_920;
            for &key in chord {
                song.tracks[0].add_note(start, start + 1_900, key, 90);
            }
        }
        let rate = 22_050_u32;
        let bar = (2 * rate) as usize;
        let mut pcm = Vec::new();
        for chord in chords.iter().cycle().skip(1).take(8) {
            for i in 0..bar {
                let t = i as f32 / rate as f32;
                let v: f32 = chord
                    .iter()
                    .map(|&k| {
                        let hz = 440.0 * 2_f32.powf((k as f32 - 69.0) / 12.0);
                        (2.0 * std::f32::consts::PI * hz * t).sin()
                    })
                    .sum::<f32>()
                    * 0.2
                    * (1.0 - i as f32 / bar as f32);
                pcm.push((v * 32767.0) as i16);
            }
        }
        let wave = wave_of(&pcm);
        let takes = estimate_starts(&song, &wave, std::slice::from_ref(&(0..pcm.len() as u32)));
        assert!(takes[0].aligned);
        let error = takes[0].start_micros as i64 - 2_000_000;
        assert!(error.abs() <= 60_000, "start {}", takes[0].start_micros);
    }

    #[test]
    #[ignore = "requires a Digital Orchestrator file path in NU_DIGI_ORC_SPLIT_TEST"]
    fn real_orc_places_each_guitar_take_on_its_lane() {
        let path = std::env::var_os("NU_DIGI_ORC_SPLIT_TEST").unwrap();
        let (song, status) = Song::open_arrangement(std::path::Path::new(&path)).unwrap();
        eprintln!("{status}");
        for track in &song.tracks {
            for clip in &track.clips {
                eprintln!(
                    "{:<12} start tick {:>6} frames {}..{} gain {} pan {}",
                    track.name(),
                    clip.start,
                    clip.edit.first,
                    clip.edit.last,
                    track.bus.get()[2],
                    track.bus.get()[3]
                );
            }
        }
        let lanes: Vec<_> = song
            .tracks
            .iter()
            .filter(|t| t.is_orc_audio_lane())
            .collect();
        assert!(lanes.iter().all(|t| t.clips.len() == 1));
    }
}
