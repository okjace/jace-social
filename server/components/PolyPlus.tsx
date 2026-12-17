"use client";
// Poly+ (Polyfrost's friends and chat, the one OneClient uses) inside Jace Social: the player's
// Poly+ chats and friends, and replying to them, like a Poly+ web app. The server talks to Poly+
// (lib/polyplus.ts); linking happens on a device with the player's Minecraft account (the desktop
// app proves it to Mojang itself), so no Microsoft or Minecraft token reaches Jace Social.
import { useCallback, useEffect, useRef, useState } from "react";
import { api, desktopReady, getToken, inDesktop, timeLabel } from "@/lib/client";
import { Avatar } from "./ui";

export type PolyState = { linked: boolean; available: boolean; name?: string; uuid?: string; linked_at?: string };
type PPerson = { uuid: string; name: string; avatar_url: string };
type PFriend = PPerson & { online: boolean; best: boolean; since: string };
type PRequest = PPerson & { id: number; at: string };
type PChat = { id: number; kind: "dm" | "group"; name: string; avatar_url: string | null; members: PPerson[]; unread: boolean;
  last_message: { content: string; sender: string; sender_name: string; sent_at: string } | null };
type PMessage = PPerson & { id: number; content: string; sent_at: string; edited_at: string | null };

const POLL_MS = 8000;

export function PolyPlus({ state, onState, onError, back, onUnread }: {
  state: PolyState | null; onState: (s: PolyState) => void; onError: (m: string) => void; back: () => void;
  onUnread?: (n: number) => void;
}) {
  const [tab, setTab] = useState<"chats" | "friends">("chats");
  const [chats, setChats] = useState<PChat[] | null>(null);
  const [friends, setFriends] = useState<{ friends: PFriend[]; incoming: PRequest[]; outgoing: PRequest[] } | null>(null);
  const [open, setOpen] = useState<PChat | null>(null);
  const [problem, setProblem] = useState("");

  const fail = useCallback((e: unknown) => {
    const msg = (e as Error).message;
    if (/link Poly\+ again|isn't linked/.test(msg)) { onState({ linked: false, available: true }); onError(msg); return; }
    setProblem(msg);
  }, [onError, onState]);

  const loadChats = useCallback(async () => {
    try { const r = await api<{ chats: PChat[] }>("/polyplus/chats"); setChats(r.chats); setProblem(""); onUnread?.(r.chats.filter((c) => c.unread).length); }
    catch (e) { fail(e); }
  }, [fail, onUnread]);
  const loadFriends = useCallback(async () => {
    try { setFriends(await api("/polyplus/friends")); setProblem(""); } catch (e) { fail(e); }
  }, [fail]);

  useEffect(() => {
    if (!state?.linked) return;
    void loadChats(); void loadFriends();
    const t = setInterval(() => { if (!document.hidden) { void loadChats(); } }, POLL_MS * 2);
    return () => clearInterval(t);
  }, [state?.linked, loadChats, loadFriends]);

  if (!state) return <div className="empty">Loading…</div>;
  if (!state.linked) return <PolyLink state={state} onState={onState} onError={onError} back={back} />;

  async function message(f: PPerson) {
    try {
      const { id } = await api<{ id: number }>(`/polyplus/dm/${f.uuid}`, { method: "POST" });
      await loadChats();
      setOpen({ id, kind: "dm", name: f.name, avatar_url: f.avatar_url, members: [f], unread: false, last_message: null });
    } catch (e) { onError((e as Error).message); }
  }
  async function answer(r: PRequest, accept: boolean) {
    try { await api(`/polyplus/requests/${r.id}`, { body: { accept } }); void loadFriends(); } catch (e) { onError((e as Error).message); }
  }
  async function unlink() {
    if (!confirm("Unlink Poly+? Jace Social forgets your Poly+ sign-in. Your Poly+ friends and chats stay on Poly+.")) return;
    try { onState(await api<PolyState>("/polyplus", { method: "DELETE" })); } catch (e) { onError((e as Error).message); }
  }

  if (open) return <PolyChat chat={open} onBack={() => { setOpen(null); void loadChats(); }} onError={onError} onGone={fail} />;

  const online = friends?.friends.filter((f) => f.online).length ?? 0;
  return <>
    <div className="main-head">
      <button className="icon-btn mobile-only" onClick={back}>←</button>
      <span className="title">Poly+</span>
      <div className="tabs">
        <button className={`tab${tab === "chats" ? " active" : ""}`} onClick={() => setTab("chats")}>Chats</button>
        <button className={`tab${tab === "friends" ? " active" : ""}`} onClick={() => setTab("friends")}>
          Friends{!!friends?.incoming.length && <> <span className="badge">{friends.incoming.length}</span></>}</button>
      </div>
      <span className="spacer" />
      <span className="topic">as {state.name}</span>
      <button className="icon-btn" title="Refresh" onClick={() => { void loadChats(); void loadFriends(); }}>⟳</button>
      <button className="icon-btn" title="Unlink Poly+" onClick={() => void unlink()}>⏏</button>
    </div>
    <div className="list">
      {problem && <p className="small" style={{ color: "var(--red)" }}>{problem}</p>}
      {tab === "chats" && <>
        {chats === null && <p className="muted">Loading your Poly+ chats…</p>}
        {chats?.length === 0 && <p className="muted">No Poly+ chats yet. Message a friend from Friends.</p>}
        {chats?.map((c) => (
          <div key={c.id} className={`row${c.unread ? " unread" : ""}`} style={{ cursor: "pointer" }} onClick={() => setOpen(c)}>
            <Avatar p={{ name: c.name, avatar_url: c.avatar_url }} size={36} />
            <div className="info">
              <b>{c.name}{c.unread && <span className="badge" style={{ marginLeft: 6 }}>new</span>}</b>
              <span>{c.last_message ? `${c.kind === "group" && c.last_message.sender_name ? c.last_message.sender_name + ": " : ""}${c.last_message.content}`
                : c.kind === "group" ? `${c.members.length} members` : "No messages yet"}</span>
            </div>
            {c.last_message && <span className="muted small">{timeLabel(c.last_message.sent_at)}</span>}
          </div>
        ))}
      </>}
      {tab === "friends" && <>
        {friends === null && <p className="muted">Loading your Poly+ friends…</p>}
        {!!friends?.incoming.length && <>
          <div className="side-label">Friend requests — {friends.incoming.length}</div>
          {friends.incoming.map((r) => (
            <div key={r.id} className="row">
              <Avatar p={r} size={36} />
              <div className="info"><b>{r.name}</b><span>Wants to be friends on Poly+</span></div>
              <button className="btn primary small" onClick={() => void answer(r, true)}>Accept</button>
              <button className="btn small" onClick={() => void answer(r, false)}>Decline</button>
            </div>
          ))}
        </>}
        {friends && <div className="side-label">Friends — {online} online of {friends.friends.length}</div>}
        {friends?.friends.length === 0 && <p className="muted">No Poly+ friends yet. Add them in OneClient or Jace OneClient.</p>}
        {friends?.friends.map((f) => (
          <div key={f.uuid} className="row">
            <Avatar p={f} size={36} status={f.online ? "online" : "offline"} />
            <div className="info"><b>{f.name}{f.best && " ★"}</b><span>{f.online ? "Online" : "Offline"}</span></div>
            <button className="btn small" onClick={() => void message(f)}>Message</button>
          </div>
        ))}
        {!!friends?.outgoing.length && <>
          <div className="side-label">Sent — {friends.outgoing.length}</div>
          {friends.outgoing.map((r) => (
            <div key={r.id} className="row"><Avatar p={r} size={36} /><div className="info"><b>{r.name}</b><span>Waiting for them to accept</span></div></div>
          ))}
        </>}
      </>}
    </div>
  </>;
}

/** Not linked yet: how to link, and the button where this device can do it. */
function PolyLink({ state, onState, onError, back }: { state: PolyState; onState: (s: PolyState) => void; onError: (m: string) => void; back: () => void }) {
  const [busy, setBusy] = useState(false);
  const desktopApp = inDesktop();
  async function link() {
    setBusy(true);
    try {
      const d = await desktopReady();
      if (!d?.linkPolyplus) { onError("Update the Jace Social desktop app to link Poly+"); return; }
      const r = await d.linkPolyplus(getToken() ?? "");
      if (r.error) onError(r.error);
      else onState(await api<PolyState>("/polyplus"));
    } finally { setBusy(false); }
  }
  return <>
    <div className="main-head">
      <button className="icon-btn mobile-only" onClick={back}>←</button>
      <span className="title">Poly+</span><span className="topic">Your Poly+ friends and chats, here in Jace Social</span>
    </div>
    <div className="list" style={{ maxWidth: 560 }}>
      <h3>Link Poly+</h3>
      <p>Poly+ is Polyfrost&apos;s friends and chat service, the one in OneClient and Jace OneClient. Link it to read your Poly+ chats here and reply to them.</p>
      {!state.available && <p className="small" style={{ color: "var(--red)" }}>Poly+ isn&apos;t turned on for this server yet.</p>}
      {desktopApp ? <>
        <p className="muted small">You&apos;ll sign in with Microsoft in the desktop app. Your computer proves your Minecraft account to Mojang itself, and
          Jace Social gets only a Poly+ sign-in (kept encrypted). Your Microsoft and Minecraft sign-ins never leave your computer.</p>
        <button className="btn primary" disabled={busy || !state.available} onClick={() => void link()}>{busy ? "Linking…" : "Link Poly+"}</button>
      </> : <>
        <p className="muted small">Poly+ signs in with your Minecraft account, and for your safety Jace Social never asks for your Microsoft or Minecraft
          sign-in on its server. So link Poly+ once from the <b>Jace Social desktop app</b> (Poly+ in the sidebar → Link Poly+). After that, your Poly+
          chats show up here, in the browser and in the phone apps too.</p>
        <a className="btn" href="/#download">Get the desktop app</a>
      </>}
      <p className="muted small" style={{ marginTop: 16 }}>Poly+ is run by Polyfrost, not Jace Social: its terms and privacy policy cover what you send there.</p>
    </div>
  </>;
}

/** One Poly+ conversation: messages (checked every few seconds) and a reply box. */
function PolyChat({ chat, onBack, onError, onGone }: { chat: PChat; onBack: () => void; onError: (m: string) => void; onGone: (e: unknown) => void }) {
  const [msgs, setMsgs] = useState<PMessage[] | null>(null);
  const [mine, setMine] = useState("");
  const [text, setText] = useState("");
  const [sending, setSending] = useState(false);
  const [older, setOlder] = useState(true);
  const box = useRef<HTMLDivElement>(null);
  const lastRead = useRef(0);

  const load = useCallback(async () => {
    try {
      const r = await api<{ messages: PMessage[]; me: string }>(`/polyplus/chats/${chat.id}/messages`);
      setMine(r.me);
      setMsgs((old) => {
        if (!old) return r.messages;
        const byId = new Map(old.map((m) => [m.id, m]));
        for (const m of r.messages) byId.set(m.id, m);
        return [...byId.values()].sort((a, b) => a.id - b.id);
      });
      const last = r.messages[r.messages.length - 1];
      if (last && last.id > lastRead.current) {
        lastRead.current = last.id;
        void api(`/polyplus/chats/${chat.id}/read`, { body: { message_id: last.id } }).catch(() => {});
      }
    } catch (e) { onGone(e); }
  }, [chat.id, onGone]);

  useEffect(() => {
    void load();
    const t = setInterval(() => { if (!document.hidden) void load(); }, POLL_MS);
    return () => clearInterval(t);
  }, [load]);

  const count = msgs?.length ?? 0;
  useEffect(() => { const b = box.current; if (b && b.scrollHeight - b.scrollTop - b.clientHeight < 200) b.scrollTop = b.scrollHeight; }, [count]);
  useEffect(() => { const b = box.current; if (b && msgs) b.scrollTop = b.scrollHeight; }, [msgs === null]); // eslint-disable-line react-hooks/exhaustive-deps

  async function loadOlder() {
    if (!msgs?.length) return;
    try {
      const r = await api<{ messages: PMessage[] }>(`/polyplus/chats/${chat.id}/messages?before=${msgs[0].id}`);
      if (r.messages.length < 50) setOlder(false);
      setMsgs((old) => [...r.messages.filter((m) => !old?.some((o) => o.id === m.id)), ...(old ?? [])]);
    } catch (e) { onError((e as Error).message); }
  }
  async function send(e: React.FormEvent) {
    e.preventDefault();
    const content = text.trim();
    if (!content || sending) return;
    setSending(true);
    try {
      const m = await api<PMessage>(`/polyplus/chats/${chat.id}/messages`, { body: { content } });
      setText("");
      setMsgs((old) => [...(old ?? []).filter((o) => o.id !== m.id), m]);
      requestAnimationFrame(() => { if (box.current) box.current.scrollTop = box.current.scrollHeight; });
    } catch (err) { onError((err as Error).message); }
    finally { setSending(false); }
  }

  return <>
    <div className="main-head">
      <button className="icon-btn" onClick={onBack} title="Back to Poly+">←</button>
      <Avatar p={{ name: chat.name, avatar_url: chat.avatar_url }} size={26} />
      <span className="title">{chat.name}</span>
      <span className="topic">Poly+{chat.kind === "group" ? ` · ${chat.members.length} members` : ""}</span>
    </div>
    <div className="messages" ref={box}>
      {msgs === null && <p className="muted" style={{ padding: "0 16px" }}>Loading…</p>}
      {msgs && older && msgs.length >= 50 && <div style={{ textAlign: "center" }}><button className="btn small" onClick={() => void loadOlder()}>Older messages</button></div>}
      {msgs?.length === 0 && <p className="muted" style={{ padding: "0 16px" }}>No messages yet. Say hi!</p>}
      {msgs?.map((m, i) => {
        const prev = msgs[i - 1];
        const first = !prev || prev.uuid !== m.uuid || new Date(m.sent_at).getTime() - new Date(prev.sent_at).getTime() > 5 * 60_000;
        return (
          <div key={m.id} className={`msg${first ? " first" : ""}`}>
            <div className="av">{first && <Avatar p={m} size={40} />}</div>
            <div>
              {first && <div className="meta"><b style={{ color: m.uuid === mine ? "var(--green)" : undefined }}>{m.name}</b><span className="time">{timeLabel(m.sent_at)}</span></div>}
              <div className="body">{m.content}{m.edited_at && <span className="edited">(edited)</span>}</div>
            </div>
          </div>
        );
      })}
    </div>
    <div className="composer">
      <form onSubmit={(e) => void send(e)}>
        <textarea rows={1} maxLength={512} value={text} placeholder={`Message ${chat.name} on Poly+`}
          onChange={(e) => setText(e.target.value)}
          onKeyDown={(e) => { if (e.key === "Enter" && !e.shiftKey) { e.preventDefault(); void send(e); } }} />
        <button className="btn primary small" disabled={sending || !text.trim()}>Send</button>
      </form>
    </div>
  </>;
}
