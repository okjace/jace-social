"use client";
// Voice changer: your microphone goes through a small Web Audio chain before it's sent to a call, so
// everyone hears the changed voice. Picked in Settings -> Voice & video or the 🎭 button in a call,
// saved on this device; switching works mid-call (every open microphone follows).
//
// The changed track keeps the microphone's life: when the microphone stops by itself the changed track
// ends too (so lib/media.ts reviveMic / onMicDead still notice), and stopping it stops the microphone.

export type VoiceEffect = "none" | "deep" | "high" | "robot" | "radio" | "echo" | "alien" | "monster" | "cave";

export const VOICE_EFFECTS: { id: VoiceEffect; label: string; emoji: string }[] = [
  { id: "none", label: "Your voice", emoji: "🙂" },
  { id: "deep", label: "Deep", emoji: "🐻" },
  { id: "high", label: "High", emoji: "🐿️" },
  { id: "robot", label: "Robot", emoji: "🤖" },
  { id: "radio", label: "Radio", emoji: "📻" },
  { id: "echo", label: "Echo", emoji: "🏔️" },
  { id: "cave", label: "Big room", emoji: "🏛️" },
  { id: "alien", label: "Alien", emoji: "👽" },
  { id: "monster", label: "Monster", emoji: "👹" },
];

const KEY = "jace_social_voice_fx";
export function voiceEffect(): VoiceEffect {
  try { const v = localStorage.getItem(KEY) as VoiceEffect | null; return v && VOICE_EFFECTS.some((e) => e.id === v) ? v : "none"; } catch { return "none"; }
}

type Live = { ctx: AudioContext; source: MediaStreamAudioSourceNode; dest: MediaStreamAudioDestinationNode; chain: Chain | null };
const live = new Set<Live>();
const listeners = new Set<(e: VoiceEffect) => void>();

export function onVoiceEffect(fn: (e: VoiceEffect) => void) { listeners.add(fn); return () => { listeners.delete(fn); }; }

export function setVoiceEffect(e: VoiceEffect) {
  try { if (e === "none") localStorage.removeItem(KEY); else localStorage.setItem(KEY, e); } catch { /* private mode */ }
  for (const l of live) void rewire(l, e);
  for (const fn of listeners) fn(e);
}

// --- pitch shifting: a tiny granular shifter (two overlapping read heads over a ring buffer)
const WORKLET = `
class Pitch extends AudioWorkletProcessor {
  static get parameterDescriptors() { return [{ name: "ratio", defaultValue: 1, minValue: 0.25, maxValue: 4 }]; }
  constructor() { super(); this.size = 4096; this.buf = new Float32Array(this.size); this.w = 0; this.phase = 0; this.grain = 1600; }
  process(inputs, outputs, params) {
    const input = inputs[0][0], output = outputs[0][0];
    if (!output) return true;
    const ratio = params.ratio[0], N = this.size, G = this.grain;
    for (let i = 0; i < output.length; i++) {
      this.buf[this.w] = input ? input[i] : 0;
      // two heads half a grain apart; each reads (1 - ratio) samples behind per sample, wrapping in the grain
      this.phase = (this.phase + (1 - ratio) + G) % G;
      let out = 0;
      for (let h = 0; h < 2; h++) {
        const d = (this.phase + h * G / 2) % G;           // delay of this head, 0..G
        const pos = (this.w - d - 1 + N * 2) % N;
        const a = Math.floor(pos), f = pos - a;
        const s = this.buf[a] * (1 - f) + this.buf[(a + 1) % N] * f;
        out += s * Math.sin(Math.PI * d / G);               // fade each head in and out across its grain
      }
      output[i] = out * 0.85;
      this.w = (this.w + 1) % N;
    }
    for (let c = 1; c < outputs[0].length; c++) outputs[0][c].set(output);
    return true;
  }
}
registerProcessor("jace-pitch", Pitch);`;
const workletReady = new WeakMap<AudioContext, Promise<boolean>>();
function loadWorklet(ctx: AudioContext): Promise<boolean> {
  let p = workletReady.get(ctx);
  if (!p) {
    const url = URL.createObjectURL(new Blob([WORKLET], { type: "application/javascript" }));
    p = ctx.audioWorklet.addModule(url).then(() => true, () => false).finally(() => URL.revokeObjectURL(url));
    workletReady.set(ctx, p);
  }
  return p;
}

type Chain = { input: AudioNode; output: AudioNode; stop: () => void };

async function pitch(ctx: AudioContext, ratio: number): Promise<AudioNode | null> {
  if (!(await loadWorklet(ctx))) return null;
  const n = new AudioWorkletNode(ctx, "jace-pitch", { numberOfInputs: 1, numberOfOutputs: 1, outputChannelCount: [1] });
  n.parameters.get("ratio")!.value = ratio;
  return n;
}

function ringMod(ctx: AudioContext, hz: number, depth = 1): { node: GainNode; osc: OscillatorNode } {
  const node = ctx.createGain();
  node.gain.value = 1 - depth;
  const osc = ctx.createOscillator();
  osc.frequency.value = hz;
  const amt = ctx.createGain();
  amt.gain.value = depth;
  osc.connect(amt).connect(node.gain);
  osc.start();
  return { node, osc };
}

function impulse(ctx: AudioContext, seconds: number, decay: number) {
  const len = Math.floor(ctx.sampleRate * seconds);
  const b = ctx.createBuffer(2, len, ctx.sampleRate);
  for (let c = 0; c < 2; c++) {
    const d = b.getChannelData(c);
    for (let i = 0; i < len; i++) d[i] = (Math.random() * 2 - 1) * Math.pow(1 - i / len, decay);
  }
  return b;
}

/** Chains nodes in order -> {input, output}. */
function series(nodes: AudioNode[]): { input: AudioNode; output: AudioNode } {
  for (let i = 0; i < nodes.length - 1; i++) nodes[i].connect(nodes[i + 1]);
  return { input: nodes[0], output: nodes[nodes.length - 1] };
}

async function build(ctx: AudioContext, e: VoiceEffect): Promise<Chain | null> {
  const oscs: OscillatorNode[] = [];
  const stop = () => { for (const o of oscs) { try { o.stop(); } catch { /* */ } } };
  const gain = (v: number) => { const g = ctx.createGain(); g.gain.value = v; return g; };
  switch (e) {
    case "none": return null;
    case "deep": case "high": case "monster": {
      const p = await pitch(ctx, e === "deep" ? 0.72 : e === "high" ? 1.6 : 0.55);
      if (!p) return null;
      if (e !== "monster") return { ...series([p]), stop };
      const low = ctx.createBiquadFilter(); low.type = "lowshelf"; low.frequency.value = 250; low.gain.value = 8;
      const shape = ctx.createWaveShaper(); shape.curve = drive(8);
      return { ...series([p, low, shape, gain(0.8)]), stop };
    }
    case "alien": {
      const p = await pitch(ctx, 1.3);
      const r = ringMod(ctx, 35, 0.6); oscs.push(r.osc);
      return { ...series(p ? [p, r.node] : [r.node]), stop };
    }
    case "robot": {
      const r = ringMod(ctx, 55, 1); oscs.push(r.osc);
      const band = ctx.createBiquadFilter(); band.type = "peaking"; band.frequency.value = 1200; band.gain.value = 6;
      return { ...series([r.node, band, gain(0.75)]), stop };
    }
    case "radio": {
      const hp = ctx.createBiquadFilter(); hp.type = "highpass"; hp.frequency.value = 500;
      const lp = ctx.createBiquadFilter(); lp.type = "lowpass"; lp.frequency.value = 2800;
      const shape = ctx.createWaveShaper(); shape.curve = drive(20);
      return { ...series([hp, lp, shape, gain(0.9)]), stop };
    }
    case "echo": case "cave": {
      const input = gain(1), output = gain(0.75);
      input.connect(output);                                  // the dry voice
      if (e === "echo") {
        const d = ctx.createDelay(1); d.delayTime.value = 0.28;
        const fb = gain(0.38);
        input.connect(d); d.connect(fb).connect(d); d.connect(gain(0.6)).connect(output);
      } else {
        const rev = ctx.createConvolver(); rev.buffer = impulse(ctx, 2.6, 2.5);
        input.connect(rev); rev.connect(gain(0.5)).connect(output);
      }
      return { input, output, stop };
    }
  }
}

function drive(k: number) {
  const n = 1024, c = new Float32Array(n);
  for (let i = 0; i < n; i++) { const x = (i * 2) / n - 1; c[i] = ((1 + k) * x) / (1 + k * Math.abs(x)); }
  return c;
}

async function rewire(l: Live, e: VoiceEffect) {
  const chain = await build(l.ctx, e);
  l.source.disconnect();
  l.chain?.output.disconnect();
  l.chain?.stop();
  l.chain = chain;
  if (chain) { l.source.connect(chain.input); chain.output.connect(l.dest); }
  else l.source.connect(l.dest);
}

/**
 * The microphone with your voice effect -> a stream to send. Always through the chain (a plain
 * pass-through with no effect), so picking an effect mid-call changes the voice without swapping tracks.
 */
export async function withVoiceEffect(mic: MediaStream): Promise<MediaStream> {
  const raw = mic.getAudioTracks()[0];
  const effect = voiceEffect();
  if (!raw || typeof AudioContext === "undefined") return mic;
  try {
    const ctx = new AudioContext({ latencyHint: "interactive" });
    void ctx.resume().catch(() => {});
    const source = ctx.createMediaStreamSource(mic);
    const dest = ctx.createMediaStreamDestination();
    const l: Live = { ctx, source, dest, chain: null };
    await rewire(l, effect);
    live.add(l);
    const out = dest.stream.getAudioTracks()[0];
    const stopOut = out.stop.bind(out);
    let done = false;
    const end = (fromMic: boolean) => {
      if (done) return;
      done = true;
      live.delete(l);
      l.chain?.stop();
      raw.stop();
      stopOut();
      void ctx.close().catch(() => {});
      if (fromMic) out.dispatchEvent(new Event("ended"));
    };
    out.stop = () => end(false);
    raw.addEventListener("ended", () => end(true));
    // muting the sent track mutes the microphone too (so its light and the meter agree)
    Object.defineProperty(out, "enabled", {
      get: () => raw.enabled,
      set: (v: boolean) => { raw.enabled = v; },
      configurable: true,
    });
    return new MediaStream([out]);
  } catch {
    return mic;     // the browser can't: send the plain microphone
  }
}
