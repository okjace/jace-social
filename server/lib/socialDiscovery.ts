// Discovery in Jace Social (supabase/023_discovery.sql): find servers, bots and apps.
// (lib/discovery.ts is something else: Jace OneClient's list of Minecraft servers.)
//  - Servers and bots: the owner turns on "Show in Discovery" with a summary and tags. Jace's auto
//    moderation checks the name, summary, description and tags; if they pass, it's listed straight away.
//  - Jace staff: Verified badge, Featured (top of Discovery), Remove from Discovery (it stays removed;
//    reports on a server or bot reach staff the usual way, lib/reports.ts).
//  - The official server, "Jace Social", is made here the first time Discovery opens: owned by the Jace
//    bot, with the bot's owner (@okjace) as its admin, Verified and Featured.
//  - Apps: lib/apps.ts.
import { ApiError, db, publicProfile, siteUrl, type Profile } from "./server";
import { assertCanPost } from "./moderation";
import { checkName, checkText } from "./automod";
import { cleanId, postMessage, requireRole, type Channel } from "./chat";
import { createDefaultRole } from "./perms";
import { JACE_BOT, ensureJaceBot } from "./bots";
import { APPS } from "./apps";

export const DISCOVERY_TAGS = [
  "minecraft", "survival", "creative", "redstone", "building", "pvp", "modded", "smp", "minigames",
  "gaming", "community", "friends", "chill", "art", "music", "anime", "memes", "tech", "coding", "learning",
  "roleplay", "esports", "events", "official",
] as const;

async function isStaff(p: Profile) {
  const { isJaceStaff } = await import("./jaceBot");
  return isJaceStaff(p);
}

const cleanTags = (v: unknown) => [...new Set((Array.isArray(v) ? v : []).map((t) => String(t).toLowerCase().trim())
  .filter((t) => (DISCOVERY_TAGS as readonly string[]).includes(t) && t !== "official"))].slice(0, 5);
const term = (q: string) => q.trim().replace(/[%_,()]/g, "").slice(0, 60);

function setupNeeded(error: { message?: string } | null) {
  if (error && /discovery|verified|featured|official|bot_/.test(error.message ?? "")) throw new ApiError(503, "Discovery isn't set up yet - run supabase/023_discovery.sql");
  if (error) throw error;
}

// --- the official server -----------------------------------------------------------------------------

let officialChecked = false;
/** The official server's icon: the Jace Social logo (public/official-server.svg). */
const OFFICIAL_ICON = () => `${siteUrl()}/official-server.svg`;
/** The official "Jace Social" server: made once, owned by the Jace bot, @okjace (the bot's owner) as admin. */
export async function ensureOfficialServer(): Promise<string | null> {
  const { data: found, error } = await db().from("servers").select("id").eq("official", true).limit(1).maybeSingle();
  if (error) return null;                                   // (before 023_discovery.sql)
  if (found) {
    if (!officialChecked) {
      officialChecked = true;
      await db().from("servers").update({ discovery: "listed", verified: true, featured: true }).eq("id", found.id);
      await db().from("servers").update({ icon_url: OFFICIAL_ICON() }).eq("id", found.id).is("icon_url", null);   // (a picture its admins set stays)
    }
    return found.id;
  }
  const bot = await ensureJaceBot();
  const { data: s, error: e } = await db().from("servers").insert({
    name: "Jace Social", owner: bot.uuid, invite_code: "jacesocial", official: true, verified: true, featured: true, icon_url: OFFICIAL_ICON(),
    discovery: "listed", listed_at: new Date().toISOString(), discovery_tags: ["official", "community", "minecraft"],
    description: "The official Jace Social server: news, help, ideas and friends.",
    discovery_summary: "The official Jace Social server - news, help, ideas, showcases and friends. Everyone's welcome!",
    rules: "1. Be kind - no harassment, hate or bullying.\n2. No spam or advertising.\n3. Keep it friendly for everyone.\n4. Ask for help in #help, share your stuff in #showcase.\n5. Jace Social's Terms of Service apply: social.jace.company/legal",
    accent_color: "#3ddc84",
  }).select("*").single();
  if (e || !s) return null;                                 // (made at the same moment elsewhere)
  await db().from("server_members").insert({ server_id: s.id, uuid: bot.uuid, role: "owner", onboarded: true });
  if (bot.bot_owner) await db().from("server_members").insert({ server_id: s.id, uuid: bot.bot_owner, role: "admin", onboarded: true }).then(() => {}, () => {});
  await createDefaultRole(s.id);
  const make = async (name: string, kind: string, position: number, parent: string | null, topic?: string) =>
    (await db().from("channels").insert({ server_id: s.id, name, kind, position, parent_id: parent, topic: topic ?? null }).select("*").single()).data as Channel | null;
  const info = await make("Jace Social", "category", 0, null);
  const news = await make("announcements", "announcement", 1, info?.id ?? null, "News about Jace Social");
  await make("rules-and-info", "text", 2, info?.id ?? null, "How things work here");
  const chat = await make("Chat", "category", 3, null);
  const general = await make("general", "text", 4, chat?.id ?? null, "Say hi!");
  await make("help", "forum", 5, chat?.id ?? null, "Ask anything about Jace Social");
  await make("ideas", "forum", 6, chat?.id ?? null, "What should Jace Social do next?");
  await make("showcase", "media", 7, chat?.id ?? null, "Your builds, themes and bots");
  const voice = await make("Voice", "category", 8, null);
  await make("Hangout", "voice", 9, voice?.id ?? null);
  await make("Town hall", "stage", 10, voice?.id ?? null, "Events and Q&A");
  if (general) {
    await db().from("servers").update({ system_channel: general.id, welcome: { message: "Welcome to the official Jace Social server! Say hi in #general, ask in #help, and share your stuff in #showcase.", channels: [{ id: general.id, emoji: "👋", description: "Say hi to everyone" }] } }).eq("id", s.id);
    await postMessage(general, [bot.uuid], bot, "Welcome to the official Jace Social server! 👋 Say hi, ask for help in #help, and share your builds, themes and bots in #showcase.");
  }
  if (news) await postMessage(news, [bot.uuid], bot, "📣 News about Jace Social will be posted here.");
  return s.id;
}

// --- listing ------------------------------------------------------------------------------------------

type ServerRow = {
  id: string; name: string; icon_url: string | null; banner_url: string | null; accent_color: string | null; description: string | null;
  discovery_summary: string | null; discovery_tags: string[]; verified: boolean; featured: boolean; official: boolean; invite_code: string;
  vanity: string | null; invites_paused: boolean; listed_at: string | null; discovery: string; owner: string;
};

/** Listed servers: featured first, then the busiest (search by name/summary, or one tag). */
export async function listServers(viewer: Profile, q: string, tag: string) {
  await ensureOfficialServer();
  let query = db().from("servers").select("*").eq("discovery", "listed").limit(60);
  const t = term(q);
  if (t) query = query.or(`name.ilike.%${t}%,discovery_summary.ilike.%${t}%,description.ilike.%${t}%`);
  if (tag && (DISCOVERY_TAGS as readonly string[]).includes(tag)) query = query.contains("discovery_tags", [tag]);
  const { data, error } = await query.order("featured", { ascending: false }).order("listed_at", { ascending: false });
  setupNeeded(error);
  const rows = (data ?? []) as ServerRow[];
  const ids = rows.map((r) => r.id);
  const [counts, mine] = await Promise.all([
    Promise.all(ids.map((id) => db().from("server_members").select("uuid", { count: "exact", head: true }).eq("server_id", id).then((r) => r.count ?? 0))),
    ids.length ? db().from("server_members").select("server_id").eq("uuid", viewer.uuid).in("server_id", ids) : Promise.resolve({ data: [] as { server_id: string }[] }),
  ]);
  const joined = new Set((mine.data ?? []).map((m) => m.server_id));
  const servers = rows.map((r, i) => ({
    id: r.id, name: r.name, icon_url: r.icon_url, banner_url: r.banner_url, accent_color: r.accent_color,
    summary: r.discovery_summary || r.description || "", tags: r.official ? ["official", ...r.discovery_tags.filter((x) => x !== "official")] : r.discovery_tags,
    verified: r.verified, featured: r.featured, official: r.official, members: counts[i], joined: joined.has(r.id),
    invite: r.invites_paused ? null : (r.vanity || r.invite_code),
  }));
  servers.sort((a, b) => Number(b.official) - Number(a.official) || Number(b.featured) - Number(a.featured) || b.members - a.members);
  return { servers, tags: DISCOVERY_TAGS, staff: await isStaff(viewer) };
}

/** Listed bots (the Jace bot first). Add one from its page (Server settings -> Bots). */
export async function listBots(viewer: Profile, q: string, tag: string) {
  await ensureJaceBot();
  let query = db().from("profiles").select("*").eq("is_bot", true).eq("bot_public", true).or(`bot_discovery.eq.listed,uuid.eq.${JACE_BOT}`).limit(60);
  const t = term(q);
  if (t) query = query.or(`name.ilike.%${t}%,bot_summary.ilike.%${t}%,bio.ilike.%${t}%`);
  if (tag && (DISCOVERY_TAGS as readonly string[]).includes(tag)) query = query.contains("bot_tags", [tag]);
  const { data, error } = await query;
  setupNeeded(error);
  const bots = ((data ?? []) as (Profile & { bot_summary?: string | null; bot_tags?: string[]; bot_verified?: boolean; bot_featured?: boolean })[]).map((b) => ({
    ...publicProfile(b), summary: b.bot_summary || b.bio || "", tags: b.bot_tags ?? [],
    verified: b.uuid === JACE_BOT || !!b.bot_verified, featured: b.uuid === JACE_BOT || !!b.bot_featured, official: b.uuid === JACE_BOT,
  }));
  bots.sort((a, b) => Number(b.official) - Number(a.official) || Number(b.featured) - Number(a.featured) || a.name.localeCompare(b.name));
  return { bots, tags: DISCOVERY_TAGS, staff: await isStaff(viewer) };
}

export function listApps() {
  return { apps: APPS.map(({ id, name, icon, summary, description, tags, official }) => ({ id, name, icon, summary, description, tags, official, verified: official })) };
}

// --- showing in Discovery -----------------------------------------------------------------------------

type ListingInput = { on?: unknown; summary?: unknown; tags?: unknown };

/** A server's owner (or someone who can manage it): show it in Discovery, or stop. */
export async function setServerListing(p: Profile, serverId: string, b: ListingInput) {
  const id = cleanId(serverId);
  await requireRole(id, p.uuid, "admin");
  const { data: s, error } = await db().from("servers").select("*").eq("id", id).single();
  setupNeeded(error);
  const row = s as ServerRow;
  if (b.on === false) {
    if (row.discovery !== "removed") await db().from("servers").update({ discovery: "off" }).eq("id", id);
    return { discovery: row.discovery === "removed" ? "removed" : "off" };
  }
  if (row.discovery === "removed") throw new ApiError(403, "Jace staff removed this server from Discovery, so it can't be listed again");
  const summary = String(b.summary ?? row.discovery_summary ?? "").trim().slice(0, 200);
  if (summary.length < 10) throw new ApiError(400, "Write a short summary (10 characters or more) so people know what the server is about");
  const tags = cleanTags(b.tags ?? row.discovery_tags);
  if (!tags.length) throw new ApiError(400, "Pick at least one tag");
  // Jace's auto moderation: everything people will see in Discovery
  assertCanPost(p);
  await checkName(p, "a server in Discovery", row.name);
  await checkText(p, "a server in Discovery", summary, row.description, tags.join(" "));
  await db().from("servers").update({ discovery: "listed", discovery_summary: summary, discovery_tags: tags, listed_at: row.discovery === "listed" ? row.listed_at : new Date().toISOString() }).eq("id", id);
  return { discovery: "listed" };
}

/** A bot's owner: show it in Discovery (it becomes public, so anyone can add it), or stop. */
export async function setBotListing(p: Profile, botId: string, b: ListingInput) {
  const { data: bot, error } = await db().from("profiles").select("*").eq("uuid", cleanId(botId)).eq("is_bot", true).maybeSingle();
  setupNeeded(error);
  if (!bot || bot.bot_owner !== p.uuid) throw new ApiError(404, "Bot not found");
  if (b.on === false) {
    if (bot.bot_discovery !== "removed") await db().from("profiles").update({ bot_discovery: "off" }).eq("uuid", bot.uuid);
    return { discovery: bot.bot_discovery === "removed" ? "removed" : "off" };
  }
  if (bot.bot_discovery === "removed") throw new ApiError(403, "Jace staff removed this bot from Discovery, so it can't be listed again");
  const summary = String(b.summary ?? bot.bot_summary ?? "").trim().slice(0, 200);
  if (summary.length < 10) throw new ApiError(400, "Write a short summary (10 characters or more) of what your bot does");
  const tags = cleanTags(b.tags ?? bot.bot_tags);
  if (!tags.length) throw new ApiError(400, "Pick at least one tag");
  assertCanPost(p);
  await checkName(p, "a bot in Discovery", bot.name);
  await checkText(p, "a bot in Discovery", summary, bot.bio, tags.join(" "));
  await db().from("profiles").update({ bot_discovery: "listed", bot_public: true, bot_summary: summary, bot_tags: tags,
    bot_listed_at: bot.bot_discovery === "listed" ? bot.bot_listed_at : new Date().toISOString() }).eq("uuid", bot.uuid);
  return { discovery: "listed" };
}

/** What a server or bot shows in Discovery now (for its settings). */
export async function serverListing(p: Profile, serverId: string) {
  const id = cleanId(serverId);
  await requireRole(id, p.uuid, "admin");
  const { data, error } = await db().from("servers").select("discovery, discovery_summary, discovery_tags, verified, featured, official").eq("id", id).single();
  setupNeeded(error);
  return { listing: data, tags: DISCOVERY_TAGS.filter((t) => t !== "official") };
}

// --- Jace staff ---------------------------------------------------------------------------------------

type StaffInput = { verified?: unknown; featured?: unknown; removed?: unknown };

export async function staffServer(p: Profile, serverId: string, b: StaffInput) {
  if (!(await isStaff(p))) throw new ApiError(403, "Only Jace staff can do that");
  const patch: Record<string, unknown> = {};
  if (typeof b.verified === "boolean") patch.verified = b.verified;
  if (typeof b.featured === "boolean") patch.featured = b.featured;
  if (b.removed === true) Object.assign(patch, { discovery: "removed", featured: false });
  if (b.removed === false) patch.discovery = "off";            // (they can list it again)
  const { error } = await db().from("servers").update(patch).eq("id", cleanId(serverId));
  setupNeeded(error);
  return { ok: true };
}

export async function staffBot(p: Profile, botId: string, b: StaffInput) {
  if (!(await isStaff(p))) throw new ApiError(403, "Only Jace staff can do that");
  if (cleanId(botId) === JACE_BOT && b.removed === true) throw new ApiError(400, "The Jace bot stays in Discovery");
  const patch: Record<string, unknown> = {};
  if (typeof b.verified === "boolean") patch.bot_verified = b.verified;
  if (typeof b.featured === "boolean") patch.bot_featured = b.featured;
  if (b.removed === true) Object.assign(patch, { bot_discovery: "removed", bot_featured: false });
  if (b.removed === false) patch.bot_discovery = "off";
  const { error } = await db().from("profiles").update(patch).eq("uuid", cleanId(botId)).eq("is_bot", true);
  setupNeeded(error);
  return { ok: true };
}

