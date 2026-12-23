// A server's apps (lib/apps.ts; supabase/023_discovery.sql server_apps), for people who can manage it.
// GET -> {apps: [{app, config, created_at}]}     POST {app, config?} -> install (or change its settings)
// DELETE ?app= -> uninstall
import { ApiError, body, db, handler, me } from "@/lib/server";
import { cleanId, requireRole } from "@/lib/chat";
import { appById } from "@/lib/apps";

export const GET = handler(async (req, ctx) => {
  const p = await me(req);
  const id = cleanId((await ctx.params).id);
  await requireRole(id, p.uuid, "admin");
  const { data, error } = await db().from("server_apps").select("app, config, created_at").eq("server_id", id);
  if (error) throw new ApiError(503, "Apps aren't set up yet - run supabase/023_discovery.sql");
  return { apps: data ?? [] };
});

export const POST = handler(async (req, ctx) => {
  const p = await me(req);
  const id = cleanId((await ctx.params).id);
  await requireRole(id, p.uuid, "admin");
  const b = await body<{ app?: string; config?: Record<string, unknown> }>(req);
  const app = appById(String(b.app ?? ""));
  if (!app) throw new ApiError(404, "No such app");
  const config = b.config && typeof b.config === "object" ? b.config : {};
  if (JSON.stringify(config).length > 4000) throw new ApiError(400, "Too many settings");
  const { error } = await db().from("server_apps").upsert({ server_id: id, app: app.id, config, installed_by: p.uuid });
  if (error) throw new ApiError(503, "Apps aren't set up yet - run supabase/023_discovery.sql");
  return { ok: true, app: app.id };
});

export const DELETE = handler(async (req, ctx) => {
  const p = await me(req);
  const id = cleanId((await ctx.params).id);
  await requireRole(id, p.uuid, "admin");
  await db().from("server_apps").delete().eq("server_id", id).eq("app", String(new URL(req.url).searchParams.get("app") ?? ""));
  return { ok: true };
});
