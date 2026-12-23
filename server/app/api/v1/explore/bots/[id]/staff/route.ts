// POST {verified?, featured?, removed?}: Jace staff - a bot in Discovery (lib/socialDiscovery.ts)
import { body, handler, me } from "@/lib/server";
import { staffBot } from "@/lib/socialDiscovery";

export const POST = handler(async (req, ctx) => staffBot(await me(req), (await ctx.params).id, await body(req)));
