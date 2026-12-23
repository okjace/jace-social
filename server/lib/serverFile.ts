// Server files: export a server's setup to a file, and make a new server from one (Server settings ->
// Export; Create a server -> Import from a file). The format is plain JSON, written to be readable and
// writable by hand - see social.jace.company/server-file (app/server-file/page.tsx) and
// public/example-server.json. Things refer to each other by name (a role's name, a channel's name).
// Only the setup goes in a file: never members, messages, bans, invites or pictures from elsewhere.
import { ApiError, db, type Profile } from "./server";
import { assertCanPost } from "./moderation";
import { checkName, checkText } from "./automod";
import { MAX_SERVERS, cleanId, inviteCode, postMessage, requireRole, type Channel } from "./chat";
import { DEFAULT_EVERYONE, P } from "./permbits";
import { isOurFile } from "./storage";

export const FORMAT = "jace-social-server";
const VERSION = 1;
const KINDS = ["text", "voice", "announcement", "forum", "media", "stage"] as const;
type Kind = (typeof KINDS)[number];

/** Permission names in files (P in lib/permbits.ts). */
const PERMS = Object.keys(P) as (keyof typeof P)[];
const toNames = (bits: number) => PERMS.filter((k) => (bits & P[k]) === P[k]);
function toBits(v: unknown, where: string): number {
  if (v === undefined || v === null) return 0;
  if (!Array.isArray(v)) throw new ApiError(400, `${where}: permissions must be a list like ["VIEW", "SEND"]`);
  let bits = 0;
  for (const name of v) {
    const k = String(name).toUpperCase().trim() as keyof typeof P;
    if (!(k in P)) throw new ApiError(400, `${where}: "${name}" isn't a permission (see social.jace.company/server-file)`);
    bits |= P[k];
  }
  return bits;
}

type Overrides = Record<string, { allow?: string[]; deny?: string[] }>;
export type FileChannel = { name: string; kind?: Kind; topic?: string; slowmode?: number; user_limit?: number; tags?: { name: string; emoji?: string }[]; permissions?: Overrides };
type FileCategory = { name: string; kind: "category"; channels?: FileChannel[]; permissions?: Overrides };
export type ServerFile = {
  format: typeof FORMAT; version: number;
  server: { name: string; description?: string; accent_color?: string; rules?: string; icon_url?: string; banner_url?: string };
  everyone?: { permissions?: string[] };
  roles?: { name: string; color?: string; icon?: string; hoist?: boolean; mentionable?: boolean; permissions?: string[] }[];
  channels?: (FileCategory | FileChannel)[];
  welcome?: { message?: string; channels?: { channel: string; emoji?: string; description?: string }[] };
  onboarding?: { question: string; multiple?: boolean; options: { label: string; emoji?: string; roles?: string[] }[] }[];
};

// --- export ---------------------------------------------------------------------------------------------

type RoleRow = { id: string; name: string; color: string | null; icon: string | null; position: number; permissions: number | string; hoist: boolean; mentionable: boolean; is_default: boolean };
type ChannelRow = { id: string; name: string; kind: string; topic: string | null; position: number; parent_id: string | null; slowmode: number; user_limit: number; available_tags: { name: string; emoji?: string }[] | null };

export async function exportServer(p: Profile, serverId: string): Promise<ServerFile> {
  const id = cleanId(serverId);
  await requireRole(id, p.uuid, "admin");
  const [{ data: s }, { data: roles }, { data: chans }] = await Promise.all([
    db().from("servers").select("*").eq("id", id).single(),
    db().from("server_roles").select("*").eq("server_id", id).order("position", { ascending: false }),
    db().from("channels").select("*").eq("server_id", id).neq("kind", "post").order("position"),
  ]);
  if (!s) throw new ApiError(404, "Server not found");
  const roleRows = (roles ?? []) as RoleRow[];
  const chanRows = (chans ?? []) as ChannelRow[];
  const { data: ov } = chanRows.length ? await db().from("channel_overrides").select("*").in("channel_id", chanRows.map((c) => c.id)).eq("target_type", "role") : { data: [] };
  const roleName = (rid: string) => { const r = roleRows.find((x) => x.id === rid); return r ? (r.is_default ? "@everyone" : r.name) : null; };
  const overridesOf = (cid: string): Overrides | undefined => {
    const mine = (ov ?? []).filter((o) => o.channel_id === cid);
    if (!mine.length) return undefined;
    const out: Overrides = {};
    for (const o of mine) {
      const n = roleName(o.target_id);
      if (!n) continue;
      out[n] = { ...(Number(o.allow) ? { allow: toNames(Number(o.allow)) } : {}), ...(Number(o.deny) ? { deny: toNames(Number(o.deny)) } : {}) };
    }
    return Object.keys(out).length ? out : undefined;
  };
  const channelOf = (c: ChannelRow): FileChannel => ({
    name: c.name, kind: c.kind as Kind,
    ...(c.topic ? { topic: c.topic } : {}), ...(c.slowmode ? { slowmode: c.slowmode } : {}), ...(c.user_limit ? { user_limit: c.user_limit } : {}),
    ...(c.available_tags?.length ? { tags: c.available_tags.map((t) => ({ name: t.name, ...(t.emoji ? { emoji: t.emoji } : {}) })) } : {}),
    ...(overridesOf(c.id) ? { permissions: overridesOf(c.id) } : {}),
  });
  const channels: ServerFile["channels"] = [];
  for (const c of chanRows.filter((x) => !x.parent_id)) {
    if (c.kind === "category") {
      channels.push({ name: c.name, kind: "category", channels: chanRows.filter((x) => x.parent_id === c.id).map(channelOf), ...(overridesOf(c.id) ? { permissions: overridesOf(c.id) } : {}) });
    } else channels.push(channelOf(c));
  }
  const chanName = (cid: string) => chanRows.find((c) => c.id === cid)?.name;
  const everyone = roleRows.find((r) => r.is_default);
  const welcome = (s.welcome ?? {}) as { message?: string; channels?: { id: string; emoji?: string; description?: string }[] };
  const onboarding = (s.onboarding ?? []) as { question: string; multiple?: boolean; options: { label: string; emoji?: string | null; role_ids?: string[] }[] }[];
  return {
    format: FORMAT, version: VERSION,
    server: {
      name: s.name, ...(s.description ? { description: s.description } : {}), ...(s.accent_color ? { accent_color: s.accent_color } : {}),
      ...(s.rules ? { rules: s.rules } : {}), ...(s.icon_url ? { icon_url: s.icon_url } : {}), ...(s.banner_url ? { banner_url: s.banner_url } : {}),
    },
    everyone: { permissions: toNames(Number(everyone?.permissions ?? DEFAULT_EVERYONE)) },
    roles: roleRows.filter((r) => !r.is_default).map((r) => ({
      name: r.name, ...(r.color ? { color: r.color } : {}), ...(r.icon ? { icon: r.icon } : {}),
      ...(r.hoist ? { hoist: true } : {}), ...(r.mentionable ? { mentionable: true } : {}), permissions: toNames(Number(r.permissions)),
    })),
    channels,
    ...(welcome.message || welcome.channels?.length ? { welcome: {
      ...(welcome.message ? { message: welcome.message } : {}),
      channels: (welcome.channels ?? []).map((w) => ({ channel: chanName(w.id) ?? "", ...(w.emoji ? { emoji: w.emoji } : {}), ...(w.description ? { description: w.description } : {}) })).filter((w) => w.channel),
    } } : {}),
    ...(onboarding.length ? { onboarding: onboarding.map((q) => ({
      question: q.question, ...(q.multiple ? { multiple: true } : {}),
      options: q.options.map((o) => ({ label: o.label, ...(o.emoji ? { emoji: o.emoji } : {}), ...(o.role_ids?.length ? { roles: o.role_ids.map(roleName).filter((n): n is string => !!n && n !== "@everyone") } : {}) })),
    })) } : {}),
  };
}

// --- import ---------------------------------------------------------------------------------------------

const str = (v: unknown, max: number, where: string, need = false) => {
  const s = typeof v === "string" ? v.trim() : v === undefined || v === null ? "" : null;
  if (s === null) throw new ApiError(400, `${where} must be text`);
  if (need && !s) throw new ApiError(400, `${where} can't be empty`);
  if (s.length > max) throw new ApiError(400, `${where} can be up to ${max} characters`);
  return s;
};
const color = (v: unknown) => (typeof v === "string" && /^#[0-9a-fA-F]{6}$/.test(v) ? v.toLowerCase() : null);
const tagId = () => Math.random().toString(36).slice(2, 10);

/** Check a file and make a server from it -> {server}. The importer owns it. */
export async function importServer(p: Profile, raw: unknown) {
  if (JSON.stringify(raw ?? null).length > 200_000) throw new ApiError(400, "That file is too big (up to 200 KB)");
  const f = raw as ServerFile;
  if (!f || typeof f !== "object" || f.format !== FORMAT) throw new ApiError(400, `That isn't a Jace Social server file (it needs "format": "${FORMAT}")`);
  if (Number(f.version) > VERSION) throw new ApiError(400, "That server file is from a newer Jace Social - update and try again");
  // --- read and check everything before making anything
  const name = str(f.server?.name, 48, "server.name", true);
  const description = str(f.server?.description, 300, "server.description");
  const rules = str(f.server?.rules, 2000, "server.rules");
  const roles = (Array.isArray(f.roles) ? f.roles : []).map((r, i) => ({
    name: str(r?.name, 32, `roles[${i}].name`, true), color: color(r?.color), icon: str(r?.icon, 16, `roles[${i}].icon`) || null,
    hoist: r?.hoist === true, mentionable: r?.mentionable === true, permissions: toBits(r?.permissions, `roles[${i}] (${r?.name})`),
  }));
  if (roles.length > 50) throw new ApiError(400, "A server file can have up to 50 roles");
  const roleNames = new Set(roles.map((r) => r.name.toLowerCase()));
  if (roleNames.size !== roles.length) throw new ApiError(400, "Two roles have the same name - each role needs its own name");
  const everyoneBits = f.everyone?.permissions ? toBits(f.everyone.permissions, "everyone") : DEFAULT_EVERYONE;
  const checkOverrides = (o: unknown, where: string) => {
    if (o === undefined) return {} as Record<string, { allow: number; deny: number }>;
    if (!o || typeof o !== "object" || Array.isArray(o)) throw new ApiError(400, `${where}.permissions must be like {"@everyone": {"deny": ["SEND"]}}`);
    const out: Record<string, { allow: number; deny: number }> = {};
    for (const [who, v] of Object.entries(o as Overrides)) {
      if (who !== "@everyone" && !roleNames.has(who.toLowerCase())) throw new ApiError(400, `${where}: there's no role called "${who}"`);
      out[who] = { allow: toBits(v?.allow, `${where} (${who}) allow`), deny: toBits(v?.deny, `${where} (${who}) deny`) };
    }
    return out;
  };
  type Planned = { name: string; kind: Kind | "category"; topic: string; slowmode: number; user_limit: number; tags: { id: string; name: string; emoji?: string }[]; perms: Record<string, { allow: number; deny: number }>; parent: number | null };
  const planned: Planned[] = [];
  const planChannel = (c: FileChannel, where: string, parent: number | null) => {
    const kind = (c?.kind ?? "text") as Kind;
    if (!KINDS.includes(kind)) throw new ApiError(400, `${where}.kind must be one of ${KINDS.join(", ")} (or "category" at the top)`);
    const cname = str(c?.name, 48, `${where}.name`, true);
    const tags = (Array.isArray(c?.tags) ? c.tags : []).slice(0, 20).map((t, k) => ({ id: tagId(), name: str(t?.name, 24, `${where}.tags[${k}].name`, true), ...(t?.emoji ? { emoji: str(t.emoji, 16, `${where}.tags[${k}].emoji`) } : {}) }));
    planned.push({ name: kind === "text" || kind === "announcement" || kind === "forum" || kind === "media" ? cname.toLowerCase().replace(/\s+/g, "-") : cname, kind,
      topic: str(c?.topic, 200, `${where}.topic`), slowmode: Math.max(0, Math.min(21600, Number(c?.slowmode) || 0)),
      user_limit: Math.max(0, Math.min(99, Number(c?.user_limit) || 0)), tags, perms: checkOverrides(c?.permissions, where), parent });
  };
  (Array.isArray(f.channels) ? f.channels : []).forEach((c, i) => {
    if ((c as FileCategory)?.kind === "category") {
      planned.push({ name: str(c.name, 48, `channels[${i}].name`, true), kind: "category", topic: "", slowmode: 0, user_limit: 0, tags: [], perms: checkOverrides(c.permissions, `channels[${i}]`), parent: null });
      const at = planned.length - 1;
      ((c as FileCategory).channels ?? []).forEach((cc, k) => planChannel(cc, `channels[${i}].channels[${k}]`, at));
    } else planChannel(c as FileChannel, `channels[${i}]`, null);
  });
  if (planned.length > 200) throw new ApiError(400, "A server file can have up to 200 channels");
  if (!planned.some((c) => c.kind === "text" || c.kind === "announcement")) planned.unshift({ name: "general", kind: "text", topic: "", slowmode: 0, user_limit: 0, tags: [], perms: {}, parent: null });
  const welcomeMsg = str(f.welcome?.message, 500, "welcome.message");
  const onboarding = (Array.isArray(f.onboarding) ? f.onboarding : []).slice(0, 10).map((q, i) => ({
    question: str(q?.question, 100, `onboarding[${i}].question`, true), multiple: q?.multiple === true,
    options: (Array.isArray(q?.options) ? q.options : []).slice(0, 20).map((o, k) => {
      for (const rn of o?.roles ?? []) if (!roleNames.has(String(rn).toLowerCase())) throw new ApiError(400, `onboarding[${i}].options[${k}]: there's no role called "${rn}"`);
      return { label: str(o?.label, 50, `onboarding[${i}].options[${k}].label`, true), emoji: o?.emoji ? str(o.emoji, 16, "emoji") : null, roles: (o?.roles ?? []).map(String) };
    }),
  }));
  // --- Jace's auto moderation, and the usual limits
  assertCanPost(p);
  await checkName(p, "a server's name", name);
  for (const n of [...roles.map((r) => r.name), ...planned.map((c) => c.name)]) await checkName(p, "a server file", n);
  await checkText(p, "a server file", description, rules, welcomeMsg, ...planned.map((c) => c.topic), ...onboarding.flatMap((q) => [q.question, ...q.options.map((o) => o.label)]));
  const { count } = await db().from("server_members").select("uuid", { count: "exact", head: true }).eq("uuid", p.uuid);
  if ((count ?? 0) >= MAX_SERVERS) throw new ApiError(400, `You can be in up to ${MAX_SERVERS} servers`);
  // --- make it
  const icon = isOurFile(f.server?.icon_url, "avatars") ? f.server!.icon_url : null;
  const banner = isOurFile(f.server?.banner_url, "avatars") ? f.server!.banner_url : null;
  const { data: s, error } = await db().from("servers").insert({
    name, owner: p.uuid, invite_code: inviteCode(), description: description || null, rules: rules || null,
    accent_color: color(f.server?.accent_color), icon_url: icon, banner_url: banner,
  }).select("*").single();
  if (error || !s) throw error ?? new ApiError(500, "Couldn't make the server");
  await db().from("server_members").insert({ server_id: s.id, uuid: p.uuid, role: "owner", onboarded: true });
  const { data: everyone } = await db().from("server_roles").insert({ server_id: s.id, name: "@everyone", position: 0, permissions: everyoneBits, is_default: true }).select("id").single();
  const roleIds: Record<string, string> = { "@everyone": everyone!.id };
  for (const [i, r] of roles.entries()) {
    const { data } = await db().from("server_roles").insert({ server_id: s.id, name: r.name, color: r.color, icon: r.icon, hoist: r.hoist, mentionable: r.mentionable,
      permissions: r.permissions, position: roles.length - i }).select("id").single();
    if (data) roleIds[r.name.toLowerCase()] = data.id;
  }
  const roleId = (n: string) => (n === "@everyone" ? roleIds["@everyone"] : roleIds[n.toLowerCase()]);
  const made: (Channel | null)[] = [];
  for (const [i, c] of planned.entries()) {
    const { data } = await db().from("channels").insert({
      server_id: s.id, name: c.name, kind: c.kind, topic: c.topic || null, position: i, parent_id: c.parent !== null ? made[c.parent]?.id ?? null : null,
      slowmode: c.slowmode, user_limit: c.user_limit, ...(c.tags.length ? { available_tags: c.tags } : {}),
    }).select("*").single();
    made.push(data as Channel | null);
    const rows = Object.entries(c.perms).map(([who, v]) => ({ channel_id: data?.id, target_type: "role", target_id: roleId(who), allow: v.allow, deny: v.deny })).filter((r) => r.channel_id && r.target_id);
    if (rows.length) await db().from("channel_overrides").insert(rows);
  }
  const byName = (n: string) => made.find((c, i) => c && planned[i].name.toLowerCase() === n.toLowerCase().replace(/^#/, "").replace(/\s+/g, "-"));
  const firstText = made.find((c, i) => c && (planned[i].kind === "text" || planned[i].kind === "announcement")) ?? null;
  const welcome = { ...(welcomeMsg ? { message: welcomeMsg } : {}), channels: (f.welcome?.channels ?? []).slice(0, 5)
    .map((w) => ({ id: byName(String(w?.channel ?? ""))?.id, emoji: w?.emoji ? String(w.emoji).slice(0, 16) : undefined, description: w?.description ? String(w.description).slice(0, 100) : undefined }))
    .filter((w) => w.id) };
  await db().from("servers").update({
    system_channel: firstText?.id ?? null, welcome,
    onboarding: onboarding.map((q) => ({ question: q.question, multiple: q.multiple, options: q.options.map((o) => ({ label: o.label, emoji: o.emoji, role_ids: o.roles.map(roleId).filter(Boolean) })) })),
  }).eq("id", s.id);
  if (firstText) await postMessage(firstText, [p.uuid], null, `Welcome to ${name}! Made from a server file. Invite friends with the link social.jace.company/${s.invite_code}`, "system");
  return { server: s };
}
