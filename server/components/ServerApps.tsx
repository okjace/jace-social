"use client";
// Server settings -> Apps: the apps installed on this server (lib/apps.ts) - add more from 🧭 Discover -> Apps.
import { useEffect, useState } from "react";
import { api } from "@/lib/client";

type Installed = { app: string; config: Record<string, unknown>; created_at: string };
const NAMES: Record<string, [string, string]> = {
  "minecraft-bridge": ["🌉", "Minecraft Chat Bridge"],
  "minecraft-status": ["📡", "Minecraft Server Status"],
};

export function AppsTab({ sid, onError }: { sid: string; onError: (m: string) => void }) {
  const [apps, setApps] = useState<Installed[] | null>(null);
  const load = () => api<{ apps: Installed[] }>(`/servers/${sid}/apps`).then((d) => setApps(d.apps)).catch((e) => { setApps([]); onError(e.message); });
  useEffect(() => { void load(); }, [sid]);   // eslint-disable-line react-hooks/exhaustive-deps
  return <>
    <h2>Apps</h2>
    <p className="muted" style={{ margin: 0 }}>Add apps from 🧭 Discover → Apps. They show up here to set up or remove.</p>
    {apps === null ? <p className="muted">Loading…</p> : apps.length === 0 ? <p className="muted">No apps yet.</p> : apps.map((a) => (
      <div key={a.app} className="perm-row">
        <span style={{ fontSize: 26 }}>{NAMES[a.app]?.[0] ?? "🧩"}</span>
        <div className="grow"><b>{NAMES[a.app]?.[1] ?? a.app}</b><div className="muted small">Added {new Date(a.created_at).toLocaleDateString()}</div></div>
        <button className="btn small danger" onClick={async () => {
          if (!confirm(`Remove ${NAMES[a.app]?.[1] ?? a.app} from this server?`)) return;
          try { await api(`/servers/${sid}/apps?app=${a.app}`, { method: "DELETE" }); void load(); } catch (e) { onError((e as Error).message); }
        }}>Remove</button>
      </div>
    ))}
  </>;
}
