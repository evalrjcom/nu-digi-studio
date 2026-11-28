use crate::{
    song::{Result, Song},
    wave::{Clip, Wave},
};
use std::{
    collections::HashMap,
    io::{Read, Write},
    path::Path,
    sync::Arc,
};

const MAGIC: &[u8] = b"NDS\x01";

pub fn is_project(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("nds"))
}

pub fn save(song: &Song, path: &Path) -> Result<()> {
    save_with_references(song, path, &HashMap::new())
}

pub fn save_with_media(song: &Song, path: &Path) -> Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let media = tempfile::Builder::new()
        .prefix("studio-media-")
        .tempdir_in(parent.canonicalize()?)?;
    let mut references = HashMap::new();
    for clip in song.tracks.iter().flat_map(|track| &track.clips) {
        let index = references.len();
        if let std::collections::hash_map::Entry::Vacant(entry) =
            references.entry(clip.wave.path.clone())
        {
            let filename = clip
                .wave
                .path
                .file_name()
                .ok_or("Missing media filename.")?;
            let mut name = std::ffi::OsString::from(format!("{index}-"));
            name.push(filename);
            let target = media.path().join(name);
            std::fs::copy(&clip.wave.path, &target)?;
            entry.insert(target);
        }
    }
    save_with_references(song, path, &references)?;
    if !references.is_empty() {
        media.keep();
    }
    Ok(())
}

fn save_with_references(
    song: &Song,
    path: &Path,
    references: &HashMap<std::path::PathBuf, std::path::PathBuf>,
) -> Result<()> {
    if !is_project(path) {
        return Err("Use the .nds extension for studio projects.".into());
    }
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let root = parent.canonicalize()?;
    let mut file = tempfile::NamedTempFile::new_in(parent)?;
    file.write_all(MAGIC)?;
    let midi = song.encode_project_midi()?;
    write_blob(&mut file, &midi)?;
    for track in &song.tracks {
        file.write_all(&[u8::from(track.mute), u8::from(track.solo)])?;
        file.write_all(&track.bus.get())?;
        file.write_all(&track.bus.effects())?;
        file.write_all(&u32::try_from(track.clips.len())?.to_le_bytes())?;
        for clip in &track.clips {
            let path = references.get(&clip.wave.path).unwrap_or(&clip.wave.path);
            let reference = path.strip_prefix(&root).unwrap_or(path);
            file.write_all(&clip.start.to_le_bytes())?;
            write_blob(
                &mut file,
                reference
                    .to_str()
                    .ok_or("Media path is not valid UTF-8.")?
                    .as_bytes(),
            )?;
        }
    }
    file.persist(path)?;
    Ok(())
}

pub fn open(path: &Path) -> Result<Song> {
    let file = std::fs::read(path)?;
    let mut input = file
        .strip_prefix(MAGIC)
        .ok_or("Unsupported Nu-Digi-Studio project version.")?;
    let mut song = Song::decode(read_blob(&mut input)?)?;
    let root = path.parent().unwrap_or(Path::new("."));
    let mut media = HashMap::new();
    for track in &mut song.tracks {
        let mut settings = [0; 9];
        input.read_exact(&mut settings)?;
        let [mute, solo, bass, treble, gain, pan, reverb, chorus, delay] = settings;
        track.mute = mute != 0;
        track.solo = solo != 0;
        track
            .bus
            .set(bass.min(24) as i8 - 12, treble.min(24) as i8 - 12, gain);
        track.bus.set_pan(pan);
        for (index, value) in [reverb, chorus, delay].into_iter().enumerate() {
            track.bus.set_effect(index, value);
        }
        for _ in 0..read_length(&mut input)? {
            let mut tick = [0; 8];
            input.read_exact(&mut tick)?;
            let reference = root.join(std::str::from_utf8(read_blob(&mut input)?)?);
            let wave: &Arc<Wave> = match media.entry(reference.clone()) {
                std::collections::hash_map::Entry::Occupied(entry) => entry.into_mut(),
                std::collections::hash_map::Entry::Vacant(entry) => entry.insert(
                    load_media(&reference)
                        .map_err(|err| format!("{}: {err}", reference.display()))?,
                ),
            };
            track.clips.push(Clip {
                start: u64::from_le_bytes(tick),
                wave: wave.clone(),
            });
        }
    }
    if !input.is_empty() {
        return Err("Unexpected data at the end of the studio project.".into());
    }
    Ok(song)
}

pub fn load_media(path: &Path) -> Result<Arc<Wave>> {
    if path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("orc"))
    {
        Wave::open_orc_pool(path)
    } else {
        Wave::open(path)
    }
}

fn write_blob(output: &mut impl Write, bytes: &[u8]) -> Result<()> {
    output.write_all(&u32::try_from(bytes.len())?.to_le_bytes())?;
    output.write_all(bytes)?;
    Ok(())
}

fn read_length(input: &mut &[u8]) -> Result<usize> {
    let mut length = [0; 4];
    input.read_exact(&mut length)?;
    Ok(u32::from_le_bytes(length) as usize)
}

fn read_blob<'a>(input: &mut &'a [u8]) -> Result<&'a [u8]> {
    let length = read_length(input)?;
    let (value, rest) = input
        .split_at_checked(length)
        .ok_or("Truncated studio project.")?;
    *input = rest;
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_audio_survives_save_reopen_and_renders_after_seek() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("source.wav");
        let mut writer = hound::WavWriter::create(
            &path,
            hound::WavSpec {
                channels: 1,
                sample_rate: 22050,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            },
        )
        .unwrap();
        for _ in 0..2205 {
            writer.write_sample(8192_i16).unwrap();
        }
        writer.finalize().unwrap();
        let sample = Wave::open(&path).unwrap();
        let mut song = Song::new();
        let mut track = crate::song::Track::default();
        track.rename("Audio");
        track.clips.extend([
            Clip {
                start: 0,
                wave: sample.clone(),
            },
            Clip {
                start: 480,
                wave: sample,
            },
        ]);
        track.bus.set_pan(0);
        song.tracks.push(track);
        let portable_dir = tempfile::tempdir().unwrap();
        let portable_path = portable_dir.path().join("portable.nds");
        save_with_media(&song, &portable_path).unwrap();
        let portable = open(&portable_path).unwrap();
        let copied = &portable.tracks[1].clips;
        assert!(Arc::ptr_eq(&copied[0].wave, &copied[1].wave));
        assert!(copied[0]
            .wave
            .path
            .starts_with(portable_dir.path().canonicalize().unwrap()));
        let path = dir.path().join("project.nds");
        save(&song, &path).unwrap();
        let loaded = open(&path).unwrap();
        let clips = &loaded.tracks[1].clips;
        assert_eq!(loaded.tracks[1].name(), "Audio");
        assert_eq!(clips[1].start, 480);
        assert!(Arc::ptr_eq(&clips[0].wave, &clips[1].wave));
        let moved = tempfile::tempdir().unwrap();
        std::fs::rename(&path, moved.path().join("project.nds")).unwrap();
        std::fs::rename(
            dir.path().join("source.wav"),
            moved.path().join("source.wav"),
        )
        .unwrap();
        let reopened = open(&moved.path().join("project.nds")).unwrap();
        assert_eq!(
            reopened.tracks[1].clips[0].wave.path,
            moved.path().join("source.wav").canonicalize().unwrap()
        );
        let mut timeline = loaded.timeline();
        assert_eq!(timeline.duration, 600_000);
        timeline.seek(550_000);
        let output = dir.path().join("mix.wav");
        crate::audio::export_wav(&output, None, timeline, Arc::default()).unwrap();
        let data = hound::WavReader::open(output)
            .unwrap()
            .into_samples::<i16>()
            .collect::<std::result::Result<Vec<_>, _>>()
            .unwrap();
        assert_eq!(&data[..4], &[8192, 0, 8192, 0]);
        assert_eq!(data.len(), 4410);
    }
}
