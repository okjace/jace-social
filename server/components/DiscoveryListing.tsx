"use client";
// "Show in Discovery" for a server (Server settings -> Discovery) or a bot (Settings -> My bots):
// a summary and tags, checked by Jace's auto moderation when you turn it on (lib/socialDiscovery.ts).
import { useEffect, useState } from "react";
import { api } from "@/lib/client";

type Listing = { discovery: "off" | "listed" | "removed"; summary: string; tags: string[]; verified?: boolean; featured?: boolean; official?: boolean };
const DEFAULT_TAGS = ["minecraft", "survival", "creative", "redstone", "building", "pvp", "modded", "smp", "minigames", "gaming", "community",
  "friends", "chill", "art", "music", "anime", "memes", "tech", "coding", "learning", "roleplay", "esports", "events"];

/** what: "server" | "bot"; start: what it shows now. */
export function DiscoveryListing({ what, id, start, onError, onChanged }: {
  what: "server" | "bot"; id: string; start?: Listing | null; onError: (m: string) => void; onChanged?: () => void;
}) {
  const [l, setL] = useState<Listing | null>(start ?? null);
  const [summary, setSummary] = useState(start?.summary ?? "");
  const [tags, setTags] = useState<string[]>(start?.tags ?? []);
  const [busy, setBusy] = useState(false);
  const [note, setNote] = useState("");
  useEffect(() => {
    if (what !== "server" || start) return;
    api<{ listing: { discovery: Listing["discovery"]; discovery_summary: string | null; discovery_tags: string[]; verified: boolean; featured: boolean; official: boolean } }>(`/servers/${id}/discovery`)
      .then(({ listing: x }) => { setL({ discovery: x.discovery, summary: x.discovery_summary ?? "", tags: x.discovery_tags ?? [], verified: x.verified, featured: x.featured, official: x.official }); setSummary(x.discovery_summary ?? ""); setTags(x.discovery_tags ?? []); })
      .catch((e) => onError(e.message));
  }, [what, id]);   // eslint-disable-line react-hooks/exhaustive-deps
  async function save(on: boolean) {
    setBusy(true); setNote("");
    try {
      const r = await api<{ discovery: Listing["discovery"] }>(what === "server" ? `/servers/${id}/discovery` : `/bots/${id}/discovery`, { body: { on, summary, tags } });
      setL((x) => ({ ...(x ?? { summary, tags, discovery: "off" }), discovery: r.discovery, summary, tags }));
      setNote(r.discovery === "listed" ? "It's in Discovery - anyone can find it now." : "It's no longer in Discovery.");
      onChanged?.();
    } catch (e) { onError((e as Error).message); } finally { setBusy(false); }
  }
  const status = l?.discovery ?? "off";
  if (l?.official) return <p className="muted">This is the official Jace Social server: it's always in Discovery, Verified and Featured.</p>;
  return (
    <div className="listing">
      <div className={`listing-status ${status}`}>
        <span className="listing-dot" />
        <b>{status === "listed" ? "In Discovery" : status === "removed" ? "Removed from Discovery by Jace staff" : "Not in Discovery"}</b>
        {l?.verified && <span className="verified">✓ Verified</span>}
        {l?.featured && <span className="chip small">⭐ Featured</span>}
      </div>
      {status !== "removed" && <>
        <label>Summary - what people see in Discovery
          <textarea rows={3} maxLength={200} value={summary} placeholder={what === "server" ? "A friendly survival SMP with weekly events…" : "Rolls dice, runs giveaways and…"}
            onChange={(e) => setSummary(e.target.value)} />
        </label>
        <span className="muted small">{summary.length}/200</span>
        <label>Tags (up to 5)</label>
        <div className="chips">
          {DEFAULT_TAGS.map((t) => (
            <button key={t} className={`chip tag-chip${tags.includes(t) ? " on" : ""}`}
              onClick={() => setTags(tags.includes(t) ? tags.filter((x) => x !== t) : tags.length < 5 ? [...tags, t] : tags)}>#{t}</button>
          ))}
        </div>
        <p className="muted small" style={{ margin: 0 }}>
          When you turn it on, Jace&apos;s auto moderation checks the name, summary and description. If they pass, it&apos;s listed straight away.
          Jace staff can give it a Verified badge, feature it, or remove it.
        </p>
        <div style={{ display: "flex", gap: 8 }}>
          <button className="btn primary" disabled={busy} onClick={() => void save(true)}>{status === "listed" ? "Save" : "Show in Discovery"}</button>
          {status === "listed" && <button className="btn" disabled={busy} onClick={() => void save(false)}>Take out of Discovery</button>}
        </div>
      </>}
      {note && <p className="muted small" style={{ margin: 0 }}>{note}</p>}
    </div>
  );
}
