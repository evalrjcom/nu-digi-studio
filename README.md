# Nu-Digi-Studio 0.12.0

Nu-Digi-Studio is a lightweight desktop MIDI and audio studio in Rust and FLTK. Compose in a chord-aware piano roll, record from a microphone or audio interface with punch in/out, arrange MIDI and WAV clips, render through VST plug-ins, audition instruments on a virtual piano, and export a stereo mix. You can also route the arrangement to an external MIDI device.

Press **F1** (**Help → Keyboard Shortcuts**) for the keyboard and mouse controls. **Esc** discards a chord preview; it does not close the app.

[Download a build from GitHub Actions](https://github.com/evalrjcom/nu-digi-studio/actions/workflows/build.yml).

Nu-Digi-Studio is the production edition of [nu-digi-core](https://github.com/evalrjcom/nu-digi-core), the engine it shares with the composer app [Nu Digi Orch](https://github.com/evalrjcom/nu-digi-orch). Both read and write the same `.nds`, `.mid` and `.orc` files. Studio adds microphone and audio-interface recording, punch in/out, input latency calibration and VST rendering. Each app keeps its own settings.

## Track view and playhead

The composer opens in split view. The upper table combines track names, channel, program, bank, volume, pan, mute, and solo with the arrangement lanes. Click a row to edit that track in the piano roll below. Double-click a name or numeric cell to edit it, or click M or S to toggle mute or solo. Scroll over the table to reach additional tracks.

Choose **Full track view** for the arrangement alone. Click a beat on either ruler to cue playback or jump while playing. Play and Loop start at the cue. Use the BPM up/down arrows or click the up/down controls beside channel, program, bank, volume, or pan. Select a numeric cell to adjust it with the keyboard arrow keys.

Choose **Full piano roll** or double-click an arrangement lane to expand the piano roll across the editing area. Use the track selector beside **View** to switch tracks in Full Piano Roll. **Split view** restores the table. Both panes share the same beat grid and playback position.

During playback and recording, the amber vertical line marks the current musical position in both views. It follows tempo changes, advances to the next 16-beat page, and returns to the cue during loop playback.

| Control | Action |
| --- | --- |
| Space | Play or pause. Space remains available for typing in text fields. |
| Ctrl+Left / Ctrl+Right | Jump backward or forward five seconds per press, including while paused or stopped. |
| Stop | Stop at the current position. Click twice within 400 ms to return to the beginning. |
| Ctrl+K | Open the virtual piano. |
| Ctrl+Z / Ctrl+Y | Undo or redo. |

## Piano roll editing

Use the tool selector below the piano roll in Split View or Full Piano Roll.

| Tool or control | What it does |
| --- | --- |
| **Pencil** | Click to add a note at the snap grid. Drag across empty space to draw a longer note. |
| **Select** | Click a note or drag a box from empty space. Shift-click or Ctrl-click toggles individual notes, and Shift-drag adds to the selection. |
| **Move / resize** | With Pencil or Select, drag the body of a note to move it in time and pitch. Drag either edge (the cursor changes) to change its duration. Drag a selected note to edit the whole selection. |
| **Velocity** | Drag up or down on a note to change its velocity. Select several notes first to change them together. |
| **Double-click** | Opens a dialog for the exact start tick, key, length and velocity of a note. |
| **Apply / Quantize** | Enter exact values in the note fields and click Apply, or snap the selected starts with Quantize. With several notes selected, Apply uses the first selected note as the reference and shifts the group by the same amounts. |
| **Edit menu** | Select All Notes (Ctrl+A), Cut (Ctrl+X), Copy (Ctrl+C), Paste Notes at Cursor (Ctrl+V) and Duplicate (Ctrl+D) work with groups. Click the ruler to set the paste cursor. Delete removes the selection and right-click erases one note. Undo restores the entire edit. |

### Compose from detected chords

Select a melodic track for the new notes and click below a detected chord with **Chord tone**, **Chord shape**, **1st inversion**, **Arp up**, **Arp down**, or **Strum**. The generated notes appear as an outlined preview. Set the rhythm (snap grid or triplet) or voicing (close or octave spread) in **Edit → Piano Roll**, then click again for a new preview. Click **Commit pattern** to add the MIDI notes, or press **Esc** to discard them. Generated notes stop at the next chord boundary. Switching tracks or editing the song discards an uncommitted preview.

**Strum** lays guitar-style strokes across the range you drag: one stroke per snap step, alternating down (low to high) and up (high to low). Each voice lands a 1/32 beat after the last and plays a little softer, and upstrokes are slightly softer than downstrokes.

To reuse a motif, select notes and copy them with **Ctrl+C**, switch to the destination track, then choose **Fit motif**. Click to fit it once or drag across a range to repeat it. The preview keeps the motif's rhythm and velocity, moves each attack to the nearest tone of the detected chord, and leaves gaps where no chord is detected.

### Velocity and MIDI automation lanes

In **Edit → Piano Roll → Lane**, choose **Velocity**, **Expression (CC11)**, or **Sustain (CC64)**. The lane opens under the roll. Click to set one grid position or drag to draw across several. Velocity changes existing attacks, Expression draws a level ramp, and the upper and lower halves of the Sustain lane set pedal down and pedal up. Each stroke is one undo step. Controller events are saved in projects, MIDI and ORC exports. Software playback applies the lanes per instrument track, and external devices receive standard MIDI channel messages.

## Track mixer

Choose **Track mixer** in the view selector. Each strip shows the track name, MIDI channel and program. Drag the vertical volume fader or horizontal pan slider, and click Mute or Solo while playing. Scroll over the mixer to reach additional tracks. Volume and pan use standard MIDI values from 0 to 127, with pan centered at 64. SoundFont instrument tracks have independent volume, pan, bank, and program even when their MIDI channels match. External MIDI devices share these settings per channel.

## Start composing

1. Open a MIDI file with **File → Open**, or open the built-in two-track song with **File → Open Demo**.
2. Open **Audio / MIDI… → Load SF2…** and select a SoundFont 2 file. The software synth plays through the system default or a device selected under **Audio output**. On Linux the app also checks common system SoundFont locations. Set `NU_DIGI_STUDIO_SF2` to load a specific file at startup. The older `NU_DIGI_ORCH_SF2` is still read when `NU_DIGI_STUDIO_SF2` is unset.
3. Press **Play** or activate **Loop** before playback. To send MIDI to hardware or another application, select its port under **Audio / MIDI… → MIDI output**.
4. Double-click a track lane to open its piano roll. Choose a tool in the selector below the roll (see [Piano roll editing](#piano-roll-editing)). **Snap** controls the edit grid, and **New length** controls the duration of newly drawn notes. The note fields below the roll set exact tick position, pitch, duration, and velocity.
5. Use **+ Add** to add a MIDI track, or **−** to remove the selected track. Select a MIDI channel and program and set bank, volume, and pan in the track table. Channel 10 is percussion in General MIDI. Click a **Prog** value or **SoundFont presets…** to browse banks, patches, and names in the loaded SoundFont. Select a preset, then click **Apply to track**. External devices share patch and controller settings per MIDI channel. Mute and Solo control playback and WAV export for the current session.
6. Choose your keyboard in **Audio / MIDI… → MIDI controller**. Play the selected track immediately, or press **Record** to capture a take from the start of the timeline. **Stop** adds the take as a new editable track. The app remembers the controller and reopens it at the next start. If you unplug it, held notes, pedals, and pitch bend are released, and the controller reconnects automatically within about two seconds of being plugged back in.
7. Use **File → Save Project** to save the arrangement as `.nds`, **Export MIDI** for standard MIDI, or **Export WAV** for a stereo 44.1 kHz, 16-bit mix.

For longer songs, set **First beat** to move horizontally and **Top key** to change the pitch range.

### WAV tracks

- Use **File → Import WAV** and select one or more mono or stereo WAVs. Each file gets its own track at the playhead. Use the track mixer to set volume, pan, and effects, or mute and solo tracks.
- Select an audio track, click the ruler at the destination, and choose **Track → Repeat First Audio Clip at Playhead** to use the same source again. Drag a waveform left or right to move it. Choose **Track → WAV Snap → Beat** (the default), **Bar**, or **Off**. Double-click to enter an exact start tick or right-click to remove a clip. Clip timing edits leave the original file intact.
- Save as `.nds` to keep clip positions and track mixer settings. Source WAVs stay on disk. Save media under the project folder to get relative links, and keep the folder structure together when moving or sharing a project. Moving a referenced file independently can break its link.
- Select the software audio output for WAV playback. Audio-only projects play and export without an SF2. Mixed audio/MIDI projects use the loaded SF2 for their MIDI parts.

### Digital Orchestrator import

**File → Import MIDI into Tracks…** appends the MIDI-bearing tracks from one or more files to the open project at bar 1. It preserves their beat positions if the files use a different tick resolution. The project keeps its own tempo, meter, and key. An imported melodic track that would share a MIDI channel with a different instrument moves to a free channel. Drums stay on channel 10. Undo removes the whole import.

**File → Open** accepts standard MIDI (`.mid`, `.midi`), RIFF MIDI (`.rmi`), and Voyetra Digital Orchestrator (`.orc`) with an embedded RIFF MIDI sequence. The importer uses MIDI program changes on each track's note channel, including setup on a separate track. Use a GM SoundFont for General MIDI sounds. Voyetra track patch metadata is restored as standard GM program changes when the track has no explicit startup program.

When an ORC contains an embedded WAVE form, **File → Open** places its audio exactly where Digital Orchestrator played it. The private `voyl` chunk divides the audio pool into blocks and stores, for each audio track, the sequence of silences and blocks from the start of the song. The importer reads that table and puts each clip on its designated audio track, such as *Clean Gtr*, *Dirt Gtr*, and *Lead Gtr*, at its recorded time to the sample. Blocks that continue one recording become one clip, so a part with gaps appears as several clips on the same track. If the file has more audio lanes than audio tracks, the extra lanes get **ORC audio lane N** tracks. Each lane's ORC volume and pan carry over to the track mixer. If the placement table cannot be read, the whole pool is put on one **ORC audio pool** track at the start and the status line says so. Clips are trimmed views of the shared pool, so no audio is copied.

**File → Add Audio from ORC** adds an ORC's audio to an existing project at the playhead, one track per audio lane, keeping the clips' relative timing. Opening a complete ORC already loads its embedded audio. With a MIDI output selected (including Microsoft GS), Nu-Digi-Studio plays WAV tracks through **Audio device** at the same time. Save edits as a separate `.nds` project and keep the original ORC available for playback of its referenced audio.

### Digital Orchestrator export

**File → Export ORC (Digital Orchestrator)…** writes a `.orc` in the same layout Digital Orchestrator saves: a RIFF MIDI sequence followed by a WAVE form whose `voyl` table places the audio. Every audio track becomes a Voyetra audio lane, keeping its name, volume, and pan. Each clip is rendered with its trim, fades, gain, and envelope, mixed to mono, and resampled to 16-bit 44.1 kHz into the shared pool. A lane plays one clip at a time, so a clip that overlaps the next one ends where the next one starts. Audio on a track that also holds notes goes to a new *‹track› audio* lane, because Digital Orchestrator lanes hold no notes. If track 1 holds notes, a *Conductor* track is added first, carrying the tempo, meter, and key. An ORC holds up to about 100 minutes of pooled audio. A failed export leaves any existing file untouched. Exports of the bundled test songs reopen with every clip on the same lane within one tick.

## Sound Blaster and MIDI routing

The **MIDI output** list uses the operating system's MIDI API (WinMM, ALSA sequencer, or CoreMIDI). Ports whose names contain common Creative/Sound Blaster identifiers are labeled **Sound Blaster**. **Playback → Refresh Devices** rescans after connecting hardware. A card or driver must expose a MIDI port to appear in the list. If a card exposes audio output only, choose it under **Audio output** and select **Software SoundFont**. Devices whose audio driver name matches a Sound Blaster identifier are labeled there too.

SF2 banks are loaded into the internal software synthesizer. To use an onboard hardware synth, configure its bank with its driver or vendor utility, then choose the MIDI port in Nu-Digi-Studio. A virtual MIDI port can route events to another application. The app's internal software synth works without a virtual MIDI port.

## Builds

GitHub Actions builds Windows x64, Linux x64, and macOS arm64 binaries. Windows gets two MSVC builds: **windows-x64** needs the Microsoft Visual C++ Redistributable, which most PCs already have, and **windows-x64-msvc-static** has the C runtime built in, so it runs on a clean install. Download the artifact for your platform from a passing **Build composer** run and extract the archive inside it. Linux and macOS archives preserve the executable permission. The macOS binary is unsigned and runs from a terminal.

To build locally, install current stable Rust, CMake 3.28 or later, and a C++ compiler. Use Visual Studio Build Tools with Desktop development with C++ on Windows or Xcode Command Line Tools on macOS. On Debian or Ubuntu, install:

```sh
sudo apt-get install build-essential cmake pkg-config libasound2-dev libx11-dev libxext-dev \
  libxft-dev libxinerama-dev libxcursor-dev libxrender-dev libxfixes-dev libxrandr-dev libxss-dev
```

```sh
cargo test --locked
cargo run --release --locked
```

This repository contains only the app entry point (`src/main.rs`). The engine and UI come from `nu-digi-core`, pinned by `rev` in `Cargo.toml`. To build against a local checkout of the core placed next to this one, without editing `Cargo.toml`:

```sh
cargo run --config 'patch."https://github.com/evalrjcom/nu-digi-core".nu-digi-core.path="../nu-digi-core"'
```

Report engine bugs and send engine changes to nu-digi-core. Both apps pick them up when their `rev` is bumped.

The CLI can generate the demo MIDI and render a file without opening a window:

```sh
nu-digi-studio --demo-midi demo.mid
nu-digi-studio --render demo.mid GeneralMIDI.sf2 demo.wav
```

The project (`.nds`) stores its MIDI data as Standard MIDI File 0 or 1 with ticks-per-quarter timing. Tempo changes, MIDI channel events, and MIDI metadata are retained when saving. SysEx and escape events are preserved in MIDI files. Playback and WAV rendering process channel messages and the tempo map. SoundFonts are supplied separately.

## SoundFont effects

Open **Playback → SoundFont effects** to adjust the master reverb, chorus and stereo feedback delay during playback. Each slider runs from 0 to 100%. The settings apply to the software synth and GUI WAV exports for this session. Playback and WAV export allow four seconds of decay after the final MIDI event when effects are active, or one second otherwise. WAV export captures the current settings. External MIDI devices use their own audio processing.

### Mix and master controls

In **Track mixer**, drag the Bass or Treble line left or right to cut or boost up to 12 dB around 200 Hz or 4 kHz. The fixed **Master** strip controls the combined SoundFont output after effects, with unity at 100% and silence at 0%. Each track and the master have a segmented stereo peak meter on a −60 to 0 dBFS scale. Green shows normal level, yellow starts above −12 dBFS, and the red **CLIP** light holds for one second after either channel exceeds full scale. Track meters read after track effects and EQ. The master meter reads after master effects, EQ, and gain, before samples are clamped for output. External MIDI output has no audio return to meter.

The **Mixer** menu offers track starting points (Flat, Vocal presence, Bass weight, Acoustic sparkle) and master EQ/gain starting points (Flat unity, Warm tape EQ, Gentle smile EQ, Bright clarity). Select a track before applying a track preset. Tone and master settings apply during the session and are captured by GUI WAV export; Standard MIDI files retain their usual MIDI controls.

Track and mixer views show the instrument associated with each track’s initial bank and patch. On MIDI import, the app checks Program Change events before the first note, including events on a separate setup track. Patch numbers use the MIDI range (0–127), one lower than printed GM tables (1–128). With a loaded SoundFont, labels use its preset names and follow the software synth’s fallback for missing presets. Without a SoundFont, the app uses General MIDI names for bank 0, Drum Kit for channel 10, and Bank Preset for other banks.

## Virtual piano and track effects

Open **Playback → Virtual piano** or press **Ctrl+K**. The piano plays through the MIDI output chosen in the output selector, such as **Microsoft GS Wavetable Synth** on Windows or a hardware synth. With **Software SoundFont** selected, it plays through the loaded SF2. If no SF2 is loaded, the piano uses Microsoft GS Wavetable Synth when Windows provides it, and the status line says so. Song playback keeps its own output setting. On Windows, Nu-Digi-Studio selects Microsoft GS Wavetable Synth at startup, so the piano and song playback work without an SF2. It doesn't do this when the song opened at startup contains WAV clips, because GS can't play them. After that, the app remembers the output you last chose in the selector, including **Software SoundFont**, and starts with it next time. A remembered device that isn't connected falls back to software output. The piano and song playback share one connection to a MIDI output, so you can play along with the song on the same device. Some Windows drivers allow only one connection at a time, so a second one would fail with "device in use". Changing the output, loading an SF2, or clicking **Refresh** moves the piano to the new output and releases any held notes. The piano and MIDI controller audition the selected track’s channel, bank, and patch. The virtual piano has a pitch-bend slider, a Center button, and a modulation slider (CC1). Hardware pitch bend, modulation, sustain, and other MIDI channel messages are forwarded during live play and captured during recording. Controller notes play as soon as they arrive, even while a dialog is open. Changing the output, the controller, or the instrument it plays releases anything still held and recentres the bend and modulation sliders. Click a piano key or hold its printed computer key. The white keys are `qwertyuiop[]\`. Number keys `1–9` play the black keys from left to right. The left and right arrows move the keyboard by an octave. The chord indicator beside **Dock** shows the chord formed by the keys you hold, including notes held with the mouse.

In **Track Mixer**, drag the Reverb, Chorus, or Delay slider on an individual track. These effects process SoundFont and WAV tracks before the master effects. Track effects are included in project saves and GUI WAV exports.


## Recording and metronome

### Live arpeggiator

Choose **Playback → Live Arpeggiator** to arpeggiate the keys you hold on a hardware MIDI controller. **Up**, **Down** and **Up-Down** cycle through the held keys. **Chord Follow** plays the detected chord at the playhead, voiced upward from the lowest held key, and changes chord as playback moves. Set **Rate** (eighths, sixteenths, sixteenth triplets or thirty-seconds at the song tempo) and **Octaves** (1–3). Takes record the arpeggiated notes. Choose **Off** to play the controller normally.

Select a track and press **Ctrl+R** or choose **Track → Record into selected track** to overdub from the playhead. The red Record button starts a separate take from the beginning. Select a MIDI input for hardware capture, or leave the selector on **No MIDI controller** to open and record the virtual piano. Press **Stop** to keep the take. **Escape** also stops a take from the virtual piano window.

### Microphone and audio-interface recording

Choose a capture source in the **Audio input…** selector beside the menu bar. Each device is listed once per stereo pair and once per channel, for example *Inputs 1–2* or *Input 3* on a multichannel interface. Press Record to capture a 32-bit float WAV take at the device's native rate. During the take the status line shows the input peak in dBFS and **CLIP** when the signal reaches full scale.

With a MIDI input also selected, MIDI and audio record together. With only an audio input selected, the virtual piano stays closed. **Record into selected track** adds the clip to the selected audio track. Otherwise the take goes to a new **Audio take N** track. Count-in and metronome work as for MIDI. The count-in is trimmed from the clip without modifying the file, so it can be recovered by lowering the clip's first frame under **Track → Audio**.

Takes are saved in a *‹project name› Audio* folder beside a saved project, or in *Nu-Digi-Studio Recordings* in your home folder before the first save. Existing files are never overwritten. Use **Playback → Audio input latency…** to shift new takes earlier by the interface's round-trip latency in milliseconds. The capture thread never waits on the disk. If the disk falls behind, the status line reports the number of dropped frames. A take stops growing at 32 million frames, which is about 11 minutes at 48 kHz.

The thin bar under the audio input selector is a live input meter. It runs whenever an input is selected, including before recording and during the count-in, so levels can be set before the take starts. It turns yellow above −6 dBFS and red at full scale.

**Playback → Audio input latency…** is remembered for each input device. Devices are identified by name and by their position among devices with the same name, so two identical interfaces keep separate values. **Playback → Measure audio input latency** plays a short click on the selected output and listens for it on the selected input. Connect the output to the input, or hold the microphone near a speaker. The measured round trip is saved as that device's latency. Settings are stored in `settings.txt` in the per-user configuration folder, which is written atomically.

**File → Clean Up Unused Recordings…** lists *Audio take* WAVs in the project's recordings folder that no clip uses, including clips in undo and redo history. Files are deleted only after you confirm. Links are never followed. WAVs recorded as 32-bit float keep values above full scale when reopened, up to ±16. The master output still limits playback.

### Punch in and out

Place the playhead and choose **Track → Punch → Set Punch In at Playhead**, then **Set Punch Out at Playhead**. If you set only one edge, the range defaults to one bar. The range is shown in red on the ruler. **Record into selected track** then starts from the playhead, so you can begin before the range to play along, but only material inside the range replaces the track:

- **MIDI.** Notes that start inside the range are kept. A note still held at punch-out is released there. Old notes that start inside the range are removed, and old notes held into the range are shortened. This happens only if the take has notes, so an empty pass changes nothing.
- **Audio.** The new clip is trimmed to the range. Existing clips on the track are split around it. Each edge gets a 10 ms crossfade, so the joins do not click. The recorded file stays whole, so you can widen a trim later.

Recording does not stop at punch-out. The whole punch is one undo step. **Clear Punch Range** returns to normal overdubbing.

Toggle **Metronome** before or during playback or recording. Use the pattern selector to choose **Click**, **Rock**, **Four-on-floor**, **Hip-hop**, or **Shuffle**. The patterns follow the song tempo and repeat every four beats. On an empty project, enable Metronome and press Play to audition four bars, or enable Loop to keep them repeating. The click uses the selected playback output and stays out of MIDI saves and WAV exports. With the metronome enabled, recording provides up to one hour of click past the starting position.

## Count-in and harmony

Choose **Playback → Count-in** for zero, one, or two bars before recording. Choose **Count-in sound** for Click, Cowbell, or Side stick. The count uses the tempo at the entry point and four beats per bar. Recording starts after the count, and count-in notes stay out of saves and exports. Cowbell and Side stick are also available in the live metronome selector.

Click **Dock** on the virtual piano to hide it. The main window’s piano button shows whether the piano is docked during playback or recording. Click that button to bring the piano back. While docked, play from the main window with the same computer keys. The left and right arrows still shift the piano octave, and the transport shortcuts and text inputs keep their usual behavior. Existing hardware MIDI capture continues when the piano is docked.

The boxes beside the clock show the recognized chord, MIDI key signature at the playhead, and cumulative transposition in semitones since opening the file. Use the Key arrows to add or remove one sharp at the playhead, preserving major or minor mode. The Transpose arrows shift the song by one semitone. Chords come from overlapping notes on audible melodic tracks. Use **Edit → Set key signature** at the playhead to save a major or minor key change, or **Edit → Transpose song** to shift all melodic notes and key signatures by a signed number of semitones. General MIDI drums keep their original pitches.


## Scrollbars and chord ruler

Drag the bottom timeline scrollbar to browse beats in Track View and Piano Roll together. Use the right-side scrollbars or the mouse wheel over each pane to browse tracks or pitches independently. The Mixer has a separate horizontal scrollbar for channel strips. Starting playback or seeking on the beat ruler restores automatic playhead following after manual timeline scrolling.

The chord ruler above each beat ruler shows detected chord changes at their musical positions. A chord held into the visible range is shown at the left edge. The box beside the clock continues to show the chord at the current playhead.


### Harmony and portable projects

- Use **Edit → Harmony** at the playhead to generate chord voicings, arpeggios, or bass notes over detected chords. Enter the length in quarter-note beats, octave, inversion, and velocity. Arpeggios use the piano-roll snap subdivision. Confirm the note count to insert editable MIDI notes as one undoable edit.
- Use **Edit → Piano Roll → Toggle Ghost Notes** to display notes from other tracks as a guide.
- Opening a project that refers to audio outside its own folder asks once before loading that audio and lists the outside files. A refusal cancels opening, so a downloaded project cannot silently read other files on your computer. The answer is remembered for that project while it uses the same outside files. A different project saved at the same path, or a new outside file, asks again. A missing audio file is reported by name without asking. Repeated opens of the same WAV or ORC in one session reuse the decoded audio rather than decoding it again.
- **File → Save Project with Media** creates a portable copy with one copy of each source file in a companion folder. Move the project and folder together.


### Group editing, patterns, and clip edits

- Group selection, cut/copy/paste and quantize are described under [Piano roll editing](#piano-roll-editing). **Edit → Piano Roll → Set Selection Velocity** sets a shared velocity.
- Under **Edit → Patterns**, save the selected notes as a named pattern and insert copies at the playhead. Patterns are available for the current app session. Inserted notes are saved with the project. **Program Drum Steps** adds a 16-step kick, snare, and closed-hat pattern on a channel 10 track.
- Under **Track → Audio**, edit a clip at the playhead to set sample-frame trim boundaries, fade lengths, and gain, or split the clip at the playhead. Use **Edit Clip Gain Automation** to enter source-frame and gain pairs. Gain interpolates between points during playback and export. The edits reference the original audio file. Projects are saved in NDS format version 3; versions 1 and 2 still open.

### Linked accompaniment

Select notes in the piano roll and choose **Edit → Harmony → Accompaniment → Link Progression**, or enter the range directly in ticks. The linked bass, pad, and arpeggio use the detected chords in that range. Use **Settings** to set each part's pitch limits, notes per beat, swing, gate, and velocity. **Preview Together** plays the arrangement from the linked range's start. **Toggle Follow Chords** enables or mutes linked generation. Enabled parts are regenerated from the current arrangement at playback and WAV export. **Convert to MIDI** turns the group into three editable tracks in one undoable step. Convert before MIDI export to include the parts in the MIDI file.

The link and part settings are stored in NDS version 3. The editor supports one linked group per project and still reads versions 1 and 2.

### New song from a progression

Choose **File → New Song from Progression…**. Pick one of 25 presets or enter your own sequence in Roman numerals or chord names, including slash bass notes such as `C/E`. Roman numerals use major-scale degrees relative to the chosen tonic, with explicit accidentals for borrowed chords. Use spaces, commas or bars between chords. Each chord occupies one 4/4 bar.

Choose a tonic and one of ten styles, from Pop and Rock to Jazz swing, Reggae and Latin, then set BPM and repeats. The wizard creates editable MIDI tracks for drums, bass, pad, arpeggio, and rhythm keys. The style sets the groove, rhythm, and General MIDI patches, and the key signature follows the tonic quality after the opening chord.

Click **Suggest** beside the chord sequence for likely next chords. Suggestions follow functional harmony from the last chord: secondary dominants resolve down a fifth, and a minor opening chord switches to minor-key moves. They use the same notation you typed. Pick one to append it.

### New song from a genre template

Choose **File → New Song from Genre Template…** for the genre builder. Select a genre and progression, then set the key, BPM, and repeats. Genre settings shape the drum pattern, instruments, groove, and meter.

Roman numerals are relative to the selected key. Try `I V vi IV`, `V7/V V7 I`, or use spelled chords such as `Dm7 G7 Cmaj7:8`. A suffix such as `:8` sets the duration in quarter-note beats. A slash note such as `C/E` sets the bass note. For a voicing outside the built-in chord symbols, specify increasing semitone offsets from the root, for example `C[0+2+7+13]`. Use a GM SoundFont or MIDI output to hear the generated song.

### Offline VST2 and VST3 export

Nu-Digi-Studio can render through one installed VST effect or instrument in a separate
Python host process. This does not require Python for regular playback
or exports. Use Python 3.12 x64 with a DawDreamer 0.9.0 wheel and NumPy. For
example, create a virtual environment and install the host dependencies:

```
python -m venv .vst-host
python -m pip --python .vst-host install dawdreamer==0.9.0 numpy
```

Set `NU_DIGI_STUDIO_VST_PYTHON` to the absolute path to
`.vst-host/Scripts/python.exe` on Windows or `.vst-host/bin/python` on Linux
before launching Nu-Digi-Studio. The host and plug-in must be built for the same OS and
architecture. Use a VST2 DLL on Windows or shared object on Linux, or select a
VST3 bundle. The installed DawDreamer build must support the selected format.

- **File → Export through VST → Effect** applies a stereo insert to the full
  exported mix. It uses a SoundFont for existing MIDI tracks, as regular WAV
  export does.
- **File → Export through VST → Instrument** renders the audible project MIDI
  through one instrument and adds two seconds for release. Import the rendered
  WAV into the project to use it as a track. This export uses the instrument's
  default configuration.
- Each export writes a 44.1 kHz stereo, 16-bit WAV. Offline export has a
  ten-minute length limit. The app also exposes
  `--vst-effect INPUT.wav PLUGIN OUTPUT.wav` and
  `--vst-instrument INPUT.mid PLUGIN OUTPUT.wav` for command-line use. The effect
  CLI expects 44.1 kHz stereo PCM16 input.

Select a MIDI track and use **Track → Bounce MIDI through VST Instrument** to
render just that track. Choose the installed instrument and the WAV destination.
The bounce keeps the original song timing and adds a new audio track from the
start of the project. The app mutes the source MIDI track after a successful
render. Use Undo to remove the audio track and restore the MIDI track's original
mute/solo settings. Keep the rendered WAV alongside the project. The plug-in is
used during offline rendering; MIDI edits require a new bounce.

### WAV stem export

Choose **File → Export WAV Stems** and select a destination folder. The app creates
a new subfolder with one numbered stereo 44.1 kHz, 16-bit WAV for each audible
MIDI or WAV track, including enabled accompaniment. Mute and solo apply. All
stems start at project zero and have the same length. Track mixer settings
and effects are included. Master effects are available on the regular stereo mix
export. Load an SF2 SoundFont before exporting MIDI stems.
