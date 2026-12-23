"use client";
// Your look: theme, accent color, text size, compact mode and less motion (Settings ->
// Appearance). Saved with your account, applied by swapping the CSS variables in globals.css.
import type { Settings } from "./client";
import { cleanCss, cleanVars, FONTS, THEME_VARS } from "./themeVars";

type Palette = Record<string, string>;

export type BuiltinTheme = "dark" | "light" | "midnight" | "forest" | "sunset" | "ocean" | "neon" | "mono" | "sakura" | "aurora" | "studio" | "zen" | "terminal" | "arcade";
const THEMES: Record<BuiltinTheme, Palette> = {
  dark: {},   // the defaults in globals.css (glass + glow)
  sunset: {
    "--bg": "#17110f", "--bg2": "#1d1512", "--panel": "#241a16", "--panel2": "#2d211c", "--line": "#3a2a23", "--line2": "#44322a",
    "--deep": "#0e0907", "--hover": "#2a1f1a", "--float": "#221813", "--me-bg": "#140e0b", "--btn": "#33251f", "--btn-hover": "#3e2d25",
    "--btn-line": "#4a352c", "--muted": "#b39a8e", "--green": "#ff8a4c", "--accent-hover": "#ffa673", "--on-accent": "#1a0d06",
    "--glow-a-color": "#ff6b3d", "--glow-b-color": "#ff3d8b", "--glow-c-color": "#ffc23d",
  },
  ocean: {
    "--bg": "#0b1419", "--bg2": "#0e1a20", "--panel": "#122129", "--panel2": "#172a33", "--line": "#1f3641", "--line2": "#26404c",
    "--deep": "#060d11", "--hover": "#15262f", "--float": "#112028", "--me-bg": "#0a141a", "--btn": "#1a303b", "--btn-hover": "#213a46",
    "--btn-line": "#2a4654", "--muted": "#8fa9b5", "--green": "#3cc8d8", "--accent-hover": "#68d9e6", "--on-accent": "#04161a",
    "--glow-a-color": "#2fa8ff", "--glow-b-color": "#3cf0d0", "--glow-c-color": "#4a5bff",
  },
  neon: {
    "--bg": "#0a0812", "--bg2": "#0e0b18", "--panel": "#141024", "--panel2": "#1b1630", "--line": "#2a2148", "--line2": "#332856",
    "--deep": "#05040a", "--hover": "#191430", "--float": "#130f22", "--me-bg": "#0b0915", "--btn": "#221b3d", "--btn-hover": "#2b2350",
    "--btn-line": "#3a2f66", "--muted": "#a39cc4", "--green": "#ff3df2", "--accent-hover": "#ff70f5", "--on-accent": "#16021a",
    "--glow-a-color": "#ff2bd6", "--glow-b-color": "#2bf3ff", "--glow-c-color": "#7a2bff", "--glow-strength": "160%",
  },
  // themes that change the layout too
  aurora: {   // Dock: the servers along the bottom
    "--bg": "#0a1016", "--bg2": "#0d141b", "--panel": "#111b24", "--panel2": "#16232e", "--line": "#1e2f3c", "--line2": "#253846",
    "--deep": "#05090d", "--hover": "#142029", "--float": "#101a22", "--me-bg": "#09121a", "--btn": "#192a36", "--btn-hover": "#203442",
    "--btn-line": "#284050", "--muted": "#8fa6b6", "--green": "#5cf2c2", "--accent-hover": "#86f6d4", "--on-accent": "#03140e",
    "--glow-a-color": "#2cf0b4", "--glow-b-color": "#8a5cff", "--glow-c-color": "#2c9bff", "--glow-strength": "140%",
    "--layout": "dock", "--panel-radius": "24px", "--panel-gap": "12px",
  },
  studio: {   // Mirror: the sidebar on the right
    "--bg": "#14110e", "--bg2": "#19150f", "--panel": "#201b15", "--panel2": "#28221a", "--line": "#352d23", "--line2": "#3e352a",
    "--deep": "#0c0a07", "--hover": "#251f18", "--float": "#1e1913", "--me-bg": "#120f0b", "--btn": "#2e271e", "--btn-hover": "#383025",
    "--btn-line": "#43392c", "--muted": "#b3a48f", "--green": "#f0b44a", "--accent-hover": "#f5c876", "--on-accent": "#1a1205",
    "--glow-a-color": "#f0a23c", "--glow-b-color": "#e0605a", "--glow-c-color": "#f0d23c",
    "--layout": "mirror", "--font": '"Nunito", "Varela Round", "Segoe UI", system-ui, sans-serif',
  },
  zen: {      // Focus: just the chat, no member list, calm and roomy
    "--bg": "#0f1211", "--bg2": "#121615", "--panel": "#171c1a", "--panel2": "#1d2321", "--line": "#262e2b", "--line2": "#2d3632",
    "--deep": "#0a0d0c", "--hover": "#1a201e", "--float": "#161b19", "--me-bg": "#0d1110", "--btn": "#212826", "--btn-hover": "#29312e",
    "--btn-line": "#313a37", "--muted": "#96a39e", "--green": "#9fd8b5", "--accent-hover": "#bde6cc", "--on-accent": "#0b1510",
    "--glow-strength": "55%", "--layout": "focus", "--panel-radius": "28px", "--panel-gap": "16px", "--font-size": "16px", "--msg-gap": "5px",
  },
  terminal: { // Edge to edge, green on black, monospace
    "--bg": "#050805", "--bg2": "#060a06", "--panel": "#081008", "--panel2": "#0c160c", "--line": "#143214", "--line2": "#1a401a",
    "--deep": "#020402", "--hover": "#0c180c", "--float": "#081008", "--me-bg": "#050a05", "--btn": "#0f1f0f", "--btn-hover": "#142a14",
    "--btn-line": "#1f4a1f", "--text": "#b6ffb6", "--muted": "#5fbf5f", "--gray": "#3f8f3f", "--green": "#39ff6a", "--accent-hover": "#7dff9c",
    "--on-accent": "#021004", "--glow-strength": "40%", "--glow-b-color": "#39ff6a", "--glow-c-color": "#0aa82e",
    "--layout": "wide", "--font": '"JetBrains Mono", ui-monospace, monospace', "--font-heading": '"VT323", ui-monospace, monospace',
    "--control-radius": "2px", "--radius": "4px", "--rail-item-radius": "6px",
  },
  arcade: {   // Top bar, pixel headings, bright and loud
    "--bg": "#120b2a", "--bg2": "#160d33", "--panel": "#1c1240", "--panel2": "#24184f", "--line": "#33246b", "--line2": "#3d2b7d",
    "--deep": "#0a0619", "--hover": "#22174b", "--float": "#1b113d", "--me-bg": "#110a28", "--btn": "#2a1c5c", "--btn-hover": "#34236e",
    "--btn-line": "#45308c", "--muted": "#a99ad6", "--green": "#ffd23f", "--accent-hover": "#ffe27a", "--on-accent": "#1a1200",
    "--glow-a-color": "#ff3fa4", "--glow-b-color": "#3fd8ff", "--glow-c-color": "#ffd23f", "--glow-strength": "170%",
    "--layout": "top", "--font": '"Rubik", system-ui, sans-serif', "--font-heading": '"Press Start 2P", "VT323", ui-monospace, monospace',
    "--rail-item-radius": "10px",
  },
  mono: {
    "--bg": "#101010", "--bg2": "#141414", "--panel": "#1a1a1a", "--panel2": "#222222", "--line": "#2c2c2c", "--line2": "#333333",
    "--deep": "#0a0a0a", "--hover": "#1e1e1e", "--float": "#191919", "--me-bg": "#121212", "--btn": "#262626", "--btn-hover": "#303030",
    "--btn-line": "#383838", "--muted": "#9a9a9a", "--green": "#f2f2f2", "--accent-hover": "#ffffff", "--on-accent": "#111111",
    "--glow-strength": "0%",
  },
  sakura: {
    "--bg": "#fbeff3", "--bg2": "#fdf4f7", "--panel": "#ffffff", "--panel2": "#f8e7ee", "--line": "#efd3de", "--line2": "#e7c4d2",
    "--text": "#3a2630", "--muted": "#8c6676", "--gray": "#b08a99", "--hover": "#fbeef3", "--float": "#ffffff", "--deep": "#f3dde6",
    "--me-bg": "#f7e6ed", "--btn": "#f6e3eb", "--btn-hover": "#f0d5e0", "--btn-line": "#e8c6d4", "--green-dim": "#fde3ee",
    "--green": "#e0559a", "--accent-hover": "#ea78b0", "--on-accent": "#ffffff",
    "--glow-a-color": "#ff9cc8", "--glow-b-color": "#c9a2ff", "--glow-c-color": "#ffd29c",
    "--shadow": "rgba(120, 40, 80, .18)", "--backdrop": "rgba(80, 30, 55, .35)", "--mention-bg": "rgba(224, 85, 154, .14)",
  },
  midnight: {
    "--bg": "#000000", "--bg2": "#07080a", "--panel": "#0e1013", "--panel2": "#16191e", "--line": "#20242b", "--line2": "#262b33",
    "--hover": "#121418", "--float": "#101216", "--deep": "#000000", "--me-bg": "#050608", "--btn": "#1a1e24", "--btn-hover": "#232830",
    "--btn-line": "#2a2f38",
  },
  forest: {
    "--bg": "#0e1512", "--bg2": "#121b17", "--panel": "#17221d", "--panel2": "#1d2a24", "--line": "#26362e", "--line2": "#2c3e35",
    "--hover": "#1a2620", "--float": "#17221d", "--deep": "#0a100d", "--me-bg": "#0f1714", "--btn": "#22322a", "--btn-hover": "#2a3d33",
    "--btn-line": "#30453a", "--muted": "#8ea398",
  },
  light: {
    "--bg": "#e9ebef", "--bg2": "#f2f3f5", "--panel": "#ffffff", "--panel2": "#ebedf0", "--line": "#d5d9df", "--line2": "#c9ced6",
    "--text": "#1d2127", "--muted": "#5e6672", "--gray": "#8a919b", "--hover": "#f4f5f7", "--float": "#ffffff", "--deep": "#d8dbe0",
    "--me-bg": "#e6e8ec", "--btn": "#e3e6ea", "--btn-hover": "#d8dce1", "--btn-line": "#ccd1d8", "--green-dim": "#dff5e8",
    "--shadow": "rgba(20, 24, 31, .18)", "--backdrop": "rgba(20, 24, 31, .45)", "--mention-bg": "rgba(224, 180, 74, .18)",
  },
};

const ALL_KEYS = new Set(Object.values(THEMES).flatMap((t) => Object.keys(t)));

function lighten(hex: string, amount: number) {
  const n = parseInt(hex.slice(1), 16);
  const c = [(n >> 16) & 255, (n >> 8) & 255, n & 255].map((v) => Math.round(v + (255 - v) * amount));
  return `#${c.map((v) => v.toString(16).padStart(2, "0")).join("")}`;
}

/** Readable text on the accent color (dark on light accents, white on dark ones). */
function onColor(hex: string) {
  const n = parseInt(hex.slice(1), 16);
  const [r, g, b] = [(n >> 16) & 255, (n >> 8) & 255, n & 255];
  return (r * 299 + g * 587 + b * 114) / 1000 > 140 ? "#0c1410" : "#ffffff";
}

export function applySettings(s: Settings) {
  if (typeof document === "undefined") return;
  const root = document.documentElement;
  let theme = s.theme ?? "dark";
  if (theme === "system") theme = matchMedia("(prefers-color-scheme: light)").matches ? "light" : "dark";
  // start clean: the last theme's colours and knobs go, then this one's palette
  for (const k of ALL_KEYS) root.style.removeProperty(k);
  for (const k of THEME_KEYS) root.style.removeProperty(k);
  const palette = THEMES[theme as BuiltinTheme] ?? {};
  for (const [k, v] of Object.entries(palette)) root.style.setProperty(k, v);
  root.style.colorScheme = theme === "light" || theme === "sakura" ? "light" : "dark";
  if (s.accent && /^#[0-9a-fA-F]{6}$/.test(s.accent)) {
    root.style.setProperty("--green", s.accent);
    root.style.setProperty("--accent-hover", lighten(s.accent, 0.2));
    root.style.setProperty("--on-accent", onColor(s.accent));
  } else {
    for (const k of ["--green", "--accent-hover", "--on-accent"]) if (!(k in palette)) root.style.removeProperty(k);
  }
  // Background picture: the panels go see-through (background_opacity is how solid they stay)
  if (s.background) {
    root.style.setProperty("--bg-image", `url("${s.background.replace(/["\\]/g, "")}")`);
    root.style.setProperty("--panel-alpha", `${Math.round(Math.max(0.2, Math.min(1, s.background_opacity ?? 0.8)) * 100)}%`);
    root.dataset.bgimage = "1";
  } else {
    root.style.removeProperty("--bg-image"); root.style.removeProperty("--panel-alpha"); root.dataset.bgimage = "";
  }
  // your own theme or one from the Theme Store: its variables on top of the built-in theme, then its CSS
  const own = cleanVars(s.theme_vars);
  for (const [k, v] of Object.entries(own)) root.style.setProperty(k, v);
  root.dataset.layout = own["--layout"] ?? palette["--layout"] ?? "classic";
  // "How glassy": one slider for the panels' see-through and the blur (any of those set on their own wins)
  const glassy = own["--glassiness"] ?? palette["--glassiness"];
  if (glassy) {
    const g = Math.max(0, Math.min(100, parseFloat(glassy)));
    const set = (k: string, v: string) => { if (!(k in own) && !(k in palette)) root.style.setProperty(k, v); };
    set("--glass-alpha", `${100 - g}%`);
    set("--glass-strong-alpha", `${Math.round(100 - g * 0.66)}%`);
    set("--glass-soft-alpha", `${Math.round(100 - g * 1.02)}%`);
    set("--blur-px", `${Math.round(g * 0.42)}px`);
  }
  loadFonts([own["--font"] ?? palette["--font"], own["--font-heading"] ?? palette["--font-heading"]]);
  applyStyle("theme-css", cssDisabled() ? "" : cleanCss(s.theme_css ?? ""));
  applyCustomCss(s.custom_css ?? "");
  root.dataset.theme = theme;
  root.dataset.compact = s.compact ? "1" : "";
  root.dataset.motion = s.reduce_motion ? "reduce" : "";
  root.dataset.avatars = s.show_avatars === false ? "off" : "";
  document.body.style.zoom = String(Math.max(0.8, Math.min(1.4, s.font_scale ?? 1)));
}

const THEME_KEYS = THEME_VARS.map((v) => v.key);

/** The theme's fonts from Google Fonts - one stylesheet, only while a theme uses them. */
function loadFonts(values: (string | undefined)[]) {
  const families = [...new Set(values.map((v) => FONTS.find((f) => f.value === v)?.google).filter((g): g is string => !!g))];
  let link = document.getElementById("theme-fonts") as HTMLLinkElement | null;
  if (!families.length) { link?.remove(); return; }
  const href = `https://fonts.googleapis.com/css2?${families.map((f) => `family=${f}`).join("&")}&display=swap`;
  if (!link) { link = document.createElement("link"); link.id = "theme-fonts"; link.rel = "stylesheet"; document.head.appendChild(link); }
  if (link.href !== href) link.href = href;
}
function applyStyle(id: string, css: string) {
  let el = document.getElementById(id) as HTMLStyleElement | null;
  if (!css.trim()) { el?.remove(); return; }
  if (!el) { el = document.createElement("style"); el.id = id; document.head.appendChild(el); }
  if (el.textContent !== css) el.textContent = css;
  const custom = document.getElementById("custom-css");
  if (custom) document.head.appendChild(custom);   // your own CSS stays last
}

/** Your custom CSS, after everything else. Open the app with ?nocss to start without it (if it hid something). */
export const cssDisabled = () => typeof location !== "undefined" && new URLSearchParams(location.search).has("nocss");
function applyCustomCss(css: string) {
  let el = document.getElementById("custom-css") as HTMLStyleElement | null;
  if (!css.trim() || cssDisabled()) { el?.remove(); return; }
  if (!el) { el = document.createElement("style"); el.id = "custom-css"; document.head.appendChild(el); }
  else document.head.appendChild(el);   // keep it last so it wins
  if (el.textContent !== css) el.textContent = css;
}

/** The built-in themes: [id, name, a preview background]. */
export const THEME_NAMES: [NonNullable<Settings["theme"]>, string, string][] = [
  ["dark", "Glass", "radial-gradient(circle at 25% 30%, #3ddc8466, transparent 60%), radial-gradient(circle at 80% 20%, #b07cf066, transparent 60%), #1c1f26"],
  ["midnight", "Midnight", "#0e1013"], ["forest", "Forest", "#17221d"],
  ["sunset", "Sunset", "radial-gradient(circle at 25% 30%, #ff6b3d88, transparent 60%), radial-gradient(circle at 80% 20%, #ff3d8b77, transparent 60%), #241a16"],
  ["ocean", "Ocean", "radial-gradient(circle at 25% 30%, #2fa8ff77, transparent 60%), radial-gradient(circle at 80% 20%, #3cf0d066, transparent 60%), #122129"],
  ["neon", "Neon", "radial-gradient(circle at 25% 30%, #ff2bd699, transparent 60%), radial-gradient(circle at 80% 20%, #2bf3ff88, transparent 60%), #141024"],
  ["mono", "Mono", "#1a1a1a"],
  ["terminal", "Terminal · Edge", "linear-gradient(transparent 0 48%, #39ff6a22 48% 52%, transparent 52%), #050805"],
  ["arcade", "Arcade · Top bar", "radial-gradient(circle at 25% 70%, #ff3fa499, transparent 60%), radial-gradient(circle at 80% 70%, #3fd8ff88, transparent 60%), linear-gradient(#ffffff22 0 20%, transparent 20%), #1c1240"],
  ["aurora", "Aurora · Dock", "radial-gradient(circle at 25% 30%, #2cf0b488, transparent 60%), radial-gradient(circle at 80% 20%, #8a5cff77, transparent 60%), linear-gradient(transparent 78%, #ffffff22 78%), #111b24"],
  ["studio", "Studio · Mirror", "radial-gradient(circle at 75% 30%, #f0a23c88, transparent 60%), linear-gradient(90deg, transparent 72%, #ffffff22 72%), #201b15"],
  ["zen", "Zen · Focus", "radial-gradient(circle at 50% 40%, #9fd8b555, transparent 65%), #171c1a"],
  ["sakura", "Sakura", "radial-gradient(circle at 25% 30%, #ff9cc888, transparent 60%), radial-gradient(circle at 80% 20%, #c9a2ff77, transparent 60%), #fbeff3"],
  ["light", "Light", "#ffffff"], ["system", "Match my computer", "linear-gradient(135deg, #ffffff 50%, #1c1f26 50%)"],
];

export const ACCENTS = ["#3ddc84", "#4f8fd6", "#b07cf0", "#e0605a", "#e0b44a", "#ef7fb4", "#3cc8d8", "#f08a3c"];
