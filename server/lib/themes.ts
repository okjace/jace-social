// The Theme Store (supabase/022_themes.sql). Anyone makes themes (their knobs from lib/themeVars.ts
// plus their own CSS) and keeps them private, or publishes them: publishing goes through Jace's auto
// moderation (the name, description and CSS text). Others browse, search and install them. Jace staff
// mark themes Verified or take them down (also from a report: lib/reports.ts).
import { ApiError, db, type Profile } from "./server";
import { assertCanPost } from "./moderation";
import { checkName, checkText } from "./automod";
import { cleanId, profilesById } from "./chat";
import { cleanCss, cleanVars } from "./themeVars";

const BASES = ["dark", "light", "midnight", "forest", "sunset", "ocean", "neon", "mono", "sakura", "aurora", "studio", "zen", "terminal", "arcade"];

type Row = {
  id: string; author: string; name: string; description: string; base: string; vars: Record<string, string>; css: string;
  published: boolean; verified: boolean; removed: boolean; installs: number; created_at: string; updated_at: string;
};

async function isStaff(p: Profile) {
  const { isJaceStaff } = await import("./jaceBot");
  return isJaceStaff(p);
}

async function shape(rows: Row[], viewer: Profile) {
  const authors = await profilesById([...new Set(rows.map((r) => r.author))]);
  return rows.map((r) => ({
    id: r.id, name: r.name, description: r.description, base: r.base, vars: r.vars, css: r.css, has_css: !!r.css.trim(),
    published: r.published, verified: r.verified, removed: r.removed, installs: r.installs, updated_at: r.updated_at,
    author: authors[r.author] ? { uuid: r.author, name: authors[r.author].name, avatar_url: authors[r.author].avatar_url } : null,
    mine: r.author === viewer.uuid,
  }));
}

function missingTable(error: { message?: string; code?: string } | null) {
  if (!error) return;
  if (error.code === "42P01" || error.code === "PGRST205" || /does not exist|schema cache/i.test(error.message ?? ""))
    throw new ApiError(503, "The Theme Store isn't set up yet - run supabase/022_themes.sql");
  if (error.code === "42501" || /permission denied/i.test(error.message ?? ""))
    throw new ApiError(503, "The Theme Store can't reach its table yet - run supabase/024_grants.sql");
  throw new ApiError(500, `The Theme Store had a problem: ${error.message ?? "unknown"}`);
}

/** The store: published themes (search by name or description; popular, new or verified first). */
export async function listStore(viewer: Profile, q: string, sort: string) {
  let query = db().from("themes").select("*").eq("published", true).eq("removed", false).limit(60);
  const term = q.trim().replace(/[%_,()]/g, "");
  if (term) query = query.or(`name.ilike.%${term}%,description.ilike.%${term}%`);
  if (sort === "new") query = query.order("updated_at", { ascending: false });
  else if (sort === "verified") query = query.order("verified", { ascending: false }).order("installs", { ascending: false });
  else query = query.order("installs", { ascending: false }).order("updated_at", { ascending: false });
  const { data, error } = await query;
  missingTable(error);
  return { themes: await shape((data ?? []) as Row[], viewer), staff: await isStaff(viewer) };
}

/** Your own themes, published or not. */
export async function listMine(viewer: Profile) {
  const { data, error } = await db().from("themes").select("*").eq("author", viewer.uuid).order("updated_at", { ascending: false }).limit(100);
  missingTable(error);
  return { themes: await shape((data ?? []) as Row[], viewer) };
}

async function get(id: string): Promise<Row> {
  const { data, error } = await db().from("themes").select("*").eq("id", cleanId(id)).maybeSingle();
  missingTable(error);
  if (!data) throw new ApiError(404, "Theme not found");
  return data as Row;
}

type Input = { name?: unknown; description?: unknown; base?: unknown; vars?: unknown; css?: unknown; published?: unknown };

function fields(b: Input, old?: Row) {
  const name = b.name !== undefined ? String(b.name ?? "").trim() : old?.name ?? "";
  if (!name) throw new ApiError(400, "Give your theme a name");
  if (name.length > 40) throw new ApiError(400, "Theme names can be up to 40 characters");
  const description = b.description !== undefined ? String(b.description ?? "").trim().slice(0, 300) : old?.description ?? "";
  const base = b.base !== undefined ? (BASES.includes(String(b.base)) ? String(b.base) : "dark") : old?.base ?? "dark";
  const vars = b.vars !== undefined ? cleanVars(b.vars) : old?.vars ?? {};
  const css = b.css !== undefined ? cleanCss(b.css) : old?.css ?? "";
  return { name, description, base, vars, css };
}

/** Published themes are public: Jace's auto moderation checks what others will read. */
async function checkPublic(p: Profile, f: { name: string; description: string; css: string }) {
  assertCanPost(p);
  await checkName(p, "a theme name", f.name);
  await checkText(p, "a theme", f.description, f.css.replace(/[{};:#().,>~+*\[\]"'=-]/g, " "));
}

export async function create(p: Profile, b: Input) {
  const f = fields(b);
  const { count } = await db().from("themes").select("id", { count: "exact", head: true }).eq("author", p.uuid);
  if ((count ?? 0) >= 50) throw new ApiError(400, "You can have up to 50 themes - delete one first");
  const published = b.published === true;
  if (published) await checkPublic(p, f);
  const { data, error } = await db().from("themes").insert({ author: p.uuid, ...f, published }).select("*").single();
  missingTable(error);
  return { theme: (await shape([data as Row], p))[0] };
}

export async function update(p: Profile, id: string, b: Input) {
  const old = await get(id);
  if (old.author !== p.uuid) throw new ApiError(403, "That's someone else's theme");
  const f = fields(b, old);
  const published = b.published !== undefined ? b.published === true : old.published;
  if (published && old.removed) throw new ApiError(403, "Jace staff took this theme down, so it can't go back in the store");
  if (published) await checkPublic(p, f);
  const { data, error } = await db().from("themes").update({ ...f, published, updated_at: new Date().toISOString() }).eq("id", old.id).select("*").single();
  missingTable(error);
  return { theme: (await shape([data as Row], p))[0] };
}

export async function remove(p: Profile, id: string) {
  const old = await get(id);
  if (old.author !== p.uuid && !(await isStaff(p))) throw new ApiError(403, "That's someone else's theme");
  await db().from("themes").delete().eq("id", old.id);
  return { ok: true };
}

/** Someone used it: one more install (shown in the store). */
export async function install(p: Profile, id: string) {
  const t = await get(id);
  if ((!t.published || t.removed) && t.author !== p.uuid) throw new ApiError(404, "Theme not found");
  if (t.author !== p.uuid) await db().from("themes").update({ installs: t.installs + 1 }).eq("id", t.id);
  return { theme: (await shape([t], p))[0] };
}

/** Jace staff: Verified badge, or take it out of the store (or put it back). */
export async function staffSet(p: Profile, id: string, b: { verified?: unknown; removed?: unknown }) {
  if (!(await isStaff(p))) throw new ApiError(403, "Only Jace staff can do that");
  const t = await get(id);
  const patch: Record<string, unknown> = {};
  if (typeof b.verified === "boolean") patch.verified = b.verified;
  if (typeof b.removed === "boolean") { patch.removed = b.removed; if (b.removed) patch.published = false; }
  const { data } = await db().from("themes").update(patch).eq("id", t.id).select("*").single();
  return { theme: (await shape([data as Row], p))[0] };
}
