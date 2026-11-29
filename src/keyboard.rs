use super::*;
use std::sync::mpsc::Sender;

const WHITE: [u8; 13] = [0, 2, 4, 5, 7, 9, 11, 12, 14, 16, 17, 19, 21];
const BLACK: [(usize, u8); 9] = [
    (0, 1),
    (1, 3),
    (3, 6),
    (4, 8),
    (5, 10),
    (7, 13),
    (8, 15),
    (10, 18),
    (11, 20),
];
const KEYS: &str = "q1w2er3t4y5ui6o7p[8]9\\";

/// Where piano notes sound.
enum Sink {
    /// The built-in SoundFont synth on its own audio stream.
    Synth {
        sender: Sender<song::Packet>,
        _stream: audio::Playback,
    },
    /// A MIDI output such as Microsoft GS Wavetable Synth, shared with song playback.
    Midi {
        port: String,
        output: audio::SharedMidiOut,
    },
}

impl Sink {
    fn send(&self, note: song::Packet) {
        match self {
            // A closed stream or port only silences the piano; it must not panic the UI.
            Self::Synth { sender, .. } => {
                let _ = sender.send(note);
            }
            Self::Midi { output, .. } => {
                let _ = audio::send_midi(output, &note.bytes[..note.len]);
            }
        }
    }

    fn matches(&self, midi: Option<&str>) -> bool {
        match (self, midi) {
            (Self::Synth { .. }, None) => true,
            (Self::Midi { port, .. }, Some(name)) => port == name,
            _ => false,
        }
    }
}

#[derive(Default)]
struct State {
    base: u8,
    held: [bool; 22],
    mouse: Option<usize>,
    channel: u8,
    sink: Option<Sink>,
    capture: Option<crate::recording::Capture>,
    docked: bool,
    patch: [u8; 5],
    external: std::collections::BTreeSet<u8>,
    controllers: std::collections::BTreeSet<u8>,
    bent: bool,
}

impl State {
    fn active(&self, index: usize) -> bool {
        self.held[index] || self.mouse == Some(index)
    }

    fn chord(&self) -> Option<harmony::Chord> {
        let mut notes = (0..self.held.len())
            .filter(|&index| self.active(index))
            .map(|index| self.base + index as u8);
        let bass = notes.next()? % 12;
        // Count each pitch class once, even when it is held in multiple octaves.
        let mask = notes.fold(1 << bass, |mask, note| mask | (1 << (note % 12)));
        harmony::detect(mask, bass)
    }

    fn change(&mut self, index: usize, down: bool, mouse: bool) {
        let before = self.active(index);
        if mouse {
            self.mouse = down.then_some(index);
        } else {
            self.held[index] = down;
        }
        let after = self.active(index);
        if before != after {
            let note = packet(
                self.channel,
                if after { 0x90 } else { 0x80 },
                self.base + index as u8,
                if after { 96 } else { 0 },
                3,
            );
            if let Some(sink) = &self.sink {
                sink.send(note);
            }
            if let Some(capture) = &self.capture {
                capture.send(note.bytes);
            }
        }
    }

    fn controller(&mut self, mut bytes: [u8; 3], time: std::time::Instant) {
        let kind = bytes[0] & 0xf0;
        bytes[0] = kind | self.channel;
        match kind {
            0x90 if bytes[2] != 0 => {
                self.external.insert(bytes[1]);
            }
            0x80 | 0x90 => {
                self.external.remove(&bytes[1]);
            }
            0xb0 if matches!(bytes[1], 1 | 33 | 64 | 66) => {
                if bytes[2] == 0 {
                    self.controllers.remove(&bytes[1]);
                } else {
                    self.controllers.insert(bytes[1]);
                }
            }
            0xe0 => self.bent = bytes[1..] != [0, 64],
            _ => {}
        }
        if let Some(sink) = &self.sink {
            sink.send(song::Packet {
                track: 0,
                micros: 0,
                bytes,
                len: if matches!(kind, 0xc0 | 0xd0) { 2 } else { 3 },
            });
        }
        if let Some(capture) = &self.capture {
            capture.send_at(time, bytes);
        }
    }

    fn release_external(&mut self) {
        if let Some(sink) = &self.sink {
            for key in std::mem::take(&mut self.external) {
                sink.send(packet(self.channel, 0x80, key, 0, 3));
            }
            for cc in std::mem::take(&mut self.controllers) {
                sink.send(packet(self.channel, 0xb0, cc, 0, 3));
            }
            if self.bent {
                sink.send(packet(self.channel, 0xe0, 0, 64, 3));
            }
        }
        self.external.clear();
        self.controllers.clear();
        self.bent = false;
    }

    fn handle_keys(&mut self, event: Event, allow_press: bool) -> bool {
        if event == Event::Unfocus {
            self.release();
            return false;
        }
        if !matches!(event, Event::KeyDown | Event::KeyUp) {
            return false;
        }
        let down = event == Event::KeyDown;
        let key = app::event_key();
        if down
            && (!allow_press
                || app::event_state().intersects(Shortcut::Ctrl | Shortcut::Alt | Shortcut::Meta))
        {
            return false;
        }
        if down && matches!(key, Key::Left | Key::Right) {
            self.release();
            self.base = if key == Key::Left {
                self.base.saturating_sub(12)
            } else {
                (self.base + 12).min(96)
            };
            return true;
        }
        let Some(index) = KEYS.bytes().position(|c| key == Key::from_char(c as char)) else {
            return false;
        };
        if !down && !self.held[index] {
            return false;
        }
        self.change(index, down, false);
        true
    }

    fn release(&mut self) {
        if let Some(index) = self.mouse {
            self.change(index, false, true);
        }
        for index in 0..self.held.len() {
            self.change(index, false, false);
        }
    }
}

fn packet(channel: u8, code: u8, a: u8, b: u8, len: usize) -> song::Packet {
    song::Packet {
        track: 0,
        micros: 0,
        bytes: [code | channel, a, b],
        len,
    }
}

pub(super) struct Keyboard {
    window: Window,
    keys: Frame,
    chord: Frame,
    state: Rc<RefCell<State>>,
}

impl Keyboard {
    pub fn new(tx: app::Sender<Action>) -> Self {
        let mut window = Window::new(140, 160, 720, 280, "Virtual piano");
        window.set_color(BG);
        flat_label(
            14,
            8,
            487,
            28,
            "Q–\\ play white keys · 1–9 play black keys    •    ← / → change octave",
            14,
            TEXT,
        );
        let mut chord = Frame::new(504, 8, 108, 28, None);
        chord.set_tooltip("Chord formed by held virtual piano notes");
        let mut keys = Frame::new(14, 44, 692, 159, None);
        let state = Rc::new(RefCell::new(State {
            base: 48,
            ..State::default()
        }));
        let shared = state.clone();
        chord.draw(move |frame| {
            let name = shared
                .borrow()
                .chord()
                .map_or_else(|| "—".into(), |chord| chord.label(false));
            draw::draw_rect_fill(frame.x(), frame.y(), frame.w(), frame.h(), PANEL);
            draw::set_font(Font::Helvetica, 14);
            draw::set_draw_color(ACCENT);
            draw::draw_text2(
                &format!("Chord  {name}"),
                frame.x(),
                frame.y(),
                frame.w(),
                frame.h(),
                Align::Center,
            );
        });
        let shared = state.clone();
        keys.draw(move |f| {
            let s = shared.borrow();
            let width = f.w() / WHITE.len() as i32;
            let active = |note: u8| s.active(note as usize);
            draw::set_font(Font::Helvetica, 13);
            for (i, note) in WHITE.into_iter().enumerate() {
                let x = f.x() + i as i32 * width;
                draw::draw_rect_fill(
                    x,
                    f.y(),
                    width - 1,
                    f.h(),
                    if active(note) { ACCENT } else { Color::White },
                );
                draw::set_draw_color(BG);
                let key = KEYS.as_bytes()[note as usize] as char;
                let label = if note % 12 == 0 {
                    format!("{key} · C{}", (s.base + note) / 12 - 1)
                } else {
                    key.to_string()
                };
                draw::draw_text2(&label, x, f.y() + f.h() - 36, width - 1, 30, Align::Center);
            }
            for (i, note) in BLACK {
                let x = f.x() + (i as i32 + 1) * width - width / 3;
                let h = f.h() * 3 / 5;
                draw::draw_rect_fill(
                    x,
                    f.y(),
                    width * 2 / 3,
                    h,
                    if active(note) { ACCENT } else { BG },
                );
                draw::set_draw_color(if active(note) { BG } else { TEXT });
                draw::draw_text2(
                    &(KEYS.as_bytes()[note as usize] as char).to_string(),
                    x,
                    f.y() + h - 26,
                    width * 2 / 3,
                    22,
                    Align::Center,
                );
            }
        });
        let shared = state.clone();
        let mut indicator = chord.clone();
        keys.handle(move |frame, event| {
            let mut s = shared.borrow_mut();
            match event {
                Event::Focus => return true,
                Event::Unfocus => s.release(),
                Event::Push | Event::Drag => {
                    if event == Event::Push && app::event_mouse_button() != MouseButton::Left {
                        return false;
                    }
                    let x = app::event_x() - frame.x();
                    let y = app::event_y() - frame.y();
                    let w = frame.w() / WHITE.len() as i32;
                    let mut note = None;
                    if (0..w * WHITE.len() as i32).contains(&x) && (0..frame.h()).contains(&y) {
                        note = Some(WHITE[(x / w) as usize] as usize);
                        if y < frame.h() * 3 / 5 {
                            if let Some((_, black)) = BLACK.into_iter().find(|(i, _)| {
                                let edge = (*i as i32 + 1) * w - w / 3;
                                (edge..edge + w * 2 / 3).contains(&x)
                            }) {
                                note = Some(black as usize);
                            }
                        }
                    }
                    if s.mouse != note {
                        if let Some(old) = s.mouse {
                            s.change(old, false, true);
                        }
                        if let Some(note) = note {
                            s.change(note, true, true);
                        }
                    }
                }
                Event::Released => {
                    if let Some(note) = s.mouse {
                        s.change(note, false, true);
                    }
                }
                _ => return false,
            }
            frame.redraw();
            indicator.redraw();
            true
        });
        let shared = state.clone();
        let mut display = keys.clone();
        let mut indicator = chord.clone();
        window.handle(move |_, event| {
            let mut s = shared.borrow_mut();
            if event == Event::KeyDown && app::event_key() == Key::Escape && s.capture.is_some() {
                tx.send(Action::Stop);
                return true;
            }
            let handled = s.handle_keys(event, true);
            if handled || event == Event::Unfocus {
                display.redraw();
                indicator.redraw();
            }
            handled
        });
        let shared = state.clone();
        window.set_callback(move |w| {
            let mut s = shared.borrow_mut();
            s.release();
            s.docked = true;
            drop(s);
            w.hide();
        });
        let mut dock = fltk::button::Button::new(622, 8, 84, 28, "Dock");
        let shared = state.clone();
        let mut dock_window = window.clone();
        dock.set_callback(move |_| {
            let mut state = shared.borrow_mut();
            state.release();
            state.docked = true;
            drop(state);
            dock_window.hide();
        });
        flat_label(14, 212, 85, 25, "Pitch bend", 13, SUBTLE);
        let mut pitch = fltk::valuator::HorNiceSlider::new(100, 212, 180, 25, None);
        pitch.set_bounds(-8192., 8191.);
        pitch.set_step(1., 1);
        pitch.set_value(0.);
        pitch.set_tooltip("Pitch bend. Use Center to reset.");
        let shared = state.clone();
        pitch.set_callback(move |slider| {
            let bend = slider.value() as i32 + 8192;
            shared.borrow_mut().controller(
                [0xe0, (bend & 127) as u8, (bend >> 7) as u8],
                std::time::Instant::now(),
            );
        });
        let mut center = Button::new(290, 212, 65, 25, "Center");
        center.set_callback(move |_| {
            pitch.set_value(0.);
            pitch.do_callback();
        });
        flat_label(377, 212, 92, 25, "Modulation", 13, SUBTLE);
        let mut modulation = fltk::valuator::HorNiceSlider::new(473, 212, 233, 25, None);
        modulation.set_bounds(0., 127.);
        modulation.set_step(1., 1);
        modulation.set_tooltip("Modulation wheel (MIDI CC1)");
        let shared = state.clone();
        modulation.set_callback(move |slider| {
            shared
                .borrow_mut()
                .controller([0xb0, 1, slider.value() as u8], std::time::Instant::now());
        });
        window.end();
        Self {
            window,
            keys,
            chord,
            state,
        }
    }

    pub fn docked(&self) -> bool {
        self.state.borrow().docked
    }

    pub fn docked_keys(&self) -> impl Fn(Event, bool) -> bool + 'static {
        let shared = self.state.clone();
        move |event, allow_press| {
            let Ok(mut state) = shared.try_borrow_mut() else {
                return false;
            };
            state.docked && state.handle_keys(event, allow_press)
        }
    }

    pub fn capture(&mut self, capture: Option<crate::recording::Capture>) {
        let mut state = self.state.borrow_mut();
        state.release();
        state.capture = capture;
        drop(state);
        self.keys.redraw();
        self.chord.redraw();
    }

    pub fn controller(&self, bytes: [u8; 3], time: std::time::Instant) {
        self.state.borrow_mut().controller(bytes, time);
    }

    pub fn release_controller(&self) {
        self.state.borrow_mut().release_external();
    }

    /// True while the piano has somewhere to send notes.
    pub fn connected(&self) -> bool {
        self.state.borrow().sink.is_some()
    }

    /// Releases held notes and closes the piano's output.
    pub fn disconnect(&mut self) {
        let mut state = self.state.borrow_mut();
        state.release();
        state.release_external();
        state.sink = None;
    }

    /// Routes the piano to `midi` (a MIDI output) or, without one, to the SoundFont.
    /// Re-sends the track's bank, volume, pan and program whenever the route changes.
    /// Returns `true` when the route or instrument changed, so callers can report
    /// routing once instead of on every UI sync.
    pub fn connect(
        &mut self,
        font: Option<&Arc<rustysynth::SoundFont>>,
        midi: Option<(String, audio::SharedMidiOut)>,
        track: &song::Track,
        levels: Arc<effects::Levels>,
        device: Option<&audio::SoundDevice>,
    ) -> song::Result<bool> {
        let channel = track.channel;
        let patch = [
            track.setting(Some(0)),
            track.setting(Some(32)),
            track.setting(Some(7)),
            track.setting(Some(10)),
            track.setting(None),
        ];
        let unchanged = {
            let state = self.state.borrow();
            state.channel == channel
                && state.patch == patch
                && state
                    .sink
                    .as_ref()
                    .is_some_and(|sink| sink.matches(midi.as_ref().map(|(name, _)| name.as_str())))
        };
        if unchanged {
            return Ok(false);
        }
        let sink = match (midi, font) {
            (Some((port, output)), _) => Sink::Midi { port, output },
            (None, Some(font)) => {
                let timeline = song::Timeline {
                    clips: vec![],
                    audio_tracks: vec![],
                    instrument_tracks: vec![0],
                    buses: vec![Arc::new(track.bus.snapshot())],
                    packets: vec![],
                    duration: 86_400_000_000,
                };
                // Keep audition voices separate from the song's transport and export.
                let stream =
                    audio::Playback::software(Some(font), timeline, true, device, levels, true)?;
                // FIX: report a missing audition input as an error instead of panicking the UI.
                let sender = stream
                    .notes
                    .as_ref()
                    .ok_or("The software synthesizer has no audition input.")?
                    .clone();
                Sink::Synth {
                    sender,
                    _stream: stream,
                }
            }
            (None, None) => {
                return Err("Load an SF2 SoundFont, or choose a MIDI output such as \
                     Microsoft GS Wavetable Synth, to play the virtual piano."
                    .into())
            }
        };
        let mut state = self.state.borrow_mut();
        // Release the old route before applying the new instrument on shared MIDI outputs.
        state.release();
        state.release_external();
        for (cc, value) in [0, 32, 7, 10].into_iter().zip(patch) {
            sink.send(packet(channel, 0xb0, cc, value, 3));
        }
        sink.send(packet(channel, 0xc0, patch[4], 0, 2));
        state.channel = channel;
        state.patch = patch;
        state.sink = Some(sink);
        Ok(true)
    }

    pub fn show(&mut self) {
        self.state.borrow_mut().docked = false;
        self.window.show();
        self.keys.redraw();
        self.chord.redraw();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn controller_captures_pitch_bend_and_modulation_on_selected_channel() {
        let (recording, capture) = crate::recording::Recording::virtual_piano();
        let mut state = State {
            channel: 2,
            capture: Some(capture),
            ..State::default()
        };
        let time = recording.origin();
        state.controller([0xe8, 127, 127], time);
        state.controller([0xb8, 1, 96], time);
        state.controller([0x98, 60, 90], time);
        assert!(state.bent);
        assert!(state.controllers.contains(&1));
        assert!(state.external.contains(&60));
        state.controller([0x98, 60, 0], time);
        assert!(state.external.is_empty());
        state.release_external();
        assert!(!state.bent);
        assert!(state.controllers.is_empty());
        assert_eq!(
            recording.events().collect::<Vec<_>>(),
            [
                (0, [0xe2, 127, 127]),
                (0, [0xb2, 1, 96]),
                (0, [0x92, 60, 90]),
                (0, [0x92, 60, 0]),
            ]
        );
    }

    #[test]
    fn live_chord_combines_mouse_and_keyboard_and_clears_on_release() {
        let mut state = State {
            base: 48,
            ..State::default()
        };
        for index in [0, 4, 12] {
            state.change(index, true, false);
        }
        assert!(state.chord().is_none());
        state.change(7, true, true);
        assert_eq!(state.chord().unwrap().label(false), "C");
        state.release();
        assert!(state.chord().is_none());
    }
}
