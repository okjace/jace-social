// The Minecraft Chat Bridge app (lib/apps.ts): a Minecraft world's chat <-> one channel of a Jace Social
// server (Server settings -> Apps picks the channel).
//  - The Minecraft side signs in with the server's bridge key ("Authorization: Bearer jsb_...", for a
//    server you run) or as someone who can manage the server (?server=<id>, with their own Jace Social
//    session - the Jace Social mod, for a world you host).
//  - POST /api/v1/bridge {kind: chat|join|leave|death|advancement, player, uuid?, text?}: chat shows in the
//    channel under the player's name and Minecraft head (posted by the Jace bot "as" them: persona);
//    the rest as a line like "⛏️ Steve joined the game".
//  - GET /api/v1/bridge?after=<id>: what was said in the channel since, to show in the game.
import { createHash, randomBytes } from "node:crypto";
import { ApiError, db, me, type Profile } from "./server";
import { channelViewers, cleanId, postMessage, requireRole, type Channel } from "./chat";
import { ensureJaceBot, JACE_BOT } from "./bots";

const APP = "minecraft-bridge";
const sha = (s: string) => createHash("sha256").update(s).digest("hex");

type Bridge = { serverId: string; channel: Channel };

async function bridgeChannel(serverId: string): Promise<Bridge> {
  const { data: app, error } = await db().from("server_apps").select("config").eq("server_id", serverId).eq("app", APP).maybeSingle();
  if (error) throw new ApiError(503, "Apps aren't set up yet - run supabase/023_discovery.sql");
  if (!app) throw new ApiError(404, "This server doesn't have the Minecraft Chat Bridge app - add it from Discover → Apps");
  const channelId = (app.config as { channel_id?: string } | null)?.channel_id;
  if (!channelId) throw new ApiError(400, "Pick the bridge channel first (Server settings → Apps)");
  const { data: ch } = await db().from("channels").select("*").eq("id", channelId).eq("server_id", serverId).maybeSingle();
  if (!ch) throw new ApiError(404, "The bridge channel was deleted - pick another (Server settings → Apps)");
  return { serverId, channel: ch as Channel };
}

/** Who's asking: a bridge key, or someone who can manage the server (?server=). */
export async function bridgeFor(req: Request): Promise<Bridge> {
  const auth = req.headers.get("authorization") ?? "";
  const key = /^Bearer (jsb_[A-Za-z0-9_-]{20,})$/.exec(auth)?.[1];
  if (key) {
    const { data } = await db().from("server_apps").select("server_id").eq("app", APP).eq("secret", sha(key)).maybeSingle();
    if (!data) throw new ApiError(401, "That bridge key doesn't work any more - make a new one in Server settings → Apps");
    return bridgeChannel(data.server_id);
  }
  const p = await me(req);
  const serverId = cleanId(new URL(req.url).searchParams.get("server") ?? "");
  await requireRole(serverId, p.uuid, "admin");
  return bridgeChannel(serverId);
}

/** A new bridge key for a server (the old one stops working). Shown once. */
export async function newBridgeKey(p: Profile, serverId: string) {
  const id = cleanId(serverId);
  await requireRole(id, p.uuid, "admin");
  const { data: app } = await db().from("server_apps").select("config").eq("server_id", id).eq("app", APP).maybeSingle();
  if (!app) throw new ApiError(404, "Add the Minecraft Chat Bridge app first");
  const key = `jsb_${randomBytes(24).toString("base64url")}`;
  await db().from("server_apps").update({ secret: sha(key), config: { ...(app.config as object), has_key: true } }).eq("server_id", id).eq("app", APP);
  return { key };
}

// a bridge can't flood the channel: a few messages a second at most
const recent = new Map<string, number[]>();
function limit(serverId: string) {
  const now = Date.now();
  const list = (recent.get(serverId) ?? []).filter((t) => now - t < 10_000);
  if (list.length >= 40) throw new ApiError(429, "Too many messages from Minecraft - slow down");
  list.push(now);
  recent.set(serverId, list);
}

const LINES: Record<string, string> = { join: "joined the game", leave: "left the game" };

/** Something that happened in Minecraft -> the bridge channel. */
export async function fromMinecraft(b: Bridge, body: { kind?: string; player?: string; uuid?: string; text?: string }) {
  limit(b.serverId);
  const kind = String(body.kind ?? "chat");
  const player = String(body.player ?? "").trim();
  if (!/^[A-Za-z0-9_]{1,16}$/.test(player)) throw new ApiError(400, "player must be a Minecraft name");
  const uuid = /^[0-9a-f-]{32,36}$/i.test(String(body.uuid ?? "")) ? String(body.uuid).replace(/-/g, "") : null;
  const text = String(body.text ?? "").replace(/§./g, "").trim().slice(0, 1000);
  const bot = await ensureJaceBot();
  const viewers = await channelViewers(b.channel);
  if (kind === "chat") {
    if (!text) return { ok: true };
    const posted = await postMessage(b.channel, viewers, bot as Profile, text, "text", {
      persona: { name: player, avatar_url: `https://mc-heads.net/avatar/${uuid ?? player}/64`, source: "minecraft" },
    }) as { id?: number } | null;
    return { ok: true, id: posted?.id };
  }
  const line = kind === "death" || kind === "advancement" ? text : LINES[kind];
  if (!line) throw new ApiError(400, "kind must be chat, join, leave, death or advancement");
  await postMessage(b.channel, viewers, null, `⛏️ ${kind === "death" || kind === "advancement" ? line : `${player} ${line}`}`.slice(0, 300), "system");
  return { ok: true };
}

/** What was said in the bridge channel after `after` (not what came from Minecraft) -> shown in the game. */
export async function toMinecraft(b: Bridge, after: number | null) {
  if (!after) {
    const { data } = await db().from("channel_messages").select("id").eq("channel_id", b.channel.id).order("id", { ascending: false }).limit(1).maybeSingle();
    return { after: data?.id ?? 0, messages: [], channel: b.channel.name };
  }
  const { data } = await db().from("channel_messages").select("id, sender, body, kind, persona, attachments")
    .eq("channel_id", b.channel.id).gt("id", after).order("id").limit(50);
  const rows = (data ?? []).filter((m) => !m.persona && m.kind !== "system" && m.sender);
  const senders = [...new Set(rows.map((m) => m.sender as string))];
  const { data: people } = senders.length ? await db().from("profiles").select("uuid, name, display_name").in("uuid", senders) : { data: [] };
  const name = (u: string) => { const p = (people ?? []).find((x) => x.uuid === u); return p?.display_name || p?.name || (u === JACE_BOT ? "Jace" : "someone"); };
  return {
    after: data?.length ? data[data.length - 1].id : after,
    channel: b.channel.name,
    messages: rows.map((m) => ({ id: m.id, name: name(m.sender as string),
      text: (m.body || ((m.attachments as unknown[] | null)?.length ? "[a file]" : "")).replace(/\s+/g, " ").slice(0, 256) })),
  };
}
