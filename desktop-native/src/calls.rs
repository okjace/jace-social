//! Calls, voice rooms and screen sharing, in the app (WebRTC, no browser).
//!
//! The same signalling as the website and the phone apps:
//! - calls with a friend (server/lib/calls.ts): POST /calls offer / answer / hangup / renegotiate /
//!   reanswer, live "call" events, GET /calls?ringing=1 and ?call_id=&after= to catch up;
//! - voice rooms (server voice channels and group chat calls, server/lib/voice.ts): everyone
//!   connects to everyone, the one who joins makes the offers; POST /voice/signal, live
//!   "voice_signal" and "voice" events.
//!
//! Descriptions are sent whole (no trickle ICE). This side can't take back an offer, so ours say
//! `a=x-jace-noyield` and the others give way when both change something at once.
//!
//! Everything runs on a small tokio runtime, started when the first call does. The UI reads
//! `View` (who's in the call, levels, screens) and sends commands.

use crate::api::{Api, enc};
use crate::media::{self, Audio, Frame, Tone, VideoDecoder, VideoEncoder, sdp_read, sdp_tag};
use parking_lot::Mutex;
use rtc::media::Sample;
use rtc::peer_connection::configuration::media_engine::{MIME_TYPE_H264, MIME_TYPE_OPUS};
use rtc::rtp::codec::h264::H264Packet;
use rtc::rtp::packetizer::Depacketizer;
use rtc::rtp_transceiver::rtp_sender::{RTCPFeedback, RTCRtpCodec, RTCRtpCodecParameters, RTCRtpCodingParameters, RTCRtpEncodingParameters, RtpCodecKind};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use webrtc::media_stream::track_local::TrackLocal;
use webrtc::media_stream::track_local::static_sample::TrackLocalStaticSample;
use webrtc::media_stream::track_remote::{TrackRemote, TrackRemoteEvent};
use webrtc::media_stream::MediaStreamTrack;
use webrtc::peer_connection::{
    MediaEngine, PeerConnection, PeerConnectionBuilder, PeerConnectionEventHandler, RTCConfigurationBuilder, RTCIceGatheringState, RTCIceServer, RTCPeerConnectionState,
    RTCSessionDescription, Registry, register_default_interceptors,
};
use webrtc::rtp_transceiver::RtpSender;

/// What the app hears about (shown as toasts, notifications, the incoming call card).
pub enum CallEvent {
    /// something in `View` changed
    Changed,
    /// a call ended (the reason, or empty)
    Ended(String),
    /// a friend is calling (their name)
    Incoming(String),
    Error(String),
    /// the people in a voice room changed (its channel): the app reloads the server's voice list
    Room(String),
}

#[derive(Clone, PartialEq, Debug)]
pub enum Phase {
    Calling,
    Ringing,
    InCall,
}

#[derive(Clone, Debug)]
pub struct DmView {
    pub peer: String,
    pub name: String,
    pub phase: Phase,
    pub since: Option<Instant>,
    pub connected: bool,
}

#[derive(Clone, Debug, Deserialize, Default)]
#[serde(default)]
pub struct Participant {
    pub uuid: String,
    pub muted: bool,
    pub deafened: bool,
    pub streaming: bool,
    pub person: Option<crate::models::Person>,
    pub speaker: Option<bool>,
}

#[derive(Clone, Debug)]
pub struct RoomView {
    pub channel: String,
    pub server: Option<String>,
    pub name: String,
    pub participants: Vec<Participant>,
    pub connecting: bool,
    pub can_speak: bool,
    pub can_stream: bool,
}

#[derive(Clone)]
pub struct Screen {
    pub frame: Frame,
    pub camera: bool,
}

#[derive(Default)]
pub struct View {
    pub dm: Option<DmView>,
    pub room: Option<RoomView>,
    pub muted: bool,
    pub deafened: bool,
    pub sharing: bool,
    pub no_mic: bool,
    /// who's sharing: "<uuid>/<stream>" -> the newest picture
    pub screens: HashMap<String, Screen>,
    /// connections per person (rooms): connected or not
    pub connected: HashSet<String>,
}

enum Cmd {
    Call { uuid: String, name: String },
    Answer,
    Decline,
    HangUp,
    Join { channel: String, server: Option<String>, name: String },
    Leave,
    Mute(bool),
    Deafen(bool),
    Share(bool),
    Devices { mic: String, speakers: String },
    Live(String, Value),
    Me(String),
    // from the connections
    PeerState(String, u64, RTCPeerConnectionState),
    ShareStopped,
    Tick,
}

/// The app's handle: cheap to call from the UI thread.
pub struct Calls {
    api: Arc<Api>,
    notify: Arc<dyn Fn(CallEvent) + Send + Sync>,
    rt: Option<tokio::runtime::Runtime>,
    tx: Option<UnboundedSender<Cmd>>,
    pub view: Arc<Mutex<View>>,
    levels: Arc<Mutex<Option<Arc<Mutex<HashMap<String, f32>>>>>>,
    me: String,
    mic: String,
    speakers: String,
}

impl Calls {
    pub fn new(api: Arc<Api>, notify: impl Fn(CallEvent) + Send + Sync + 'static) -> Calls {
        Calls { api, notify: Arc::new(notify), rt: None, tx: None, view: Default::default(), levels: Default::default(), me: String::new(), mic: String::new(), speakers: String::new() }
    }

    fn send(&mut self, c: Cmd) {
        if self.tx.is_none() {
            let Ok(rt) = tokio::runtime::Builder::new_multi_thread().worker_threads(2).thread_name("calls").enable_all().build() else {
                (self.notify)(CallEvent::Error("Couldn't start calls".into()));
                return;
            };
            let (tx, rx) = unbounded_channel();
            let engine = Engine {
                api: self.api.clone(),
                notify: self.notify.clone(),
                view: self.view.clone(),
                levels: self.levels.clone(),
                tx: tx.clone(),
                me: self.me.clone(),
                mic: self.mic.clone(),
                speakers: self.speakers.clone(),
                mode: Mode::Idle,
                peers: HashMap::new(),
                outs: Arc::new(Mutex::new(HashMap::new())),
                audio: None,
                tone: None,
                capture: None,
                ice: vec![],
                generation: 0,
                last_signal: 0,
                last_ring_check: Instant::now() - Duration::from_secs(60),
                last_catch_up: Instant::now(),
                last_beat: Instant::now(),
                timeout: None,
            };
            rt.spawn(engine.run(rx));
            let t2 = tx.clone();
            rt.spawn(async move {
                loop {
                    tokio::time::sleep(Duration::from_secs(1)).await;
                    if t2.send(Cmd::Tick).is_err() {
                        break;
                    }
                }
            });
            self.rt = Some(rt);
            self.tx = Some(tx);
        }
        if let Some(tx) = &self.tx {
            let _ = tx.send(c);
        }
    }

    /// Signed in (or switched account): calls ring for this account.
    pub fn set_me(&mut self, uuid: &str) {
        if self.me != uuid {
            self.me = uuid.to_string();
            self.send(Cmd::Me(uuid.to_string()));
        }
    }

    pub fn call(&mut self, uuid: &str, name: &str) {
        self.send(Cmd::Call { uuid: uuid.into(), name: name.into() });
    }
    pub fn answer(&mut self) {
        self.send(Cmd::Answer);
    }
    pub fn decline(&mut self) {
        self.send(Cmd::Decline);
    }
    pub fn hang_up(&mut self) {
        self.send(Cmd::HangUp);
    }
    pub fn join(&mut self, channel: &str, server: Option<&str>, name: &str) {
        self.send(Cmd::Join { channel: channel.into(), server: server.map(str::to_string), name: name.into() });
    }
    pub fn leave(&mut self) {
        self.send(Cmd::Leave);
    }
    pub fn set_muted(&mut self, on: bool) {
        self.send(Cmd::Mute(on));
    }
    pub fn set_deafened(&mut self, on: bool) {
        self.send(Cmd::Deafen(on));
    }
    pub fn share(&mut self, on: bool) {
        self.send(Cmd::Share(on));
    }
    pub fn live(&mut self, event: &str, payload: &Value) {
        if self.tx.is_some() || event == "call" {
            self.send(Cmd::Live(event.into(), payload.clone()));
        }
    }

    pub fn hang_up_all(&mut self) {
        if self.tx.is_some() {
            self.send(Cmd::HangUp);
            self.send(Cmd::Leave);
        }
    }

    pub fn active(&self) -> bool {
        let v = self.view.lock();
        v.dm.is_some() || v.room.is_some()
    }
    pub fn room_server(&self) -> Option<String> {
        self.view.lock().room.as_ref().and_then(|r| r.server.clone())
    }
    pub fn room_channel(&self) -> Option<String> {
        self.view.lock().room.as_ref().map(|r| r.channel.clone())
    }
    pub fn dm_peer(&self) -> Option<String> {
        self.view.lock().dm.as_ref().map(|d| d.peer.clone())
    }
    pub fn level(&self, uuid: &str) -> f32 {
        self.levels.lock().as_ref().and_then(|l| l.lock().get(uuid).copied()).unwrap_or(0.0)
    }
    /// Who's talking right now.
    pub fn speaking_set(&self) -> HashSet<String> {
        self.levels.lock().as_ref().map(|l| l.lock().iter().filter(|(_, v)| **v > 0.06).map(|(k, _)| k.clone()).collect()).unwrap_or_default()
    }
    pub fn devices(&self) -> (Vec<String>, Vec<String>) {
        media::device_names()
    }
    pub fn set_devices(&mut self, mic: &str, speakers: &str) {
        self.mic = mic.into();
        self.speakers = speakers.into();
        if self.tx.is_some() {
            self.send(Cmd::Devices { mic: mic.into(), speakers: speakers.into() });
        }
    }
}

impl Drop for Calls {
    fn drop(&mut self) {
        if let Some(rt) = self.rt.take() {
            rt.shutdown_timeout(Duration::from_millis(300));
        }
    }
}

// --------------------------------------------------------------------------------- engine

enum Mode {
    Idle,
    Dm { call_id: String, peer: String, name: String, phase: Phase, caller: bool, offer: Option<String>, last_seen: i64 },
    Room { channel: String, last_seen: i64 },
}

/// What the microphone and screen loops write to, per person.
struct Out {
    mic: Arc<TrackLocalStaticSample>,
    mic_ssrc: u32,
    mic_pt: Mutex<Option<u8>>,
    screen: Mutex<Option<(Arc<TrackLocalStaticSample>, u32, Option<u8>)>>,
}

struct Peer {
    pc: Arc<dyn PeerConnection>,
    generation: u64,
    gathered: Arc<tokio::sync::Notify>,
    remote: Arc<Mutex<(Option<String>, Option<String>)>>,
    mic_sender: Option<Arc<dyn RtpSender>>,
    screen_sender: Option<Arc<dyn RtpSender>>,
    offering: Option<Instant>,
    pending: bool,
    out: Arc<Out>,
}

struct Engine {
    api: Arc<Api>,
    notify: Arc<dyn Fn(CallEvent) + Send + Sync>,
    view: Arc<Mutex<View>>,
    levels: Arc<Mutex<Option<Arc<Mutex<HashMap<String, f32>>>>>>,
    tx: UnboundedSender<Cmd>,
    me: String,
    mic: String,
    speakers: String,
    mode: Mode,
    peers: HashMap<String, Peer>,
    outs: Arc<Mutex<HashMap<String, Arc<Out>>>>,
    audio: Option<Arc<Audio>>,
    tone: Option<Tone>,
    capture: Option<crate::capture::Capture>,
    ice: Vec<RTCIceServer>,
    generation: u64,
    last_signal: i64,
    last_ring_check: Instant,
    last_catch_up: Instant,
    last_beat: Instant,
    timeout: Option<Instant>,
}

const SCREEN_STREAM: &str = "jace-screen";

fn new_call_id() -> String {
    use base64::Engine as _;
    let b: [u8; 12] = rand::random();
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(b)
}

fn h264(pt: u8, profile: &str) -> RTCRtpCodecParameters {
    RTCRtpCodecParameters {
        rtp_codec: RTCRtpCodec {
            mime_type: MIME_TYPE_H264.to_owned(),
            clock_rate: 90000,
            channels: 0,
            sdp_fmtp_line: format!("level-asymmetry-allowed=1;packetization-mode=1;profile-level-id={profile}"),
            rtcp_feedback: vec![
                RTCPFeedback { typ: "nack".into(), parameter: "".into() },
                RTCPFeedback { typ: "nack".into(), parameter: "pli".into() },
                RTCPFeedback { typ: "ccm".into(), parameter: "fir".into() },
            ],
        },
        payload_type: pt,
        ..Default::default()
    }
}

fn opus() -> RTCRtpCodecParameters {
    RTCRtpCodecParameters {
        rtp_codec: RTCRtpCodec { mime_type: MIME_TYPE_OPUS.to_owned(), clock_rate: 48000, channels: 2, sdp_fmtp_line: "minptime=10;useinbandfec=1".into(), rtcp_feedback: vec![] },
        payload_type: 111,
        ..Default::default()
    }
}

fn track(kind: RtpCodecKind, stream: &str, id: &str, codec: RTCRtpCodec) -> Option<(Arc<TrackLocalStaticSample>, u32)> {
    let ssrc = rand::random::<u32>();
    let t = MediaStreamTrack::new(
        stream.to_string(),
        id.to_string(),
        id.to_string(),
        kind,
        vec![RTCRtpEncodingParameters { rtp_coding_parameters: RTCRtpCodingParameters { ssrc: Some(ssrc), ..Default::default() }, codec, ..Default::default() }],
    );
    TrackLocalStaticSample::new(Instant::now(), t).ok().map(|t| (Arc::new(t), ssrc))
}

/// A connection that speaks what the Jace apps do: Opus, and H.264 for screens.
async fn build_pc(ice: Vec<RTCIceServer>, handler: Arc<dyn PeerConnectionEventHandler>) -> Result<Arc<dyn PeerConnection>, String> {
    let mut me = MediaEngine::default();
    me.register_codec(opus(), RtpCodecKind::Audio).map_err(|e| e.to_string())?;
    me.register_codec(h264(102, "42e01f"), RtpCodecKind::Video).map_err(|e| e.to_string())?;
    me.register_codec(h264(127, "42001f"), RtpCodecKind::Video).map_err(|e| e.to_string())?;
    let registry = register_default_interceptors(Registry::new(), &mut me).map_err(|e| e.to_string())?;
    let config = RTCConfigurationBuilder::new().with_ice_servers(ice).build();
    let runtime = webrtc::runtime::default_runtime().ok_or("no runtime")?;
    let pc = PeerConnectionBuilder::new()
        .with_configuration(config)
        .with_media_engine(me)
        .with_interceptor_registry(registry)
        .with_handler(handler)
        .with_runtime(runtime)
        .with_udp_addrs(vec!["0.0.0.0:0".to_string()])
        .build()
        .await
        .map_err(|e| format!("Couldn't start the connection: {e}"))?;
    Ok(Arc::new(pc))
}

async fn negotiated_pt(s: &Arc<dyn RtpSender>) -> Option<u8> {
    s.get_parameters().await.ok()?.rtp_parameters.codecs.first().map(|c| c.payload_type)
}

/// Each connection's events go to the engine; sound and pictures are handled right here.
struct Handler {
    key: String,
    generation: u64,
    tx: UnboundedSender<Cmd>,
    gathered: Arc<tokio::sync::Notify>,
    audio: Option<Arc<Audio>>,
    view: Arc<Mutex<View>>,
    notify: Arc<dyn Fn(CallEvent) + Send + Sync>,
    remote: Arc<Mutex<(Option<String>, Option<String>)>>,
}

#[async_trait::async_trait]
impl PeerConnectionEventHandler for Handler {
    async fn on_ice_gathering_state_change(&self, state: RTCIceGatheringState) {
        if state == RTCIceGatheringState::Complete {
            self.gathered.notify_one();
        }
    }

    async fn on_connection_state_change(&self, state: RTCPeerConnectionState) {
        let _ = self.tx.send(Cmd::PeerState(self.key.clone(), self.generation, state));
    }

    async fn on_track(&self, track: Arc<dyn TrackRemote>) {
        let kind = track.kind().await;
        let key = self.key.clone();
        if kind == RtpCodecKind::Audio {
            let Some(audio) = self.audio.clone() else { return };
            tokio::spawn(async move {
                let Some(mut dec) = media::OpusDecoder::new() else { return };
                let mut pcm = vec![0f32; 5760];
                while let Some(ev) = track.poll().await {
                    match ev {
                        TrackRemoteEvent::OnRtpPacket(p) => {
                            if p.payload.is_empty() {
                                continue;
                            }
                            let n = dec.decode(&p.payload, &mut pcm);
                            if n > 0 {
                                audio.levels.lock().insert(key.clone(), media::level(&pcm[..n]));
                                audio.play(&key, &pcm[..n]);
                            }
                        }
                        TrackRemoteEvent::OnEnded => break,
                        _ => {}
                    }
                }
                audio.levels.lock().remove(&key);
            });
            return;
        }
        // a camera or a shared screen
        let stream = track.stream_id().await.to_string();
        let camera = self.remote.lock().0.as_deref() == Some(stream.as_str());
        let slot = format!("{key}/{stream}");
        let (view, notify) = (self.view.clone(), self.notify.clone());
        let ssrc = track.ssrcs().await.first().copied().unwrap_or(0);
        let want_key = Arc::new(std::sync::atomic::AtomicBool::new(true));
        let (v2, n2, s2, w2) = (view.clone(), notify.clone(), slot.clone(), want_key.clone());
        let Some(dec) = VideoDecoder::start(
            move |frame| {
                w2.store(false, Ordering::Relaxed);
                v2.lock().screens.insert(s2.clone(), Screen { frame, camera });
                n2(CallEvent::Changed);
            },
            {
                let w = want_key.clone();
                move || w.store(true, Ordering::Relaxed)
            },
        ) else {
            return;
        };
        // ask for a keyframe now, and again while we have nothing to show
        let t2 = track.clone();
        let w3 = want_key.clone();
        tokio::spawn(async move {
            loop {
                if w3.load(Ordering::Relaxed) {
                    let pli = rtc::rtcp::payload_feedbacks::picture_loss_indication::PictureLossIndication { sender_ssrc: 0, media_ssrc: ssrc };
                    if t2.write_rtcp(vec![Box::new(pli)]).await.is_err() {
                        break;
                    }
                }
                tokio::time::sleep(Duration::from_millis(1500)).await;
                if Arc::strong_count(&w3) == 1 {
                    break;
                }
            }
        });
        tokio::spawn(async move {
            let mut depack = H264Packet::default();
            let mut frame: Vec<u8> = vec![];
            let mut ts: Option<u32> = None;
            while let Some(ev) = track.poll().await {
                match ev {
                    TrackRemoteEvent::OnRtpPacket(p) => {
                        if ts.is_some_and(|t| t != p.header.timestamp) && !frame.is_empty() {
                            // the end of the last frame went missing
                            dec.push(std::mem::take(&mut frame));
                        }
                        ts = Some(p.header.timestamp);
                        match depack.depacketize(&p.payload) {
                            Ok(b) => frame.extend_from_slice(&b),
                            Err(_) => want_key.store(true, Ordering::Relaxed),
                        }
                        if p.header.marker && !frame.is_empty() {
                            dec.push(std::mem::take(&mut frame));
                        }
                    }
                    TrackRemoteEvent::OnEnded => break,
                    _ => {}
                }
            }
            drop(want_key);
            view.lock().screens.remove(&slot);
            notify(CallEvent::Changed);
        });
    }
}

impl Engine {
    async fn run(mut self, mut rx: UnboundedReceiver<Cmd>) {
        while let Some(c) = rx.recv().await {
            self.handle(c).await;
        }
    }

    fn changed(&self) {
        (self.notify)(CallEvent::Changed);
    }

    async fn http(&self, method: &'static str, path: String, body: Option<Value>) -> Result<Value, String> {
        let api = self.api.clone();
        tokio::task::spawn_blocking(move || api.call(method, &path, body.as_ref()).map_err(|e| e.message)).await.map_err(|e| e.to_string())?
    }

    async fn load_ice(&mut self) {
        let Ok(v) = self.http("GET", "/calls/ice".into(), None).await else {
            self.ice = vec![RTCIceServer { urls: vec!["stun:stun.l.google.com:19302".into()], ..Default::default() }];
            return;
        };
        let mut out = vec![];
        for s in v["ice_servers"].as_array().cloned().unwrap_or_default() {
            let urls: Vec<String> = match &s["urls"] {
                Value::String(u) => vec![u.clone()],
                Value::Array(a) => a.iter().filter_map(|u| u.as_str().map(str::to_string)).collect(),
                _ => vec![],
            };
            // UDP STUN and TURN (TURN over TCP / TLS isn't supported here)
            let urls: Vec<String> = urls.into_iter().filter(|u| (u.starts_with("stun:") || u.starts_with("turn:")) && !u.contains("transport=tcp")).collect();
            if !urls.is_empty() {
                out.push(RTCIceServer { urls, username: s["username"].as_str().unwrap_or("").into(), credential: s["credential"].as_str().unwrap_or("").into() });
            }
        }
        self.ice = out;
    }

    /// The microphone and speakers (opened with the first connection, closed with the last).
    fn audio(&mut self) -> Arc<Audio> {
        if let Some(a) = &self.audio {
            return a.clone();
        }
        let (tx, mut rx) = unbounded_channel::<Vec<u8>>();
        let a = Arc::new(Audio::start(&self.mic, &self.speakers, self.me.clone(), tx));
        {
            let v = self.view.lock();
            a.muted.store(v.muted, Ordering::Relaxed);
            a.deafened.store(v.deafened, Ordering::Relaxed);
        }
        self.view.lock().no_mic = !a.has_mic;
        *self.levels.lock() = Some(a.levels.clone());
        // every 20 ms of sound goes to everyone we're connected to
        let outs = self.outs.clone();
        tokio::spawn(async move {
            while let Some(packet) = rx.recv().await {
                let data = bytes::Bytes::from(packet);
                let list: Vec<Arc<Out>> = outs.lock().values().cloned().collect();
                for o in list {
                    let Some(pt) = *o.mic_pt.lock() else { continue };
                    let s = Sample { data: data.clone(), duration: Duration::from_millis(20), ..Sample::new(Instant::now()) };
                    let _ = o.mic.sample_writer(o.mic_ssrc, pt).write_sample(&s).await;
                }
            }
        });
        self.audio = Some(a.clone());
        a
    }

    async fn new_peer(&mut self, key: &str) -> Result<(), String> {
        if self.ice.is_empty() {
            self.load_ice().await;
        }
        let audio = self.audio();
        self.generation += 1;
        let gathered = Arc::new(tokio::sync::Notify::new());
        let remote = Arc::new(Mutex::new((None, None)));
        let handler = Arc::new(Handler {
            key: key.to_string(),
            generation: self.generation,
            tx: self.tx.clone(),
            gathered: gathered.clone(),
            audio: Some(audio),
            view: self.view.clone(),
            notify: self.notify.clone(),
            remote: remote.clone(),
        });
        let pc = build_pc(self.ice.clone(), handler as Arc<dyn PeerConnectionEventHandler>).await?;
        let (mic, mic_ssrc) = track(RtpCodecKind::Audio, "mic", "mic", opus().rtp_codec).ok_or("Couldn't set up the microphone")?;
        let out = Arc::new(Out { mic, mic_ssrc, mic_pt: Mutex::new(None), screen: Mutex::new(None) });
        self.peers.insert(key.to_string(), Peer { pc, generation: self.generation, gathered, remote, mic_sender: None, screen_sender: None, offering: None, pending: false, out });
        Ok(())
    }

    /// Our sound (and screen, if we're sharing) on a connection: before an offer, or after
    /// taking theirs in (so the tracks join the lines they offered).
    async fn add_tracks(&mut self, key: &str) {
        let sharing = self.capture.is_some();
        let Some(p) = self.peers.get_mut(key) else { return };
        if p.mic_sender.is_none() {
            if let Ok(s) = p.pc.add_track(p.out.mic.clone() as Arc<dyn TrackLocal>).await {
                p.mic_sender = Some(s);
            }
        }
        if sharing && p.screen_sender.is_none() {
            if let Some((t, ssrc)) = track(RtpCodecKind::Video, SCREEN_STREAM, "screen", h264(102, "42e01f").rtp_codec) {
                if let Ok(s) = p.pc.add_track(t.clone() as Arc<dyn TrackLocal>).await {
                    p.screen_sender = Some(s);
                    *p.out.screen.lock() = Some((t, ssrc, None));
                }
            }
        }
    }

    /// After a description was settled: which payload types to stamp on what we send.
    async fn learn_pts(&mut self, key: &str) {
        let Some(p) = self.peers.get(key) else { return };
        if let Some(s) = &p.mic_sender {
            *p.out.mic_pt.lock() = negotiated_pt(s).await;
        }
        if let Some(s) = &p.screen_sender {
            let pt = negotiated_pt(s).await;
            if let Some(sc) = p.out.screen.lock().as_mut() {
                sc.2 = pt;
            }
        }
        self.outs.lock().insert(key.to_string(), p.out.clone());
    }

    /// Our description, once ICE gathering finished (or after 2.5 s with what we have).
    async fn describe(&mut self, key: &str, offer: bool) -> Result<String, String> {
        let p = self.peers.get(key).ok_or("gone")?;
        let pc = p.pc.clone();
        let gathered = p.gathered.clone();
        let d = if offer { pc.create_offer(None).await } else { pc.create_answer(None).await }.map_err(|e| e.to_string())?;
        pc.set_local_description(d).await.map_err(|e| e.to_string())?;
        let _ = tokio::time::timeout(Duration::from_millis(2500), gathered.notified()).await;
        let sdp = pc.local_description().await.map(|d| d.sdp).ok_or("no description")?;
        let screen = self.peers.get(key).and_then(|p| p.screen_sender.as_ref()).map(|_| SCREEN_STREAM);
        Ok(sdp_tag(&sdp, screen))
    }

    async fn take_offer(&mut self, key: &str, sdp: &str) -> Result<String, String> {
        let r = sdp_read(sdp);
        let pc = self.peers.get(key).ok_or("gone")?.pc.clone();
        *self.peers[key].remote.lock() = (r.camera.clone(), r.screen.clone());
        let desc = RTCSessionDescription::offer(r.sdp).map_err(|e| e.to_string())?;
        pc.set_remote_description(desc).await.map_err(|e| e.to_string())?;
        self.add_tracks(key).await;
        let answer = self.describe(key, false).await?;
        self.learn_pts(key).await;
        if r.screen.is_none() && r.camera.is_none() {
            self.view.lock().screens.retain(|k, _| !k.starts_with(&format!("{key}/")));
        }
        Ok(answer)
    }

    async fn take_answer(&mut self, key: &str, sdp: &str) -> Result<(), String> {
        let r = sdp_read(sdp);
        let Some(p) = self.peers.get_mut(key) else { return Ok(()) };
        if p.offering.is_none() {
            return Ok(());
        }
        p.offering = None;
        {
            let mut rm = p.remote.lock();
            if r.camera.is_some() {
                rm.0 = r.camera;
            }
            if r.screen.is_some() {
                rm.1 = r.screen;
            }
        }
        let pc = p.pc.clone();
        let desc = RTCSessionDescription::answer(r.sdp).map_err(|e| e.to_string())?;
        pc.set_remote_description(desc).await.map_err(|e| e.to_string())?;
        self.learn_pts(key).await;
        Ok(())
    }

    fn drop_peer(&mut self, key: &str) {
        self.outs.lock().remove(key);
        if let Some(p) = self.peers.remove(key) {
            let pc = p.pc;
            tokio::spawn(async move {
                let _ = pc.close().await;
            });
        }
        if let Some(a) = &self.audio {
            a.forget(key);
        }
        let mut v = self.view.lock();
        v.screens.retain(|k, _| !k.starts_with(&format!("{key}/")));
        v.connected.remove(key);
    }

    /// Everything off: connections, microphone, screen sharing, ringing.
    fn end(&mut self, reason: &str) {
        for k in self.peers.keys().cloned().collect::<Vec<_>>() {
            self.drop_peer(&k);
        }
        self.audio = None;
        *self.levels.lock() = None;
        self.tone = None;
        self.capture = None;
        self.timeout = None;
        self.mode = Mode::Idle;
        {
            let mut v = self.view.lock();
            v.dm = None;
            v.room = None;
            v.screens.clear();
            v.connected.clear();
            v.sharing = false;
        }
        self.changed();
        if !reason.is_empty() {
            (self.notify)(CallEvent::Ended(reason.into()));
        }
    }

    fn set_dm(&mut self) {
        let mut v = self.view.lock();
        match &self.mode {
            Mode::Dm { peer, name, phase, .. } => {
                let since = v.dm.as_ref().and_then(|d| d.since).or(if *phase == Phase::InCall { Some(Instant::now()) } else { None });
                let connected = v.connected.contains(peer);
                v.dm = Some(DmView { peer: peer.clone(), name: name.clone(), phase: phase.clone(), since: if *phase == Phase::InCall { since } else { None }, connected });
            }
            _ => v.dm = None,
        }
        drop(v);
        self.changed();
    }

    async fn dm_signal(&self, to: &str, call_id: &str, kind: &str, sdp: Option<String>) -> Result<(), String> {
        let mut b = json!({ "to": to, "call_id": call_id, "kind": kind });
        if let Some(s) = sdp {
            b["sdp"] = json!(s);
        }
        self.http("POST", "/calls".into(), Some(b)).await.map(|_| ())
    }

    async fn handle(&mut self, c: Cmd) {
        match c {
            Cmd::Me(uuid) => {
                if self.me != uuid {
                    self.end("");
                    self.me = uuid;
                }
            }
            Cmd::Devices { mic, speakers } => {
                self.mic = mic;
                self.speakers = speakers;
            }
            Cmd::Call { uuid, name } => {
                if !matches!(self.mode, Mode::Idle) {
                    if matches!(self.mode, Mode::Room { .. }) {
                        self.leave_room().await;
                    } else {
                        (self.notify)(CallEvent::Error("You're already in a call".into()));
                        return;
                    }
                }
                let call_id = new_call_id();
                self.mode = Mode::Dm { call_id: call_id.clone(), peer: uuid.clone(), name, phase: Phase::Calling, caller: true, offer: None, last_seen: 0 };
                self.tone = Some(Tone::start(false, &self.speakers));
                self.timeout = Some(Instant::now() + Duration::from_secs(45));
                self.set_dm();
                let r = async {
                    self.new_peer(&uuid).await?;
                    self.add_tracks(&uuid).await;
                    let sdp = self.describe(&uuid, true).await?;
                    if let Some(p) = self.peers.get_mut(&uuid) {
                        p.offering = Some(Instant::now());
                    }
                    self.dm_signal(&uuid, &call_id, "offer", Some(sdp)).await
                }
                .await;
                if let Err(e) = r {
                    if matches!(&self.mode, Mode::Dm { call_id: c, .. } if *c == call_id) {
                        self.end(&e);
                    }
                }
            }
            Cmd::Answer => {
                let Mode::Dm { call_id, peer, phase: Phase::Ringing, offer: Some(offer), .. } = &self.mode else { return };
                let (call_id, peer, offer) = (call_id.clone(), peer.clone(), offer.clone());
                self.tone = None;
                self.timeout = None;
                if let Mode::Dm { phase, .. } = &mut self.mode {
                    *phase = Phase::InCall;
                }
                self.set_dm();
                let r = async {
                    self.new_peer(&peer).await?;
                    let sdp = self.take_offer(&peer, &offer).await?;
                    self.dm_signal(&peer, &call_id, "answer", Some(sdp)).await
                }
                .await;
                if let Err(e) = r {
                    let _ = self.dm_signal(&peer, &call_id, "hangup", None).await;
                    self.end(&format!("Couldn't answer: {e}"));
                }
            }
            Cmd::Decline | Cmd::HangUp => {
                if let Mode::Dm { call_id, peer, .. } = &self.mode {
                    let (c, p) = (call_id.clone(), peer.clone());
                    self.end("");
                    let _ = self.dm_signal(&p, &c, "hangup", None).await;
                }
            }
            Cmd::Join { channel, server, name } => self.join(channel, server, name).await,
            Cmd::Leave => self.leave_room().await,
            Cmd::Mute(on) => {
                self.view.lock().muted = on;
                if let Some(a) = &self.audio {
                    a.muted.store(on, Ordering::Relaxed);
                }
                self.changed();
                self.room_state().await;
            }
            Cmd::Deafen(on) => {
                self.view.lock().deafened = on;
                if let Some(a) = &self.audio {
                    a.deafened.store(on, Ordering::Relaxed);
                }
                self.changed();
                self.room_state().await;
            }
            Cmd::Share(on) => self.share(on).await,
            Cmd::ShareStopped => {
                if self.capture.as_ref().is_some_and(|c| c.stopped()) {
                    self.share(false).await;
                }
            }
            Cmd::PeerState(key, generation, state) => {
                if self.peers.get(&key).is_none_or(|p| p.generation != generation) {
                    return;
                }
                match state {
                    RTCPeerConnectionState::Connected => {
                        self.view.lock().connected.insert(key.clone());
                        if matches!(self.mode, Mode::Dm { .. }) {
                            self.set_dm();
                        } else {
                            self.changed();
                        }
                    }
                    RTCPeerConnectionState::Failed => match &self.mode {
                        Mode::Dm { call_id, peer, .. } => {
                            let (c, p) = (call_id.clone(), peer.clone());
                            self.end("Couldn't connect the call");
                            let _ = self.dm_signal(&p, &c, "hangup", None).await;
                        }
                        Mode::Room { .. } => {
                            // try once more, from scratch
                            self.drop_peer(&key);
                            self.connect(&key).await;
                        }
                        Mode::Idle => {}
                    },
                    RTCPeerConnectionState::Disconnected => {
                        self.view.lock().connected.remove(&key);
                        self.changed();
                    }
                    _ => {}
                }
            }
            Cmd::Live(event, p) => match event.as_str() {
                "call" => self.on_call(&p).await,
                "voice_signal" => self.on_voice_signal(&p).await,
                "voice" => {
                    if let Mode::Room { channel, .. } = &self.mode {
                        if p["channel_id"].as_str() == Some(channel.as_str()) {
                            self.refresh_room().await;
                        }
                    }
                }
                _ => {}
            },
            Cmd::Tick => self.tick().await,
        }
    }

    async fn tick(&mut self) {
        // ringing or calling for too long
        if self.timeout.is_some_and(|t| Instant::now() > t) {
            self.timeout = None;
            match &self.mode {
                Mode::Dm { phase: Phase::Calling, call_id, peer, .. } => {
                    let (c, p) = (call_id.clone(), peer.clone());
                    self.end("No answer");
                    let _ = self.dm_signal(&p, &c, "hangup", None).await;
                }
                Mode::Dm { phase: Phase::Ringing, name, .. } => {
                    let n = name.clone();
                    self.end(&format!("Missed call from {n}"));
                }
                _ => {}
            }
        }
        // an offer of ours nobody answered (both sides may have offered at once): try again
        let stuck: Vec<String> = self.peers.iter().filter(|(_, p)| p.offering.is_some_and(|t| t.elapsed() > Duration::from_secs(10))).map(|(k, _)| k.clone()).collect();
        for k in stuck {
            if let Some(p) = self.peers.get_mut(&k) {
                p.offering = None;
                p.pending = false;
            }
            self.renegotiate(&k).await;
        }
        if self.capture.as_ref().is_some_and(|c| c.stopped()) {
            self.share(false).await;
        }
        match &self.mode {
            Mode::Idle => {
                // calls that rang while a live event was missed (the live connection gets
                // nearly all of them; this is the safety net)
                if self.last_ring_check.elapsed() > Duration::from_secs(15) && !self.me.is_empty() {
                    self.last_ring_check = Instant::now();
                    if let Ok(v) = self.http("GET", "/calls?ringing=1".into(), None).await {
                        if let Some(s) = v["signals"].as_array().and_then(|a| a.first()).cloned() {
                            self.on_call(&s).await;
                        }
                    }
                }
            }
            Mode::Dm { call_id, last_seen, .. } => {
                if self.last_catch_up.elapsed() > Duration::from_secs(3) {
                    self.last_catch_up = Instant::now();
                    let path = format!("/calls?call_id={}&after={}", enc(call_id), last_seen);
                    if let Ok(v) = self.http("GET", path, None).await {
                        for s in v["signals"].as_array().cloned().unwrap_or_default() {
                            self.on_call(&s).await;
                        }
                    }
                }
            }
            Mode::Room { channel, last_seen } => {
                let ch = channel.clone();
                let after = *last_seen;
                if self.last_beat.elapsed() > Duration::from_secs(20) {
                    self.last_beat = Instant::now();
                    self.room_state().await;
                }
                if self.last_catch_up.elapsed() > Duration::from_secs(3) {
                    self.last_catch_up = Instant::now();
                    let path = format!("/voice/signal?channel_id={}&after={}", enc(&ch), after);
                    if let Ok(v) = self.http("GET", path, None).await {
                        for s in v["signals"].as_array().cloned().unwrap_or_default() {
                            self.on_voice_signal(&s).await;
                        }
                    }
                }
            }
        }
    }

    // ----------------------------------------------------------------------- calls with friends

    async fn on_call(&mut self, e: &Value) {
        let kind = e["kind"].as_str().unwrap_or("");
        let event_call = e["call_id"].as_str().unwrap_or("").to_string();
        let Some(sid) = e["id"].as_i64() else { return };
        // the same signal from the live event and from catching up
        if let Mode::Dm { call_id, last_seen, .. } = &mut self.mode {
            if *call_id == event_call {
                if sid <= *last_seen {
                    return;
                }
                *last_seen = sid;
            }
        }
        if sid <= self.last_signal && kind == "offer" {
            return;
        }
        let read = |s: &Engine| {
            let api = s.api.clone();
            async move { tokio::task::spawn_blocking(move || api.call("GET", &format!("/calls?id={sid}"), None).ok()).await.ok().flatten().map(|v| v["signal"].clone()) }
        };
        match kind {
            "offer" => {
                self.last_signal = self.last_signal.max(sid);
                let Some(sig) = read(self).await else { return };
                let sdp = sig["sdp"].as_str().unwrap_or("").to_string();
                let sender = sig["sender"].as_str().unwrap_or("").to_string();
                let name = sig["name"].as_str().filter(|n| !n.is_empty()).or(e["name"].as_str()).unwrap_or("A friend").to_string();
                // a call we're in, moved to another of their devices: a new connection
                if let Mode::Dm { call_id, peer, phase: Phase::InCall, .. } = &self.mode {
                    if *call_id == event_call && *peer == sender {
                        let (c, p) = (call_id.clone(), peer.clone());
                        self.drop_peer(&p);
                        let r = async {
                            self.new_peer(&p).await?;
                            let answer = self.take_offer(&p, &sdp).await?;
                            self.dm_signal(&p, &c, "answer", Some(answer)).await
                        }
                        .await;
                        if let Err(e) = r {
                            self.end(&format!("Couldn't move the call: {e}"));
                        }
                        return;
                    }
                }
                if sdp_read(&sdp).moving {
                    return; // someone moving their own call between devices
                }
                if !matches!(self.mode, Mode::Idle) {
                    let _ = self.dm_signal(&sender, &event_call, "hangup", None).await; // busy
                    return;
                }
                self.mode = Mode::Dm { call_id: event_call, peer: sender, name: name.clone(), phase: Phase::Ringing, caller: false, offer: Some(sdp), last_seen: sid };
                self.tone = Some(Tone::start(true, &self.speakers));
                self.timeout = Some(Instant::now() + Duration::from_secs(45));
                self.set_dm();
                (self.notify)(CallEvent::Incoming(name));
            }
            _ => {
                let Mode::Dm { call_id, peer, name, phase, caller, .. } = &self.mode else { return };
                if *call_id != event_call {
                    return;
                }
                let (call_id, peer, name, phase, caller) = (call_id.clone(), peer.clone(), name.clone(), phase.clone(), *caller);
                match kind {
                    "answer" if phase == Phase::Calling => {
                        self.tone = None;
                        self.timeout = None;
                        if let Mode::Dm { phase, .. } = &mut self.mode {
                            *phase = Phase::InCall;
                        }
                        self.set_dm();
                        let Some(sig) = read(self).await else { return };
                        if let Err(e) = self.take_answer(&peer, sig["sdp"].as_str().unwrap_or("")).await {
                            let _ = self.dm_signal(&peer, &call_id, "hangup", None).await;
                            self.end(&format!("Couldn't connect the call: {e}"));
                        }
                    }
                    "answer" if phase == Phase::InCall => self.end("Moved the call to another device"),
                    "renegotiate" => {
                        let Some(sig) = read(self).await else { return };
                        let sdp = sig["sdp"].as_str().unwrap_or("").to_string();
                        let r = sdp_read(&sdp);
                        let offering = self.peers.get(&peer).is_some_and(|p| p.offering.is_some());
                        if offering {
                            // both changed something at once: we can't take ours back, so the
                            // other side gives way (it saw our noyield) - unless it can't either
                            if caller || !r.no_yield {
                                if let Some(p) = self.peers.get_mut(&peer) {
                                    p.pending = true;
                                }
                                return;
                            }
                        }
                        match self.take_offer(&peer, &sdp).await {
                            Ok(answer) => {
                                let _ = self.dm_signal(&peer, &call_id, "reanswer", Some(answer)).await;
                            }
                            Err(e) => (self.notify)(CallEvent::Error(format!("The call changed and that went wrong: {e}"))),
                        }
                        self.changed();
                    }
                    "reanswer" => {
                        let Some(sig) = read(self).await else { return };
                        let _ = self.take_answer(&peer, sig["sdp"].as_str().unwrap_or("")).await;
                        self.after_answer(&peer).await;
                    }
                    "hangup" => {
                        let reason = match phase {
                            Phase::InCall => format!("{name} hung up"),
                            Phase::Calling => format!("{name} didn't pick up"),
                            Phase::Ringing => format!("Missed call from {name}"),
                        };
                        self.end(&reason);
                    }
                    _ => {}
                }
            }
        }
    }

    /// A change of ours was settled: if another one waited, send it now.
    async fn after_answer(&mut self, key: &str) {
        let pending = self.peers.get_mut(key).map(|p| std::mem::take(&mut p.pending)).unwrap_or(false);
        if pending {
            self.renegotiate(key).await;
        }
    }

    /// Send our current setup (sound, screen) to one person. One change at a time.
    async fn renegotiate(&mut self, key: &str) {
        let Some(p) = self.peers.get_mut(key) else { return };
        if p.offering.is_some() {
            p.pending = true;
            return;
        }
        p.offering = Some(Instant::now());
        self.add_tracks(key).await;
        let sdp = match self.describe(key, true).await {
            Ok(s) => s,
            Err(_) => {
                if let Some(p) = self.peers.get_mut(key) {
                    p.offering = None;
                }
                return;
            }
        };
        match &self.mode {
            Mode::Dm { call_id, peer, .. } => {
                let (c, p) = (call_id.clone(), peer.clone());
                let _ = self.dm_signal(&p, &c, "renegotiate", Some(sdp)).await;
            }
            Mode::Room { channel, .. } => {
                let b = json!({ "channel_id": channel, "to": key, "kind": "offer", "sdp": sdp });
                let _ = self.http("POST", "/voice/signal".into(), Some(b)).await;
            }
            Mode::Idle => {}
        }
    }

    // ---------------------------------------------------------------------------- voice rooms

    async fn join(&mut self, channel: String, server: Option<String>, name: String) {
        if matches!(&self.mode, Mode::Room { channel: c, .. } if *c == channel) {
            return;
        }
        if matches!(self.mode, Mode::Dm { .. }) {
            (self.notify)(CallEvent::Error("Hang up your call first".into()));
            return;
        }
        if matches!(self.mode, Mode::Room { .. }) {
            self.leave_room().await;
        }
        self.view.lock().room = Some(RoomView { channel: channel.clone(), server: server.clone(), name, participants: vec![], connecting: true, can_speak: true, can_stream: true });
        self.changed();
        let latest = self.http("GET", format!("/voice/signal?channel_id={}&latest=1", enc(&channel)), None).await.ok().and_then(|v| v["latest"].as_i64()).unwrap_or(0);
        self.mode = Mode::Room { channel: channel.clone(), last_seen: latest };
        let muted = self.view.lock().muted;
        let deafened = self.view.lock().deafened;
        let r = self.http("POST", format!("/channels/{}/voice", enc(&channel)), Some(json!({ "action": "join", "muted": muted, "deafened": deafened }))).await;
        let v = match r {
            Ok(v) => v,
            Err(e) => {
                self.end("");
                (self.notify)(CallEvent::Error(format!("Couldn't join: {e}")));
                return;
            }
        };
        let parts: Vec<Participant> = serde_json::from_value(v["participants"].clone()).unwrap_or_default();
        let can_speak = v["can_speak"].as_bool().unwrap_or(true);
        if !can_speak {
            self.view.lock().muted = true;
        }
        let a = self.audio();
        a.muted.store(self.view.lock().muted, Ordering::Relaxed);
        if let Some(r) = self.view.lock().room.as_mut() {
            r.participants = parts.clone();
            r.connecting = false;
            r.can_speak = can_speak;
            r.can_stream = v["can_stream"].as_bool().unwrap_or(true);
        }
        self.last_beat = Instant::now();
        self.changed();
        (self.notify)(CallEvent::Room(channel.clone()));
        // the one who joins connects to everyone already here
        for p in parts {
            if p.uuid != self.me {
                self.connect(&p.uuid).await;
            }
        }
    }

    async fn connect(&mut self, uuid: &str) {
        if self.peers.contains_key(uuid) {
            return;
        }
        if self.new_peer(uuid).await.is_ok() {
            self.renegotiate(uuid).await;
        }
    }

    async fn leave_room(&mut self) {
        let Mode::Room { channel, .. } = &self.mode else { return };
        let ch = channel.clone();
        self.end("");
        let _ = self.http("POST", format!("/channels/{}/voice", enc(&ch)), Some(json!({ "action": "leave" }))).await;
        (self.notify)(CallEvent::Room(ch));
    }

    async fn room_state(&mut self) {
        let Mode::Room { channel, .. } = &self.mode else { return };
        let ch = channel.clone();
        let (muted, deafened, sharing) = {
            let v = self.view.lock();
            (v.muted, v.deafened, v.sharing)
        };
        if let Err(e) = self.http("POST", format!("/channels/{}/voice", enc(&ch)), Some(json!({ "action": "state", "muted": muted, "deafened": deafened, "streaming": sharing }))).await {
            if e.contains("join") || e.contains("not in") {
                self.end("You left the voice room");
            }
        }
    }

    async fn refresh_room(&mut self) {
        let Mode::Room { channel, .. } = &self.mode else { return };
        let ch = channel.clone();
        let Ok(v) = self.http("GET", format!("/channels/{}/voice", enc(&ch)), None).await else { return };
        let parts: Vec<Participant> = serde_json::from_value(v["participants"].clone()).unwrap_or_default();
        if !parts.iter().any(|p| p.uuid == self.me) {
            self.end("You were removed from the voice room");
            (self.notify)(CallEvent::Room(ch));
            return;
        }
        for k in self.peers.keys().cloned().collect::<Vec<_>>() {
            if !parts.iter().any(|p| p.uuid == k) {
                self.drop_peer(&k);
            }
        }
        if let Some(r) = self.view.lock().room.as_mut() {
            r.participants = parts;
        }
        self.changed();
        (self.notify)(CallEvent::Room(ch));
    }

    async fn on_voice_signal(&mut self, e: &Value) {
        let Mode::Room { channel, last_seen } = &mut self.mode else { return };
        if e["channel_id"].as_str() != Some(channel.as_str()) {
            return;
        }
        let Some(sid) = e["id"].as_i64() else { return };
        if sid <= *last_seen {
            return;
        }
        *last_seen = sid;
        let ch = channel.clone();
        let Some(from) = e["from"].as_str().map(str::to_string) else { return };
        let Ok(v) = self.http("GET", format!("/voice/signal?id={sid}"), None).await else { return };
        let sig = &v["signal"];
        let sdp = sig["sdp"].as_str().unwrap_or("").to_string();
        if sig["kind"] == "offer" {
            let is_new = !self.peers.contains_key(&from);
            if is_new && self.new_peer(&from).await.is_err() {
                return;
            }
            let r = sdp_read(&sdp);
            let offering = self.peers.get(&from).is_some_and(|p| p.offering.is_some());
            if offering {
                // both at once: the bigger id keeps its offer; we can't give way, so when we're
                // the smaller one we wait for them to (they see our noyield)
                if self.me > from || !r.no_yield {
                    if let Some(p) = self.peers.get_mut(&from) {
                        p.pending = true;
                    }
                    return;
                }
            }
            match self.take_offer(&from, &sdp).await {
                Ok(answer) => {
                    let b = json!({ "channel_id": ch, "to": from, "kind": "answer", "sdp": answer });
                    let _ = self.http("POST", "/voice/signal".into(), Some(b)).await;
                }
                Err(e) => eprintln!("voice offer: {e}"),
            }
            let pending = self.peers.get_mut(&from).map(|p| std::mem::take(&mut p.pending)).unwrap_or(false);
            if (is_new && self.capture.is_some()) || pending {
                tokio::time::sleep(Duration::from_millis(300)).await;
                self.renegotiate(&from).await;
            }
            self.changed();
        } else {
            let _ = self.take_answer(&from, &sdp).await;
            self.after_answer(&from).await;
        }
    }

    // ---------------------------------------------------------------------------- screen sharing

    async fn share(&mut self, on: bool) {
        if on == self.capture.is_some() {
            return;
        }
        if !on {
            self.capture = None;
            for (k, p) in self.peers.iter_mut() {
                if let Some(s) = p.screen_sender.take() {
                    let _ = p.pc.remove_track(&s).await;
                }
                *p.out.screen.lock() = None;
                let _ = k;
            }
            self.view.lock().sharing = false;
            let me = self.me.clone();
            self.view.lock().screens.remove(&format!("{me}/{SCREEN_STREAM}"));
            for k in self.peers.keys().cloned().collect::<Vec<_>>() {
                self.renegotiate(&k).await;
            }
            self.room_state().await;
            self.changed();
            return;
        }
        if matches!(self.mode, Mode::Idle) || matches!(self.mode, Mode::Dm { phase: Phase::Calling | Phase::Ringing, .. }) {
            return;
        }
        // frames -> H.264 (on its own thread) -> everyone's screen track
        let (ftx, frx) = std::sync::mpsc::sync_channel::<(Vec<u8>, usize, usize, usize, bool)>(1);
        let (etx, mut erx) = unbounded_channel::<bytes::Bytes>();
        let (view, me, notify) = (self.view.clone(), self.me.clone(), self.notify.clone());
        std::thread::Builder::new()
            .name("screen-encode".into())
            .spawn(move || {
                let Some(mut enc) = VideoEncoder::new(15.0) else { return };
                let mut shown = Instant::now() - Duration::from_secs(1);
                let mut seq = 0;
                while let Ok((data, w, h, stride, rgb)) = frx.recv() {
                    if let Some(b) = enc.encode(&data, w, h, stride, rgb) {
                        if etx.send(bytes::Bytes::from(b)).is_err() {
                            break;
                        }
                    }
                    // your own screen, small, a few times a second
                    if shown.elapsed() > Duration::from_millis(250) {
                        shown = Instant::now();
                        seq += 1;
                        let step = (w / 640).max(1);
                        let (pw, ph) = (w / step, h / step);
                        let mut rgba = Vec::with_capacity(pw * ph * 4);
                        for y in 0..ph {
                            let row = &data[y * step * stride..];
                            for x in 0..pw {
                                let p = &row[x * step * 4..x * step * 4 + 4];
                                if rgb {
                                    rgba.extend_from_slice(&[p[0], p[1], p[2], 255]);
                                } else {
                                    rgba.extend_from_slice(&[p[2], p[1], p[0], 255]);
                                }
                            }
                        }
                        view.lock().screens.insert(format!("{me}/{SCREEN_STREAM}"), Screen { frame: Frame { width: pw, height: ph, rgba: Arc::new(rgba), seq }, camera: false });
                        notify(CallEvent::Changed);
                    }
                }
            })
            .ok();
        let on_frame: crate::capture::OnFrame = Box::new(move |data, w, h, stride, rgb| {
            let _ = ftx.try_send((data[..(stride * (h - 1) + w * 4).min(data.len())].to_vec(), w, h, stride, rgb));
        });
        match crate::capture::start(on_frame).await {
            Ok(c) => self.capture = Some(c),
            Err(e) => {
                (self.notify)(CallEvent::Error(e));
                return;
            }
        }
        let outs = self.outs.clone();
        tokio::spawn(async move {
            while let Some(frame) = erx.recv().await {
                let list: Vec<Arc<Out>> = outs.lock().values().cloned().collect();
                for o in list {
                    let sc = o.screen.lock().clone();
                    if let Some((t, ssrc, Some(pt))) = sc {
                        let s = Sample { data: frame.clone(), duration: Duration::from_millis(66), ..Sample::new(Instant::now()) };
                        let _ = t.sample_writer(ssrc, pt).write_sample(&s).await;
                    }
                }
            }
        });
        self.view.lock().sharing = true;
        for k in self.peers.keys().cloned().collect::<Vec<_>>() {
            self.renegotiate(&k).await;
        }
        self.room_state().await;
        self.changed();
        let tx = self.tx.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_secs(2)).await;
            let _ = tx.send(Cmd::ShareStopped);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two connections on this computer: sound one way, a screen the other, through the same
    /// pieces the calls use (codecs, tracks, tags, the handler's decoding).
    #[test]
    fn loopback_call() {
        let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
        rt.block_on(async {
            let (tx, mut rx) = unbounded_channel::<Cmd>();
            let view: Arc<Mutex<View>> = Default::default();
            let screens = Arc::new(std::sync::atomic::AtomicUsize::new(0));
            let s2 = screens.clone();
            let notify: Arc<dyn Fn(CallEvent) + Send + Sync> = Arc::new(move |_| {
                s2.fetch_add(1, Ordering::Relaxed);
            });
            // b plays what it hears through an Audio with no devices needed: levels show it arrived
            let (ptx, _prx) = unbounded_channel();
            let audio_b = Arc::new(Audio::start("-", "-", "b".into(), ptx));
            let mk = |key: &str, audio: Option<Arc<Audio>>| {
                let gathered = Arc::new(tokio::sync::Notify::new());
                let remote = Arc::new(Mutex::new((None, None)));
                let h = Arc::new(Handler { key: key.into(), generation: 1, tx: tx.clone(), gathered: gathered.clone(), audio, view: view.clone(), notify: notify.clone(), remote: remote.clone() });
                (h, gathered, remote)
            };
            let (ha, ga, _) = mk("b", None);
            let (hb, gb, rb) = mk("a", Some(audio_b.clone()));
            let a = build_pc(vec![], ha).await.unwrap();
            let b = build_pc(vec![], hb).await.unwrap();
            // a: a microphone; b: a screen
            let (mic, mic_ssrc) = track(RtpCodecKind::Audio, "mic", "mic", opus().rtp_codec).unwrap();
            let mic_sender = a.add_track(mic.clone() as Arc<dyn TrackLocal>).await.unwrap();
            // room for b's screen (an answer can't add what the offer lacks)
            use webrtc::rtp_transceiver::{RTCRtpTransceiverDirection, RTCRtpTransceiverInit};
            a.add_transceiver_from_kind(RtpCodecKind::Video, Some(RTCRtpTransceiverInit { direction: RTCRtpTransceiverDirection::Recvonly, ..Default::default() })).await.unwrap();
            let offer = a.create_offer(None).await.unwrap();
            a.set_local_description(offer).await.unwrap();
            let _ = tokio::time::timeout(Duration::from_secs(3), ga.notified()).await;
            let offer = sdp_tag(&a.local_description().await.unwrap().sdp, None);
            let r = sdp_read(&offer);
            assert!(r.no_yield);
            *rb.lock() = (r.camera, r.screen);
            b.set_remote_description(RTCSessionDescription::offer(r.sdp).unwrap()).await.unwrap();
            let (scr, scr_ssrc) = track(RtpCodecKind::Video, SCREEN_STREAM, "screen", h264(102, "42e01f").rtp_codec).unwrap();
            let scr_sender = b.add_track(scr.clone() as Arc<dyn TrackLocal>).await.unwrap();
            let answer = b.create_answer(None).await.unwrap();
            b.set_local_description(answer).await.unwrap();
            let _ = tokio::time::timeout(Duration::from_secs(3), gb.notified()).await;
            let answer = sdp_tag(&b.local_description().await.unwrap().sdp, Some(SCREEN_STREAM));
            a.set_remote_description(RTCSessionDescription::answer(sdp_read(&answer).sdp).unwrap()).await.unwrap();
            // wait until both are connected
            let mut up = HashSet::new();
            let deadline = Instant::now() + Duration::from_secs(15);
            while up.len() < 2 && Instant::now() < deadline {
                if let Ok(Some(Cmd::PeerState(k, _, RTCPeerConnectionState::Connected))) = tokio::time::timeout(Duration::from_millis(200), rx.recv()).await {
                    up.insert(k);
                }
            }
            assert_eq!(up.len(), 2, "both connections should connect");
            let mic_pt = negotiated_pt(&mic_sender).await.expect("audio payload type");
            let scr_pt = negotiated_pt(&scr_sender).await;
            println!("audio pt {mic_pt}, video pt {scr_pt:?}");
            // 1 s of a tone from a to b, and frames of a picture from b to a
            let mut enc = media::OpusEncoder::new().expect("libopus");
            let mut venc = VideoEncoder::new(15.0).unwrap();
            let (w, h) = (640, 360);
            let mut pic = vec![0u8; w * h * 4];
            for (i, p) in pic.chunks_mut(4).enumerate() {
                p.copy_from_slice(&[(i % 255) as u8, ((i / w) % 255) as u8, 128, 255]);
            }
            let mut pkt = vec![0u8; 1500];
            for f in 0..60 {
                let pcm: Vec<f32> = (0..media::FRAME).map(|i| ((f * media::FRAME + i) as f32 * 440.0 * std::f32::consts::TAU / 48000.0).sin() * 0.5).collect();
                let n = enc.encode(&pcm, &mut pkt);
                let s = Sample { data: bytes::Bytes::copy_from_slice(&pkt[..n]), duration: Duration::from_millis(20), ..Sample::new(Instant::now()) };
                mic.sample_writer(mic_ssrc, mic_pt).write_sample(&s).await.unwrap();
                if f % 3 == 0 {
                    if let (Some(pt), Some(data)) = (scr_pt, venc.encode(&pic, w, h, w * 4, false)) {
                        let s = Sample { data: bytes::Bytes::from(data), duration: Duration::from_millis(66), ..Sample::new(Instant::now()) };
                        scr.sample_writer(scr_ssrc, pt).write_sample(&s).await.unwrap();
                    }
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
            let heard = audio_b.levels.lock().get("a").copied();
            println!("level heard at b: {heard:?}");
            assert!(heard.is_some(), "b should have decoded a's sound");
            let shown = view.lock().screens.get(&format!("b/{SCREEN_STREAM}")).map(|s| (s.frame.width, s.frame.height, s.camera));
            println!("screen shown at a: {shown:?}");
            assert_eq!(shown, Some((640, 360, false)), "a should show b's screen");
            let _ = a.close().await;
            let _ = b.close().await;
        });
    }
}

/// A browser calls the app's WebRTC stack (start this, then open http://127.0.0.1:8796/ in a
/// browser): Opus both ways, the browser's H.264 "screen" decoded here.
#[cfg(test)]
mod browser {
    use super::*;
    use std::io::{Read, Write};

    fn serve(tx: std::sync::mpsc::Sender<(String, String, std::sync::mpsc::Sender<String>)>) {
        let l = std::net::TcpListener::bind("127.0.0.1:8796").unwrap();
        for s in l.incoming().flatten() {
            let tx = tx.clone();
            std::thread::spawn(move || {
                let mut s = s;
                let mut buf = vec![];
                let mut tmp = [0u8; 8192];
                let (head, mut body) = loop {
                    let n = s.read(&mut tmp).unwrap_or(0);
                    if n == 0 {
                        return;
                    }
                    buf.extend_from_slice(&tmp[..n]);
                    if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                        break (String::from_utf8_lossy(&buf[..i]).to_string(), buf[i + 4..].to_vec());
                    }
                };
                let len = head.lines().find_map(|l| l.to_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap_or(0))).unwrap_or(0);
                while body.len() < len {
                    let n = s.read(&mut tmp).unwrap_or(0);
                    if n == 0 {
                        break;
                    }
                    body.extend_from_slice(&tmp[..n]);
                }
                let path = head.split_whitespace().nth(1).unwrap_or("/").to_string();
                let (rtx, rrx) = std::sync::mpsc::channel();
                let (ctype, out) = if path == "/" {
                    ("text/html", std::fs::read_to_string("test/webrtc_interop.html").unwrap())
                } else {
                    let _ = tx.send((path, String::from_utf8_lossy(&body).to_string(), rtx));
                    ("text/plain", rrx.recv_timeout(Duration::from_secs(20)).unwrap_or_default())
                };
                let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{out}", out.len());
            });
        }
    }

    #[test]
    #[ignore]
    fn browser_interop() {
        let (htx, hrx) = std::sync::mpsc::channel();
        std::thread::spawn(move || serve(htx));
        println!("open http://127.0.0.1:8796/ in a browser");
        let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
        rt.block_on(async {
            let (tx, _rx) = unbounded_channel::<Cmd>();
            let view: Arc<Mutex<View>> = Default::default();
            let notify: Arc<dyn Fn(CallEvent) + Send + Sync> = Arc::new(|_| {});
            let (ptx, _prx) = unbounded_channel();
            let audio = Arc::new(Audio::start("-", "-", "me".into(), ptx));
            let gathered = Arc::new(tokio::sync::Notify::new());
            let remote = Arc::new(Mutex::new((None, None)));
            let h = Arc::new(Handler { key: "browser".into(), generation: 1, tx, gathered: gathered.clone(), audio: Some(audio.clone()), view: view.clone(), notify, remote: remote.clone() });
            let pc = build_pc(vec![], h).await.unwrap();
            let (_path, body, reply) = tokio::task::spawn_blocking(move || loop {
                let (p, b, r) = hrx.recv().unwrap();
                if p == "/offer" {
                    break (p, b, r);
                }
                let _ = r.send(String::new());
            })
            .await
            .unwrap();
            let r = sdp_read(&body);
            println!("browser offer: screen stream {:?}", r.screen);
            *remote.lock() = (r.camera, r.screen);
            pc.set_remote_description(RTCSessionDescription::offer(r.sdp).unwrap()).await.unwrap();
            let (mic, ssrc) = track(RtpCodecKind::Audio, "mic", "mic", opus().rtp_codec).unwrap();
            let sender = pc.add_track(mic.clone() as Arc<dyn TrackLocal>).await.unwrap();
            let (scr, scr_ssrc) = track(RtpCodecKind::Video, SCREEN_STREAM, "screen", h264(102, "42e01f").rtp_codec).unwrap();
            let scr_sender = pc.add_track(scr.clone() as Arc<dyn TrackLocal>).await.unwrap();
            pc.set_local_description(pc.create_answer(None).await.unwrap()).await.unwrap();
            let _ = tokio::time::timeout(Duration::from_secs(3), gathered.notified()).await;
            let answer = sdp_tag(&pc.local_description().await.unwrap().sdp, Some(SCREEN_STREAM));
            println!("answer m-lines: {:?}", answer.lines().filter(|l| l.starts_with("m=") || l.starts_with("a=rtpmap")).collect::<Vec<_>>());
            reply.send(answer).unwrap();
            let pt = negotiated_pt(&sender).await.expect("audio pt");
            // our "screen": moving bars, 15 frames a second
            if let Some(vpt) = negotiated_pt(&scr_sender).await {
                tokio::spawn(async move {
                    let mut venc = VideoEncoder::new(15.0).unwrap();
                    let (w, h) = (1280, 720);
                    for f in 0..120usize {
                        let mut pic = vec![0u8; w * h * 4];
                        for (i, p) in pic.chunks_mut(4).enumerate() {
                            let x = i % w;
                            p.copy_from_slice(&[((x + f * 8) % 256) as u8, 90, 200, 255]);
                        }
                        if let Some(d) = venc.encode(&pic, w, h, w * 4, false) {
                            let s = Sample { data: bytes::Bytes::from(d), duration: Duration::from_millis(66), ..Sample::new(Instant::now()) };
                            let _ = scr.sample_writer(scr_ssrc, vpt).write_sample(&s).await;
                        }
                        tokio::time::sleep(Duration::from_millis(66)).await;
                    }
                });
            }
            // a tone back, 8 s
            let m2 = mic.clone();
            tokio::spawn(async move {
                let mut enc = media::OpusEncoder::new().unwrap();
                let mut pkt = vec![0u8; 1500];
                for f in 0..400 {
                    let pcm: Vec<f32> = (0..media::FRAME).map(|i| ((f * media::FRAME + i) as f32 * 550.0 * std::f32::consts::TAU / 48000.0).sin() * 0.3).collect();
                    let n = enc.encode(&pcm, &mut pkt);
                    let s = Sample { data: bytes::Bytes::copy_from_slice(&pkt[..n]), duration: Duration::from_millis(20), ..Sample::new(Instant::now()) };
                    let _ = m2.sample_writer(ssrc, pt).write_sample(&s).await;
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
            });
            let hrx2 = std::sync::Arc::new(std::sync::Mutex::new(None::<String>));
            let _ = hrx2;
            // the page reports after ~6 s
            tokio::time::sleep(Duration::from_secs(9)).await;
            let heard = audio.levels.lock().get("browser").copied();
            let shown = view.lock().screens.values().next().map(|s| (s.frame.width, s.frame.height, s.frame.seq, s.camera));
            println!("RESULT heard browser tone: {heard:?}; browser screen here: {shown:?}");
            assert!(heard.is_some_and(|l| l > 0.01), "should hear the browser");
            assert!(shown.is_some_and(|s| s.2 > 5), "should show the browser's screen");
            let _ = pc.close().await;
        });
    }
}
