// POST {on, summary?, tags?}: your bot in Discovery -> {discovery} (lib/socialDiscovery.ts; auto moderation first)
import { body, handler, me } from "@/lib/server";
import { setBotListing } from "@/lib/socialDiscovery";

export const POST = handler(async (req, ctx) => setBotListing(await me(req), (await ctx.params).id, await body(req)));
