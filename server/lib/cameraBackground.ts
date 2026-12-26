"use client";
// Camera backgrounds: blur what's behind you, or put a picture there. Google's MediaPipe selfie
// segmenter finds you in each frame (in the browser - nothing leaves your device but the finished
// video); the frame is redrawn on a canvas with the background swapped, and that canvas is what the
// call sends. Loaded only when a background is on. Picked in Settings -> Voice & video or in a call,
// saved on this device; changing it while the camera is on (with a background already on) is live.

export type CameraBackground = "none" | "blur" | `preset:${string}` | "custom";

export const BACKGROUND_PRESETS: { id: string; label: string; stops: string[]; stars?: boolean }[] = [
  { id: "aurora", label: "Aurora", stops: ["#0b1d2a", "#1f6f5c", "#6b3fa0"] },
  { id: "sunset", label: "Sunset", stops: ["#2a1b3d", "#d1495b", "#f6ae2d"] },
  { id: "ocean", label: "Ocean", stops: ["#03256c", "#1768ac", "#06bee1"] },
  { id: "forest", label: "Forest", stops: ["#0f2417", "#2d6a4f", "#95d5b2"] },
  { id: "space", label: "Space", stops: ["#020111", "#191654", "#43135a"], stars: true },
  { id: "studio", label: "Studio", stops: ["#1b1b1f", "#3a3a44", "#1b1b1f"] },
  { id: "candy", label: "Candy", stops: ["#ff9a9e", "#fad0c4", "#a18cd1"] },
];

const KEY = "jace_social_cam_bg", IMG_KEY = "jace_social_cam_bg_img";
const read = (k: string) => { try { return localStorage.getItem(k) || ""; } catch { return ""; } };

export function cameraBackground(): CameraBackground {
  const v = read(KEY);
  if (v === "blur" || v === "custom" || (v.startsWith("preset:") && BACKGROUND_PRESETS.some((p) => `preset:${p.id}` === v))) return v as CameraBackground;
  return "none";
}
export const customBackground = () => read(IMG_KEY);

const listeners = new Set<(b: CameraBackground) => void>();
export function onCameraBackground(fn: (b: CameraBackground) => void) { listeners.add(fn); return () => { listeners.delete(fn); }; }

export function setCameraBackground(b: CameraBackground) {
  try { if (b === "none") localStorage.removeItem(KEY); else localStorage.setItem(KEY, b); } catch { /* */ }
  for (const s of sessions) s.use(b);
  for (const fn of listeners) fn(b);
}

/** Your own picture as the background: shrunk to 1280x720 at most (it's kept on this device). */
export async function setCustomBackground(file: File) {
  // createImageBitmap, or an <img> for kinds it can't read; then shrunk so it fits on this device
  let img: ImageBitmap | HTMLImageElement;
  try { img = await createImageBitmap(file); }
  catch {
    const url = URL.createObjectURL(file);
    try {
      img = await new Promise<HTMLImageElement>((ok, bad) => { const i = new Image(); i.onload = () => ok(i); i.onerror = bad; i.src = url; });
    } catch { throw new Error("That picture couldn't be opened - try a JPG or PNG"); }
    finally { setTimeout(() => URL.revokeObjectURL(url), 1000); }
  }
  const w = (img as ImageBitmap).width || (img as HTMLImageElement).naturalWidth, h = (img as ImageBitmap).height || (img as HTMLImageElement).naturalHeight;
  const scale = Math.min(1, 1280 / w, 720 / h);
  const c = document.createElement("canvas");
  c.width = Math.round(w * scale); c.height = Math.round(h * scale);
  c.getContext("2d")!.drawImage(img, 0, 0, c.width, c.height);
  if ("close" in img) img.close();
  let url = c.toDataURL("image/jpeg", 0.85);
  try { localStorage.setItem(IMG_KEY, url); }
  catch {
    url = c.toDataURL("image/jpeg", 0.6);                // a smaller copy if the device's storage is tight
    try { localStorage.setItem(IMG_KEY, url); } catch { throw new Error("That picture is too big to keep - try a smaller one"); }
  }
  for (const s of sessions) s.use("custom");            // (a new picture while it's already on)
  setCameraBackground("custom");
}

/** A background picture to draw behind you (presets are drawn here, so they cost nothing to download). */
function backgroundImage(b: CameraBackground, w: number, h: number): Promise<CanvasImageSource | null> {
  if (b === "custom") {
    const url = customBackground();
    if (!url) return Promise.resolve(null);
    return new Promise((ok) => { const i = new Image(); i.onload = () => ok(i); i.onerror = () => ok(null); i.src = url; });
  }
  const p = BACKGROUND_PRESETS.find((x) => `preset:${x.id}` === b);
  if (!p) return Promise.resolve(null);
  const c = document.createElement("canvas");
  c.width = w; c.height = h;
  const g = c.getContext("2d")!;
  const grad = g.createLinearGradient(0, 0, w, h);
  p.stops.forEach((s, i) => grad.addColorStop(i / (p.stops.length - 1), s));
  g.fillStyle = grad; g.fillRect(0, 0, w, h);
  // soft glows, like the app's look
  for (const [x, y, r, col] of [[0.2, 0.25, 0.5, p.stops[1]], [0.85, 0.8, 0.45, p.stops[2]]] as const) {
    const rg = g.createRadialGradient(x * w, y * h, 0, x * w, y * h, r * w);
    rg.addColorStop(0, col + "99"); rg.addColorStop(1, col + "00");
    g.fillStyle = rg; g.fillRect(0, 0, w, h);
  }
  if (p.stars) {
    g.fillStyle = "#fff";
    for (let i = 0; i < 140; i++) { g.globalAlpha = Math.random() * 0.8 + 0.2; g.fillRect(Math.random() * w, Math.random() * h, 1.5, 1.5); }
    g.globalAlpha = 1;
  }
  return Promise.resolve(c);
}

// --- the segmenter (one for the page, made the first time it's needed)
const MP_VERSION = "1.5.0";
type Segmenter = import("@mediapipe/tasks-vision").ImageSegmenter;
let segmenter: Promise<Segmenter> | null = null;
function getSegmenter(): Promise<Segmenter> {
  if (!segmenter) {
    segmenter = (async () => {
      const { FilesetResolver, ImageSegmenter } = await import("@mediapipe/tasks-vision");
      const files = await FilesetResolver.forVisionTasks(`https://cdn.jsdelivr.net/npm/@mediapipe/tasks-vision@${MP_VERSION}/wasm`);
      const make = (delegate: "GPU" | "CPU") => ImageSegmenter.createFromOptions(files, {
        baseOptions: {
          modelAssetPath: "https://storage.googleapis.com/mediapipe-models/image_segmenter/selfie_segmenter/float16/latest/selfie_segmenter.tflite",
          delegate,
        },
        // the graphics chip needs a surface of its own to work on
        ...(delegate === "GPU" ? { canvas: document.createElement("canvas") } : {}),
        runningMode: "VIDEO", outputConfidenceMasks: true, outputCategoryMask: false,
      });
      // try it on a blank frame: some devices make a graphics-chip finder that then fails on every frame
      const works = (x: Segmenter) => {
        const c = document.createElement("canvas"); c.width = 64; c.height = 36;
        c.getContext("2d")!.fillRect(0, 0, 64, 36);
        let ok = false;
        x.segmentForVideo(c, 1, (r) => { ok = !!r.confidenceMasks?.length; });
        return ok;
      };
      try {
        const gpu = await make("GPU");
        try { if (works(gpu)) return gpu; } catch { /* fall through */ }
        gpu.close();
      } catch { /* no graphics chip finder */ }
      const cpu = await make("CPU");
      if (!works(cpu)) { cpu.close(); throw new Error("the person finder doesn't run here"); }
      return cpu;
    })();
    segmenter.catch(() => { segmenter = null; });       // try again next time
  }
  return segmenter;
}

type Session = { use: (b: CameraBackground) => void };
const sessions = new Set<Session>();

// why a background couldn't start (the 🎭 panel and Settings show it)
const errorListeners = new Set<(m: string) => void>();
export function onBackgroundError(fn: (m: string) => void) { errorListeners.add(fn); return () => { errorListeners.delete(fn); }; }
let lastError = "";
export const backgroundError = () => lastError;
function report(e: unknown) {
  console.warn("camera background unavailable", e);
  lastError = "The background couldn't start on this device (its graphics can't run the person finder) - your plain camera is shown.";
  for (const fn of errorListeners) fn(lastError);
}

/**
 * The camera with your background -> a stream to send. The camera always goes through here (with no
 * background it's just copied, which is cheap), so picking a background while the camera is on works
 * at once; the person finder loads the first time a background is picked.
 */
export async function withBackground(cam: MediaStream): Promise<MediaStream> {
  const raw = cam.getVideoTracks()[0];
  if (!raw || typeof document === "undefined") return cam;
  let seg: Segmenter | null = null;
  let loading = false;
  const needSeg = () => {
    if (seg || loading || mode === "none") return;
    loading = true;
    getSegmenter().then((x) => { seg = x; lastError = ""; }, report).finally(() => { loading = false; });
  };

  const video = document.createElement("video");
  video.muted = true; video.playsInline = true; video.autoplay = true; video.srcObject = cam;
  // on the page (invisible): some browsers stop decoding a video that isn't on the page
  Object.assign(video.style, { position: "fixed", left: "0", top: "0", width: "2px", height: "2px", opacity: "0", pointerEvents: "none" });
  document.body.appendChild(video);
  await video.play().catch(() => {});
  if (!video.videoWidth) await Promise.race([
    new Promise((ok) => video.addEventListener("loadedmetadata", ok, { once: true })),
    new Promise((ok) => setTimeout(ok, 3000)),
  ]);
  const W = video.videoWidth || 640, H = video.videoHeight || 360;

  const out = document.createElement("canvas"); out.width = W; out.height = H;
  const g = out.getContext("2d")!;
  const mask = document.createElement("canvas");
  const mg = mask.getContext("2d")!;
  const small = document.createElement("canvas"); small.width = 48; small.height = Math.max(1, Math.round(48 * H / W));
  const sg = small.getContext("2d")!;
  let maskData: ImageData | null = null;

  let mode = cameraBackground();
  let bg: CanvasImageSource | null = null;
  const loadBg = async () => { bg = mode === "blur" || mode === "none" ? null : await backgroundImage(mode, W, H); };
  await loadBg();
  needSeg();
  let gotMask = false;
  const session: Session = { use: (b) => { mode = b; void loadBg(); needSeg(); } };
  sessions.add(session);

  let running = true;
  let lastTs = 0;
  let frames = 0;
  let pending = false;
  const draw = () => {
    if (!running) return;
    pending = false;
    frames++;
    if (video.readyState >= 2) {
      if (mode === "none" || !seg) { g.drawImage(video, 0, 0, W, H); }   // no background (or still loading)
      else {
        let ts = performance.now(); if (ts <= lastTs) ts = lastTs + 1; lastTs = ts;
        try {
          seg.segmentForVideo(video, ts, (res) => {
            gotMask = true;
            const m = res.confidenceMasks?.[0];
            if (!m) return;
            if (mask.width !== m.width || mask.height !== m.height || !maskData) {
              mask.width = m.width; mask.height = m.height; maskData = mg.createImageData(m.width, m.height);
            }
            const f = m.getAsFloat32Array(), d = maskData.data;
            for (let i = 0; i < f.length; i++) { const a = f[i]; d[i * 4 + 3] = a < 0.15 ? 0 : a > 0.85 ? 255 : (a * 255) | 0; }
            mg.putImageData(maskData, 0, 0);
          });
        } catch { /* a skipped frame */ }
        if (!gotMask) { g.drawImage(video, 0, 0, W, H); schedule(); return; }
        g.save();
        g.clearRect(0, 0, W, H);
        g.imageSmoothingEnabled = true;
        g.drawImage(mask, 0, 0, W, H);                         // you, as a soft-edged shape
        g.globalCompositeOperation = "source-in";
        g.drawImage(video, 0, 0, W, H);                        // ... filled with the camera
        g.globalCompositeOperation = "destination-over";       // and behind you:
        if (mode === "blur" || !bg) {
          sg.drawImage(video, 0, 0, small.width, small.height);  // a tiny copy, stretched back up = a cheap blur
          g.drawImage(small, 0, 0, W, H);
        } else {
          const iw = (bg as HTMLImageElement).width, ih = (bg as HTMLImageElement).height;
          const s = Math.max(W / iw, H / ih);                   // cover the frame
          g.drawImage(bg, (W - iw * s) / 2, (H - ih * s) / 2, iw * s, ih * s);
        }
        g.restore();
      }
    }
    schedule();
  };
  // the next frame: when the camera has one, or after 1/24 s anyway (some browsers never call back)
  const v = video as HTMLVideoElement & { requestVideoFrameCallback?: (cb: () => void) => number };
  const schedule = () => {
    if (!running || pending) return;
    pending = true;
    let fired = false;
    const once = () => { if (fired) return; fired = true; draw(); };
    v.requestVideoFrameCallback?.(once);
    setTimeout(once, 1000 / 24);
  };
  schedule();

  let stream: MediaStream;
  try { stream = out.captureStream(24); } catch (e) { console.warn("camera background: no canvas video", e); running = false; video.remove(); return cam; }
  const track = stream.getVideoTracks()[0];
  // make sure frames really come through; if not, send the plain camera instead
  const t0 = Date.now();
  while (frames < 3 && Date.now() - t0 < 2500) await new Promise((ok) => setTimeout(ok, 100));
  if (frames < 3 || !track) {
    console.warn("camera background: no frames, using the plain camera");
    running = false; sessions.delete(session); track?.stop(); video.srcObject = null; video.remove();
    if (mode !== "none") report(new Error("no frames"));
    return cam;
  }
  const stopOut = track.stop.bind(track);
  let done = false;
  const end = (fromCamera: boolean) => {
    if (done) return;
    done = true; running = false;
    sessions.delete(session);
    raw.stop(); stopOut();
    video.srcObject = null; video.remove();
    if (fromCamera) track.dispatchEvent(new Event("ended"));
  };
  track.stop = () => end(false);
  raw.addEventListener("ended", () => end(true));
  return new MediaStream([track]);
}
