"use client";
// Themes: the Theme Store (browse, try, use, remix, report; Jace staff verify or take down), your own
// themes (make, edit, publish), and the Theme editor - every knob in lib/themeVars.ts plus your own CSS,
// shown live on the whole app while you edit (it slides in from the side so you can see everything).
// Server: lib/themes.ts. Settings: theme (the built-in base), theme_vars, theme_css, theme_id, theme_name.
import { useEffect, useMemo, useState } from "react";
import { createPortal } from "react-dom";
import { api, type Settings } from "@/lib/client";
import { perfMode, setPerfMode, type PerfMode } from "@/lib/perf";
import { applySettings, THEME_NAMES } from "@/lib/theme";
import { THEME_GROUPS, THEME_VARS, type ThemeVar } from "@/lib/themeVars";
import { ReportModal } from "./Moderation";
import { Avatar, Modal } from "./ui";

type Err = (m: string) => void;
type Base = NonNullable<Settings["theme"]>;
export type StoreTheme = {
  id: string; name: string; description: string; base: Base; vars: Record<string, string>; css: string; has_css: boolean;
  published: boolean; verified: boolean; removed: boolean; installs: number; updated_at: string; mine: boolean;
  author: { uuid: string; name: string; avatar_url: string | null } | null;
};
type Draft = { id?: string; name: string; description: string; base: Base; vars: Record<string, string>; css: string; published?: boolean };

/** Use a theme: it becomes your look on every device. */
function useTheme(t: { id?: string; name: string; base: Base; vars: Record<string, string>; css: string }): Settings {
  return { theme: t.base, theme_vars: t.vars, theme_css: t.css, theme_id: t.id ?? null, theme_name: t.name };
}

/** A little picture of the app in a theme: its background, glows, panels and accent. */
export function ThemePreview({ base, vars }: { base: Base; vars: Record<string, string> }) {
  const builtin = THEME_NAMES.find(([id]) => id === base)?.[2] ?? "#1c1f26";
  const v = (k: string, d: string) => vars[k] ?? d;
  const accent = v("--green", base === "sakura" ? "#e0559a" : base === "sunset" ? "#ff8a4c" : base === "ocean" ? "#3cc8d8" : base === "neon" ? "#ff3df2" : base === "mono" ? "#f2f2f2" : "#3ddc84");
  const bg = vars["--bg"]
    ? `radial-gradient(circle at 22% 28%, ${v("--glow-a-color", accent)}66, transparent 55%), radial-gradient(circle at 82% 18%, ${v("--glow-b-color", "#b07cf0")}55, transparent 55%), ${vars["--deep"] ?? vars["--bg"]}`
    : builtin;
  const panel = vars["--panel"] ? `${vars["--panel"]}cc` : "rgba(28,31,38,.75)";
  const r = v("--panel-radius", "20px");
  return (
    <div className="theme-preview" style={{ background: bg }}>
      <span style={{ background: panel, borderRadius: `calc(${r} / 3)` }} className="tp-rail"><i style={{ background: accent }} /></span>
      <span style={{ background: panel, borderRadius: `calc(${r} / 3)` }} className="tp-side"><b style={{ background: `${accent}55` }} /><b /><b /></span>
      <span style={{ background: panel, borderRadius: `calc(${r} / 3)` }} className="tp-main"><b /><b /><em style={{ background: accent }} /></span>
    </div>
  );
}

/** Settings -> Appearance: what you're using, and the ways into the store and the editor. */
export function ThemeSection({ s, set, onError }: { s: Settings; set: (p: Settings) => Promise<void>; onError: Err }) {
  const [store, setStore] = useState(false);
  const [editing, setEditing] = useState<Draft | null>(null);
  const custom = !!(s.theme_name || Object.keys(s.theme_vars ?? {}).filter((k) => k !== "--glassiness").length || s.theme_css);
  const [glass, setGlass] = useState(() => Math.round(parseFloat(s.theme_vars?.["--glassiness"] ?? "54")));
  const [perf, setPerf] = useState<PerfMode>(() => perfMode());
  return <>
    <div className="theme-current">
      <ThemePreview base={s.theme === "system" ? "dark" : (s.theme ?? "dark")} vars={s.theme_vars ?? {}} />
      <div className="grow">
        <b>{custom ? s.theme_name || "Your own theme" : THEME_NAMES.find(([id]) => id === (s.theme ?? "dark"))?.[1] ?? "Glass"}</b>
        <div className="muted small">{custom ? "On top of the built-in theme below" : "Built-in theme"}</div>
      </div>
      <button className="btn small" onClick={() => setEditing({ name: s.theme_name || "My theme", description: "", base: s.theme === "system" || !s.theme ? "dark" : s.theme,
        vars: s.theme_vars ?? {}, css: s.theme_css ?? "", id: undefined })}>🎨 Customize</button>
      {custom && <button className="btn small" onClick={() => void set({ theme_vars: {}, theme_css: "", theme_id: null, theme_name: null })}>Stop using</button>}
    </div>
    <label>Glass: {glass}%{" "}<span className="muted small" style={{ textTransform: "none", fontWeight: 400 }}>
      ({glass < 15 ? "solid" : glass < 45 ? "frosted" : glass < 75 ? "glassy" : "crystal clear"})</span>
      <input type="range" min={0} max={100} step={1} value={glass}
        onChange={(e) => { const v = Number(e.target.value); setGlass(v); applySettings({ ...s, theme_vars: { ...(s.theme_vars ?? {}), "--glassiness": `${v}%` } }); }}
        onPointerUp={() => void set({ theme_vars: { ...(s.theme_vars ?? {}), "--glassiness": `${glass}%` } })}
        onKeyUp={() => void set({ theme_vars: { ...(s.theme_vars ?? {}), "--glassiness": `${glass}%` } })} />
    </label>
    <label>Performance (this device)
      <select value={perf} onChange={(e) => { const m = e.target.value as PerfMode; setPerf(m); setPerfMode(m); }}>
        <option value="auto">Automatic - simpler effects if this device is slow</option>
        <option value="smooth">Smooth - no blur, fewer animations</option>
        <option value="pretty">Pretty - all the glass and animations</option>
      </select>
    </label>
    <button className="btn primary theme-store-btn" onClick={() => setStore(true)}>✨ Theme Store - browse, make and share themes</button>
    {store && <ThemeStore s={s} set={set} onError={onError} onClose={() => setStore(false)} onEdit={(d) => { setStore(false); setEditing(d); }} />}
    {editing && <ThemeEditor initial={editing} s={s} set={set} onError={onError} onClose={() => setEditing(null)} />}
  </>;
}

/** The store and your own themes. */
function ThemeStore({ s, set, onError, onClose, onEdit }: {
  s: Settings; set: (p: Settings) => Promise<void>; onError: Err; onClose: () => void; onEdit: (d: Draft) => void;
}) {
  const [tab, setTab] = useState<"store" | "mine">("store");
  const [q, setQ] = useState("");
  const [sort, setSort] = useState("popular");
  const [list, setList] = useState<StoreTheme[] | null>(null);
  const [staff, setStaff] = useState(false);
  const [trying, setTrying] = useState<StoreTheme | null>(null);
  const [reporting, setReporting] = useState<StoreTheme | null>(null);
  const load = () => {
    const path = tab === "mine" ? "/themes?mine=1" : `/themes?sort=${sort}${q.trim() ? `&q=${encodeURIComponent(q.trim())}` : ""}`;
    api<{ themes?: StoreTheme[]; staff?: boolean }>(path)
      .then((d) => { setList(Array.isArray(d?.themes) ? d.themes : []); setStaff(!!d?.staff); })
      .catch((e) => { setList([]); onError(e.message); });
  };
  useEffect(() => { const t = setTimeout(load, q ? 250 : 0); return () => clearTimeout(t); }, [tab, sort, q]);   // eslint-disable-line react-hooks/exhaustive-deps
  // trying one: shown live on the app until you keep it or undo
  useEffect(() => { if (trying) applySettings({ ...s, ...useTheme(trying) }); }, [trying]);   // eslint-disable-line react-hooks/exhaustive-deps
  const undoTry = () => { setTrying(null); applySettings(s); };
  async function use(t: StoreTheme) {
    try { await api(`/themes/${t.id}/install`, { body: {} }); } catch { /* still use it */ }
    setTrying(null);
    await set(useTheme(t));
  }
  async function act(fn: () => Promise<unknown>) { try { await fn(); load(); } catch (e) { onError((e as Error).message); } }
  const close = () => { if (trying) applySettings(s); onClose(); };
  // drawn at the top of the page, above Settings (inside the frosted Settings window it would be stuck in it)
  return createPortal(
    <Modal onClose={close} wide>
      <div className="modal-body theme-store">
        <div className="theme-store-head">
          <h2>✨ Theme Store</h2>
          <div className="tabs-inline">
            <button className={`tab${tab === "store" ? " active" : ""}`} onClick={() => setTab("store")}>Browse</button>
            <button className={`tab${tab === "mine" ? " active" : ""}`} onClick={() => setTab("mine")}>My themes</button>
          </div>
          <button className="btn primary small" onClick={() => onEdit({ name: "My theme", description: "", base: "dark", vars: {}, css: "" })}>＋ Make a theme</button>
        </div>
        {tab === "store" && <div className="theme-store-bar">
          <input placeholder="Search themes" value={q} onChange={(e) => setQ(e.target.value)} />
          <select value={sort} onChange={(e) => setSort(e.target.value)} style={{ width: "auto" }}>
            <option value="popular">Most used</option><option value="new">Newest</option><option value="verified">Verified first</option>
          </select>
        </div>}
        {list === null ? <p className="muted">Loading…</p> : list.length === 0 ? (
          <p className="muted">{tab === "mine" ? "You haven't made a theme yet. Make one, then publish it for everyone." : q ? "No themes match." : "No themes in the store yet - be the first to publish one!"}</p>
        ) : (
          <div className="theme-cards">
            {list.map((t) => (
              <div key={t.id} className={`theme-item${s.theme_id === t.id ? " on" : ""}`}>
                <ThemePreview base={t.base} vars={t.vars} />
                <div className="theme-item-info">
                  <b>{t.name} {t.verified && <span className="verified" title="Verified by Jace">✓ Verified</span>}</b>
                  {t.description && <span className="muted small">{t.description}</span>}
                  <span className="muted small theme-meta">
                    {t.author && <><Avatar p={t.author} size={16} /> {t.author.name} · </>}
                    {t.installs} {t.installs === 1 ? "use" : "uses"}{t.has_css && " · custom CSS"}
                    {t.mine && (t.removed ? " · taken down by Jace" : t.published ? " · in the store" : " · private")}
                  </span>
                </div>
                <div className="theme-item-actions">
                  {s.theme_id === t.id ? <span className="chip">Using</span> : <button className="btn primary small" onClick={() => void use(t)}>Use</button>}
                  {!t.mine && s.theme_id !== t.id && <button className="btn small" onClick={() => setTrying(t)}>Try</button>}
                  <button className="btn small" onClick={() => onEdit(t.mine ? { ...t } : { name: `${t.name} remix`, description: t.description, base: t.base, vars: t.vars, css: t.css })}>{t.mine ? "Edit" : "Remix"}</button>
                  {t.mine && !t.removed && <button className="btn small" onClick={() => void act(() => api(`/themes/${t.id}`, { method: "PATCH", body: { published: !t.published } }))}>{t.published ? "Unpublish" : "Publish"}</button>}
                  {t.mine && <button className="btn small danger" onClick={() => { if (confirm(`Delete "${t.name}"?`)) void act(() => api(`/themes/${t.id}`, { method: "DELETE" })); }}>Delete</button>}
                  {!t.mine && <button className="icon-btn" title="Report this theme" onClick={() => setReporting(t)}>🚩</button>}
                  {staff && !t.mine && <>
                    <button className="btn small" onClick={() => void act(() => api(`/themes/${t.id}/staff`, { body: { verified: !t.verified } }))}>{t.verified ? "Unverify" : "Verify"}</button>
                    <button className="btn small danger" onClick={() => { if (confirm(`Take "${t.name}" out of the store?`)) void act(() => api(`/themes/${t.id}/staff`, { body: { removed: true } })); }}>Take down</button>
                  </>}
                </div>
              </div>
            ))}
          </div>
        )}
      </div>
      {trying && (
        <div className="modal-foot theme-try-bar">
          <span className="grow">Trying <b>{trying.name}</b> - this is how the app looks with it.</span>
          <button className="btn" onClick={undoTry}>Undo</button>
          <button className="btn primary" onClick={() => void use(trying)}>Keep it</button>
        </div>
      )}
      {reporting && <ReportModal target={{ kind: "theme", item_id: reporting.id, name: reporting.name }} onClose={() => setReporting(null)} onError={onError} />}
    </Modal>,
    document.body,
  );
}

/** One knob. */
function Knob({ v, value, onChange }: { v: ThemeVar; value: string | undefined; onChange: (val: string | undefined) => void }) {
  const current = value ?? (typeof document !== "undefined" ? getComputedStyle(document.documentElement).getPropertyValue(v.key).trim() : "") ?? v.default;
  const changed = value !== undefined;
  return (
    <div className={`knob${changed ? " changed" : ""}`}>
      <span className="knob-label">{v.label}</span>
      {v.type === "color" && <>
        <input type="color" value={/^#[0-9a-f]{6}/i.test(current) ? current.slice(0, 7) : v.default} onChange={(e) => onChange(e.target.value)} />
        <input className="knob-hex" value={value ?? ""} placeholder={/^#/.test(current) ? current : v.default} maxLength={9} spellCheck={false}
          onChange={(e) => { const t = e.target.value.trim(); onChange(t ? (t.startsWith("#") ? t : `#${t}`) : undefined); }} />
      </>}
      {v.type === "number" && <>
        <input type="range" min={v.min} max={v.max} step={v.step} value={parseFloat(value ?? v.default)} onChange={(e) => onChange(`${e.target.value}${v.unit}`)} />
        <span className="knob-value">{value ?? v.default}</span>
      </>}
      {v.type === "choice" && (
        <select value={value ?? v.default} onChange={(e) => onChange(e.target.value)}>
          {v.options.map((o) => <option key={o.label} value={o.value}>{o.label}</option>)}
        </select>
      )}
      {changed && <button className="icon-btn" title="Back to the theme's own" onClick={() => onChange(undefined)}>↺</button>}
    </div>
  );
}

/**
 * The Theme editor: a panel at the side, while the whole app shows your changes live. Use it (your look),
 * save it to My themes, and publish it to the store.
 */
function ThemeEditor({ initial, s, set, onError, onClose }: {
  initial: Draft; s: Settings; set: (p: Settings) => Promise<void>; onError: Err; onClose: () => void;
}) {
  const [d, setD] = useState<Draft>(initial);
  const [open, setOpen] = useState<string>(THEME_GROUPS[0]);
  const [busy, setBusy] = useState(false);
  const [note, setNote] = useState("");
  useEffect(() => { applySettings({ ...s, ...useTheme(d) }); }, [d]);   // eslint-disable-line react-hooks/exhaustive-deps
  // while editing, the Settings window fades away so the whole app shows your changes
  useEffect(() => {
    document.documentElement.dataset.themeEditing = "1";
    return () => { delete document.documentElement.dataset.themeEditing; };
  }, []);
  const cancel = () => { applySettings(s); onClose(); };
  const setVar = (k: string, val: string | undefined) => setD((x) => {
    const vars = { ...x.vars };
    if (val === undefined) delete vars[k]; else vars[k] = val;
    return { ...x, vars };
  });
  const groups = useMemo(() => THEME_GROUPS.map((g) => [g, THEME_VARS.filter((v) => v.group === g)] as const), []);
  async function save(publish?: boolean) {
    setBusy(true); setNote("");
    try {
      const payload = { name: d.name, description: d.description, base: d.base, vars: d.vars, css: d.css, ...(publish !== undefined ? { published: publish } : {}) };
      const r = d.id ? await api<{ theme: StoreTheme }>(`/themes/${d.id}`, { method: "PATCH", body: payload })
        : await api<{ theme: StoreTheme }>("/themes", { body: payload });
      setD((x) => ({ ...x, id: r.theme.id, published: r.theme.published }));
      setNote(r.theme.published ? "Saved - it's in the Theme Store." : "Saved to My themes.");
    } catch (e) { onError((e as Error).message); } finally { setBusy(false); }
  }
  async function useIt() {
    await set(useTheme(d));
    onClose();
  }
  // drawn at the top of the page: inside the (frosted) Settings window it would be stuck in that window
  return createPortal(
    <aside className="theme-editor" aria-label="Theme editor">
      <div className="theme-editor-head">
        <b>🎨 Theme editor</b>
        <button className="icon-btn" title="Close without using it" onClick={cancel}>✕</button>
      </div>
      <div className="theme-editor-body">
        <input value={d.name} maxLength={40} placeholder="Theme name" onChange={(e) => setD({ ...d, name: e.target.value })} />
        <textarea value={d.description} maxLength={300} rows={2} placeholder="What's it like? (shown in the store)" onChange={(e) => setD({ ...d, description: e.target.value })} />
        <span className="knob-label">Starts from</span>
        <div className="theme-bases">
          {THEME_NAMES.filter(([id]) => id !== "system").map(([id, label, bg]) => (
            <button key={id} title={label} className={`theme-base${d.base === id ? " on" : ""}`} style={{ background: bg }} onClick={() => setD({ ...d, base: id })} />
          ))}
        </div>
        {groups.map(([g, vars]) => (
          <section key={g} className={`knob-group${open === g ? " open" : ""}`}>
            <button className="knob-group-head" onClick={() => setOpen(open === g ? "" : g)}>
              <span>{g}</span><span className="muted small">{vars.filter((v) => d.vars[v.key] !== undefined).length || ""} {open === g ? "▾" : "▸"}</span>
            </button>
            {open === g && vars.map((v) => <Knob key={v.key} v={v} value={d.vars[v.key]} onChange={(val) => setVar(v.key, val)} />)}
          </section>
        ))}
        <section className={`knob-group${open === "css" ? " open" : ""}`}>
          <button className="knob-group-head" onClick={() => setOpen(open === "css" ? "" : "css")}><span>Your own CSS</span><span className="muted small">{d.css.trim() ? "on" : ""} {open === "css" ? "▾" : "▸"}</span></button>
          {open === "css" && <>
            <textarea className="css-editor" value={d.css} maxLength={20000} spellCheck={false} rows={10}
              placeholder={".msg .body { font-size: 16px; }\n.rail-item { border-radius: 12px; }"} onChange={(e) => setD({ ...d, css: e.target.value })} />
            <span className="muted small">For anything the knobs don&apos;t cover - down to the last pixel. Shared themes can&apos;t load files from other sites (pictures must be written in as data:image).</span>
          </>}
        </section>
        {note && <p className="muted small" style={{ margin: 0 }}>{note}</p>}
      </div>
      <div className="theme-editor-foot">
        <button className="btn small" onClick={() => setD({ ...d, vars: {}, css: "" })}>Reset</button>
        <button className="btn small" disabled={busy} onClick={() => void save()}>{d.id ? "Save" : "Save to My themes"}</button>
        <button className="btn small" disabled={busy} onClick={() => void save(!d.published)}>{d.published ? "Unpublish" : "Publish"}</button>
        <button className="btn primary small" onClick={() => void useIt()}>Use it</button>
      </div>
    </aside>,
    document.body,
  );
}
