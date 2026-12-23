//! Sound and pictures for calls: the microphone and speakers (cpal), Opus, how loud each person is,
//! H.264 for shared screens (OpenH264), and the SDP tags the Jace apps add to descriptions.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use parking_lot::Mutex;
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

pub const RATE: u32 = 48_000;
/// 20 ms of sound at 48 kHz: one Opus packet.
pub const FRAME: usize = 960;

// ------------------------------------------------------------------------------------ Opus

#[cfg(target_os = "linux")]
mod opus_impl {
    //! Linux: the system's libopus, loaded when a call starts (every desktop has it, and the app
    //! still starts without it).
    use std::ffi::c_void;
    use std::sync::OnceLock;

    type EncCreate = unsafe extern "C" fn(i32, i32, i32, *mut i32) -> *mut c_void;
    type EncodeFloat = unsafe extern "C" fn(*mut c_void, *const f32, i32, *mut u8, i32) -> i32;
    type EncCtl = unsafe extern "C" fn(*mut c_void, i32, ...) -> i32;
    type Destroy = unsafe extern "C" fn(*mut c_void);
    type DecCreate = unsafe extern "C" fn(i32, i32, *mut i32) -> *mut c_void;
    type DecodeFloat = unsafe extern "C" fn(*mut c_void, *const u8, i32, *mut f32, i32, i32) -> i32;

    struct Lib {
        _lib: libloading::Library,
        enc_create: EncCreate,
        encode: EncodeFloat,
        enc_ctl: EncCtl,
        enc_destroy: Destroy,
        dec_create: DecCreate,
        decode: DecodeFloat,
        dec_destroy: Destroy,
    }

    fn lib() -> Option<&'static Lib> {
        static LIB: OnceLock<Option<Lib>> = OnceLock::new();
        LIB.get_or_init(|| unsafe {
            let l = ["libopus.so.0", "libopus.so"].iter().find_map(|n| libloading::Library::new(n).ok())?;
            Some(Lib {
                enc_create: *l.get::<EncCreate>(b"opus_encoder_create\0").ok()?,
                encode: *l.get::<EncodeFloat>(b"opus_encode_float\0").ok()?,
                enc_ctl: *l.get::<EncCtl>(b"opus_encoder_ctl\0").ok()?,
                enc_destroy: *l.get::<Destroy>(b"opus_encoder_destroy\0").ok()?,
                dec_create: *l.get::<DecCreate>(b"opus_decoder_create\0").ok()?,
                decode: *l.get::<DecodeFloat>(b"opus_decode_float\0").ok()?,
                dec_destroy: *l.get::<Destroy>(b"opus_decoder_destroy\0").ok()?,
                _lib: l,
            })
        })
        .as_ref()
    }

    pub struct Encoder(*mut c_void);
    unsafe impl Send for Encoder {}
    impl Encoder {
        pub fn new() -> Option<Encoder> {
            let l = lib()?;
            let mut err = 0;
            // 2048 = OPUS_APPLICATION_VOIP
            let p = unsafe { (l.enc_create)(super::RATE as i32, 1, 2048, &mut err) };
            if p.is_null() || err != 0 {
                return None;
            }
            // 4002 = OPUS_SET_BITRATE, 4012 = OPUS_SET_INBAND_FEC
            unsafe {
                (l.enc_ctl)(p, 4002, 32_000i32);
                (l.enc_ctl)(p, 4012, 1i32);
            }
            Some(Encoder(p))
        }
        pub fn encode(&mut self, pcm: &[f32], out: &mut [u8]) -> usize {
            let l = lib().unwrap();
            let n = unsafe { (l.encode)(self.0, pcm.as_ptr(), pcm.len() as i32, out.as_mut_ptr(), out.len() as i32) };
            n.max(0) as usize
        }
    }
    impl Drop for Encoder {
        fn drop(&mut self) {
            if let Some(l) = lib() {
                unsafe { (l.enc_destroy)(self.0) }
            }
        }
    }

    pub struct Decoder(*mut c_void);
    unsafe impl Send for Decoder {}
    impl Decoder {
        pub fn new() -> Option<Decoder> {
            let l = lib()?;
            let mut err = 0;
            let p = unsafe { (l.dec_create)(super::RATE as i32, 1, &mut err) };
            if p.is_null() || err != 0 {
                return None;
            }
            Some(Decoder(p))
        }
        pub fn decode(&mut self, data: &[u8], out: &mut [f32]) -> usize {
            let l = lib().unwrap();
            let n = unsafe { (l.decode)(self.0, data.as_ptr(), data.len() as i32, out.as_mut_ptr(), out.len() as i32, 0) };
            n.max(0) as usize
        }
    }
    impl Drop for Decoder {
        fn drop(&mut self) {
            if let Some(l) = lib() {
                unsafe { (l.dec_destroy)(self.0) }
            }
        }
    }
}

#[cfg(not(target_os = "linux"))]
mod opus_impl {
    pub struct Encoder(opus::Encoder);
    impl Encoder {
        pub fn new() -> Option<Encoder> {
            let mut e = opus::Encoder::new(super::RATE, opus::Channels::Mono, opus::Application::Voip).ok()?;
            let _ = e.set_bitrate(opus::Bitrate::Bits(32_000));
            let _ = e.set_inband_fec(true);
            Some(Encoder(e))
        }
        pub fn encode(&mut self, pcm: &[f32], out: &mut [u8]) -> usize {
            self.0.encode_float(pcm, out).unwrap_or(0)
        }
    }
    pub struct Decoder(opus::Decoder);
    impl Decoder {
        pub fn new() -> Option<Decoder> {
            opus::Decoder::new(super::RATE, opus::Channels::Mono).ok().map(Decoder)
        }
        pub fn decode(&mut self, data: &[u8], out: &mut [f32]) -> usize {
            self.0.decode_float(data, out, false).unwrap_or(0)
        }
    }
}

pub use opus_impl::{Decoder as OpusDecoder, Encoder as OpusEncoder};

// ----------------------------------------------------------------------------------- sound

/// Turns one sample rate into another (linear: plenty for voice).
pub struct Resampler {
    step: f64,
    pos: f64,
    last: f32,
}

impl Resampler {
    pub fn new(from: u32, to: u32) -> Self {
        Resampler { step: from as f64 / to as f64, pos: 0.0, last: 0.0 }
    }
    pub fn run(&mut self, input: &[f32], out: &mut Vec<f32>) {
        if (self.step - 1.0).abs() < 1e-9 {
            out.extend_from_slice(input);
            return;
        }
        // pos is where the next output sample sits, counted from `last` (index -1)
        while self.pos < input.len() as f64 {
            let i = self.pos.floor();
            let f = (self.pos - i) as f32;
            let a = if i < 1.0 { self.last } else { input[i as usize - 1] };
            let b = input[(i as usize).min(input.len() - 1)];
            out.push(a + (b - a) * f);
            self.pos += self.step;
        }
        self.pos -= input.len() as f64;
        self.last = *input.last().unwrap_or(&0.0);
    }
}

/// How loud 20 ms of sound is (0..1, roughly: speech sits around 0.1-0.5).
pub fn level(pcm: &[f32]) -> f32 {
    if pcm.is_empty() {
        return 0.0;
    }
    let rms = (pcm.iter().map(|s| s * s).sum::<f32>() / pcm.len() as f32).sqrt();
    (rms * 4.0).min(1.0)
}

/// Sound from one person, waiting to be played (at the speakers' rate).
struct Incoming {
    buf: VecDeque<f32>,
    started: bool,
    resampler: Resampler,
    volume: f32,
}

/// The microphone and speakers for a call or a voice room. Sound from the microphone comes out as
/// Opus packets on `packets`; sound for the speakers goes in with `play`.
pub struct Audio {
    stop: Arc<AtomicBool>,
    pub muted: Arc<AtomicBool>,
    pub deafened: Arc<AtomicBool>,
    incoming: Arc<Mutex<HashMap<String, Incoming>>>,
    out_rate: Arc<Mutex<u32>>,
    pub levels: Arc<Mutex<HashMap<String, f32>>>,
    pub has_mic: bool,
}

pub fn device_names() -> (Vec<String>, Vec<String>) {
    let host = cpal::default_host();
    let name = |d: &cpal::Device| d.description().ok().map(|x| x.name().to_string());
    let ins = host.input_devices().map(|d| d.filter_map(|x| name(&x)).collect()).unwrap_or_default();
    let outs = host.output_devices().map(|d| d.filter_map(|x| name(&x)).collect()).unwrap_or_default();
    (ins, outs)
}

fn pick(devices: Option<impl Iterator<Item = cpal::Device>>, want: &str, default: Option<cpal::Device>) -> Option<cpal::Device> {
    if !want.is_empty() {
        if let Some(d) = devices.and_then(|mut it| it.find(|d| d.description().ok().is_some_and(|x| x.name() == want))) {
            return Some(d);
        }
    }
    default
}

/// One frame of samples from the device as mono f32.
fn to_mono<T: Copy>(data: &[T], channels: usize, conv: impl Fn(T) -> f32, out: &mut Vec<f32>) {
    out.clear();
    if channels <= 1 {
        out.extend(data.iter().map(|s| conv(*s)));
    } else {
        out.extend(data.chunks(channels).map(|c| c.iter().map(|s| conv(*s)).sum::<f32>() / channels as f32));
    }
}

impl Audio {
    /// Opens the microphone (if there is one) and the speakers. `packets` gets one Opus packet
    /// every 20 ms while the microphone is on and you're not muted.
    pub fn start(mic: &str, speakers: &str, me: String, packets: tokio::sync::mpsc::UnboundedSender<Vec<u8>>) -> Audio {
        let stop = Arc::new(AtomicBool::new(false));
        let muted = Arc::new(AtomicBool::new(false));
        let deafened = Arc::new(AtomicBool::new(false));
        let incoming: Arc<Mutex<HashMap<String, Incoming>>> = Arc::new(Mutex::new(HashMap::new()));
        let out_rate = Arc::new(Mutex::new(RATE));
        let levels = Arc::new(Mutex::new(HashMap::new()));
        let (ready_tx, ready_rx) = std::sync::mpsc::channel::<bool>();
        {
            let (stop, muted, deafened, incoming, out_rate, levels) = (stop.clone(), muted.clone(), deafened.clone(), incoming.clone(), out_rate.clone(), levels.clone());
            let (mic, speakers) = (mic.to_string(), speakers.to_string());
            // cpal's streams have to stay on the thread that made them on some systems
            std::thread::Builder::new()
                .name("call-audio".into())
                .spawn(move || {
                    let host = cpal::default_host();
                    // "-": no device (tests)
                    let input = if mic == "-" { None } else { pick(host.input_devices().ok(), &mic, host.default_input_device()) };
                    let output = if speakers == "-" { None } else { pick(host.output_devices().ok(), &speakers, host.default_output_device()) };
                    let in_stream = input.and_then(|d| open_mic(&d, me, muted, levels.clone(), packets));
                    let out_stream = output.and_then(|d| open_speakers(&d, incoming, deafened, out_rate));
                    let _ = ready_tx.send(in_stream.is_some());
                    while !stop.load(Ordering::Relaxed) {
                        std::thread::sleep(std::time::Duration::from_millis(100));
                    }
                    drop(in_stream);
                    drop(out_stream);
                })
                .ok();
        }
        let has_mic = ready_rx.recv_timeout(std::time::Duration::from_secs(5)).unwrap_or(false);
        Audio { stop, muted, deafened, incoming, out_rate, levels, has_mic }
    }

    /// Someone's decoded sound (48 kHz mono).
    pub fn play(&self, who: &str, pcm: &[f32]) {
        let rate = *self.out_rate.lock();
        let mut map = self.incoming.lock();
        let e = map.entry(who.to_string()).or_insert_with(|| Incoming { buf: VecDeque::new(), started: false, resampler: Resampler::new(RATE, rate), volume: 1.0 });
        if self.deafened.load(Ordering::Relaxed) {
            e.buf.clear();
            return;
        }
        let mut out = Vec::with_capacity(pcm.len() * rate as usize / RATE as usize + 2);
        e.resampler.run(pcm, &mut out);
        for s in out {
            e.buf.push_back(s * e.volume);
        }
        // more than 250 ms waiting: drop the oldest (catch up after a hiccup)
        let max = rate as usize / 4;
        while e.buf.len() > max {
            e.buf.pop_front();
        }
    }

    pub fn forget(&self, who: &str) {
        self.incoming.lock().remove(who);
        self.levels.lock().remove(who);
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn open_mic(d: &cpal::Device, me: String, muted: Arc<AtomicBool>, levels: Arc<Mutex<HashMap<String, f32>>>, packets: tokio::sync::mpsc::UnboundedSender<Vec<u8>>) -> Option<cpal::Stream> {
    let cfg = d.default_input_config().ok()?;
    let channels = cfg.channels() as usize;
    let rate = cfg.sample_rate();
    let format = cfg.sample_format();
    let mut enc = OpusEncoder::new()?;
    let mut resampler = Resampler::new(rate, RATE);
    let mut pending: Vec<f32> = Vec::with_capacity(FRAME * 4);
    let mut mono: Vec<f32> = Vec::new();
    let mut packet = vec![0u8; 1500];
    let mut handle = move |mono: &Vec<f32>| {
        resampler.run(mono, &mut pending);
        while pending.len() >= FRAME {
            let frame: Vec<f32> = pending.drain(..FRAME).collect();
            let lvl = level(&frame);
            if muted.load(Ordering::Relaxed) {
                levels.lock().insert(me.clone(), 0.0);
                continue;
            }
            levels.lock().insert(me.clone(), lvl);
            let n = enc.encode(&frame, &mut packet);
            if n > 0 {
                let _ = packets.send(packet[..n].to_vec());
            }
        }
    };
    let err = |e| eprintln!("microphone: {e}");
    let stream = match format {
        cpal::SampleFormat::I16 => d
            .build_input_stream::<i16, _, _>(
                cfg.config(),
                move |data, _| {
                    to_mono(data, channels, |s| s as f32 / 32768.0, &mut mono);
                    handle(&mono)
                },
                err,
                None,
            )
            .ok()?,
        cpal::SampleFormat::U16 => d
            .build_input_stream::<u16, _, _>(
                cfg.config(),
                move |data, _| {
                    to_mono(data, channels, |s| (s as f32 - 32768.0) / 32768.0, &mut mono);
                    handle(&mono)
                },
                err,
                None,
            )
            .ok()?,
        cpal::SampleFormat::I32 => d
            .build_input_stream::<i32, _, _>(
                cfg.config(),
                move |data, _| {
                    to_mono(data, channels, |s| s as f32 / 2147483648.0, &mut mono);
                    handle(&mono)
                },
                err,
                None,
            )
            .ok()?,
        _ => d
            .build_input_stream::<f32, _, _>(
                cfg.config(),
                move |data, _| {
                    to_mono(data, channels, |s| s, &mut mono);
                    handle(&mono)
                },
                err,
                None,
            )
            .ok()?,
    };
    stream.play().ok()?;
    Some(stream)
}

fn open_speakers(d: &cpal::Device, incoming: Arc<Mutex<HashMap<String, Incoming>>>, deafened: Arc<AtomicBool>, out_rate: Arc<Mutex<u32>>) -> Option<cpal::Stream> {
    let cfg = d.default_output_config().ok()?;
    let channels = cfg.channels() as usize;
    let rate = cfg.sample_rate();
    *out_rate.lock() = rate;
    for e in incoming.lock().values_mut() {
        e.resampler = Resampler::new(RATE, rate);
    }
    let format = cfg.sample_format();
    // 60 ms waiting before someone's sound starts (smooths out the network)
    let prebuffer = rate as usize * 6 / 100;
    let mix = move |frames: usize, out: &mut dyn FnMut(usize, f32)| {
        let mut map = incoming.lock();
        let deaf = deafened.load(Ordering::Relaxed);
        for i in 0..frames {
            let mut s = 0.0f32;
            if !deaf {
                for e in map.values_mut() {
                    if !e.started {
                        if e.buf.len() >= prebuffer {
                            e.started = true;
                        } else {
                            continue;
                        }
                    }
                    match e.buf.pop_front() {
                        Some(v) => s += v,
                        None => e.started = false,
                    }
                }
            }
            out(i, s.clamp(-1.0, 1.0));
        }
    };
    let err = |e| eprintln!("speakers: {e}");
    let stream = match format {
        cpal::SampleFormat::I16 => d
            .build_output_stream::<i16, _, _>(
                cfg.config(),
                move |data: &mut [i16], _| {
                    let frames = data.len() / channels;
                    mix(frames, &mut |i, s| {
                        for c in 0..channels {
                            data[i * channels + c] = (s * 32767.0) as i16;
                        }
                    })
                },
                err,
                None,
            )
            .ok()?,
        cpal::SampleFormat::I32 => d
            .build_output_stream::<i32, _, _>(
                cfg.config(),
                move |data: &mut [i32], _| {
                    let frames = data.len() / channels;
                    mix(frames, &mut |i, s| {
                        for c in 0..channels {
                            data[i * channels + c] = (s as f64 * 2147483647.0) as i32;
                        }
                    })
                },
                err,
                None,
            )
            .ok()?,
        _ => d
            .build_output_stream::<f32, _, _>(
                cfg.config(),
                move |data: &mut [f32], _| {
                    let frames = data.len() / channels;
                    mix(frames, &mut |i, s| {
                        for c in 0..channels {
                            data[i * channels + c] = s;
                        }
                    })
                },
                err,
                None,
            )
            .ok()?,
    };
    stream.play().ok()?;
    Some(stream)
}

// ----------------------------------------------------------------------------- tones

/// Ringing and calling sounds, played on their own (no microphone needed).
pub struct Tone {
    stop: Arc<AtomicBool>,
}

impl Tone {
    /// incoming: a two-note ring every 2 s; outgoing: a soft beep every 3 s.
    pub fn start(incoming: bool, speakers: &str) -> Tone {
        let stop = Arc::new(AtomicBool::new(false));
        let s2 = stop.clone();
        let speakers = speakers.to_string();
        std::thread::Builder::new()
            .name("call-tone".into())
            .spawn(move || {
                let host = cpal::default_host();
                let Some(d) = pick(host.output_devices().ok(), &speakers, host.default_output_device()) else { return };
                let Ok(cfg) = d.default_output_config() else { return };
                if cfg.sample_format() != cpal::SampleFormat::F32 && cfg.sample_format() != cpal::SampleFormat::I16 {
                    return;
                }
                let rate = cfg.sample_rate() as f32;
                let channels = cfg.channels() as usize;
                let mut t: u64 = 0;
                let period = if incoming { 2.0 } else { 3.0 };
                let mut sample = move || {
                    let secs = t as f32 / rate;
                    t += 1;
                    let p = secs % period;
                    let (on, f) = if incoming {
                        if p < 0.4 { (true, 880.0) } else if p < 0.8 { (true, 660.0) } else { (false, 0.0) }
                    } else if p < 1.0 {
                        (true, 440.0)
                    } else {
                        (false, 0.0)
                    };
                    if !on {
                        return 0.0;
                    }
                    let env = (p * 30.0).min(1.0) * ((if incoming { 0.4 } else { 1.0 } - p % 0.4).max(0.0) * 30.0).min(1.0);
                    let env = if incoming { env } else { (p * 30.0).min(1.0) * ((1.0 - p) * 30.0).min(1.0) };
                    (secs * f * std::f32::consts::TAU).sin() * 0.18 * env
                };
                let stream = if cfg.sample_format() == cpal::SampleFormat::F32 {
                    d.build_output_stream::<f32, _, _>(
                        cfg.config(),
                        move |data: &mut [f32], _| {
                            for f in data.chunks_mut(channels) {
                                let s = sample();
                                f.iter_mut().for_each(|x| *x = s);
                            }
                        },
                        |_| {},
                        None,
                    )
                } else {
                    d.build_output_stream::<i16, _, _>(
                        cfg.config(),
                        move |data: &mut [i16], _| {
                            for f in data.chunks_mut(channels) {
                                let s = (sample() * 32767.0) as i16;
                                f.iter_mut().for_each(|x| *x = s);
                            }
                        },
                        |_| {},
                        None,
                    )
                };
                let Ok(stream) = stream else { return };
                let _ = stream.play();
                while !s2.load(Ordering::Relaxed) {
                    std::thread::sleep(std::time::Duration::from_millis(50));
                }
            })
            .ok();
        Tone { stop }
    }
}

impl Drop for Tone {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

// ----------------------------------------------------------------------------- video

/// A picture to show: RGBA, with a counter that changes with each new frame.
#[derive(Clone)]
pub struct Frame {
    pub width: usize,
    pub height: usize,
    pub rgba: Arc<Vec<u8>>,
    pub seq: u64,
}

/// H.264 frames in, pictures out (decoding runs on its own thread: it can take a few ms).
pub struct VideoDecoder {
    tx: std::sync::mpsc::SyncSender<Vec<u8>>,
}

impl VideoDecoder {
    /// `show` gets each decoded picture; `broken` is called when a keyframe is needed.
    pub fn start(show: impl Fn(Frame) + Send + 'static, broken: impl Fn() + Send + 'static) -> Option<VideoDecoder> {
        let (tx, rx) = std::sync::mpsc::sync_channel::<Vec<u8>>(8);
        std::thread::Builder::new()
            .name("screen-decode".into())
            .spawn(move || {
                let Ok(mut dec) = openh264::decoder::Decoder::new() else { return };
                let mut seq = 0u64;
                let mut buf: Vec<u8> = vec![];
                while let Ok(data) = rx.recv() {
                    match dec.decode(&data) {
                        Ok(Some(yuv)) => {
                            use openh264::formats::YUVSource;
                            let (w, h) = yuv.dimensions();
                            buf.resize(w * h * 4, 0);
                            yuv.write_rgba8(&mut buf);
                            seq += 1;
                            show(Frame { width: w, height: h, rgba: Arc::new(buf.clone()), seq });
                        }
                        Ok(None) => {}
                        Err(_) => broken(),
                    }
                }
            })
            .ok()?;
        Some(VideoDecoder { tx })
    }

    pub fn push(&self, annex_b: Vec<u8>) {
        // a full queue means decoding can't keep up: skip the frame (a keyframe catches up)
        let _ = self.tx.try_send(annex_b);
    }
}

/// Pictures in (BGRA / BGRx bytes), H.264 out. Big screens are scaled down to 1920 wide.
pub struct VideoEncoder {
    enc: openh264::encoder::Encoder,
    frames: u64,
}

impl VideoEncoder {
    pub fn new(fps: f32) -> Option<VideoEncoder> {
        use openh264::encoder::{BitRate, EncoderConfig, FrameRate, RateControlMode, UsageType};
        let cfg = EncoderConfig::new()
            .bitrate(BitRate::from_bps(2_500_000))
            .max_frame_rate(FrameRate::from_hz(fps))
            .usage_type(UsageType::ScreenContentRealTime)
            .rate_control_mode(RateControlMode::Bitrate)
            .skip_frames(true);
        let enc = openh264::encoder::Encoder::with_api_config(openh264::OpenH264API::from_source(), cfg).ok()?;
        Some(VideoEncoder { enc, frames: 0 })
    }

    /// `bgra`: width * height * 4 bytes, `stride` bytes a row; `rgb`: the bytes are R,G,B rather
    /// than B,G,R.
    pub fn encode(&mut self, bgra: &[u8], width: usize, height: usize, stride: usize, rgb: bool) -> Option<Vec<u8>> {
        // scale down (by whole steps: fast, and screens stay sharp)
        let step = width.div_ceil(1920).max(height.div_ceil(1200)).max(1);
        let w = (width / step) & !1;
        let h = (height / step) & !1;
        if w < 16 || h < 16 {
            return None;
        }
        let mut yuv = vec![0u8; w * h * 3 / 2];
        let (yp, uv) = yuv.split_at_mut(w * h);
        let (up, vp) = uv.split_at_mut(w * h / 4);
        let (ri, bi) = if rgb { (0, 2) } else { (2, 0) };
        for y in 0..h {
            let row = &bgra[(y * step) * stride..];
            for x in 0..w {
                let p = &row[x * step * 4..x * step * 4 + 4];
                let (r, g, b) = (p[ri] as i32, p[1] as i32, p[bi] as i32);
                yp[y * w + x] = (((66 * r + 129 * g + 25 * b + 128) >> 8) + 16).clamp(0, 255) as u8;
                if y % 2 == 0 && x % 2 == 0 {
                    let i = (y / 2) * (w / 2) + x / 2;
                    up[i] = (((-38 * r - 74 * g + 112 * b + 128) >> 8) + 128).clamp(0, 255) as u8;
                    vp[i] = (((112 * r - 94 * g - 18 * b + 128) >> 8) + 128).clamp(0, 255) as u8;
                }
            }
        }
        // a keyframe every 4 seconds or so, for people who join or lose packets
        if self.frames % 60 == 0 {
            self.enc.force_intra_frame();
        }
        self.frames += 1;
        let src = openh264::formats::YUVBuffer::from_vec(yuv, w, h);
        self.enc.encode(&src).ok().map(|b| b.to_vec()).filter(|v| !v.is_empty())
    }
}

// ------------------------------------------------------------------------------- SDP

/// What the Jace apps add to a description, read off (and the tags taken out).
#[derive(Default, Debug, Clone)]
pub struct SdpInfo {
    pub sdp: String,
    pub camera: Option<String>,
    pub screen: Option<String>,
    pub moving: bool,
    pub no_yield: bool,
}

const TAG: &str = "a=x-jace-streams:";

pub fn sdp_read(sdp: &str) -> SdpInfo {
    let mut i = SdpInfo::default();
    let mut lines = vec![];
    for line in sdp.split('\n').map(|l| l.trim_end_matches('\r')) {
        if line == "a=x-jace-move" {
            i.moving = true;
        } else if line == "a=x-jace-noyield" {
            i.no_yield = true;
        } else if let Some(rest) = line.strip_prefix(TAG) {
            for part in rest.split(',') {
                let mut kv = part.splitn(2, '=');
                let (k, v) = (kv.next().unwrap_or(""), kv.next().unwrap_or("").trim());
                if !v.is_empty() {
                    match k {
                        "camera" => i.camera = Some(v.to_string()),
                        "screen" => i.screen = Some(v.to_string()),
                        _ => {}
                    }
                }
            }
        } else if !line.starts_with("a=x-jace-") {
            lines.push(line);
        }
    }
    while lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }
    i.sdp = lines.join("\r\n") + "\r\n";
    i
}

/// Our description, tagged: which stream is the screen, and that we can't give way in a clash
/// (this app can't take back an offer, so the others always do).
pub fn sdp_tag(sdp: &str, screen: Option<&str>) -> String {
    let mut s = sdp.trim_end_matches(['\r', '\n']).to_string();
    s.push_str("\r\na=x-jace-noyield\r\n");
    if let Some(sc) = screen {
        s.push_str(&format!("{TAG}screen={sc}\r\n"));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sdp_tags() {
        let s = sdp_tag("v=0\r\no=- 1 1 IN IP4 0.0.0.0\r\n", Some("jace-screen"));
        let r = sdp_read(&s);
        assert!(r.no_yield && !r.moving);
        assert_eq!(r.screen.as_deref(), Some("jace-screen"));
        assert_eq!(r.sdp, "v=0\r\no=- 1 1 IN IP4 0.0.0.0\r\n");
        let r = sdp_read("v=0\na=x-jace-streams:camera=a,screen=b\na=x-jace-move\na=x-jace-other\n");
        assert_eq!((r.camera.as_deref(), r.screen.as_deref(), r.moving), (Some("a"), Some("b"), true));
        assert_eq!(r.sdp, "v=0\r\n");
    }

    #[test]
    fn resampling() {
        let mut r = Resampler::new(44_100, 48_000);
        let mut out = vec![];
        for _ in 0..100 {
            r.run(&[0.5; 441], &mut out);
        }
        assert!((out.len() as i64 - 48_000).abs() <= 2, "{}", out.len());
        assert!(out[10..].iter().all(|s| (s - 0.5).abs() < 1e-6));
    }
}
