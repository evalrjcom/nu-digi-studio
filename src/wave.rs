use crate::song::{Result, Tick};
use std::io::{BufReader, Cursor};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub struct Wave {
    pub path: PathBuf,
    pub rate: u32,
    pub samples: Vec<[f32; 2]>,
    pub peaks: Vec<f32>,
}

#[derive(Clone)]
pub struct Clip {
    pub start: Tick,
    pub wave: Arc<Wave>,
}

pub struct PlaybackClip {
    pub track: usize,
    pub micros: i128,
    pub wave: Arc<Wave>,
}

impl Wave {
    pub fn open(path: &Path) -> Result<Arc<Self>> {
        let path = path.canonicalize()?;
        let file = std::fs::File::open(&path)?;
        let reader = hound::WavReader::new(BufReader::new(file))?;
        Self::decode(path, reader)
    }

    // An ORC's WAVE form is a pool of source samples. Its original placements
    // depend on Voyetra's sequencer events and are intentionally left to the user.
    pub fn open_orc_pool(path: &Path) -> Result<Arc<Self>> {
        let path = path.canonicalize()?;
        let data = std::fs::read(&path)?;
        let mut chunks = data.as_slice();
        while let Some(header) = chunks.get(..12).filter(|h| &h[..4] == b"RIFF") {
            let length = (u32::from_le_bytes(header[4..8].try_into()?) as usize)
                .checked_add(8)
                .ok_or("Invalid RIFF size.")?;
            let form = chunks.get(..length).ok_or("Truncated RIFF form.")?;
            if &header[8..12] == b"WAVE" {
                return Self::decode(path, hound::WavReader::new(Cursor::new(form))?);
            }
            chunks = chunks
                .get(length + length % 2..)
                .ok_or("Missing embedded WAVE form.")?;
        }
        Err("This ORC has no embedded WAVE form.".into())
    }

    pub fn length(&self) -> u64 {
        (self.samples.len() as u64 * 1_000_000).div_ceil(u64::from(self.rate))
    }

    pub fn sample(&self, frame: f64) -> [f32; 2] {
        if frame < 0.0 {
            return [0.; 2];
        }
        let index = frame as usize;
        let Some(&a) = self.samples.get(index) else {
            return [0.; 2];
        };
        let b = self.samples.get(index + 1).copied().unwrap_or(a);
        let fraction = (frame - index as f64) as f32;
        std::array::from_fn(|ch| a[ch] + (b[ch] - a[ch]) * fraction)
    }

    fn decode<R: std::io::Read>(
        path: PathBuf,
        mut reader: hound::WavReader<R>,
    ) -> Result<Arc<Self>> {
        let spec = reader.spec();
        if !matches!(spec.channels, 1 | 2) || spec.sample_rate == 0 || reader.duration() == 0 {
            return Err("Expected a nonempty mono or stereo WAV.".into());
        }
        let frames = reader.duration() as usize;
        if frames > 32 * 1024 * 1024 {
            return Err("The WAV exceeds the 256 MiB decoded audio limit per file.".into());
        }
        let mut samples = Vec::new();
        samples.try_reserve_exact(frames)?;
        let stereo = spec.channels == 2;
        let mut read = |mut next: Box<dyn FnMut() -> Result<f32> + '_>| -> Result<()> {
            for _ in 0..frames {
                let left = next()?;
                let right = if stereo { next()? } else { left };
                samples.push([left, right]);
            }
            Ok(())
        };
        let missing = || std::io::Error::new(std::io::ErrorKind::UnexpectedEof, "Truncated WAV");
        match spec.sample_format {
            hound::SampleFormat::Float => {
                let mut input = reader.samples::<f32>();
                read(Box::new(move || {
                    let value = input.next().ok_or_else(missing)??;
                    Ok(if value.is_finite() {
                        value.clamp(-1., 1.)
                    } else {
                        0.
                    })
                }))?;
            }
            hound::SampleFormat::Int => {
                let scale = 2_f32.powi(i32::from(spec.bits_per_sample) - 1);
                let mut input = reader.samples::<i32>();
                read(Box::new(move || {
                    Ok(input.next().ok_or_else(missing)?? as f32 / scale)
                }))?;
            }
        }
        let peaks = samples
            .chunks(256)
            .map(|chunk| {
                chunk
                    .iter()
                    .flatten()
                    .map(|v| v.abs())
                    .fold(0_f32, f32::max)
            })
            .collect();
        Ok(Arc::new(Self {
            path,
            rate: spec.sample_rate,
            samples,
            peaks,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_embedded_orc_wave_form_with_voyetra_chunk() {
        let mut wav = Cursor::new(Vec::new());
        let mut writer = hound::WavWriter::new(
            &mut wav,
            hound::WavSpec {
                channels: 1,
                sample_rate: 8000,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            },
        )
        .unwrap();
        writer.write_sample(16384_i16).unwrap();
        writer.finalize().unwrap();
        let mut wav = wav.into_inner();
        wav.splice(36..36, *b"voyl\x02\0\0\0ab");
        let length = (wav.len() as u32 - 8).to_le_bytes();
        wav[4..8].copy_from_slice(&length);
        let mut orc = b"RIFF\x04\0\0\0RMID".to_vec();
        orc.extend(wav);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("audio.orc");
        std::fs::write(&path, orc).unwrap();
        let recovered = Wave::open_orc_pool(&path).unwrap();
        assert_eq!(recovered.samples, vec![[0.5, 0.5]]);
        assert_eq!(recovered.length(), 125);
    }
}
