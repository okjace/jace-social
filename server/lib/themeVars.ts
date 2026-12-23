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

/** Fonts a theme can pick. `google`: loaded from Google Fonts only while a theme uses it (lib/theme.ts). */
export const FONTS: { value: string; label: string; google?: string }[] = [
  { value: 'Inter, "Segoe UI", system-ui, -apple-system, sans-serif', label: "Inter" },
  { value: 'system-ui, -apple-system, "Segoe UI", sans-serif', label: "System" },
  { value: '"Nunito", "Varela Round", "Segoe UI", system-ui, sans-serif', label: "Rounded (Nunito)", google: "Nunito:wght@400;600;700;800" },
  { value: 'Georgia, "Times New Roman", serif', label: "Serif (Georgia)" },
  { value: 'ui-monospace, "Cascadia Code", Menlo, monospace', label: "Monospace" },
  { value: '"Comic Sans MS", "Comic Neue", cursive', label: "Comic", google: "Comic+Neue:wght@400;700" },
  { value: '"Press Start 2P", "VT323", ui-monospace, monospace', label: "Pixel (Press Start)", google: "Press+Start+2P" },
  // modern
  { value: '"Poppins", system-ui, sans-serif', label: "Poppins", google: "Poppins:wght@400;500;600;700;800" },
  { value: '"Outfit", system-ui, sans-serif', label: "Outfit", google: "Outfit:wght@400;500;600;700;800" },
  { value: '"Space Grotesk", system-ui, sans-serif', label: "Space Grotesk", google: "Space+Grotesk:wght@400;500;600;700" },
  { value: '"Manrope", system-ui, sans-serif', label: "Manrope", google: "Manrope:wght@400;500;600;700;800" },
  { value: '"Lexend", system-ui, sans-serif', label: "Lexend (easy to read)", google: "Lexend:wght@400;500;600;700;800" },
  { value: '"DM Sans", system-ui, sans-serif', label: "DM Sans", google: "DM+Sans:wght@400;500;600;700;800" },
  { value: '"Rubik", system-ui, sans-serif', label: "Rubik", google: "Rubik:wght@400;500;600;700;800" },
  { value: '"IBM Plex Sans", system-ui, sans-serif', label: "IBM Plex Sans", google: "IBM+Plex+Sans:wght@400;500;600;700" },
  { value: '"Atkinson Hyperlegible", system-ui, sans-serif', label: "Atkinson Hyperlegible", google: "Atkinson+Hyperlegible:wght@400;700" },
  // rounded and friendly
  { value: '"Quicksand", system-ui, sans-serif', label: "Quicksand", google: "Quicksand:wght@400;500;600;700" },
  { value: '"Comfortaa", system-ui, sans-serif', label: "Comfortaa", google: "Comfortaa:wght@400;500;600;700" },
  { value: '"Fredoka", system-ui, sans-serif', label: "Fredoka", google: "Fredoka:wght@400;500;600;700" },
  { value: '"Baloo 2", system-ui, sans-serif', label: "Baloo", google: "Baloo+2:wght@400;500;600;700;800" },
  // serif
  { value: '"Lora", Georgia, serif', label: "Lora", google: "Lora:wght@400;500;600;700" },
  { value: '"Merriweather", Georgia, serif', label: "Merriweather", google: "Merriweather:wght@400;700;900" },
  { value: '"Playfair Display", Georgia, serif', label: "Playfair Display", google: "Playfair+Display:wght@400;600;700;800" },
  // code
  { value: '"JetBrains Mono", ui-monospace, monospace', label: "JetBrains Mono", google: "JetBrains+Mono:wght@400;500;700;800" },
  { value: '"Fira Code", ui-monospace, monospace', label: "Fira Code", google: "Fira+Code:wght@400;500;700" },
  // fun
  { value: '"Orbitron", system-ui, sans-serif', label: "Orbitron (sci-fi)", google: "Orbitron:wght@400;600;700;800" },
  { value: '"VT323", ui-monospace, monospace', label: "VT323 (terminal)", google: "VT323" },
  { value: '"Silkscreen", ui-monospace, monospace', label: "Silkscreen (pixel)", google: "Silkscreen:wght@400;700" },
  { value: '"Caveat", cursive', label: "Caveat (handwriting)", google: "Caveat:wght@400;600;700" },
  { value: '"Patrick Hand", cursive', label: "Patrick Hand", google: "Patrick+Hand" },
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
  num("--glassiness", "How glassy (0% solid - 100% all glass)", "Glass", 54, 0, 100, "%"),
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
  { key: "--font-heading", label: "Headings font", group: "Text", default: FONTS[0].value, type: "choice", options: FONTS },
  num("--font-size", "Text size", "Text", 15, 11, 22, "px"),
  num("--msg-gap", "Space between messages", "Text", 2, 0, 16, "px"),
  // Layout
  { key: "--layout", label: "Layout", group: "Layout", default: "classic", type: "choice", options: [
    { value: "classic", label: "Classic" }, { value: "mirror", label: "Mirror (sidebar on the right)" },
    { value: "dock", label: "Dock (servers along the bottom)" }, { value: "top", label: "Top bar (servers along the top)" },
    { value: "focus", label: "Focus (no member list)" }, { value: "members-left", label: "Members on the left" },
    { value: "compact", label: "Compact (small and tight)" }, { value: "wide", label: "Edge to edge (no gaps)" },
    { value: "centered", label: "Centered (a floating window)" }, { value: "cards", label: "Big cards (roomy and round)" }] },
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
