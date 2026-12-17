// GET ?before=<message id>: a Poly+ chat's messages, oldest first {messages, me}.
// POST {content}: send one (up to 512 characters, Poly+'s limit).
import { body, handler, me } from "@/lib/server";
import { polyplusMessages, polyplusSend } from "@/lib/polyplus";

export const dynamic = "force-dynamic";
export const GET = handler(async (req, ctx) =>
  polyplusMessages((await me(req)).uuid, (await ctx.params).id, new URL(req.url).searchParams.get("before")));
export const POST = handler(async (req, ctx) => {
  const p = await me(req);
  const { content } = await body<{ content?: string }>(req);
  return polyplusSend(p.uuid, (await ctx.params).id, content);
});
