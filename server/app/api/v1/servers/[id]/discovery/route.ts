// A server in Discovery (lib/socialDiscovery.ts), for people who can manage it.
// GET -> {listing, tags}      POST {on, summary?, tags?} -> {discovery}: listed (after auto moderation) or off
import { body, handler, me } from "@/lib/server";
import { serverListing, setServerListing } from "@/lib/socialDiscovery";

export const GET = handler(async (req, ctx) => serverListing(await me(req), (await ctx.params).id));
export const POST = handler(async (req, ctx) => setServerListing(await me(req), (await ctx.params).id, await body(req)));
