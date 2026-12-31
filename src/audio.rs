use crate::fireworks::AudioEvent;
use std::f32::consts::PI;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;
use windows::Win32::Media::Audio::{
    waveOutClose, waveOutOpen, waveOutPrepareHeader, waveOutUnprepareHeader, waveOutWrite,
    CALLBACK_NULL, HWAVEOUT, WAVEFORMATEX, WAVEHDR, WAVE_MAPPER,
};

pub const TRACK_NAMES: [&str; 4] = ["铃儿响叮当", "祝你圣诞快乐", "平安夜", "装饰大厅"];

enum AudioCmd {
    Music { enabled: bool, track: usize, volume: f32 },
    SfxEnabled { enabled: bool, volume: f32 },
    Event(AudioEvent),
    Shutdown,
}

#[derive(Clone)]
pub struct AudioEngine {
    tx: mpsc::Sender<AudioCmd>,
}

impl AudioEngine {
    pub fn start() -> Self {
        let (tx, rx) = mpsc::channel::<AudioCmd>();
        thread::spawn(move || run_audio_thread(rx));
        Self { tx }
    }

    pub fn set_music(&self, enabled: bool, track: usize, volume: f32) {
        let _ = self.tx.send(AudioCmd::Music {
            enabled,
            track: track % 4,
            volume: volume.clamp(0.0, 1.0),
        });
    }

    pub fn set_sfx(&self, enabled: bool, volume: f32) {
        let _ = self.tx.send(AudioCmd::SfxEnabled {
            enabled,
            volume: volume.clamp(0.0, 1.0),
        });
    }

    pub fn push_event(&self, ev: AudioEvent) {
        let _ = self.tx.send(AudioCmd::Event(ev));
    }

    pub fn shutdown(&self) {
        let _ = self.tx.send(AudioCmd::Shutdown);
    }
}

struct Voice {
    kind: u8, // 0=boom, 1=launch, 2=crackle
    start: usize,
    len: usize,
    pan: f32,
    gain: f32,
    size: f32,
    phase: f32,
    lp: f32,
    lp2: f32,
    seed: u32,
}

const PARTIALS: usize = 5;
const MAX_TINES: usize = 24;

#[derive(Clone, Copy)]
struct Tine {
    phase: [f32; PARTIALS],
    inc: [f32; PARTIALS],
    amp: [f32; PARTIALS],
    dec: [f32; PARTIALS],
    age: u32,
    live: bool,
}

impl Default for Tine {
    fn default() -> Self {
        Self {
            phase: [0.0; PARTIALS],
            inc: [0.0; PARTIALS],
            amp: [0.0; PARTIALS],
            dec: [1.0; PARTIALS],
            age: 0,
            live: false,
        }
    }
}

struct CombFilter {
    buf: Vec<f32>,
    idx: usize,
    lp: f32,
    feedback: f32,
    damp: f32,
}

impl CombFilter {
    fn new(delay: usize, feedback: f32, damp: f32) -> Self {
        Self {
            buf: vec![0.0; delay.max(1)],
            idx: 0,
            lp: 0.0,
            feedback,
            damp,
        }
    }

    #[inline]
    fn process(&mut self, input: f32) -> f32 {
        let out = self.buf[self.idx];
        self.lp = out * (1.0 - self.damp) + self.lp * self.damp;
        self.buf[self.idx] = input + self.lp * self.feedback;
        self.idx += 1;
        if self.idx >= self.buf.len() {
            self.idx = 0;
        }
        out
    }
}

struct AllpassFilter {
    buf: Vec<f32>,
    idx: usize,
    gain: f32,
}

impl AllpassFilter {
    fn new(delay: usize, gain: f32) -> Self {
        Self {
            buf: vec![0.0; delay.max(1)],
            idx: 0,
            gain,
        }
    }

    #[inline]
    fn process(&mut self, input: f32) -> f32 {
        let buf_out = self.buf[self.idx];
        let out = -input + buf_out;
        self.buf[self.idx] = input + buf_out * self.gain;
        self.idx += 1;
        if self.idx >= self.buf.len() {
            self.idx = 0;
        }
        out
    }
}

/// Lightweight Freeverb-style stereo hall reverb matching original mediumHall (~28% wet).
struct StereoReverb {
    combs_l: [CombFilter; 4],
    combs_r: [CombFilter; 4],
    ap_l: [AllpassFilter; 2],
    ap_r: [AllpassFilter; 2],
}

impl StereoReverb {
    fn new(sr: usize) -> Self {
        let scale = sr as f32 / 44100.0;
        let d = |n: usize| ((n as f32 * scale).round() as usize).max(16);
        let spread = 23usize;
        Self {
            combs_l: [
                CombFilter::new(d(1116), 0.80, 0.24),
                CombFilter::new(d(1188), 0.80, 0.24),
                CombFilter::new(d(1277), 0.80, 0.24),
                CombFilter::new(d(1356), 0.80, 0.24),
            ],
            combs_r: [
                CombFilter::new(d(1116 + spread), 0.80, 0.24),
                CombFilter::new(d(1188 + spread), 0.80, 0.24),
                CombFilter::new(d(1277 + spread), 0.80, 0.24),
                CombFilter::new(d(1356 + spread), 0.80, 0.24),
            ],
            ap_l: [
                AllpassFilter::new(d(556), 0.5),
                AllpassFilter::new(d(441), 0.5),
            ],
            ap_r: [
                AllpassFilter::new(d(556 + spread), 0.5),
                AllpassFilter::new(d(441 + spread), 0.5),
            ],
        }
    }

    #[inline]
    fn process(&mut self, input: f32) -> (f32, f32) {
        let x = input * 0.25;
        let mut wl = 0.0;
        let mut wr = 0.0;
        for c in &mut self.combs_l {
            wl += c.process(x);
        }
        for c in &mut self.combs_r {
            wr += c.process(x);
        }
        for ap in &mut self.ap_l {
            wl = ap.process(wl);
        }
        for ap in &mut self.ap_r {
            wr = ap.process(wr);
        }
        (wl * 0.5, wr * 0.5)
    }
}

fn midi_from_name(name: &str) -> Option<i32> {
    if name == "R" {
        return None;
    }
    let bytes = name.as_bytes();
    let base = match bytes.first()? {
        b'C' => 0,
        b'D' => 2,
        b'E' => 4,
        b'F' => 5,
        b'G' => 7,
        b'A' => 9,
        b'B' => 11,
        _ => return None,
    };
    let mut idx = 1;
    let mut semi = base;
    if idx < bytes.len() {
        if bytes[idx] == b'#' {
            semi += 1;
            idx += 1;
        } else if bytes[idx] == b'b' {
            semi -= 1;
            idx += 1;
        }
    }
    let octave: i32 = name[idx..].parse().ok()?;
    Some(12 * (octave + 1) + semi)
}

fn midi_to_freq(m: i32) -> f32 {
    440.0 * 2.0f32.powf((m - 69) as f32 / 12.0)
}

/// Exact port of MusicBox.swift chordTones(_:)
fn chord_tones(c: &str) -> Option<[i32; 4]> {
    if c == "-" || c.is_empty() {
        return None;
    }
    let bytes = c.as_bytes();
    let mut root = match bytes[0] {
        b'C' => 0,
        b'D' => 2,
        b'E' => 4,
        b'F' => 5,
        b'G' => 7,
        b'A' => 9,
        b'B' => 11,
        _ => return None,
    };
    let rest = if bytes.len() > 1 && bytes[1] == b'#' {
        root += 1;
        &c[2..]
    } else {
        &c[1..]
    };
    let minor = rest.starts_with('m');
    let seventh = rest.ends_with('7');
    let mut bass = 48 + root;
    if bass < 52 {
        bass += 12;
    }
    let third = bass + 12 + if minor { 3 } else { 4 };
    let fifth = bass + 12 + 7;
    let fourth = if seventh { bass + 12 + 10 } else { fifth };
    Some([bass, third, fourth, bass + 12])
}

struct SongEvent {
    frame: usize,
    freq: f32,
    vel: f32,
}

struct SongData {
    events: Vec<SongEvent>,
    end_frame: usize,
}

fn lcg_f(state: &mut u32) -> f32 {
    *state = state.wrapping_mul(1664525).wrapping_add(1013904223);
    (*state >> 8) as f32 / (1u32 << 24) as f32
}

/// 1:1 port of MusicBox.swift compile(_:) with all 4 complete scores, ritardando, humanization & chord accompaniment.
fn build_song(track: usize, sr: usize, rng_s: &mut u32) -> SongData {
    let (bpm, beats_per_bar, melody, chords, pattern): (f64, f64, &str, &[&str], &[(f64, usize, f32)]) = match track % 4 {
        0 => (
            116.0,
            4.0,
            "D5:1 B5:1 A5:1 G5:1 | D5:3 D5:0.5 D5:0.5 | D5:1 B5:1 A5:1 G5:1 | E5:4 | E5:1 C6:1 B5:1 A5:1 | F#5:4 | D6:1 D6:1 C6:1 A5:1 | B5:4 | \
             D5:1 B5:1 A5:1 G5:1 | D5:4 | D5:1 B5:1 A5:1 G5:1 | E5:3 E5:1 | E5:1 C6:1 B5:1 A5:1 | D6:1 D6:1 D6:1 D6:1 | E6:1 D6:1 C6:1 A5:1 | G5:4 | \
             B5:1 B5:1 B5:2 | B5:1 B5:1 B5:2 | B5:1 D6:1 G5:1.5 A5:0.5 | B5:4 | C6:1 C6:1 C6:1.5 C6:0.5 | C6:1 B5:1 B5:1 B5:0.5 B5:0.5 | B5:1 A5:1 A5:1 B5:1 | A5:2 D6:2 | \
             B5:1 B5:1 B5:2 | B5:1 B5:1 B5:2 | B5:1 D6:1 G5:1.5 A5:0.5 | B5:4 | C6:1 C6:1 C6:1.5 C6:0.5 | C6:1 B5:1 B5:1 B5:0.5 B5:0.5 | D6:1 D6:1 C6:1 A5:1 | G5:4",
            &[
                "G", "G", "G", "C", "C", "D", "D7", "G", "G", "G", "G", "C", "C", "D", "D7", "G",
                "G", "G", "G", "G", "C", "G", "A7", "D7", "G", "G", "G", "G", "C", "G", "D7", "G",
            ],
            &[(0.0, 0, 0.42), (1.0, 2, 0.2), (2.0, 1, 0.22), (3.0, 2, 0.2)],
        ),
        1 => (
            104.0,
            3.0,
            "D5:1 | G5:1 G5:0.5 A5:0.5 G5:0.5 F#5:0.5 | E5:1 E5:1 E5:1 | A5:1 A5:0.5 B5:0.5 A5:0.5 G5:0.5 | F#5:1 D5:1 D5:1 | B5:1 B5:0.5 C6:0.5 B5:0.5 A5:0.5 | G5:1 E5:1 D5:0.5 D5:0.5 | E5:1 A5:1 F#5:1 | G5:2 D5:1 | \
             G5:1 G5:1 G5:1 | F#5:2 F#5:1 | G5:1 F#5:1 E5:1 | D5:2 A5:1 | B5:1 A5:1 G5:1 | D6:1 D5:1 D5:0.5 D5:0.5 | E5:1 A5:1 F#5:1 | G5:2 D5:1 | \
             G5:1 G5:0.5 A5:0.5 G5:0.5 F#5:0.5 | E5:1 E5:1 E5:1 | A5:1 A5:0.5 B5:0.5 A5:0.5 G5:0.5 | F#5:1 D5:1 D5:1 | B5:1 B5:0.5 C6:0.5 B5:0.5 A5:0.5 | G5:1 E5:1 D5:0.5 D5:0.5 | E5:1 A5:1 F#5:1 | G5:3",
            &[
                "-", "G", "C", "A7", "D", "B7", "Em", "D7", "G",
                "G", "D", "C", "D", "G", "D", "D7", "G",
                "G", "C", "A7", "D", "B7", "Em", "D7", "G",
            ],
            &[(0.0, 0, 0.4), (1.0, 2, 0.2), (2.0, 1, 0.2)],
        ),
        2 => (
            76.0,
            3.0,
            "G5:1.5 A5:0.5 G5:1 | E5:3 | G5:1.5 A5:0.5 G5:1 | E5:3 | D6:2 D6:1 | B5:3 | C6:2 C6:1 | G5:3 | \
             A5:2 A5:1 | C6:1.5 B5:0.5 A5:1 | G5:1.5 A5:0.5 G5:1 | E5:3 | A5:2 A5:1 | C6:1.5 B5:0.5 A5:1 | G5:1.5 A5:0.5 G5:1 | E5:3 | \
             D6:2 D6:1 | F6:1.5 D6:0.5 B5:1 | C6:3 | E6:3 | C6:1.5 G5:0.5 E5:1 | G5:1.5 F5:0.5 D5:1 | C5:3 | R:3",
            &[
                "C", "C", "C", "C", "G", "G", "C", "C", "F", "F", "C", "C", "F", "F", "C", "C",
                "G", "G7", "C", "C", "C", "G7", "C", "C",
            ],
            &[(0.0, 0, 0.4), (0.5, 2, 0.16), (1.0, 1, 0.17), (1.5, 3, 0.19), (2.0, 1, 0.15), (2.5, 2, 0.14)],
        ),
        _ => (
            118.0,
            4.0,
            "G5:1.5 F5:0.5 E5:1 D5:1 | C5:1 D5:1 E5:1 C5:1 | D5:0.5 E5:0.5 F5:0.5 D5:0.5 E5:1.5 D5:0.5 | C5:1 B4:1 C5:2 | \
             G5:1.5 F5:0.5 E5:1 D5:1 | C5:1 D5:1 E5:1 C5:1 | D5:0.5 E5:0.5 F5:0.5 D5:0.5 E5:1.5 D5:0.5 | C5:1 B4:1 C5:2 | \
             D5:1.5 E5:0.5 F5:1 D5:1 | E5:1.5 F5:0.5 G5:1 D5:1 | E5:0.5 F#5:0.5 G5:1 A5:0.5 B5:0.5 C6:1 | B5:1 A5:1 G5:2 | \
             G5:1.5 F5:0.5 E5:1 D5:1 | C5:1 D5:1 E5:1 C5:1 | A5:0.5 A5:0.5 A5:0.5 A5:0.5 G5:1.5 F5:0.5 | E5:1 D5:1 C5:2",
            &[
                "C", "C", "G7", "C", "C", "C", "G7", "C", "G", "C", "D7", "G", "C", "C", "F", "C",
            ],
            &[(0.0, 0, 0.42), (1.0, 2, 0.2), (2.0, 1, 0.2), (3.0, 2, 0.18)],
        ),
    };

    let bars: Vec<&str> = melody.split('|').collect();
    let total_bars = bars.len() as isize;
    let spb = 60.0 / bpm;
    let mut events = Vec::new();
    let mut t = 0.0f64;

    for (bar_idx, b) in bars.iter().enumerate() {
        let bar = bar_idx as isize;
        let bar_start = t;
        let mut beat = 0.0f64;
        // Ritardando on final 2 bars matching original MusicBox.swift
        let k = if bar >= total_bars - 2 {
            1.0 + (bar - (total_bars - 3)) as f64 * 0.14
        } else {
            1.0
        };
        for tok in b.split_whitespace() {
            let mut it = tok.split(':');
            if let (Some(n), Some(dur_s)) = (it.next(), it.next()) {
                let dur: f64 = match dur_s.parse() {
                    Ok(v) => v,
                    Err(_) => continue,
                };
                if n != "R" {
                    if let Some(m) = midi_from_name(n) {
                        let jitter = (lcg_f(rng_s) - 0.5) as f64 * 0.012;
                        let accent = if (beat % beats_per_bar).abs() < 0.001 {
                            1.0
                        } else {
                            0.86
                        };
                        let vel = accent * (0.88 + 0.12 * lcg_f(rng_s));
                        let frame = ((t + jitter).max(0.0) * sr as f64) as usize;
                        events.push(SongEvent {
                            frame,
                            freq: midi_to_freq(m),
                            vel,
                        });
                    }
                }
                t += dur * spb * k;
                beat += dur;
            }
        }
        let bar_beats = beat;
        if bar_idx < chords.len() {
            if let Some(tones) = chord_tones(chords[bar_idx]) {
                for &(off, ni, base_vel) in pattern {
                    if off < bar_beats - 0.01 {
                        let m = tones[ni.min(tones.len() - 1)];
                        let vel = base_vel * (0.9 + 0.1 * lcg_f(rng_s));
                        let frame = ((bar_start + off * spb * k).max(0.0) * sr as f64) as usize;
                        events.push(SongEvent {
                            frame,
                            freq: midi_to_freq(m),
                            vel,
                        });
                    }
                }
            }
        }
    }
    events.sort_by_key(|e| e.frame);
    let end_frame = ((t + 3.0) * sr as f64) as usize;
    SongData { events, end_frame }
}

fn strike(tines: &mut [Tine; MAX_TINES], freq: f32, vel: f32, sr: f32) {
    let idx = if let Some(free) = tines.iter().position(|t| !t.live) {
        free
    } else {
        let mut oldest = 0usize;
        for i in 1..MAX_TINES {
            if tines[i].age > tines[oldest].age {
                oldest = i;
            }
        }
        oldest
    };
    const RATIOS: [f32; PARTIALS] = [1.0, 1.0017, 2.0, 5.93, 11.4];
    let amps: [f32; PARTIALS] = [
        1.0,
        0.30,
        0.08,
        0.20 * (1.0 + if freq > 1000.0 { -0.3 } else { 0.0 }),
        0.05,
    ];
    let t1 = 1.9 * (523.0 / freq.max(60.0)).powf(0.45);
    let taus: [f32; PARTIALS] = [t1, t1 * 0.9, t1 * 0.4, 0.2, 0.06];
    let t = &mut tines[idx];
    for k in 0..PARTIALS {
        let f = freq * RATIOS[k];
        if f < sr * 0.45 {
            t.inc[k] = f / sr;
            t.amp[k] = amps[k] * vel;
        } else {
            t.inc[k] = 0.0;
            t.amp[k] = 0.0;
        }
        t.dec[k] = (-1.0 / (taus[k] * sr)).exp();
        t.phase[k] = if k == 1 { 0.25 } else { 0.0 };
    }
    t.age = 0;
    t.live = true;
}

fn run_audio_thread(rx: mpsc::Receiver<AudioCmd>) {
    const SR: usize = 44100;
    const CHUNK: usize = 1024;
    const BUFS: usize = 4;
    const TABLE_N: usize = 4096;

    let fmt = WAVEFORMATEX {
        wFormatTag: 1,
        nChannels: 2,
        nSamplesPerSec: SR as u32,
        nAvgBytesPerSec: (SR * 4) as u32,
        nBlockAlign: 4,
        wBitsPerSample: 16,
        cbSize: 0,
    };

    let mut hwo = HWAVEOUT::default();
    let open_res = unsafe { waveOutOpen(Some(&mut hwo), WAVE_MAPPER, &fmt, None, None, CALLBACK_NULL) };
    if open_res != 0 {
        return;
    }

    // 4097-entry sine lookup table matching MusicBox.swift
    let mut table = vec![0.0f32; TABLE_N + 1];
    for (i, v) in table.iter_mut().enumerate() {
        *v = (i as f32 / TABLE_N as f32 * 2.0 * PI).sin();
    }

    let mut reverb = StereoReverb::new(SR);
    let mut pcm_bufs: Vec<Vec<i16>> = (0..BUFS).map(|_| vec![0i16; CHUNK * 2]).collect();
    let mut hdrs: Vec<WAVEHDR> = (0..BUFS).map(|_| WAVEHDR::default()).collect();
    let mut prepared = [false; BUFS];

    let mut rng_s = 0x9E37_79B9u32;
    let mut music_on = false;
    let mut sfx_on = false;
    let mut music_vol = 0.55f32;
    let mut sfx_vol = 0.55f32;
    let mut music_gain = 0.0f32;
    let mut track = 0usize;
    let mut song = build_song(0, SR, &mut rng_s);
    let mut ev_idx = 0usize;
    let mut song_frame = 0usize;
    let mut sfx_frame = 0usize;
    let mut tines = [Tine::default(); MAX_TINES];
    let mut voices: Vec<Voice> = Vec::with_capacity(48);
    let mut limiter = 1.0f32;
    let mut buf_idx = 0usize;

    loop {
        while let Ok(cmd) = rx.try_recv() {
            match cmd {
                AudioCmd::Music {
                    enabled,
                    track: t,
                    volume,
                } => {
                    let was_on = music_on;
                    music_on = enabled;
                    music_vol = volume;
                    if t != track || (enabled && !was_on) {
                        track = t % 4;
                        song = build_song(track, SR, &mut rng_s);
                        ev_idx = 0;
                        song_frame = 0;
                    }
                }
                AudioCmd::SfxEnabled { enabled, volume } => {
                    sfx_on = enabled;
                    sfx_vol = volume;
                }
                AudioCmd::Event(ev) => {
                    if !sfx_on {
                        continue;
                    }
                    rng_s = rng_s.wrapping_mul(1664525).wrapping_add(1013904223);
                    match ev {
                        AudioEvent::Launch { pan, size } => {
                            voices.push(Voice {
                                kind: 1,
                                start: sfx_frame,
                                len: (SR as f32 * 0.9) as usize,
                                pan,
                                gain: 0.25 + 0.15 * size.clamp(0.4, 1.5),
                                size,
                                phase: 0.0,
                                lp: 0.0,
                                lp2: 0.0,
                                seed: rng_s,
                            });
                        }
                        AudioEvent::Boom {
                            pan,
                            delay,
                            size,
                            crackle,
                        } => {
                            let start = sfx_frame + (delay.clamp(0.25, 1.8) * SR as f32) as usize;
                            voices.push(Voice {
                                kind: 0,
                                start,
                                len: (SR as f32 * 3.2) as usize,
                                pan,
                                gain: 0.5 + 0.35 * size.clamp(0.4, 1.6),
                                size,
                                phase: 0.0,
                                lp: 0.0,
                                lp2: 0.0,
                                seed: rng_s,
                            });
                            if crackle {
                                voices.push(Voice {
                                    kind: 2,
                                    start: start + (0.35 * SR as f32) as usize,
                                    len: (SR as f32 * 2.2) as usize,
                                    pan,
                                    gain: 0.32,
                                    size: 1.0,
                                    phase: 0.0,
                                    lp: 0.0,
                                    lp2: 0.0,
                                    seed: rng_s ^ 0xA5A5_5A5A,
                                });
                            }
                        }
                        AudioEvent::Cracker { pan } => {
                            let n = 12.0f32;
                            voices.push(Voice {
                                kind: 2,
                                start: sfx_frame + (0.05 * SR as f32) as usize,
                                len: (SR as f32 * (0.8 + 0.12 * n as f32)) as usize,
                                pan,
                                gain: 0.18 + 0.03 * n,
                                size: 0.4 + 0.1 * n,
                                phase: 0.0,
                                lp: 1.0,
                                lp2: 0.0,
                                seed: rng_s,
                            });
                        }
                    }
                }
                AudioCmd::Shutdown => {
                    unsafe {
                        let _ = waveOutClose(hwo);
                    }
                    return;
                }
            }
        }

        let any_tine = tines.iter().any(|t| t.live);
        if !music_on && !sfx_on && !any_tine && voices.is_empty() && music_gain < 0.001 {
            thread::sleep(Duration::from_millis(35));
            continue;
        }

        let slot = buf_idx % BUFS;
        buf_idx += 1;

        if prepared[slot] {
            while (hdrs[slot].dwFlags & 1) == 0 {
                thread::sleep(Duration::from_millis(3));
            }
            unsafe {
                let _ = waveOutUnprepareHeader(
                    hwo,
                    &mut hdrs[slot],
                    std::mem::size_of::<WAVEHDR>() as u32,
                );
            }
            prepared[slot] = false;
        }

        let sr_f = SR as f32;
        let att_div = sr_f * 0.0018;
        let target_gain = if music_on { 1.0 } else { 0.0 };
        let out = &mut pcm_bufs[slot];

        for i in 0..CHUNK {
            if music_on {
                while ev_idx < song.events.len() && song.events[ev_idx].frame <= song_frame {
                    let e = &song.events[ev_idx];
                    ev_idx += 1;
                    strike(&mut tines, e.freq, e.vel, sr_f);
                }
                song_frame += 1;
                if ev_idx >= song.events.len() && song_frame > song.end_frame {
                    track = (track + 1) % 4;
                    song = build_song(track, SR, &mut rng_s);
                    ev_idx = 0;
                    song_frame = 0;
                }
            }

            let mut acc = 0.0f32;
            for t in &mut tines {
                if !t.live {
                    continue;
                }
                let mut sum = 0.0f32;
                for k in 0..PARTIALS {
                    let ph = t.phase[k];
                    let fidx = ph * TABLE_N as f32;
                    let idx = (fidx as usize).min(TABLE_N - 1);
                    let frac = fidx - idx as f32;
                    sum += (table[idx] + (table[idx + 1] - table[idx]) * frac) * t.amp[k];
                    let mut np = ph + t.inc[k];
                    if np >= 1.0 {
                        np -= 1.0;
                    }
                    t.phase[k] = np;
                    t.amp[k] *= t.dec[k];
                }
                let att = (t.age as f32 / att_div).min(1.0);
                t.age = t.age.saturating_add(1);
                acc += sum * att;
                if t.amp[0] < 0.0002 {
                    t.live = false;
                }
            }

            music_gain += (target_gain - music_gain) * 0.0004;
            let dry_m = (acc * 0.22 * music_gain * music_vol).tanh();
            let (wet_l, wet_r) = reverb.process(dry_m);
            let ml = dry_m * 0.72 + wet_l * 0.28;
            let mr = dry_m * 0.72 + wet_r * 0.28;

            let mut fl = 0.0f32;
            let mut fr = 0.0f32;
            let cur_f = sfx_frame + i;
            for v in &mut voices {
                if cur_f < v.start || cur_f >= v.start + v.len {
                    continue;
                }
                let x = (cur_f - v.start) as f32 / sr_f;
                v.seed = v.seed.wrapping_mul(1664525).wrapping_add(1013904223);
                let white = (v.seed >> 8) as f32 / (1u32 << 24) as f32 * 2.0 - 1.0;
                let s = match v.kind {
                    0 => {
                        let f = 46.0 + 70.0 * (-x * 9.0).exp();
                        v.phase += f / sr_f;
                        let body = (v.phase * 2.0 * PI).sin() * (-x * 5.5).exp() * 0.9;
                        let cut = 0.06 * (-x * 2.2).exp() + 0.012;
                        v.lp += (white - v.lp) * cut;
                        v.lp2 += (v.lp - v.lp2) * cut;
                        let env = (1.0 - (-x * 260.0).exp()) * (-x * (2.4 / v.size.max(0.4))).exp();
                        (body + v.lp2 * 7.0) * env
                    }
                    1 => {
                        let thump = (2.0 * PI * (70.0 - 30.0 * x) * x).sin() * (-x * 30.0).exp() * 0.8;
                        v.lp += (white - v.lp) * 0.08;
                        thump + v.lp * (-x * 3.0).exp() * 0.25 * (1.0 - (-x * 40.0).exp())
                    }
                    _ => {
                        let rate_now = 900.0 * (-x * 2.6).exp() * v.size.max(0.4);
                        if ((v.seed & 0xFFFF) as f32 / 65536.0) < rate_now / sr_f {
                            v.lp = 1.0;
                        }
                        v.lp *= 0.86;
                        white * v.lp * 0.7
                    }
                };
                let gl = (0.5 * (1.0 - v.pan)).sqrt() * v.gain * sfx_vol;
                let gr = (0.5 * (1.0 + v.pan)).sqrt() * v.gain * sfx_vol;
                fl += s * gl;
                fr += s * gr;
            }

            let l_in = ml + fl;
            let r_in = mr + fr;
            let peak = l_in.abs().max(r_in.abs());
            let want = if peak > 0.85 { 0.85 / peak } else { 1.0 };
            limiter += (want - limiter) * if want < limiter { 0.02 } else { 0.0005 };
            out[i * 2] = ((l_in * limiter).tanh() * 26000.0).clamp(-32767.0, 32767.0) as i16;
            out[i * 2 + 1] = ((r_in * limiter).tanh() * 26000.0).clamp(-32767.0, 32767.0) as i16;
        }
        sfx_frame += CHUNK;
        voices.retain(|v| sfx_frame < v.start + v.len);

        hdrs[slot] = WAVEHDR {
            lpData: windows::core::PSTR(out.as_mut_ptr() as *mut u8),
            dwBufferLength: (out.len() * 2) as u32,
            ..Default::default()
        };
        unsafe {
            if waveOutPrepareHeader(hwo, &mut hdrs[slot], std::mem::size_of::<WAVEHDR>() as u32) == 0
            {
                let _ = waveOutWrite(hwo, &mut hdrs[slot], std::mem::size_of::<WAVEHDR>() as u32);
                prepared[slot] = true;
            }
        }
    }
}
