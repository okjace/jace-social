// GET: your call links. POST {name?}: make one -> {code, url, channel_id, name} (lib/callLinks.ts)
import { body, handler, me } from "@/lib/server";
import { createLink, myLinks } from "@/lib/callLinks";

export const GET = handler(async (req) => ({ links: await myLinks(await me(req)) }));

export const POST = handler(async (req) => {
  const p = await me(req);
  const b = await body<{ name?: string }>(req).catch(() => ({} as { name?: string }));
  return createLink(p, typeof b.name === "string" ? b.name : undefined);
});
