// POST: signed in (your account, or this link's guest): be let into the call -> {channel_id, name}
import { handler, me } from "@/lib/server";
import { joinLink } from "@/lib/callLinks";

export const POST = handler(async (req, ctx) => joinLink((await ctx.params).code, await me(req)));
