//! Sounds for messages and calls, like the website (server/lib/sounds.ts): your ringtone, calling
//! sound and message sound are "builtin:<id>" (made from notes here, the same way), a sound file's
//! URL (yours or from the community library, decoded once and kept), or "builtin:none".

use parking_lot::Mutex;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

pub const RATE: u32 = 48_000;
pub type Clip = Arc<Vec<f32>>;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Ringtone,
    Calling,
    Message,
}

impl Kind {
    pub fn default_choice(self) -> &'static str {
        match self {
            Kind::Ringtone => "builtin:classic",
            Kind::Calling => "builtin:dial",
            Kind::Message => "builtin:ding",
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Kind::Ringtone => "ringtone",
            Kind::Calling => "calling",
            Kind::Message => "message",
        }
    }
}

#[derive(Clone, Copy)]
enum Wave {
    Sine,
    Triangle,
    Square,
}

/// (start s, length s, Hz, wave, volume)
type Note = (f32, f32, f32, Wave, f32);

pub struct Builtin {
    pub id: &'static str,
    pub name: &'static str,
    /// a looping call sound starts again every this many seconds
    pub period: f32,
    notes: fn() -> Vec<Note>,
}

use Wave::*;
pub const BUILTIN: &[Builtin] = &[
    Builtin { id: "ding", name: "Ding", period: 2.0, notes: || vec![(0.0, 0.35, 784.0, Sine, 0.06)] },
    Builtin { id: "pop", name: "Pop", period: 1.5, notes: || vec![(0.0, 0.08, 1200.0, Sine, 0.09), (0.03, 0.12, 600.0, Sine, 0.05)] },
    Builtin { id: "blip", name: "Blip", period: 1.5, notes: || vec![(0.0, 0.07, 988.0, Triangle, 0.08), (0.09, 0.1, 1319.0, Triangle, 0.08)] },
    Builtin { id: "knock", name: "Knock", period: 1.5, notes: || vec![(0.0, 0.06, 180.0, Triangle, 0.25), (0.16, 0.06, 180.0, Triangle, 0.25)] },
    Builtin { id: "classic", name: "Classic", period: 2.0, notes: || vec![(0.0, 0.25, 880.0, Sine, 0.08), (0.35, 0.25, 880.0, Sine, 0.08)] },
    Builtin { id: "dial", name: "Dial tone", period: 3.0, notes: || vec![(0.0, 0.9, 440.0, Sine, 0.07)] },
    Builtin {
        id: "chime",
        name: "Chime",
        period: 2.4,
        notes: || [523.25, 659.25, 783.99, 1046.5].iter().enumerate().map(|(i, f)| (i as f32 * 0.14, 0.6, *f, Sine, 0.08)).collect(),
    },
    Builtin {
        id: "marimba",
        name: "Marimba",
        period: 1.8,
        notes: || [784.0, 988.0, 784.0, 1175.0].iter().enumerate().map(|(i, f)| (i as f32 * 0.12, 0.3, *f, Triangle, 0.12)).collect(),
    },
    Builtin {
        id: "retro",
        name: "Retro",
        period: 2.0,
        notes: || [660.0, 880.0, 660.0, 990.0, 1320.0].iter().enumerate().map(|(i, f)| (i as f32 * 0.09, 0.08, *f, Square, 0.04)).collect(),
    },
    Builtin { id: "soft", name: "Soft", period: 3.2, notes: || vec![(0.0, 1.4, 392.0, Sine, 0.06), (0.2, 1.2, 587.33, Sine, 0.04)] },
    Builtin {
        id: "pulse",
        name: "Pulse",
        period: 1.5,
        notes: || (0..3).map(|i| (i as f32 * 0.2, 0.12, 1000.0, Square, 0.03)).collect(),
    },
];

fn builtin(id: &str) -> Option<&'static Builtin> {
    BUILTIN.iter().find(|b| b.id == id)
}

/// The notes as sound: each rises in 15 ms and fades out exponentially (WebAudio's
/// linearRamp + exponentialRamp), padded with silence to `len` seconds.
fn render(b: &Builtin, len: f32) -> Vec<f32> {
    let notes = (b.notes)();
    let end = notes.iter().map(|n| n.0 + n.1 + 0.05).fold(len, f32::max);
    let mut out = vec![0f32; (end * RATE as f32) as usize];
    for (at, l, f, w, vol) in notes {
        let start = (at * RATE as f32) as usize;
        let n = ((l + 0.05) * RATE as f32) as usize;
        for i in 0..n {
            let t = i as f32 / RATE as f32;
            let env = if t < 0.015 { vol * t / 0.015 } else { vol * (0.0001f32 / vol).powf(((t - 0.015) / (l - 0.015).max(0.001)).min(1.0)) };
            let env = if t > l { 0.0 } else { env };
            let ph = (t * f).fract();
            let s = match w {
                Sine => (ph * std::f32::consts::TAU).sin(),
                Triangle => 1.0 - 4.0 * (ph - 0.5).abs(),
                Square => if ph < 0.5 { 1.0 } else { -1.0 },
            };
            if let Some(o) = out.get_mut(start + i) {
                *o += s * env * 2.5;
            }
        }
    }
    out
}

fn cache() -> &'static Mutex<HashMap<String, Clip>> {
    static C: OnceLock<Mutex<HashMap<String, Clip>>> = OnceLock::new();
    C.get_or_init(Default::default)
}

/// The sound for a choice, ready to play (downloads and decodes a file the first time; None if it
/// can't be had - the caller plays the default built-in one).
pub fn clip(choice: &str, looping: bool) -> Option<(Clip, f32)> {
    if let Some(id) = choice.strip_prefix("builtin:") {
        let b = builtin(id)?;
        let key = format!("{choice}|{looping}");
        if let Some(c) = cache().lock().get(&key) {
            return Some((c.clone(), b.period));
        }
        let c: Clip = Arc::new(render(b, if looping { b.period } else { 0.0 }));
        cache().lock().insert(key, c.clone());
        return Some((c, b.period));
    }
    if !(choice.starts_with("https://") || choice.starts_with("http://")) {
        return None;
    }
    if let Some(c) = cache().lock().get(choice) {
        let len = c.len() as f32 / RATE as f32;
        return Some((c.clone(), len));
    }
    let bytes = crate::api::fetch_bytes(choice, 2 << 20)?;
    let pcm = decode(bytes)?;
    let c: Clip = Arc::new(pcm);
    cache().lock().insert(choice.to_string(), c.clone());
    let len = c.len() as f32 / RATE as f32;
    Some((c, len))
}

/// mp3, ogg, wav, flac, m4a/aac -> mono 48 kHz (at most 30 s).
fn decode(bytes: Vec<u8>) -> Option<Vec<f32>> {
    use symphonia::core::audio::SampleBuffer;
    use symphonia::core::codecs::DecoderOptions;
    use symphonia::core::formats::FormatOptions;
    use symphonia::core::io::MediaSourceStream;
    use symphonia::core::meta::MetadataOptions;
    use symphonia::core::probe::Hint;
    let mss = MediaSourceStream::new(Box::new(std::io::Cursor::new(bytes)), Default::default());
    let probed = symphonia::default::get_probe().format(&Hint::new(), mss, &FormatOptions::default(), &MetadataOptions::default()).ok()?;
    let mut format = probed.format;
    let track = format.default_track()?.clone();
    let mut dec = symphonia::default::get_codecs().make(&track.codec_params, &DecoderOptions::default()).ok()?;
    let rate = track.codec_params.sample_rate.unwrap_or(RATE);
    let mut mono: Vec<f32> = Vec::new();
    while let Ok(packet) = format.next_packet() {
        if packet.track_id() != track.id {
            continue;
        }
        let Ok(buf) = dec.decode(&packet) else { continue };
        let spec = *buf.spec();
        let ch = spec.channels.count().max(1);
        let mut sb = SampleBuffer::<f32>::new(buf.capacity() as u64, spec);
        sb.copy_interleaved_ref(buf);
        for f in sb.samples().chunks(ch) {
            mono.push(f.iter().sum::<f32>() / ch as f32);
        }
        if mono.len() > rate as usize * 30 {
            break;
        }
    }
    if mono.is_empty() {
        return None;
    }
    // linear resample to 48 kHz
    if rate == RATE {
        return Some(mono);
    }
    let n = (mono.len() as u64 * RATE as u64 / rate as u64) as usize;
    let step = rate as f64 / RATE as f64;
    Some((0..n).map(|i| {
        let x = i as f64 * step;
        let j = x as usize;
        let k = (x - j as f64) as f32;
        let a = mono[j.min(mono.len() - 1)];
        let b = mono[(j + 1).min(mono.len() - 1)];
        a + (b - a) * k
    }).collect())
}

/// Plays something now: once, or looping until the handle is dropped.
pub struct Playing {
    stop: Arc<AtomicBool>,
}

impl Drop for Playing {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl Playing {
    pub fn done(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }
}

/// The speakers sounds play on (Settings -> Voice: Speakers; "" = the computer's default).
static SPEAKERS: Mutex<String> = Mutex::new(String::new());
/// What calls sound like (your ringtone and calling sound), for the call engine.
static CALL_SOUNDS: Mutex<(String, String)> = Mutex::new((String::new(), String::new()));

pub fn set_speakers(s: &str) {
    *SPEAKERS.lock() = s.to_string();
}

pub fn set_call_sounds(ringtone: Option<&str>, calling: Option<&str>) {
    *CALL_SOUNDS.lock() = (ringtone.unwrap_or("").to_string(), calling.unwrap_or("").to_string());
}

/// The call sound for ringing (incoming) or calling someone (outgoing).
pub fn call_sound(incoming: bool) -> Playing {
    let c = CALL_SOUNDS.lock().clone();
    if incoming { start(&c.0, Kind::Ringtone, true) } else { start(&c.1, Kind::Calling, true) }
}

/// Start a sound. A file that can't be played falls back to the built-in default.
pub fn start(choice: &str, kind: Kind, looping: bool) -> Playing {
    let stop = Arc::new(AtomicBool::new(false));
    let pick = if choice.is_empty() { kind.default_choice().to_string() } else { choice.to_string() };
    if pick == "builtin:none" {
        stop.store(true, Ordering::Relaxed);
        return Playing { stop };
    }
    let s2 = stop.clone();
    std::thread::Builder::new()
        .name("sound".into())
        .spawn(move || {
            let Some((pcm, period)) = clip(&pick, looping).or_else(|| clip(kind.default_choice(), looping)) else { return };
            if s2.load(Ordering::Relaxed) {
                return;
            }
            let cap = if looping { usize::MAX } else { RATE as usize * 10 };
            play_blocking(pcm, if looping { Some(period) } else { None }, cap, s2.clone());
            s2.store(true, Ordering::Relaxed);
        })
        .ok();
    Playing { stop }
}

/// A message sound, once.
pub fn play_once(choice: Option<&str>, kind: Kind) {
    let p = start(choice.unwrap_or(""), kind, false);
    std::mem::forget(p); // runs to its end
}

fn play_blocking(pcm: Clip, period: Option<f32>, cap: usize, stop: Arc<AtomicBool>) {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    let host = cpal::default_host();
    let want = SPEAKERS.lock().clone();
    let dev = if want.is_empty() {
        host.default_output_device()
    } else {
        host.output_devices().ok().and_then(|mut it| it.find(|d| d.description().ok().is_some_and(|x| x.name() == want))).or_else(|| host.default_output_device())
    };
    let Some(d) = dev else { return };
    let Ok(cfg) = d.default_output_config() else { return };
    let rate = cfg.sample_rate() as f64;
    let channels = cfg.channels() as usize;
    let loop_len = period.map(|p| ((p as f64 * RATE as f64) as usize).max(pcm.len()));
    let total = loop_len.map(|_| usize::MAX).unwrap_or(pcm.len()).min(cap);
    let pos = Arc::new(Mutex::new(0f64));
    let finished = Arc::new(AtomicBool::new(false));
    let step = RATE as f64 / rate;
    let (p2, f2, pcm2) = (pos.clone(), finished.clone(), pcm.clone());
    let next = move || -> f32 {
        let mut p = p2.lock();
        let i = *p as usize;
        if i >= total {
            f2.store(true, Ordering::Relaxed);
            return 0.0;
        }
        *p += step;
        let j = match loop_len {
            Some(l) => i % l,
            None => i,
        };
        pcm2.get(j).copied().unwrap_or(0.0) * 0.9
    };
    let stream = match cfg.sample_format() {
        cpal::SampleFormat::F32 => d.build_output_stream::<f32, _, _>(
            cfg.config(),
            move |data: &mut [f32], _| {
                for f in data.chunks_mut(channels) {
                    let s = next();
                    f.iter_mut().for_each(|x| *x = s);
                }
            },
            |_| {},
            None,
        ),
        cpal::SampleFormat::I16 => d.build_output_stream::<i16, _, _>(
            cfg.config(),
            move |data: &mut [i16], _| {
                for f in data.chunks_mut(channels) {
                    let s = (next().clamp(-1.0, 1.0) * 32767.0) as i16;
                    f.iter_mut().for_each(|x| *x = s);
                }
            },
            |_| {},
            None,
        ),
        _ => return,
    };
    let Ok(stream) = stream else { return };
    if stream.play().is_err() {
        return;
    }
    while !stop.load(Ordering::Relaxed) && !finished.load(Ordering::Relaxed) {
        std::thread::sleep(std::time::Duration::from_millis(30));
    }
    // let the device play out what it has
    std::thread::sleep(std::time::Duration::from_millis(60));
    drop(stream);
}

#[cfg(test)]
mod tests {
    #[test]
    fn builtins_render() {
        for b in super::BUILTIN {
            let (c, period) = super::clip(&format!("builtin:{}", b.id), true).unwrap();
            assert!(c.len() as f32 >= period * super::RATE as f32 - 1.0, "{}", b.id);
            let peak = c.iter().fold(0f32, |m, x| m.max(x.abs()));
            assert!(peak > 0.05 && peak < 1.0, "{} peak {peak}", b.id);
        }
        assert!(super::clip("builtin:nope", false).is_none());
        assert!(super::clip("file:///etc/passwd", false).is_none());
    }
}
