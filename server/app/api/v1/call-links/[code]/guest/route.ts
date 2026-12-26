// POST {name}: join without an account -> {token, expires_at, channel_id, name, uuid}: a guest
// sign-in (12 hours) that only works for this call.
import { ApiError, body, handler } from "@/lib/server";
import { joinAsGuest } from "@/lib/callLinks";

const recent = new Map<string, number[]>();     // per address on this server instance: 5 guests a 10 minutes

export const POST = handler(async (req, ctx) => {
  const ip = (req.headers.get("x-forwarded-for") ?? "").split(",")[0].trim() || "?";
  const now = Date.now();
  const list = (recent.get(ip) ?? []).filter((t) => now - t < 600_000);
  if (list.length >= 5) throw new ApiError(429, "Too many guests from here - wait a few minutes");
  list.push(now); recent.set(ip, list);
  const b = await body<{ name?: string }>(req);
  return joinAsGuest((await ctx.params).code, String(b.name ?? ""));
});
