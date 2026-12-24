//! Pictures (avatars, server icons, attachments): downloaded and decoded on worker threads,
//! shrunk to the size they're shown at (memory stays small), then uploaded to the GPU once.
//! Least recently used ones are dropped when the cache passes its budget. Animated GIFs and WebPs
//! play (each frame a texture) while they're on screen, unless you asked for less motion.

use crate::api::Api;
use crossbeam_channel::{Receiver, Sender, unbounded};
use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};
use std::collections::HashMap;
use std::sync::Arc;

const BUDGET: usize = 160 << 20; // bytes of decoded pictures on the GPU
const MAX_DOWNLOAD: u64 = 40 << 20;

enum State {
    Loading,
    Ready { tex: TextureHandle, size: [usize; 2], bytes: usize, used: u64, anim: Option<Anim> },
    Failed,
}

/// The other frames of an animation, and how long each one shows (ms).
struct Anim {
    frames: Vec<TextureHandle>,
    delays: Vec<u32>,
    total: u32,
}

struct Job {
    key: String,
    src: Src,
    max: u32,
}

enum Src {
    Url(String),
    Bytes(Arc<Vec<u8>>),
}

struct Done {
    key: String,
    img: Option<Vec<(ColorImage, u32)>>,
}

pub struct Images {
    map: HashMap<String, State>,
    jobs: Sender<Job>,
    done: Receiver<Done>,
    frame: u64,
    bytes: usize,
    ctx: egui::Context,
    /// show animations' first frame only (your "reduce motion" setting)
    pub still: bool,
}

impl Images {
    pub fn new(api: Arc<Api>, ctx: egui::Context) -> Images {
        let (jobs, job_rx) = unbounded::<Job>();
        let (done_tx, done) = unbounded::<Done>();
        for i in 0..3 {
            let (rx, tx, api, ctx) = (job_rx.clone(), done_tx.clone(), api.clone(), ctx.clone());
            std::thread::Builder::new()
                .name(format!("images-{i}"))
                .spawn(move || {
                    for job in rx {
                        let bytes = match &job.src {
                            Src::Url(u) => api.fetch_bytes(u, MAX_DOWNLOAD).map(Arc::new),
                            Src::Bytes(b) => Some(b.clone()),
                        };
                        let img = bytes.and_then(|b| decode(&b, job.max));
                        let _ = tx.send(Done { key: job.key, img });
                        ctx.request_repaint();
                    }
                })
                .ok();
        }
        Images { map: HashMap::new(), jobs, done, frame: 0, bytes: 0, ctx, still: false }
    }

    /// Call once per frame: uploads what finished loading, drops old pictures over the budget.
    pub fn poll(&mut self, ctx: &egui::Context) {
        self.frame += 1;
        while let Ok(d) = self.done.try_recv() {
            let state = match d.img {
                Some(mut frames) if !frames.is_empty() => {
                    let (img, first_delay) = frames.remove(0);
                    let size = img.size();
                    let bytes = size[0] * size[1] * 4 * (frames.len() + 1);
                    self.bytes += bytes;
                    let tex = ctx.load_texture(&d.key, img, TextureOptions::LINEAR);
                    let anim = (!frames.is_empty()).then(|| {
                        let mut delays = vec![first_delay];
                        let mut texs = vec![tex.clone()];
                        for (i, (f, delay)) in frames.into_iter().enumerate() {
                            texs.push(ctx.load_texture(format!("{}#{}", d.key, i + 1), f, TextureOptions::LINEAR));
                            delays.push(delay);
                        }
                        let total = delays.iter().sum::<u32>().max(1);
                        Anim { frames: texs, delays, total }
                    });
                    State::Ready { tex, size, bytes, used: self.frame, anim }
                }
                _ => State::Failed,
            };
            self.map.insert(d.key, state);
        }
        if self.bytes > BUDGET {
            let mut ready: Vec<(u64, String)> = self
                .map
                .iter()
                .filter_map(|(k, s)| match s {
                    State::Ready { used, .. } if *used + 2 < self.frame => Some((*used, k.clone())),
                    _ => None,
                })
                .collect();
            ready.sort();
            for (_, k) in ready {
                if self.bytes <= BUDGET * 3 / 4 {
                    break;
                }
                if let Some(State::Ready { bytes, .. }) = self.map.remove(&k) {
                    self.bytes -= bytes;
                }
            }
        }
    }

    /// The picture at `url`, at most `max` px on its longest side; None while it loads.
    pub fn get(&mut self, url: &str, max: u32) -> Option<(egui::TextureId, egui::Vec2)> {
        let key = format!("{max}|{url}");
        self.get_key(key, max, || Src::Url(url.to_string()))
    }

    /// A local file's picture (an attachment waiting to be sent).
    pub fn get_bytes(&mut self, id: &str, data: &Arc<Vec<u8>>, max: u32) -> Option<(egui::TextureId, egui::Vec2)> {
        let key = format!("{max}|local:{id}");
        self.get_key(key, max, || Src::Bytes(data.clone()))
    }

    fn get_key(&mut self, key: String, max: u32, src: impl FnOnce() -> Src) -> Option<(egui::TextureId, egui::Vec2)> {
        match self.map.get_mut(&key) {
            Some(State::Ready { tex, size, used, anim, .. }) => {
                *used = self.frame;
                let sz = egui::vec2(size[0] as f32, size[1] as f32);
                if let (Some(a), false) = (anim, self.still) {
                    // which frame now, and a repaint when the next one is due
                    let now = (self.ctx.input(|i| i.time) * 1000.0) as u64;
                    let mut t = (now % a.total as u64) as u32;
                    for (i, d) in a.delays.iter().enumerate() {
                        if t < *d {
                            self.ctx.request_repaint_after(std::time::Duration::from_millis((d - t).max(10) as u64));
                            return Some((a.frames[i].id(), sz));
                        }
                        t -= d;
                    }
                }
                Some((tex.id(), sz))
            }
            Some(_) => None,
            None => {
                self.map.insert(key.clone(), State::Loading);
                let _ = self.jobs.send(Job { key, src: src(), max });
                None
            }
        }
    }

    pub fn failed(&self, url: &str, max: u32) -> bool {
        matches!(self.map.get(&format!("{max}|{url}")), Some(State::Failed))
    }

    pub fn clear(&mut self) {
        self.map.clear();
        self.bytes = 0;
    }
}

/// Most frames an animation keeps, and most bytes all its frames may take decoded.
const MAX_FRAMES: usize = 240;
const MAX_ANIM_BYTES: usize = 48 << 20;

fn decode(bytes: &[u8], max: u32) -> Option<Vec<(ColorImage, u32)>> {
    if let Some(frames) = decode_animation(bytes, max) {
        return Some(frames);
    }
    let img = image::load_from_memory(bytes).ok()?;
    let img = if img.width() > max || img.height() > max { img.thumbnail(max, max) } else { img };
    let rgba = img.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    Some(vec![(ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()), 0)])
}

/// The frames of an animated GIF or WebP (None for a still picture).
fn decode_animation(bytes: &[u8], max: u32) -> Option<Vec<(ColorImage, u32)>> {
    use image::AnimationDecoder;
    let cursor = std::io::Cursor::new(bytes);
    let frames: image::Frames<'_> = if bytes.starts_with(b"GIF8") {
        image::codecs::gif::GifDecoder::new(cursor).ok()?.into_frames()
    } else if bytes.len() > 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        let d = image::codecs::webp::WebPDecoder::new(cursor).ok()?;
        if !d.has_animation() {
            return None;
        }
        d.into_frames()
    } else {
        return None;
    };
    let mut out = vec![];
    let mut total = 0usize;
    for f in frames.take(MAX_FRAMES) {
        let Ok(f) = f else { break };
        let (n, d) = f.delay().numer_denom_ms();
        // browsers show very short delays as 100 ms
        let ms = if d == 0 { 100 } else { n / d };
        let ms = if ms < 20 { 100 } else { ms };
        let mut buf = f.into_buffer();
        if buf.width() > max || buf.height() > max {
            let s = max as f32 / buf.width().max(buf.height()) as f32;
            buf = image::imageops::thumbnail(&buf, ((buf.width() as f32 * s) as u32).max(1), ((buf.height() as f32 * s) as u32).max(1));
        }
        total += buf.len();
        if total > MAX_ANIM_BYTES {
            break;
        }
        let size = [buf.width() as usize, buf.height() as usize];
        out.push((ColorImage::from_rgba_unmultiplied(size, buf.as_raw()), ms));
    }
    (out.len() > 1).then_some(out)
}

/// Width and height of a picture file without decoding all of it.
pub fn dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?.into_dimensions().ok()
}

#[cfg(test)]
mod tests {
    #[test]
    fn animated_gif_frames() {
        use image::codecs::gif::{GifEncoder, Repeat};
        use image::{Delay, Frame, RgbaImage};
        let mut data = vec![];
        {
            let mut e = GifEncoder::new(&mut data);
            e.set_repeat(Repeat::Infinite).unwrap();
            for i in 0..3u8 {
                let img = RgbaImage::from_pixel(40, 20, image::Rgba([i * 80, 0, 0, 255]));
                e.encode_frame(Frame::from_parts(img, 0, 0, Delay::from_numer_denom_ms(150, 1))).unwrap();
            }
        }
        let frames = super::decode(&data, 16).unwrap();
        assert_eq!(frames.len(), 3);
        assert_eq!(frames[0].0.size(), [16, 8]);
        assert_eq!(frames[1].1, 150);
        // a still picture: one frame
        let mut png = vec![];
        RgbaImage::new(4, 4).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
        assert_eq!(super::decode(&png, 64).unwrap().len(), 1);
    }
}
