// Poly+ inside Jace Social: a player's Poly+ friends and chats (Polyfrost's service at
// plus.polyfrost.org, the one OneClient and Jace OneClient use), read and answered here.
//
// How Poly+ signs in (Jace OneClient, packages/oneclient_polyplus/src/session.rs): whoever holds
// the Minecraft token "joins" a random server id with Mojang, and Poly+ asks Mojang whether that
// player joined it (POST /account/login?username=&server_id=), then hands out its own token.
// Only the player's own device does the Mojang part (the desktop app: app/jace_social_app,
// polyplus_link), so no Microsoft or Minecraft token ever reaches this server. It gets only the
// Poly+ token, keeps it encrypted (supabase/020_polyplus.sql) and renews it before it runs out
// (Poly+ tokens last about 2 hours; renewPolyplusLinks, from the 5-minute job).
import { createCipheriv, createDecipheriv, createHash, randomBytes, randomUUID } from "node:crypto";
import { ApiError, db } from "./server";

const PLUS = (process.env.POLYPLUS_URL || "https://plus.polyfrost.org").replace(/\/+$/, "");
const RENEW_AFTER_MS = 60 * 60_000;          // renew an hour in (Jace OneClient uses 100 minutes)
const DEAD_AFTER_MS = 115 * 60_000;          // too late to renew: link again
const TIMEOUT_MS = 15_000;

type Link = { uuid: string; mc_uuid: string; mc_name: string; token: string; issued_at: string; linked_at: string };

function key() {
  const secret = process.env.SUPABASE_SECRET_KEY;
  if (!secret) throw new ApiError(500, "Server isn't configured");
  return createHash("sha256").update("polyplus-token:" + secret).digest();
}
function seal(token: string): string {
  const iv = randomBytes(12);
  const c = createCipheriv("aes-256-gcm", key(), iv);
  const enc = Buffer.concat([c.update(token, "utf8"), c.final()]);
  return Buffer.concat([iv, c.getAuthTag(), enc]).toString("base64url");
}
function unseal(sealed: string): string {
  const b = Buffer.from(sealed, "base64url");
  const d = createDecipheriv("aes-256-gcm", key(), b.subarray(0, 12));
  d.setAuthTag(b.subarray(12, 28));
  return Buffer.concat([d.update(b.subarray(28)), d.final()]).toString("utf8");
}

async function plus(path: string, init: { method?: string; token?: string; body?: unknown } = {}) {
  let r: Response;
  try {
    r = await fetch(PLUS + path, {
      method: init.method ?? "GET",
      headers: {
        Accept: "application/json",
        ...(init.token ? { Authorization: `Bearer ${init.token}` } : {}),
        ...(init.body !== undefined ? { "Content-Type": "application/json" } : {}),
      },
      body: init.body !== undefined ? JSON.stringify(init.body) : undefined,
      signal: AbortSignal.timeout(TIMEOUT_MS),
    });
  } catch {
    throw new ApiError(502, "Can't reach Poly+ right now - try again");
  }
  return r;
}

const missingTable = (e: { code?: string } | null) => e?.code === "42P01" || e?.code === "PGRST205";

/** The player's link, or null. */
async function getLink(uuid: string): Promise<Link | null> {
  const { data, error } = await db().from("polyplus_links").select("*").eq("uuid", uuid).maybeSingle();
  if (missingTable(error)) throw new ApiError(503, "Poly+ isn't set up on this server yet (supabase/020_polyplus.sql)");
  if (error) throw error;
  return data as Link | null;
}

/** Ask Poly+ for a fresh token with the old one -> the new one, or null when Poly+ said no. */
async function renew(link: Link): Promise<string | null> {
  const r = await plus("/account/refresh", { method: "POST", token: unseal(link.token) });
  if (r.status >= 400 && r.status < 500) return null;
  if (!r.ok) throw new ApiError(502, `Poly+ didn't answer (${r.status})`);
  const token = String(((await r.json()) as { token?: string }).token ?? "");
  if (!token) return null;
  await db().from("polyplus_links").update({ token: seal(token), issued_at: new Date().toISOString() }).eq("uuid", link.uuid);
  return token;
}

/** A working Poly+ token for the player (renewing it when it's getting old). */
async function tokenFor(uuid: string): Promise<{ token: string; link: Link }> {
  const link = await getLink(uuid);
  if (!link) throw new ApiError(404, "Poly+ isn't linked");
  const age = Date.now() - new Date(link.issued_at).getTime();
  if (age < RENEW_AFTER_MS) return { token: unseal(link.token), link };
  const fresh = age < DEAD_AFTER_MS ? await renew(link) : null;
  if (!fresh) {
    await db().from("polyplus_links").delete().eq("uuid", uuid);
    throw new ApiError(410, "Your Poly+ sign-in ran out - link Poly+ again");
  }
  return { token: fresh, link };
}

/** Call Poly+ as the player -> its JSON (or null for an empty answer). */
async function call<T>(uuid: string, path: string, init: { method?: string; body?: unknown } = {}): Promise<T> {
  let { token, link } = await tokenFor(uuid);
  let r = await plus(path, { ...init, token });
  if (r.status === 401) {                                   // Poly+ dropped it early: renew once
    const fresh = await renew(link);
    if (!fresh) {
      await db().from("polyplus_links").delete().eq("uuid", uuid);
      throw new ApiError(410, "Your Poly+ sign-in ran out - link Poly+ again");
    }
    token = fresh;
    r = await plus(path, { ...init, token });
  }
  if (!r.ok) {
    const text = await r.text().catch(() => "");
    let msg = "";
    try { msg = (JSON.parse(text) as { message?: string; error?: string }).message ?? (JSON.parse(text) as { error?: string }).error ?? ""; } catch { msg = text.slice(0, 200); }
    throw new ApiError(r.status === 404 ? 404 : r.status === 429 ? 429 : 502, msg ? `Poly+: ${msg}` : `Poly+ said no (${r.status})`);
  }
  const text = await r.text();
  return (text ? JSON.parse(text) : null) as T;
}

/** Every page of a Poly+ list ({items, cursor}). */
async function paged<T>(uuid: string, path: string, max = 500): Promise<T[]> {
  const out: T[] = [];
  let cursor: string | undefined;
  do {
    const q = new URLSearchParams({ limit: "100", ...(cursor ? { cursor } : {}) });
    const page = await call<{ items: T[]; cursor?: string | null }>(uuid, `${path}?${q}`);
    out.push(...(page?.items ?? []));
    cursor = page?.cursor ?? undefined;
  } while (cursor && out.length < max);
  return out;
}

const plain = (id: string) => id.replace(/-/g, "").toLowerCase();
const dashed = (id: string) => {
  const s = plain(id);
  if (!/^[0-9a-f]{32}$/.test(s)) throw new ApiError(400, "Not a player id");
  return `${s.slice(0, 8)}-${s.slice(8, 12)}-${s.slice(12, 16)}-${s.slice(16, 20)}-${s.slice(20)}`;
};
const face = (id: string) => `https://mc-heads.net/avatar/${plain(id)}/64`;

/** Poly+ player ids -> Minecraft names (Poly+'s /players/resolve, 100 at a time). */
async function names(uuid: string, ids: string[]): Promise<Record<string, string>> {
  const want = [...new Set(ids.map(dashed))];
  const out: Record<string, string> = {};
  for (let i = 0; i < want.length; i += 100) {
    const r = await call<{ players: { id: string; username: string }[] }>(uuid, "/players/resolve",
      { method: "POST", body: { ids: want.slice(i, i + 100) } }).catch(() => ({ players: [] }));
    for (const p of r?.players ?? []) out[plain(p.id)] = p.username;
  }
  return out;
}
const person = (id: string, n: Record<string, string>) => ({ uuid: plain(id), name: n[plain(id)] ?? plain(id).slice(0, 8), avatar_url: face(id) });

// ---- what the routes call (api/v1/polyplus/...) ----

/** {linked:false} or who they're linked as. */
export async function polyplusState(uuid: string) {
  const link = await getLink(uuid).catch((e) => { if (e instanceof ApiError && e.status === 503) return "off" as const; throw e; });
  if (link === "off") return { linked: false, available: false };
  if (!link) return { linked: false, available: true };
  return { linked: true, available: true, name: link.mc_name, uuid: link.mc_uuid, linked_at: link.linked_at };
}

/**
 * Link: the player's device has just "joined" server_id with Mojang as `name`. Poly+ checks that
 * with Mojang and hands back a Poly+ token, which is kept (encrypted) for this player.
 */
export async function polyplusLink(uuid: string, name: string, serverId: string) {
  if (!/^[A-Za-z0-9_]{1,16}$/.test(name)) throw new ApiError(400, "That isn't a Minecraft name");
  if (!/^-?[0-9a-f]{1,40}$/i.test(serverId)) throw new ApiError(400, "server_id isn't valid");
  await getLink(uuid);                                          // (says so if the table is missing)
  const q = new URLSearchParams({ username: name, server_id: serverId });
  const r = await plus(`/account/login?${q}`, { method: "POST" });
  if (r.status === 503) throw new ApiError(503, "Mojang is busy - try again in a minute");
  if (!r.ok) throw new ApiError(401, "Poly+ couldn't confirm your Minecraft account - try again");
  const token = String(((await r.json()) as { token?: string }).token ?? "");
  if (!token) throw new ApiError(502, "Poly+ didn't send a sign-in");
  // who Poly+ knows them as (its id is the Minecraft id)
  const who = await plus(`/players/by-username/${encodeURIComponent(name)}`, { token });
  const found = who.ok ? (await who.json()) as { id?: string; username?: string } : {};
  const row = {
    uuid, mc_uuid: found.id ? plain(found.id) : "", mc_name: found.username ?? name,
    token: seal(token), issued_at: new Date().toISOString(), linked_at: new Date().toISOString(),
  };
  const { error } = await db().from("polyplus_links").upsert(row);
  if (error) throw error;
  return polyplusState(uuid);
}

export async function polyplusUnlink(uuid: string) {
  const { error } = await db().from("polyplus_links").delete().eq("uuid", uuid);
  if (error && !missingTable(error)) throw error;
  return { linked: false };
}

type PFriend = { player: string; kind: string; since: string; online: boolean };
type PRequest = { id: number; player: string; created_at: string };

/** Friends (online first), and friend requests both ways. */
export async function polyplusFriends(uuid: string) {
  const [friends, incoming, outgoing] = await Promise.all([
    paged<PFriend>(uuid, "/v1/social/friends"),
    paged<PRequest>(uuid, "/v1/social/requests/incoming"),
    paged<PRequest>(uuid, "/v1/social/requests/outgoing"),
  ]);
  const n = await names(uuid, [...friends.map((f) => f.player), ...incoming.map((r) => r.player), ...outgoing.map((r) => r.player)]);
  return {
    friends: friends.map((f) => ({ ...person(f.player, n), online: !!f.online, best: f.kind === "best_friend", since: f.since }))
      .sort((a, b) => Number(b.online) - Number(a.online) || a.name.localeCompare(b.name)),
    incoming: incoming.map((r) => ({ id: r.id, ...person(r.player, n), at: r.created_at })),
    outgoing: outgoing.map((r) => ({ id: r.id, ...person(r.player, n), at: r.created_at })),
  };
}

type PGroup = { id: number; kind: string; name?: string | null; members?: string[]; unread?: boolean;
  last_message?: { content: string; sender: string; sent_at: string } | null };

/** Conversations, most recent first: DMs and group chats. */
export async function polyplusChats(uuid: string) {
  const link = await getLink(uuid);
  const page = await call<{ items: PGroup[] }>(uuid, "/v1/groups?limit=100");
  const chats = (page?.items ?? []).filter((g) => g.kind === "dm" || g.kind === "group" || g.kind === "party");
  const n = await names(uuid, chats.flatMap((g) => [...(g.members ?? []), ...(g.last_message ? [g.last_message.sender] : [])]));
  const mine = link?.mc_uuid ?? "";
  return {
    chats: chats.map((g) => {
      const members = (g.members ?? []).map((m) => person(m, n));
      const others = members.filter((m) => m.uuid !== mine);
      const title = g.name || others.map((m) => m.name).join(", ") || "Chat";
      return {
        id: g.id, kind: g.kind === "dm" ? "dm" : "group", name: title,
        avatar_url: g.kind === "dm" && others[0] ? others[0].avatar_url : null,
        members, unread: !!g.unread,
        last_message: g.last_message ? { content: g.last_message.content, sender: plain(g.last_message.sender),
          sender_name: n[plain(g.last_message.sender)] ?? "", sent_at: g.last_message.sent_at } : null,
      };
    }),
  };
}

type PMessage = { id: number; sender: string; content: string; sent_at: string; edited_at?: string | null };
const chatId = (id: string | number) => {
  const n = Number(id);
  if (!Number.isInteger(n) || n <= 0) throw new ApiError(400, "Not a chat id");
  return n;
};

/** Messages in a chat, oldest first (50 at a time; before = an older message id). */
export async function polyplusMessages(uuid: string, id: string, before?: string | null) {
  const q = new URLSearchParams({ limit: "50", ...(before && /^\d+$/.test(before) ? { before } : {}) });
  const list = await call<PMessage[]>(uuid, `/groups/${chatId(id)}/messages?${q}`) ?? [];
  const n = await names(uuid, list.map((m) => m.sender));
  const out = list.map((m) => ({ id: m.id, ...person(m.sender, n), content: m.content, sent_at: m.sent_at, edited_at: m.edited_at ?? null }))
    .sort((a, b) => a.id - b.id);
  const link = await getLink(uuid);
  return { messages: out, me: link?.mc_uuid ?? "" };
}

export async function polyplusSend(uuid: string, id: string, content: unknown) {
  const text = String(content ?? "").trim();
  if (!text) throw new ApiError(400, "Write a message first");
  if (text.length > 512) throw new ApiError(400, "Poly+ messages can be up to 512 characters");
  const m = await call<PMessage>(uuid, `/groups/${chatId(id)}/messages`, { method: "POST", body: { content: text, idempotency_key: randomUUID() } });
  const n = await names(uuid, [m.sender]);
  return { id: m.id, ...person(m.sender, n), content: m.content, sent_at: m.sent_at, edited_at: null };
}

export async function polyplusRead(uuid: string, id: string, messageId: unknown) {
  const mid = Number(messageId);
  if (!Number.isInteger(mid) || mid <= 0) throw new ApiError(400, "message_id is required");
  await call(uuid, `/groups/${chatId(id)}/read/${mid}`, { method: "POST" });
  return { ok: true };
}

/** Open (or find) the direct message with a Poly+ friend -> {id}. */
export async function polyplusOpenDm(uuid: string, player: string) {
  const g = await call<PGroup>(uuid, `/groups/dm/${dashed(player)}`, { method: "POST" });
  return { id: g.id };
}

/** Accept or decline a friend request. */
export async function polyplusAnswer(uuid: string, requestId: string, accept: boolean) {
  const rid = Number(requestId);
  if (!Number.isInteger(rid) || rid <= 0) throw new ApiError(400, "Not a request id");
  await call(uuid, `/social/requests/${rid}/${accept ? "accept" : "decline"}`, { method: "POST" });
  return { ok: true };
}

/** The 5-minute job: renew every Poly+ token that's an hour old, so links don't run out. */
export async function renewPolyplusLinks(budgetMs = 10_000) {
  const until = Date.now() + budgetMs;
  const { data, error } = await db().from("polyplus_links").select("*")
    .lt("issued_at", new Date(Date.now() - RENEW_AFTER_MS).toISOString()).order("issued_at").limit(200);
  if (missingTable(error)) return { renewed: 0, dropped: 0 };
  if (error) throw error;
  let renewed = 0, dropped = 0;
  for (const link of (data ?? []) as Link[]) {
    if (Date.now() > until) break;
    const age = Date.now() - new Date(link.issued_at).getTime();
    const fresh = age < DEAD_AFTER_MS ? await renew(link).catch(() => undefined) : null;
    if (fresh) renewed++;
    else if (fresh === null) { await db().from("polyplus_links").delete().eq("uuid", link.uuid); dropped++; }
  }
  return { renewed, dropped };
}
