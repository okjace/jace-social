"use client";
// Voice changer and camera background pickers: in Settings -> Voice & video, and the 🎭 button in calls,
// voice channels and call links (changes there are live).
import { useEffect, useRef, useState } from "react";
import { VOICE_EFFECTS, onVoiceEffect, setVoiceEffect, voiceEffect, type VoiceEffect } from "@/lib/voiceChanger";
import { BACKGROUND_PRESETS, backgroundError, cameraBackground, onBackgroundError, onCameraBackground, setCameraBackground,
  setCustomBackground, customBackground, type CameraBackground } from "@/lib/cameraBackground";

export function useVoiceEffect(): VoiceEffect {
  const [e, setE] = useState<VoiceEffect>("none");
  useEffect(() => { setE(voiceEffect()); return onVoiceEffect(setE); }, []);
  return e;
}
export function useCameraBackground(): CameraBackground {
  const [b, setB] = useState<CameraBackground>("none");
  useEffect(() => { setB(cameraBackground()); return onCameraBackground(setB); }, []);
  return b;
}

export function VoiceEffectPicker() {
  const current = useVoiceEffect();
  return <div className="fx-grid">
    {VOICE_EFFECTS.map((e) => (
      <button key={e.id} type="button" className={`fx-chip${current === e.id ? " on" : ""}`} onClick={() => setVoiceEffect(e.id)}>
        <span className="fx-emoji">{e.emoji}</span>{e.label}
      </button>
    ))}
  </div>;
}

export function BackgroundPicker({ onError }: { onError?: (m: string) => void }) {
  const current = useCameraBackground();
  const file = useRef<HTMLInputElement>(null);
  const [custom, setCustom] = useState("");
  useEffect(() => setCustom(customBackground()), [current]);
  const [problem, setProblem] = useState("");
  useEffect(() => { setProblem(backgroundError()); return onBackgroundError(setProblem); }, []);
  const swatch = (stops: string[]) => ({ background: `linear-gradient(135deg, ${stops.join(", ")})` });
  return <><div className="fx-grid bg">
    <button type="button" className={`bg-swatch${current === "none" ? " on" : ""}`} onClick={() => setCameraBackground("none")}><span>None</span></button>
    <button type="button" className={`bg-swatch blur${current === "blur" ? " on" : ""}`} onClick={() => setCameraBackground("blur")}><span>Blur</span></button>
    {BACKGROUND_PRESETS.map((p) => (
      <button key={p.id} type="button" className={`bg-swatch${current === `preset:${p.id}` ? " on" : ""}`} style={swatch(p.stops)}
        onClick={() => setCameraBackground(`preset:${p.id}`)}><span>{p.label}</span></button>
    ))}
    {custom && <button type="button" className={`bg-swatch${current === "custom" ? " on" : ""}`}
      style={{ background: `center / cover url(${custom})` }} onClick={() => setCameraBackground("custom")}><span>Yours</span></button>}
    <button type="button" className="bg-swatch add" onClick={() => file.current?.click()}><span>＋ Upload</span></button>
    <input ref={file} type="file" accept="image/*" hidden onChange={async (e) => {
      const f = e.target.files?.[0];
      e.target.value = "";
      if (!f) return;
      try { await setCustomBackground(f); } catch (err) { onError?.((err as Error).message); }
    }} />
  </div>
  {problem && current !== "none" && <p className="error small" style={{ margin: 0 }}>{problem}</p>}</>;
}

/** The 🎭 button in a call: a small panel with both pickers. */
export function CallEffectsButton({ camera, onError }: { camera?: boolean; onError?: (m: string) => void }) {
  const [open, setOpen] = useState(false);
  const fx = useVoiceEffect();
  const bg = useCameraBackground();
  const wrap = useRef<HTMLSpanElement>(null);
  // close when you click somewhere else (not when the mouse leaves: picking a file to upload moves it away)
  useEffect(() => {
    if (!open) return;
    const away = (e: MouseEvent) => { if (!wrap.current?.contains(e.target as Node)) setOpen(false); };
    document.addEventListener("mousedown", away);
    return () => document.removeEventListener("mousedown", away);
  }, [open]);
  return <span className="fx-wrap" ref={wrap}>
    <button type="button" className={`btn${fx !== "none" || bg !== "none" ? " primary" : ""}`} title="Voice changer and background" onClick={() => setOpen(!open)}>🎭</button>
    {open && <div className="fx-panel">
      <b>Voice changer</b>
      <VoiceEffectPicker />
      <b>Camera background</b>
      <BackgroundPicker onError={onError} />
      {!camera && <p className="muted small" style={{ margin: 0 }}>Turn on your camera to see the background.</p>}
    </div>}
  </span>;
}
