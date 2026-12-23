"use client";
// Performance mode (per device): the frosted-glass blur and some animations are cheap with a graphics
// card but very slow when a computer draws in software (seen in the desktop app with software
// compositing on Linux). "auto" measures how smoothly this device draws after loading; if it's slow, it
// turns on lite mode (html[data-lite] in globals.css: no blur, fewer animations) and remembers that.
// Settings -> Appearance -> Performance: auto | smooth (always lite) | pretty (always full).
export type PerfMode = "auto" | "smooth" | "pretty";
const MODE = "jace_social_perf";
const SLOW = "jace_social_perf_slow";

const read = (k: string) => { try { return localStorage.getItem(k); } catch { return null; } };
const write = (k: string, v: string | null) => { try { if (v === null) localStorage.removeItem(k); else localStorage.setItem(k, v); } catch { /* fine */ } };

export const perfMode = (): PerfMode => (["smooth", "pretty"].includes(read(MODE) ?? "") ? read(MODE) as PerfMode : "auto");

function applyLite(on: boolean) {
  if (typeof document === "undefined") return;
  if (on) document.documentElement.dataset.lite = "1"; else delete document.documentElement.dataset.lite;
}

/** Frames per second over `ms` (requestAnimationFrame), or null while the page is hidden. */
function fps(ms: number): Promise<number | null> {
  return new Promise((res) => {
    if (document.hidden) return res(null);
    let n = 0;
    const t0 = performance.now();
    const f = (t: number) => { n++; if (t - t0 < ms) requestAnimationFrame(f); else res(document.hidden ? null : (n * 1000) / (t - t0)); };
    requestAnimationFrame(f);
  });
}

let measured = false;
/** Call once when the app shows: applies the mode, and in auto measures (once a session). */
export function startPerf() {
  const mode = perfMode();
  if (mode !== "auto") { applyLite(mode === "smooth"); return; }
  applyLite(read(SLOW) === "1");               // what this device needed last time, straight away
  if (measured) return;
  measured = true;
  setTimeout(async () => {
    if (document.documentElement.dataset.lite) {
      // lite already: check now and then whether full effects would be smooth (e.g. after a driver fix)
      if (Math.random() > 0.2) return;
      applyLite(false);
      const f = await fps(1500);
      const slow = f !== null && f < 50;
      applyLite(slow || f === null);
      if (f !== null) write(SLOW, slow ? "1" : null);
      return;
    }
    const f = await fps(2000);
    if (f !== null && f < 50) { applyLite(true); write(SLOW, "1"); }
  }, 4000);                                     // after loading settles
}

export function setPerfMode(mode: PerfMode) {
  write(MODE, mode === "auto" ? null : mode);
  if (mode === "auto") { write(SLOW, null); measured = false; }
  startPerf();
}
