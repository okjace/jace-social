// POST: open the Poly+ direct message with this player (a Minecraft id) -> {id}.
import { handler, me } from "@/lib/server";
import { polyplusOpenDm } from "@/lib/polyplus";

export const POST = handler(async (req, ctx) => polyplusOpenDm((await me(req)).uuid, (await ctx.params).player));
