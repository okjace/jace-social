// POST {verified?, featured?, removed?}: Jace staff - a server in Discovery (lib/socialDiscovery.ts)
import { body, handler, me } from "@/lib/server";
import { staffServer } from "@/lib/socialDiscovery";

export const POST = handler(async (req, ctx) => staffServer(await me(req), (await ctx.params).id, await body(req)));
