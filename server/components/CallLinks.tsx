"use client";
// 📹 Call links (sidebar): make a video call link to share - anyone with it can join, even without an
// account (components/CallLink.tsx is the page it opens). Lists yours, to copy, open or delete.
import { useEffect, useState } from "react";
import { api } from "@/lib/client";

type Link = { code: string; url: string; name: string; channel_id: string; created_at: string };

export function CallLinksModal({ onClose, onError }: { onClose: () => void; onError: (m: string) => void }) {
  const [links, setLinks] = useState<Link[] | null>(null);
  const [name, setName] = useState("");
  const [busy, setBusy] = useState(false);
  const [copied, setCopied] = useState("");
  const load = () => api<{ links: Link[] }>("/call-links").then((r) => setLinks(r.links)).catch((e) => onError(e.message));
  useEffect(() => { void load(); }, []); // eslint-disable-line react-hooks/exhaustive-deps
  const copy = (l: Link) => { void navigator.clipboard?.writeText(l.url); setCopied(l.code); setTimeout(() => setCopied(""), 1500); };
  async function make() {
    setBusy(true);
    try {
      const l = await api<Link>("/call-links", { body: { name } });
      setName(""); copy(l); await load();
    } catch (e) { onError((e as Error).message); } finally { setBusy(false); }
  }
  async function remove(l: Link) {
    if (!confirm(`Delete "${l.name}"? Its link stops working.`)) return;
    try { await api(`/call-links/${l.code}`, { method: "DELETE" }); await load(); } catch (e) { onError((e as Error).message); }
  }
  return (
    <div className="backdrop" onMouseDown={(e) => { if (e.target === e.currentTarget) onClose(); }}>
      <div className="modal"><div className="modal-body">
        <h2>📹 Call links</h2>
        <p className="muted small" style={{ margin: 0 }}>A video call anyone can join with the link - even people without Jace Social (they type a name and join as a guest).</p>
        <div style={{ display: "grid", gridTemplateColumns: "1fr auto", gap: 6 }}>
          <input placeholder="Name the call (optional)" value={name} maxLength={48} onChange={(e) => setName(e.target.value)}
            onKeyDown={(e) => { if (e.key === "Enter") void make(); }} />
          <button className="btn primary" disabled={busy} onClick={() => void make()}>{busy ? "Making…" : "＋ New link"}</button>
        </div>
        {links === null ? <p className="muted">Loading…</p> : !links.length ? <p className="muted">You don&apos;t have any call links yet.</p> : (
          <div style={{ display: "grid", gap: 6 }}>
            {links.map((l) => (
              <div key={l.code} className="card" style={{ display: "flex", alignItems: "center", gap: 8 }}>
                <div style={{ flex: 1, minWidth: 0 }}><b>{l.name}</b><div className="muted small" style={{ overflow: "hidden", textOverflow: "ellipsis" }}>{l.url}</div></div>
                <button className="btn small" onClick={() => copy(l)}>{copied === l.code ? "✓ Copied" : "Copy"}</button>
                <a className="btn small primary" href={`/call/${l.code}`} target="_blank" rel="noreferrer">Join</a>
                <button className="icon-btn" title="Delete" onClick={() => void remove(l)}>🗑</button>
              </div>
            ))}
          </div>
        )}
      </div>
      <div className="modal-foot"><span className="grow" /><button className="btn" onClick={onClose}>Close</button></div></div>
    </div>
  );
}
