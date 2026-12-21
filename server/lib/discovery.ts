// Server Discovery: the list of Minecraft servers in Jace OneClient's server list (the Jace
// Discovery mod). Popular servers picked by Jace, plus servers players add themselves. Players
// can report a server, and Jace (the Minecraft player okjacee) decides whether it stays.
//
// Kept in the Jace bot's own storage (bot_storage, scope "server-discovery"), so it needs no
// database change:
//   srv:<id>          a server: one a player added, or a popular one that Jace kept or removed
//   own:<uuid>        the server this player has listed (one each)
//   rep:<id>:<uuid>   this player's report about that server (one each)
// Everything players send is checked: names and descriptions with Jace's rules, and the address
// must be a public server that answers Minecraft's server list ping.
import { randomBytes } from "node:crypto";
import { ensureJaceBot } from "./bots";
import { botSay } from "./jaceBot";
import { automodRules, nameProblem, textProblem } from "./automod";
import { ApiError, db, JACE_BOT, type Profile } from "./server";
import {
  cleanLine, makeToken, parseAddress, ping, readToken, REASONS, resolve,
  type Reason, type Status, type Who,
} from "./discoveryCore";

const SCOPE = "server-discovery";
/** Who decides what stays: Jace's Minecraft account (and anyone in DISCOVERY_MODERATORS). */
const MODERATORS = ["okjacee"];
const REPORTS_PER_DAY = 20;
/** How addresses are looked up and asked (scripts/test-discovery.mjs swaps in stand-ins). */
export const network = { resolve, ping };

export type Server = {
  id: string; name: string; address: string; description: string;
  popular: boolean; by: string | null; by_uuid?: string | null; added_at: string;
  status: "listed" | "removed"; kept_at?: string | null; removed_at?: string | null; edited_at?: string | null;
};
type Override = Partial<Server> & { id: string };
export type Report = { server: string; uuid: string; name: string; reason: Reason; details: string; at: string };

/** Picked by Jace. They're asked live by the game, so one that's down shows as offline there. */
export const POPULAR: Omit<Server, "popular" | "by" | "added_at" | "status">[] = [
  { id: "jace", name: "Jace's Server", address: "mcplay.jace.company", description: "Jace's own server. Java and Bedrock (Bedrock on port 19132)." },
  { id: "hypixel", name: "Hypixel", address: "mc.hypixel.net", description: "The biggest minigame server: SkyBlock, Bed Wars, SkyWars, Murder Mystery and more." },
  { id: "mccisland", name: "MCC Island", address: "play.mccisland.net", description: "From the makers of MC Championship: minigames, fishing and events." },
  { id: "wynncraft", name: "Wynncraft", address: "play.wynncraft.com", description: "A huge MMORPG: quests, dungeons, classes and a whole world to explore." },
  { id: "cubecraft", name: "CubeCraft", address: "play.cubecraft.net", description: "Minigames like EggWars, SkyWars and Parkour, plus Survival." },
  { id: "donutsmp", name: "DonutSMP", address: "donutsmp.net", description: "A big survival SMP with an economy, auctions and PvP." },
  { id: "complex", name: "Complex Gaming", address: "org.mc-complex.com", description: "Pixelmon, survival, skyblock, prison and more." },
  { id: "manacube", name: "ManaCube", address: "play.manacube.com", description: "Skyblock, Parkour, Survival and Prison." },
  { id: "opblocks", name: "OPBlocks", address: "fun.opblocks.com", description: "Prison, Skyblock and Survival servers." },
  { id: "pika", name: "PikaNetwork", address: "play.pika-network.net", description: "Bed Wars, SkyWars, Practice, Survival and Factions." },
  { id: "blocksmc", name: "BlocksMC", address: "blocksmc.com", description: "Minigames: Bed Wars, SkyWars, The Bridge and more." },
  { id: "minemen", name: "Minemen Club", address: "minemen.club", description: "Competitive PvP practice: duels, ranked fights and events." },
  { id: "hoplite", name: "Hoplite", address: "hoplite.gg", description: "Battle royale and UHC-style fights." },
];

export function isModerator(who: Who | null): boolean {
  if (!who) return false;
  const extra = (process.env.DISCOVERY_MODERATORS ?? "").split(",").map((s) => s.trim().toLowerCase()).filter(Boolean);
  const name = who.name.toLowerCase(), uuid = who.uuid.replace(/-/g, "").toLowerCase();
  return MODERATORS.includes(name) || extra.includes(name) || extra.includes(uuid);
}

function key() {
  const k = process.env.SUPABASE_SECRET_KEY;
  if (!k) throw new ApiError(500, "Server is missing SUPABASE_SECRET_KEY");
  return k;
}

export function tokenFor(who: Who) {
  return makeToken(key(), who);
}

/** The player from "Authorization: Bearer dsc1...", or null. */
export function who(req: Request): Who | null {
  const auth = req.headers.get("authorization") ?? "";
  return readToken(key(), auth.startsWith("Bearer ") ? auth.slice(7) : null);
}

export function requireWho(req: Request): Who {
  const w = who(req);
  if (!w) throw new ApiError(401, "Sign in again from the game");
  return w;
}

// ---- storage ----

async function rows(prefix: string): Promise<{ key: string; value: unknown }[]> {
  const out: { key: string; value: unknown }[] = [];
  for (let from = 0; ; from += 1000) {
    const { data, error } = await db().from("bot_storage").select("key, value")
      .eq("bot", JACE_BOT).eq("scope", SCOPE).like("key", `${prefix}%`).range(from, from + 999);
    if (error) throw error;
    out.push(...((data ?? []) as { key: string; value: unknown }[]));
    if (!data || data.length < 1000) return out;
  }
}

async function getValue<T>(k: string): Promise<T | null> {
  const { data, error } = await db().from("bot_storage").select("value")
    .eq("bot", JACE_BOT).eq("scope", SCOPE).eq("key", k).maybeSingle();
  if (error) throw error;
  return (data?.value as T) ?? null;
}

async function put(k: string, value: unknown) {
  const { error } = await db().from("bot_storage").upsert({ bot: JACE_BOT, scope: SCOPE, key: k, value });
  if (error?.code === "23503") {                           // the Jace bot isn't made yet
    await ensureJaceBot();
    const again = await db().from("bot_storage").upsert({ bot: JACE_BOT, scope: SCOPE, key: k, value });
    if (again.error) throw again.error;
  } else if (error) throw error;
}

async function drop(k: string) {
  const { error } = await db().from("bot_storage").delete().eq("bot", JACE_BOT).eq("scope", SCOPE).eq("key", k);
  if (error) throw error;
}

async function dropPrefix(prefix: string) {
  const { error } = await db().from("bot_storage").delete().eq("bot", JACE_BOT).eq("scope", SCOPE).like("key", `${prefix}%`);
  if (error) throw error;
}

/** Every server, popular ones first (removed ones too: they keep their address from coming back). */
export async function allServers(): Promise<Server[]> {
  const saved = new Map<string, Override>();
  for (const r of await rows("srv:")) saved.set(r.key.slice(4), r.value as Override);
  const popular: Server[] = POPULAR.map((p) => ({
    ...p, popular: true, by: "Jace", added_at: "2026-12-21T00:00:00.000Z", status: "listed" as const,
    ...(saved.get(p.id) ?? {}),
  }));
  const popularIds = new Set(POPULAR.map((p) => p.id));
  const added = [...saved.entries()].filter(([id]) => !popularIds.has(id)).map(([, v]) => v as Server)
    .filter((s) => s && s.address && s.name)
    .sort((a, b) => (a.popular === b.popular ? b.added_at.localeCompare(a.added_at) : a.popular ? -1 : 1));
  return [...popular, ...added];
}

export async function server(id: string): Promise<Server> {
  if (!/^[a-z0-9]{2,16}$/.test(id)) throw new ApiError(404, "No such server");
  const s = (await allServers()).find((x) => x.id === id);
  if (!s || s.status !== "listed") throw new ApiError(404, "That server isn't in Server Discovery any more");
  return s;
}

export async function reports(): Promise<Report[]> {
  return (await rows("rep:")).map((r) => r.value as Report).filter((r) => r && r.server);
}

/** What a player sees of a server (who added it, and for Jace, its open reports). */
export function shown(s: Server, open: Report[] | null) {
  return {
    id: s.id, name: s.name, address: s.address, description: s.description,
    popular: s.popular, by: s.by, added_at: s.added_at,
    ...(open ? { reports: open.length } : {}),
  };
}

export async function listFor(w: Who | null) {
  const servers = (await allServers()).filter((s) => s.status === "listed");
  const mod = isModerator(w);
  const open = mod ? await reports() : [];
  const mine = w ? await getValue<{ id: string }>(`own:${w.uuid}`) : null;
  const myReports = w && !mod ? (await rows("rep:")).filter((r) => r.key.endsWith(`:${w.uuid}`)).map((r) => (r.value as Report).server) : [];
  return {
    servers: servers.map((s) => shown(s, mod ? open.filter((r) => r.server === s.id) : null)),
    reasons: REASONS,
    you: w ? {
      uuid: w.uuid, name: w.name, moderator: mod,
      listed: mine && servers.some((s) => s.id === mine.id) ? mine.id : null,
      reported: mod ? [] : myReports,
    } : null,
    ...(mod ? {
      open_reports: new Set(open.map((r) => r.server)).size,
      removed: (await allServers()).filter((s) => s.status === "removed").map((s) => shown(s, null)),
    } : {}),
  };
}

// ---- adding a server ----

async function checkWords(name: string, description: string) {
  const rules = await automodRules();
  const bad = nameProblem(rules, name) ?? textProblem(rules, description);
  if (bad) throw new ApiError(400, bad.message.replace("on Jace Social", "in Server Discovery"));
}

export async function addServer(w: Who, input: { name?: unknown; address?: unknown; description?: unknown; popular?: unknown }) {
  const mod = isModerator(w);
  const popular = mod && input.popular !== false;
  const name = cleanLine(input.name, 2, 40);
  if (!name) throw new ApiError(400, "Give the server a name (2 to 40 letters)");
  const description = cleanLine(input.description ?? "", 0, 200);
  if (description === null) throw new ApiError(400, "The description can be 200 letters at most");
  const addr = parseAddress(input.address);
  if (!addr) throw new ApiError(400, "That isn't a server address. It looks like play.example.com or play.example.com:25566");

  if (!mod) {
    const mine = await getValue<{ id: string }>(`own:${w.uuid}`);
    const all = await allServers();
    if (mine && all.some((s) => s.id === mine.id && s.status === "listed"))
      throw new ApiError(409, "You already have a server in Server Discovery. Remove it first to add another.");
  }
  const same = (await allServers()).find((s) => parseAddress(s.address)?.text === addr.text);
  if (same?.status === "listed") throw new ApiError(409, `${same.name} is already in Server Discovery`);
  if (same?.status === "removed" && !mod) throw new ApiError(403, "That server was taken out of Server Discovery");
  await checkWords(name, description);

  const where = await network.resolve(addr);
  if (!where) throw new ApiError(400, `Can't find ${addr.text}. Check the address (it has to be a public server).`);
  const status = await network.ping(where);
  if (!status.online) throw new ApiError(400, `${addr.text} didn't answer. Make sure the server is on, then try again.`);

  const s: Server = {
    id: same?.id ?? randomBytes(6).toString("hex").slice(0, 10).replace(/^\d/, "s"),
    name, address: addr.text, description, popular, by: mod ? "Jace" : w.name, by_uuid: w.uuid,
    added_at: new Date().toISOString(), status: "listed",
  };
  await put(`srv:${s.id}`, s);
  if (!mod) await put(`own:${w.uuid}`, { id: s.id });
  return { server: shown(s, null), status };
}

/**
 * Jace's edit of any listed server: its name, address, description, and whether it's Popular.
 * A new address must answer a server list ping, like a new server.
 */
export async function editServer(w: Who, id: string, input: { name?: unknown; address?: unknown; description?: unknown; popular?: unknown }) {
  if (!isModerator(w)) throw new ApiError(403, "Only Jace can change servers");
  const s = await server(id);
  const name = input.name === undefined ? s.name : cleanLine(input.name, 2, 40);
  if (!name) throw new ApiError(400, "Give the server a name (2 to 40 letters)");
  const description = input.description === undefined ? s.description : cleanLine(input.description ?? "", 0, 200);
  if (description === null) throw new ApiError(400, "The description can be 200 letters at most");
  if (input.popular !== undefined && typeof input.popular !== "boolean") throw new ApiError(400, "popular is true or false");
  const popular = input.popular === undefined ? s.popular : input.popular;
  let address = s.address;
  if (input.address !== undefined) {
    const addr = parseAddress(input.address);
    if (!addr) throw new ApiError(400, "That isn't a server address. It looks like play.example.com or play.example.com:25566");
    if (addr.text !== parseAddress(s.address)?.text) {
      const same = (await allServers()).find((x) => x.id !== id && parseAddress(x.address)?.text === addr.text);
      if (same?.status === "listed") throw new ApiError(409, `${same.name} is already in Server Discovery`);
      if (same) throw new ApiError(409, `${same.name} has that address and was taken out. Put it back instead.`);
      const where = await network.resolve(addr);
      if (!where) throw new ApiError(400, `Can't find ${addr.text}. Check the address (it has to be a public server).`);
      if (!(await network.ping(where)).online) throw new ApiError(400, `${addr.text} didn't answer. Make sure the server is on, then try again.`);
    }
    address = addr.text;
  }
  await checkWords(name, description);
  const saved = (await getValue<Override>(`srv:${id}`)) ?? { id };
  const changed: Override = { ...saved, id, name, address, description, popular, edited_at: new Date().toISOString() };
  await put(`srv:${id}`, changed);
  return { server: shown({ ...s, ...changed } as Server, null) };
}

/** Take a server out: its own player can, and Jace can (any of them). */
export async function removeServer(w: Who, id: string) {
  const s = await server(id);
  const mod = isModerator(w);
  if (!mod && s.by_uuid !== w.uuid) throw new ApiError(403, "Only the player who added it can take it out");
  if (!mod) {
    // a player's own: gone for good, so they can add it again later
    await drop(`srv:${id}`);
    await drop(`own:${w.uuid}`);
  } else {
    await decide(w, id, "remove");
    return { ok: true };
  }
  await dropPrefix(`rep:${id}:`);
  return { ok: true };
}

// ---- reports ----

export async function report(w: Who, id: string, input: { reason?: unknown; details?: unknown }) {
  const s = await server(id);
  if (s.by_uuid && s.by_uuid === w.uuid) throw new ApiError(400, "That's your own server. You can take it out instead.");
  const reason = typeof input.reason === "string" && input.reason in REASONS ? input.reason as Reason : null;
  if (!reason) throw new ApiError(400, "Pick why you're reporting it");
  const details = cleanLine(input.details ?? "", 0, 300);
  if (details === null) throw new ApiError(400, "Say why in 300 letters at most");
  if (await getValue(`rep:${id}:${w.uuid}`)) throw new ApiError(409, "You already reported this server. Jace will look at it.");
  const today = new Date().toISOString().slice(0, 10);
  const mineToday = (await rows("rep:")).filter((r) => r.key.endsWith(`:${w.uuid}`) && String((r.value as Report).at).startsWith(today));
  if (mineToday.length >= REPORTS_PER_DAY) throw new ApiError(429, "That's a lot of reports today. Try again tomorrow.");

  const r: Report = { server: id, uuid: w.uuid, name: w.name, reason, details, at: new Date().toISOString() };
  await put(`rep:${id}:${w.uuid}`, r);
  const count = (await rows(`rep:${id}:`)).length;
  if ([1, 3, 10].includes(count)) await tellJace(s, r, count).catch((e) => console.error("discovery: couldn't tell Jace", e));
  return { ok: true };
}

/** A message from the Jace bot to Jace's Jace Social account (the one signed in as okjacee), if there is one. */
async function tellJace(s: Server, r: Report, count: number) {
  const { data } = await db().from("profiles").select("uuid, inbox, name").ilike("name", MODERATORS[0]).eq("mc_linked", true).limit(1);
  const jace = (data ?? [])[0] as Pick<Profile, "uuid" | "inbox"> | undefined;
  if (!jace?.inbox) return;
  const times = count === 1 ? "was reported" : `has ${count} reports now`;
  await botSay(jace, `Server Discovery: ${s.name} (${s.address}) ${times}. Latest: ${r.name}, "${REASONS[r.reason]}"${r.details ? `: ${r.details}` : ""}. Open Server Discovery in the game to keep it or take it out.`);
}

/** Jace's reports page: each reported server and what players said. */
export async function reportsPage(w: Who) {
  if (!isModerator(w)) throw new ApiError(403, "Only Jace can see reports");
  const all = await allServers();
  const open = await reports();
  const byServer = new Map<string, Report[]>();
  for (const r of open) byServer.set(r.server, [...(byServer.get(r.server) ?? []), r]);
  return {
    servers: [...byServer.entries()].map(([id, list]) => {
      const s = all.find((x) => x.id === id);
      return {
        server: s ? shown(s, list) : { id, name: "(gone)", address: "", description: "", popular: false, by: null, added_at: "" },
        listed: s?.status === "listed",
        reports: list.sort((a, b) => b.at.localeCompare(a.at)).map((r) => ({ name: r.name, reason: r.reason, reason_text: REASONS[r.reason], details: r.details, at: r.at })),
      };
    }).sort((a, b) => b.reports.length - a.reports.length),
  };
}

/** Jace's choice: keep it (its reports are cleared) or take it out. */
export async function decide(w: Who, id: string, choice: unknown) {
  if (!isModerator(w)) throw new ApiError(403, "Only Jace can decide that");
  if (choice !== "keep" && choice !== "remove") throw new ApiError(400, "Choose keep or remove");
  const all = await allServers();
  const s = all.find((x) => x.id === id);
  if (!s) throw new ApiError(404, "No such server");
  const now = new Date().toISOString();
  const saved = (await getValue<Override>(`srv:${id}`)) ?? { id };
  if (choice === "keep") {
    await put(`srv:${id}`, { ...saved, id, status: "listed", kept_at: now, removed_at: null });
  } else {
    await put(`srv:${id}`, { ...saved, id, status: "removed", removed_at: now });
    if (s.by_uuid) {
      const own = await getValue<{ id: string }>(`own:${s.by_uuid}`);
      if (own?.id === id) await drop(`own:${s.by_uuid}`);
    }
  }
  await dropPrefix(`rep:${id}:`);
  return { ok: true, status: choice === "keep" ? "listed" : "removed" };
}

export type { Status };
