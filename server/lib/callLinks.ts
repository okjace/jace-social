// Call links: a video call people join with a link (social.jace.company/call/<code>), even without an
// account. The call is a hidden group-style channel (channels.call_code), so voice rooms, signals and
// cameras work as in group calls (lib/voice.ts). Guests get a short-lived guest account limited to
// that call (lib/server.ts me -> guestAllowed), named "<name> (guest)".
import { randomBytes } from "crypto";
import { ApiError, createGuestSession, db, newPlayerId, token, type Profile } from "./server";
import { checkName } from "./automod";
import { isJaceStaff } from "./jaceBot";

export const MAX_IN_LINK = 25;          // people who can be in one call link
const MAX_LINKS = 20;                   // links one person can have

const newCode = () => [...randomBytes(10)].map((b) => "abcdefghjkmnpqrstuvwxyz23456789"[b % 31]).join("");

export function linkUrl(code: string) { return `https://social.jace.company/call/${code}`; }

async function byCode(code: string) {
  if (!/^[a-z0-9]{8,16}$/.test(code)) throw new ApiError(404, "That call link doesn't exist (it may have been deleted)");
  const { data } = await db().from("channels").select("id, name, owner, call_code, created_at").eq("call_code", code).maybeSingle();
  if (!data) throw new ApiError(404, "That call link doesn't exist (it may have been deleted)");
  return data as { id: string; name: string; owner: string | null; call_code: string; created_at: string };
}

export async function createLink(p: Profile, name?: string) {
  if (p.guest || p.is_bot) throw new ApiError(403, "Sign in with your own account to make a call link");
  const { count } = await db().from("channels").select("id", { count: "exact", head: true }).eq("owner", p.uuid).not("call_code", "is", null);
  if ((count ?? 0) >= MAX_LINKS) throw new ApiError(400, `You can have up to ${MAX_LINKS} call links - delete one first`);
  const title = (name ?? "").trim().slice(0, 48) || `${p.name}'s call`.slice(0, 48);
  await checkName(p, "call link name", title);
  const code = newCode();
  const { data, error } = await db().from("channels").insert({ name: title, owner: p.uuid, call_code: code }).select("id").single();
  if (error) throw error;
  await db().from("channel_members").insert({ channel_id: data.id, uuid: p.uuid });
  return { code, url: linkUrl(code), channel_id: data.id, name: title };
}

export async function myLinks(p: Profile) {
  const { data } = await db().from("channels").select("id, name, call_code, created_at").eq("owner", p.uuid)
    .not("call_code", "is", null).order("created_at", { ascending: false });
  return (data ?? []).map((c) => ({ code: c.call_code as string, url: linkUrl(c.call_code as string), name: c.name, channel_id: c.id, created_at: c.created_at }));
}

/** What the call page shows before you join (anyone with the link). */
export async function linkInfo(code: string) {
  const c = await byCode(code);
  const [{ data: host }, { count }] = await Promise.all([
    c.owner ? db().from("profiles").select("name, avatar_url").eq("uuid", c.owner).maybeSingle() : Promise.resolve({ data: null }),
    db().from("voice_states").select("uuid", { count: "exact", head: true }).eq("channel_id", c.id),
  ]);
  return { name: c.name, host: host ? { name: host.name, avatar_url: host.avatar_url } : null, in_call: count ?? 0 };
}

async function addMember(channelId: string, uuid: string) {
  const { data: rows } = await db().from("channel_members").select("uuid").eq("channel_id", channelId);
  const members = (rows ?? []).map((r) => r.uuid as string);
  if (members.includes(uuid)) return;
  if (members.length >= MAX_IN_LINK) throw new ApiError(403, `This call is full (${MAX_IN_LINK} people)`);
  await db().from("channel_members").insert({ channel_id: channelId, uuid });
}

/** Signed in (an account or a guest of this link): be let into the call. */
export async function joinLink(code: string, p: Profile) {
  const c = await byCode(code);
  if (p.guest) {
    const { data } = await db().from("channel_members").select("uuid").eq("channel_id", c.id).eq("uuid", p.uuid).maybeSingle();
    if (!data) throw new ApiError(403, "Guests can only join the call they were invited to");
  } else await addMember(c.id, p.uuid);
  return { channel_id: c.id, name: c.name };
}

/** No account: a guest account for this call -> a sign-in token that only works for it. */
export async function joinAsGuest(code: string, name: string) {
  const c = await byCode(code);
  const clean = name.replace(/\s+/g, " ").trim().slice(0, 24);
  if (clean.length < 1) throw new ApiError(400, "Type the name people will see");
  const uuid = newPlayerId();
  const { data: guest, error } = await db().from("profiles").insert({ uuid, name: `${clean} (guest)`, inbox: token(), guest: true }).select("*").single();
  if (error) throw error;
  try { await checkName(guest as Profile, "guest name", clean); await addMember(c.id, uuid); }
  catch (e) { await db().from("profiles").delete().eq("uuid", uuid); throw e; }
  const session = await createGuestSession(uuid);
  return { ...session, channel_id: c.id, name: c.name, uuid };
}

/** The person who made it: delete the link (and the call room). */
export async function deleteLink(code: string, p: Profile) {
  const c = await byCode(code);
  if (c.owner !== p.uuid && !(await isJaceStaff(p))) throw new ApiError(403, "Only the person who made this call link can delete it");
  const { data: guests } = await db().from("channel_members").select("uuid, profiles!inner(guest)").eq("channel_id", c.id).eq("profiles.guest", true);
  await db().from("channels").delete().eq("id", c.id);
  const ids = (guests ?? []).map((g) => g.uuid as string);
  if (ids.length) await db().from("profiles").delete().in("uuid", ids).eq("guest", true);
}
