//! Pictures (avatars, server icons, attachments): downloaded and decoded on worker threads,
//! shrunk to the size they're shown at (memory stays small), then uploaded to the GPU once.
//! Least recently used ones are dropped when the cache passes its budget.

use crate::api::Api;
use crossbeam_channel::{Receiver, Sender, unbounded};
use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};
use std::collections::HashMap;
use std::sync::Arc;

const BUDGET: usize = 160 << 20; // bytes of decoded pictures on the GPU
const MAX_DOWNLOAD: u64 = 40 << 20;

enum State {
    Loading,
    Ready { tex: TextureHandle, size: [usize; 2], bytes: usize, used: u64 },
    Failed,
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
    img: Option<ColorImage>,
}

pub struct Images {
    map: HashMap<String, State>,
    jobs: Sender<Job>,
    done: Receiver<Done>,
    frame: u64,
    bytes: usize,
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
        Images { map: HashMap::new(), jobs, done, frame: 0, bytes: 0 }
    }

    /// Call once per frame: uploads what finished loading, drops old pictures over the budget.
    pub fn poll(&mut self, ctx: &egui::Context) {
        self.frame += 1;
        while let Ok(d) = self.done.try_recv() {
            let state = match d.img {
                Some(img) => {
                    let size = img.size();
                    let bytes = size[0] * size[1] * 4;
                    self.bytes += bytes;
                    let tex = ctx.load_texture(&d.key, img, TextureOptions::LINEAR);
                    State::Ready { tex, size, bytes, used: self.frame }
                }
                None => State::Failed,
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
            Some(State::Ready { tex, size, used, .. }) => {
                *used = self.frame;
                Some((tex.id(), egui::vec2(size[0] as f32, size[1] as f32)))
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

fn decode(bytes: &[u8], max: u32) -> Option<ColorImage> {
    let img = image::load_from_memory(bytes).ok()?;
    let img = if img.width() > max || img.height() > max { img.thumbnail(max, max) } else { img };
    let rgba = img.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    Some(ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()))
}

/// Width and height of a picture file without decoding all of it.
pub fn dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?.into_dimensions().ok()
}
