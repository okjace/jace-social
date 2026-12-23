// What a theme can change (Settings -> Appearance -> Theme editor, the Theme Store - lib/themes.ts):
// every colour, the glass, the glows, shapes, sizes, the font and the layout, as CSS variables that
// app/globals.css is built from. Shared by the app and the server, so both check values the same way.
// Anything else: the theme's own CSS (cleanCss below).

export type VarKind =
  | { type: "color" }
  | { type: "number"; min: number; max: number; step: number; unit: "px" | "%" }
  | { type: "choice"; options: { value: string; label: string }[] };

export type ThemeVar = { key: string; label: string; group: string; default: string } & VarKind;

const color = (key: string, label: string, group: string, def: string): ThemeVar => ({ key, label, group, default: def, type: "color" });
const num = (key: string, label: string, group: string, def: number, min: number, max: number, unit: "px" | "%", step = 1): ThemeVar =>
  ({ key, label, group, default: `${def}${unit}`, type: "number", min, max, step, unit });

export const FONTS = [
  { value: 'Inter, "Segoe UI", system-ui, -apple-system, sans-serif', label: "Inter" },
  { value: 'system-ui, -apple-system, "Segoe UI", sans-serif', label: "System" },
  { value: '"Nunito", "Varela Round", "Segoe UI", system-ui, sans-serif', label: "Rounded" },
  { value: 'Georgia, "Times New Roman", serif', label: "Serif" },
  { value: 'ui-monospace, "Cascadia Code", Menlo, monospace', label: "Monospace" },
  { value: '"Comic Sans MS", "Comic Neue", cursive', label: "Comic" },
  { value: '"Press Start 2P", "VT323", ui-monospace, monospace', label: "Pixel" },
];

export const THEME_VARS: ThemeVar[] = [
  // Colours
  color("--bg", "Background", "Colours", "#111317"),
  color("--bg2", "Sidebar", "Colours", "#16181d"),
  color("--panel", "Panels", "Colours", "#1c1f26"),
  color("--panel2", "Raised panels", "Colours", "#22262e"),
  color("--deep", "Behind everything", "Colours", "#0d0f12"),
  color("--line", "Lines", "Colours", "#2a2f38"),
  color("--text", "Text", "Colours", "#e6e8eb"),
  color("--muted", "Quiet text", "Colours", "#8b919c"),
  color("--green", "Accent", "Colours", "#3ddc84"),
  color("--accent-hover", "Accent (hover)", "Colours", "#5ae69a"),
  color("--on-accent", "Text on accent", "Colours", "#0c1410"),
  color("--red", "Danger", "Colours", "#e0605a"),
  color("--yellow", "Mentions", "Colours", "#e0b44a"),
  color("--purple", "Purple", "Colours", "#b07cf0"),
  color("--blue", "Blue", "Colours", "#4f8fd6"),
  color("--btn", "Buttons", "Colours", "#2a2f39"),
  // Glass
  num("--glass-alpha", "Panel solidness", "Glass", 46, 0, 100, "%"),
  num("--glass-strong-alpha", "Chat panel solidness", "Glass", 64, 0, 100, "%"),
  num("--glass-soft-alpha", "Buttons and cards solidness", "Glass", 45, 0, 100, "%"),
  num("--blur-px", "Blur", "Glass", 22, 0, 60, "px"),
  // Glows
  color("--glow-a-color", "Glow 1", "Glows", "#3ddc84"),
  color("--glow-b-color", "Glow 2", "Glows", "#b07cf0"),
  color("--glow-c-color", "Glow 3", "Glows", "#4f8fd6"),
  num("--glow-strength", "Glow strength", "Glows", 100, 0, 250, "%"),
  // Shapes
  num("--panel-radius", "Panel corners", "Shapes", 20, 0, 40, "px"),
  num("--panel-gap", "Space between panels", "Shapes", 10, 0, 32, "px"),
  num("--radius", "Card corners", "Shapes", 16, 0, 32, "px"),
  num("--control-radius", "Button and box corners", "Shapes", 11, 0, 24, "px"),
  num("--rail-item-radius", "Server icon corners", "Shapes", 24, 0, 24, "px"),
  // Text
  { key: "--font", label: "Font", group: "Text", default: FONTS[0].value, type: "choice", options: FONTS },
  num("--font-size", "Text size", "Text", 15, 11, 22, "px"),
  num("--msg-gap", "Space between messages", "Text", 2, 0, 16, "px"),
  // Layout
  { key: "--layout", label: "Layout", group: "Layout", default: "classic", type: "choice", options: [
    { value: "classic", label: "Classic" }, { value: "mirror", label: "Mirror (sidebar on the right)" },
    { value: "dock", label: "Dock (servers along the bottom)" }, { value: "focus", label: "Focus (no member list)" }] },
  num("--rail-w", "Server list width", "Layout", 72, 56, 120, "px"),
  num("--side-w", "Sidebar width", "Layout", 248, 180, 420, "px"),
  num("--right-w", "Member list width", "Layout", 260, 180, 420, "px"),
];

const BY_KEY = new Map(THEME_VARS.map((v) => [v.key, v]));
export const THEME_GROUPS = [...new Set(THEME_VARS.map((v) => v.group))];

/** Only known variables with valid values (anything else is dropped). */
export function cleanVars(input: unknown): Record<string, string> {
  const out: Record<string, string> = {};
  if (!input || typeof input !== "object") return out;
  for (const [k, raw] of Object.entries(input as Record<string, unknown>)) {
    const v = BY_KEY.get(k);
    if (!v) continue;
    const s = String(raw ?? "").trim();
    if (v.type === "color") {
      if (/^#[0-9a-fA-F]{6}([0-9a-fA-F]{2})?$/.test(s)) out[k] = s.toLowerCase();
    } else if (v.type === "number") {
      const n = parseFloat(s);
      if (Number.isFinite(n)) out[k] = `${Math.max(v.min, Math.min(v.max, n))}${v.unit}`;
    } else if (v.options.some((o) => o.value === s)) {
      out[k] = s;
    }
  }
  return out;
}

/**
 * A theme's own CSS, made safe to share: nothing that loads from elsewhere (it would tell another site
 * who's looking) - only pictures written into the CSS itself (data:image) - and nothing that runs code.
 */
export function cleanCss(input: unknown): string {
  let css = String(input ?? "").slice(0, 20_000);
  css = css.replace(/<\/?style[^>]*>/gi, "");
  css = css.replace(/@import[^;]*;?/gi, "/* (no @import) */");
  css = css.replace(/url\(\s*(['"]?)(.*?)\1\s*\)/gi, (m, _q, u: string) => (/^data:image\/(png|jpe?g|gif|webp|svg\+xml);/i.test(u.trim()) ? m : "none"));
  css = css.replace(/expression\s*\(|javascript:|behavior\s*:|-moz-binding/gi, "/* x */");
  css = css.replace(/image-set\s*\(|@font-face/gi, "/* x */");
  return css;
}
