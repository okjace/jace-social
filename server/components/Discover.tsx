"use client";
// Discovery: find servers, bots and apps (lib/socialDiscovery.ts, lib/apps.ts). Servers and bots are
// listed by their owners (Server settings -> Discovery, My bots) after Jace's auto moderation; Jace staff
// verify, feature or remove them right here. Report anything with the flag.
import { useEffect, useState } from "react";
import { api, type Person, type ServerItem } from "@/lib/client";
import { ReportModal, type ReportTarget } from "./Moderation";
import { Avatar, Modal } from "./ui";

type Tab = "servers" | "bots" | "apps";
type DServer = { id: string; name: string; icon_url: string | null; banner_url: string | null; accent_color: string | null; summary: string; tags: string[];
  verified: boolean; featured: boolean; official: boolean; members: number; joined: boolean; invite: string | null };
type DBot = Person & { summary: string; tags: string[]; verified: boolean; featured: boolean; official: boolean };
type DApp = { id: string; name: string; icon: string; summary: string; description: string; tags: string[]; verified: boolean };

const TAB_INFO: Record<Tab, { icon: string; label: string; blurb: string }> = {
  servers: { icon: "🏰", label: "Servers", blurb: "Communities to join - Minecraft groups, friends, art, gaming and more." },
  bots: { icon: "🤖", label: "Bots", blurb: "Add helpers, games and tools to your server." },
  apps: { icon: "🧩", label: "Apps", blurb: "Plug Minecraft and more into your server." },
};

export function Discover({ onOpenServer, onOpenProfile, onError, back, servers }: {
  onOpenServer: (id: string) => void; onOpenProfile: (uuid: string) => void; onError: (m: string) => void; back: () => void;
  servers: ServerItem[];
}) {
  const [tab, setTab] = useState<Tab>("servers");
  const [q, setQ] = useState("");
  const [tag, setTag] = useState("");
  const [data, setData] = useState<{ servers?: DServer[]; bots?: DBot[]; apps?: DApp[]; tags?: string[]; staff?: boolean } | null>(null);
  const [report, setReport] = useState<ReportTarget | null>(null);
  const [pick, setPick] = useState<{ kind: "bot" | "app"; id: string; name: string } | null>(null);
  const [busy, setBusy] = useState("");
  const load = () => api<typeof data>(`/explore?tab=${tab}&q=${encodeURIComponent(q.trim())}&tag=${tag}`).then(setData).catch((e) => { setData({}); onError(e.message); });
  useEffect(() => { setData(null); const t = setTimeout(load, q ? 250 : 0); return () => clearTimeout(t); }, [tab, q, tag]);   // eslint-disable-line react-hooks/exhaustive-deps

  async function join(s: DServer) {
    if (s.joined) return onOpenServer(s.id);
    if (!s.invite) return onError("This server isn't taking new members right now");
    setBusy(s.id);
    try { await api(`/invites/${encodeURIComponent(s.invite)}`, { body: {} }); onOpenServer(s.id); }
    catch (e) { onError((e as Error).message); } finally { setBusy(""); }
  }
  async function staff(kind: "servers" | "bots", id: string, b: Record<string, boolean>, ask?: string) {
    if (ask && !confirm(ask)) return;
    try { await api(`/explore/${kind}/${id}/staff`, { body: b }); load(); } catch (e) { onError((e as Error).message); }
  }
  const list = tab === "servers" ? data?.servers : tab === "bots" ? data?.bots : data?.apps;
  const featured = tab === "servers" ? (data?.servers ?? []).filter((s) => s.featured) : [];
  const rest = tab === "servers" ? (data?.servers ?? []).filter((s) => !s.featured) : list;
  const manageable = servers.filter((s) => s.role === "owner" || s.role === "admin");

  return (
    <div className="discover">
      <header className="discover-hero">
        <button className="icon-btn mobile-only discover-back" onClick={back}>←</button>
        <div className="discover-glow" aria-hidden />
        <h1>🧭 Discover</h1>
        <p className="muted">{TAB_INFO[tab].blurb}</p>
        <div className="discover-search">
          <input placeholder={`Search ${TAB_INFO[tab].label.toLowerCase()}`} value={q} onChange={(e) => setQ(e.target.value)} />
        </div>
        <div className="tabs-inline discover-tabs">
          {(Object.keys(TAB_INFO) as Tab[]).map((t) => (
            <button key={t} className={`tab${tab === t ? " active" : ""}`} onClick={() => { setTab(t); setTag(""); }}>{TAB_INFO[t].icon} {TAB_INFO[t].label}</button>
          ))}
        </div>
      </header>
      {tab !== "apps" && data?.tags && (
        <div className="chips discover-tags">
          <button className={`chip tag-chip${!tag ? " on" : ""}`} onClick={() => setTag("")}>All</button>
          {data.tags.filter((t) => t !== "official").map((t) => <button key={t} className={`chip tag-chip${tag === t ? " on" : ""}`} onClick={() => setTag(tag === t ? "" : t)}>#{t}</button>)}
        </div>
      )}
      <div className="discover-body">
        {data === null && <div className="discover-grid">{[0, 1, 2, 3, 4, 5].map((i) => <div key={i} className="discover-card skeleton" />)}</div>}
        {featured.length > 0 && !q && !tag && <>
          <h2 className="discover-h">⭐ Featured</h2>
          <div className="discover-featured">
            {featured.map((s) => <ServerCard key={s.id} s={s} big busy={busy === s.id} staff={!!data?.staff} onJoin={() => void join(s)}
              onReport={() => setReport({ kind: "server", server_id: s.id, name: s.name })} onStaff={(b, ask) => void staff("servers", s.id, b, ask)} />)}
          </div>
        </>}
        {data !== null && (rest?.length ?? 0) > 0 && <h2 className="discover-h">{tab === "servers" ? (featured.length && !q && !tag ? "More servers" : "Servers") : TAB_INFO[tab].label}</h2>}
        {data !== null && !list?.length && <p className="muted discover-empty">{q || tag ? "Nothing matches - try another search." : tab === "bots" ? "No bots listed yet. List yours from Settings → My bots!" : "Nothing here yet - list your server from Server settings → Discovery!"}</p>}
        <div className="discover-grid">
          {tab === "servers" && (rest as DServer[] | undefined)?.map((s) => <ServerCard key={s.id} s={s} busy={busy === s.id} staff={!!data?.staff} onJoin={() => void join(s)}
            onReport={() => setReport({ kind: "server", server_id: s.id, name: s.name })} onStaff={(b, ask) => void staff("servers", s.id, b, ask)} />)}
          {tab === "bots" && data?.bots?.map((b) => (
            <div key={b.uuid} className="discover-card bot-card">
              <div className="dc-top"><Avatar p={b} size={56} />
                <div className="dc-title"><b>{b.name}{b.verified && <span className="verified" title="Verified by Jace">✓</span>}</b>
                  {b.official && <span className="chip small">Official</span>}</div></div>
              <p className="dc-summary">{b.summary || "No description yet."}</p>
              <div className="chips">{b.tags.map((t) => <span key={t} className="chip small">#{t}</span>)}</div>
              <div className="dc-actions">
                <button className="btn primary small" onClick={() => setPick({ kind: "bot", id: b.uuid, name: b.name })}>＋ Add to server</button>
                <button className="btn small" onClick={() => onOpenProfile(b.uuid)}>Profile</button>
                {!b.official && <button className="icon-btn" title="Report" onClick={() => setReport({ uuid: b.uuid, name: b.name, bot: true })}>🚩</button>}
                {data?.staff && !b.official && <StaffButtons verified={b.verified} featured={b.featured} onStaff={(x, ask) => void staff("bots", b.uuid, x, ask)} name={b.name} />}
              </div>
            </div>
          ))}
          {tab === "apps" && data?.apps?.map((a) => (
            <div key={a.id} className="discover-card app-card">
              <div className="dc-top"><span className="app-icon">{a.icon}</span>
                <div className="dc-title"><b>{a.name}{a.verified && <span className="verified" title="Made by Jace Social">✓</span>}</b><span className="muted small">By Jace Social</span></div></div>
              <p className="dc-summary"><b>{a.summary}</b></p>
              <p className="muted small" style={{ margin: 0 }}>{a.description}</p>
              <div className="dc-actions"><button className="btn primary small" onClick={() => setPick({ kind: "app", id: a.id, name: a.name })}>＋ Add to server</button></div>
            </div>
          ))}
        </div>
      </div>
      {report && <ReportModal target={report} onClose={() => setReport(null)} onError={onError} />}
      {pick && (
        <Modal onClose={() => setPick(null)}>
          <div className="modal-body">
            <h2>Add {pick.name} to…</h2>
            {manageable.length === 0 ? <p className="muted">You need a server you own or manage. Make one with ＋ in the server list.</p> : manageable.map((s) => (
              <button key={s.id} className="side-item" onClick={async () => {
                try {
                  await api(pick.kind === "bot" ? `/servers/${s.id}/bots` : `/servers/${s.id}/apps`, { body: pick.kind === "bot" ? { bot: pick.id } : { app: pick.id } });
                  setPick(null); onOpenServer(s.id);
                } catch (e) { onError((e as Error).message); }
              }}><Avatar p={{ name: s.name, avatar_url: s.icon_url }} size={28} /><span className="name">{s.name}</span></button>
            ))}
          </div>
          <div className="modal-foot"><button className="btn" onClick={() => setPick(null)}>Cancel</button></div>
        </Modal>
      )}
    </div>
  );
}

function StaffButtons({ verified, featured, onStaff, name }: { verified: boolean; featured: boolean; name: string; onStaff: (b: Record<string, boolean>, ask?: string) => void }) {
  return <span className="dc-staff">
    <button className="btn small" onClick={() => onStaff({ verified: !verified })}>{verified ? "Unverify" : "Verify"}</button>
    <button className="btn small" onClick={() => onStaff({ featured: !featured })}>{featured ? "Unfeature" : "Feature"}</button>
    <button className="btn small danger" onClick={() => onStaff({ removed: true }, `Remove "${name}" from Discovery? It can't be listed again.`)}>Remove</button>
  </span>;
}

function ServerCard({ s, big, busy, staff, onJoin, onReport, onStaff }: {
  s: DServer; big?: boolean; busy: boolean; staff: boolean; onJoin: () => void; onReport: () => void; onStaff: (b: Record<string, boolean>, ask?: string) => void;
}) {
  const accent = s.accent_color ?? "#3ddc84";
  return (
    <div className={`discover-card server-card${big ? " big" : ""}${s.official ? " official" : ""}`}>
      <div className="dc-banner" style={{ background: s.banner_url ? `center / cover url(${s.banner_url})` : `linear-gradient(135deg, ${accent}, color-mix(in srgb, ${accent} 35%, #4f8fd6))` }} />
      <div className="dc-icon"><Avatar p={{ name: s.name, avatar_url: s.icon_url }} size={big ? 64 : 52} /></div>
      <div className="dc-title"><b>{s.name}{s.verified && <span className="verified" title="Verified by Jace">✓</span>}</b>
        {s.official && <span className="chip small official-chip">Official</span>}</div>
      <p className="dc-summary">{s.summary}</p>
      <div className="chips">{s.tags.slice(0, 4).map((t) => <span key={t} className="chip small">#{t}</span>)}</div>
      <div className="dc-actions">
        <span className="muted small dc-members"><span className="online-dot" /> {s.members} {s.members === 1 ? "member" : "members"}</span>
        <button className={`btn small${s.joined ? "" : " primary"}`} disabled={busy} onClick={onJoin}>{s.joined ? "Open" : busy ? "Joining…" : "Join"}</button>
        {!s.official && <button className="icon-btn" title="Report this server" onClick={onReport}>🚩</button>}
        {staff && !s.official && <StaffButtons verified={s.verified} featured={s.featured} onStaff={onStaff} name={s.name} />}
      </div>
    </div>
  );
}
