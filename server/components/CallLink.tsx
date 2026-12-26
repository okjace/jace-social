"use client";
// The call link page (social.jace.company/call/<code>): see the call, then join it - with your Jace
// Social account if you're signed in on this browser, or as a guest with just a name (a 12-hour guest
// sign-in that only works for this call, kept for this tab). The call itself is a voice room
// (lib/voice.ts) shown with the usual tiles and controls; your camera turns on when you join.
import { useCallback, useEffect, useRef, useState } from "react";
import { ApiError, api, connectLive, getToken, setGuestToken, type Me, type Person } from "@/lib/client";
import { Voice } from "@/lib/voice";
import { canUseCamera } from "@/lib/media";
import { VoiceRoom, useVoice } from "./Voice";
import { Avatar } from "./ui";

type Info = { name: string; host: { name: string; avatar_url: string | null } | null; in_call: number };
const GUEST_KEY = (code: string) => `jace_social_call_guest_${code}`;

export default function CallLink({ code }: { code: string }) {
  const [info, setInfo] = useState<Info | null>(null);
  const [missing, setMissing] = useState("");
  const [me, setMe] = useState<Me | null>(null);
  const [account, setAccount] = useState<Me | null>(null);        // signed in on this browser
  const [name, setName] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [channel, setChannel] = useState<{ id: string; name: string } | null>(null);
  const [left, setLeft] = useState(false);
  const [copied, setCopied] = useState(false);
  const [voice] = useState(() => new Voice((m) => setError(m)));
  const state = useVoice(voice);
  const [people, setPeople] = useState<Record<string, Person>>({});
  const asked = useRef(new Set<string>());
  const unlive = useRef<(() => void) | null>(null);

  useEffect(() => {
    api<Info>(`/call-links/${code}`).then(setInfo).catch((e) => setMissing((e as Error).message || "That call link doesn't exist (it may have been deleted)"));
    // a guest sign-in from earlier in this tab (a reload): carry on as that guest
    const saved = (() => { try { return sessionStorage.getItem(GUEST_KEY(code)); } catch { return null; } })();
    if (saved) setGuestToken(saved);
    if (saved || getToken()) {
      api<Me>("/me").then((m) => { if (saved) setMe(m); else setAccount(m); }).catch(() => {
        if (saved) { setGuestToken(null); try { sessionStorage.removeItem(GUEST_KEY(code)); } catch { /* */ } }
      });
    }
  }, [code]);

  // names and pictures of the people in the call
  useEffect(() => {
    for (const pt of state.participants) {
      if (people[pt.uuid] || asked.current.has(pt.uuid)) continue;
      asked.current.add(pt.uuid);
      api<Person>(`/users/${pt.uuid}`).then((p) => setPeople((x) => ({ ...x, [pt.uuid]: p }))).catch(() => {});
    }
  }, [state.participants, people]);

  useEffect(() => () => { unlive.current?.(); void voice.leave(); }, [voice]);
  useEffect(() => { if (channel && !state.channelId && !state.connecting && !busy) setLeft(true); }, [channel, state.channelId, state.connecting, busy]);

  const enter = useCallback(async (who: Me, ch: { id: string; name: string }) => {
    unlive.current?.();
    unlive.current = connectLive(who.realtime, who.inbox, (event, p) => {
      if (event === "voice") void voice.refresh();
      else if (event === "voice_signal") void voice.onSignal(p);
    });
    setChannel(ch); setLeft(false);
    await voice.join(who.uuid, ch.id, null, ch.name);
    if (canUseCamera() && voice.current().channelId) await voice.toggleCamera().catch(() => {});
  }, [voice]);

  async function join(asGuest: boolean) {
    setError(""); setBusy(true);
    try {
      let who = asGuest ? me : account;
      let ch: { channel_id: string; name: string };
      if (asGuest && !who) {
        const g = await api<{ token: string; channel_id: string; name: string }>(`/call-links/${code}/guest`, { body: { name } });
        setGuestToken(g.token);
        try { sessionStorage.setItem(GUEST_KEY(code), g.token); } catch { /* */ }
        who = await api<Me>("/me");
        setMe(who);
        ch = g;
      } else {
        if (!asGuest) setGuestToken(null);
        ch = await api<{ channel_id: string; name: string }>(`/call-links/${code}/join`, { body: {} });
      }
      await enter(who!, { id: ch.channel_id, name: ch.name });
    } catch (e) {
      setError(e instanceof ApiError || e instanceof Error ? e.message : "Couldn't join the call");
    } finally { setBusy(false); }
  }

  const copy = () => { void navigator.clipboard?.writeText(`${location.origin}/call/${code}`).then(() => { setCopied(true); setTimeout(() => setCopied(false), 1500); }); };

  if (missing) {
    return <main className="center"><div className="signin invite-card">
      <div style={{ fontSize: 44 }}>📹</div>
      <h1 style={{ color: "var(--text)" }}>Call not found</h1>
      <p className="muted">{missing}</p>
      <a className="btn primary invite-btn" href="/app">Open Jace Social</a>
    </div></main>;
  }

  const who = me ?? account;
  if (channel && state.channelId && who) {
    return <main className="call-link-room">
      <header className="call-link-head">
        <b>📹 {channel.name}</b>
        <span className="muted small">{state.participants.length} in the call</span>
        <span className="grow" />
        <button className="btn small" onClick={copy}>{copied ? "✓ Copied" : "🔗 Copy invite link"}</button>
      </header>
      {error && <p className="error" style={{ margin: "0 16px" }}>{error}</p>}
      <VoiceRoom voice={voice} state={state} channelId={channel.id} channelName={channel.name} people={people}
        me={who} canJoin onJoin={() => {}} />
    </main>;
  }

  return (
    <main className="center invite-page">
      <div className="signin invite-card">
        <div className="muted small">You&apos;ve been invited to a video call</div>
        <div style={{ fontSize: 52, lineHeight: 1 }}>📹</div>
        <h1 style={{ color: "var(--text)", margin: 0 }}>{info?.name ?? "…"}</h1>
        {info?.host && <div className="muted small" style={{ display: "flex", gap: 6, alignItems: "center", justifyContent: "center" }}>
          <Avatar p={{ name: info.host.name, avatar_url: info.host.avatar_url }} size={20} /> from {info.host.name}</div>}
        {info && <div className="invite-counts"><span><i className="dot online" /> {info.in_call ? `${info.in_call} in the call now` : "No one's in it yet"}</span></div>}
        {left && <p className="muted" style={{ margin: 0 }}>You left the call.</p>}
        {account && !me ? <>
          <button className="btn primary invite-btn" disabled={busy || !info} onClick={() => void join(false)}>
            {busy ? "Joining…" : left ? "Rejoin" : `Join as ${account.name}`}</button>
        </> : me ? <>
          <button className="btn primary invite-btn" disabled={busy || !info} onClick={() => void join(true)}>
            {busy ? "Joining…" : left ? "Rejoin" : `Join as ${me.name}`}</button>
        </> : <>
          <input placeholder="Your name" value={name} maxLength={24} autoFocus
            onChange={(e) => setName(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && name.trim()) void join(true); }} />
          <button className="btn primary invite-btn" disabled={busy || !info || !name.trim()} onClick={() => void join(true)}>
            {busy ? "Joining…" : "Join the call"}</button>
          <p className="muted small" style={{ margin: 0 }}>No account needed. Have one? <a href="/app">Sign in</a>, then open this link again to join as yourself.</p>
        </>}
        {error && <p className="error" style={{ margin: 0 }}>{error}</p>}
        <p className="muted small" style={{ margin: 0 }}>Your camera and microphone turn on when you join. 🎭 in the call changes your voice or background.</p>
      </div>
    </main>
  );
}
