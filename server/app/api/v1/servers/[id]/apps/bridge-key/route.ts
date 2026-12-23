// POST: a new bridge key for the Minecraft Chat Bridge -> {key} (shown once; lib/bridge.ts)
import { handler, me } from "@/lib/server";
import { newBridgeKey } from "@/lib/bridge";

export const POST = handler(async (req, ctx) => newBridgeKey(await me(req), (await ctx.params).id));
