"use client";
// Apps on a server (lib/apps.ts): Server settings -> Apps (set them up, remove them), and what they show
// in channels - the Minecraft Server Status card at the top of its channel. Add apps from 🧭 Discover.
import { useEffect, useState } from "react";
import { api, type Channel } from "@/lib/client";

type Installed = { app: string; config: Record<string, unknown>; created_at: string };
const NAMES: Record<string, [string, string]> = {
  "minecraft-bridge": ["🌉", "Minecraft Chat Bridge"],
  "minecraft-status": ["📡", "Minecraft Server Status"],
};

export function AppsTab({ sid, channels, onError }: { sid: string; channels: Channel[]; onError: (m: string) => void }) {
  const [apps, setApps] = useState<Installed[] | null>(null);
  const load = () => api<{ apps: Installed[] }>(`/servers/${sid}/apps`).then((d) => setApps(d.apps ?? [])).catch((e) => { setApps([]); onError(e.message); });
  useEffect(() => { void load(); }, [sid]);   // eslint-disable-line react-hooks/exhaustive-deps
  const text = channels.filter((c) => !c.kind || c.kind === "text" || c.kind === "announcement");
  return <>
    <h2>Apps</h2>
    <p className="muted" style={{ margin: 0 }}>Add apps from 🧭 Discover → Apps, then set them up here.</p>
    {apps === null ? <p className="muted">Loading…</p> : apps.length === 0 ? <p className="muted">No apps yet.</p> : apps.map((a) => (
      <div key={a.app} className="app-setup">
        <div className="app-setup-head">
          <span style={{ fontSize: 26 }}>{NAMES[a.app]?.[0] ?? "🧩"}</span>
          <div className="grow"><b>{NAMES[a.app]?.[1] ?? a.app}</b><div className="muted small">Added {new Date(a.created_at).toLocaleDateString()}</div></div>
          <button className="btn small danger" onClick={async () => {
            if (!confirm(`Remove ${NAMES[a.app]?.[1] ?? a.app} from this server?`)) return;
            try { await api(`/servers/${sid}/apps?app=${a.app}`, { method: "DELETE" }); void load(); } catch (e) { onError((e as Error).message); }
          }}>Remove</button>
        </div>
        {a.app === "minecraft-status" && <StatusSetup sid={sid} a={a} text={text} onError={onError} onSaved={load} />}
        {a.app === "minecraft-bridge" && <BridgeSetup sid={sid} a={a} text={text} onError={onError} onSaved={load} />}
      </div>
    ))}
  </>;
}

function StatusSetup({ sid, a, text, onError, onSaved }: { sid: string; a: Installed; text: Channel[]; onError: (m: string) => void; onSaved: () => void }) {
  const [address, setAddress] = useState(String(a.config.address ?? ""));
  const [channel, setChannel] = useState(String(a.config.channel_id ?? ""));
  const [saved, setSaved] = useState(false);
  return <div className="app-setup-body">
    <label>Minecraft server address<input value={address} placeholder="play.example.net" maxLength={100} onChange={(e) => { setAddress(e.target.value); setSaved(false); }} /></label>
    <label>Show it in
      <select value={channel} onChange={(e) => { setChannel(e.target.value); setSaved(false); }}>
        <option value="">Every text channel</option>
        {text.map((c) => <option key={c.id} value={c.id}>#{c.name}</option>)}
      </select>
    </label>
    {address.trim() && <McStatusCard address={address.trim()} />}
    <button className="btn primary small" style={{ justifySelf: "start" }} onClick={async () => {
      try { await api(`/servers/${sid}/apps`, { body: { app: a.app, config: { address: address.trim(), channel_id: channel || null } } }); setSaved(true); onSaved(); }
      catch (e) { onError((e as Error).message); }
    }}>{saved ? "✓ Saved" : "Save"}</button>
  </div>;
}

function BridgeSetup({ sid, a, text, onError, onSaved }: { sid: string; a: Installed; text: Channel[]; onError: (m: string) => void; onSaved: () => void }) {
  const [channel, setChannel] = useState(String(a.config.channel_id ?? ""));
  const [key, setKey] = useState<string | null>(null);
  return <div className="app-setup-body">
    <label>Bridge channel - Minecraft chat shows up here, and messages here go to Minecraft
      <select value={channel} onChange={async (e) => {
        setChannel(e.target.value);
        try { await api(`/servers/${sid}/apps`, { body: { app: a.app, config: { ...a.config, channel_id: e.target.value || null } } }); onSaved(); } catch (err) { onError((err as Error).message); }
      }}>
        <option value="">Pick a channel…</option>
        {text.map((c) => <option key={c.id} value={c.id}>#{c.name}</option>)}
      </select>
    </label>
    <p className="muted small" style={{ margin: 0 }}>
      Connect a Minecraft world: in Minecraft with the Jace Social mod, open <b>Host world</b> → <b>Chat bridge</b> and pick this server -
      chat in the world you host goes to the channel and back. For a server you run, give its bridge plugin this server&apos;s bridge key.
    </p>
    <div style={{ display: "flex", gap: 8, flexWrap: "wrap", alignItems: "center" }}>
      <button className="btn small" onClick={async () => {
        if (a.config.has_key && !confirm("Make a new bridge key? The old one stops working.")) return;
        try { const r = await api<{ key: string }>(`/servers/${sid}/apps/bridge-key`, { body: {} }); setKey(r.key); onSaved(); } catch (e) { onError((e as Error).message); }
      }}>{a.config.has_key ? "New bridge key" : "Make a bridge key"}</button>
      {key && <code className="bridge-key" onClick={() => void navigator.clipboard?.writeText(key)} title="Click to copy">{key}</code>}
      {key && <span className="muted small">Copy it now - it isn&apos;t shown again.</span>}
    </div>
  </div>;
}

type Status = { online: boolean; address: string; version?: string; players?: { online: number; max: number; sample: string[] }; motd?: string; icon?: string | null; latency?: number; error?: string };

/** A Minecraft server's live status (lib/minecraftPing.ts), refreshed every minute. */
export function McStatusCard({ address }: { address: string }) {
  const [s, setS] = useState<Status | null>(null);
  const [copied, setCopied] = useState(false);
  useEffect(() => {
    let gone = false;
    const load = () => api<Status>(`/minecraft/status?address=${encodeURIComponent(address)}`).then((d) => { if (!gone) setS(d); }).catch(() => {});
    setS(null);
    const t0 = setTimeout(load, 400);                 // (while typing an address)
    const iv = setInterval(load, 60_000);
    return () => { gone = true; clearTimeout(t0); clearInterval(iv); };
  }, [address]);
  return (
    <div className={`mc-status${s?.online ? " up" : s ? " down" : ""}`}>
      {s?.icon ? <img src={s.icon} alt="" className="mc-icon" /> : <span className="mc-icon mc-icon-empty">⛏️</span>}
      <div className="mc-info">
        <div className="mc-line"><span className="mc-dot" /><b>{address}</b>
          <span className="muted small">{!s ? "Checking…" : s.online ? `${s.version ?? ""}${s.latency ? ` · ${s.latency} ms` : ""}` : s.error ?? "Offline"}</span></div>
        {s?.online && s.motd && <div className="mc-motd">{s.motd}</div>}
        {s?.online && s.players && (
          <div className="mc-players">
            <b>{s.players.online.toLocaleString()}</b><span className="muted">/{s.players.max.toLocaleString()} playing</span>
            {s.players.sample.slice(0, 8).map((n) => <img key={n} src={`https://mc-heads.net/avatar/${n}/24`} alt={n} title={n} className="mc-head" loading="lazy" />)}
          </div>
        )}
      </div>
      <button className="btn small" onClick={() => { void navigator.clipboard?.writeText(address); setCopied(true); setTimeout(() => setCopied(false), 1500); }}>
        {copied ? "✓ Copied" : "Copy address"}</button>
    </div>
  );
}

/** The status cards a channel shows (the Minecraft Server Status app, for this channel or every channel). */
export function ChannelAppCards({ apps, channelId }: { apps?: { app: string; config: Record<string, unknown> }[]; channelId: string }) {
  const status = (apps ?? []).filter((a) => a.app === "minecraft-status" && typeof a.config.address === "string" && a.config.address
    && (!a.config.channel_id || a.config.channel_id === channelId));
  if (!status.length) return null;
  return <div className="channel-apps">{status.map((a) => <McStatusCard key={String(a.config.address)} address={String(a.config.address)} />)}</div>;
}
