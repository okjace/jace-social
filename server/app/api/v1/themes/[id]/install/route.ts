// POST: you're using this theme -> {theme} (counts an install; lib/themes.ts)
import { handler, me } from "@/lib/server";
import { install } from "@/lib/themes";

export const POST = handler(async (req, ctx) => install(await me(req), (await ctx.params).id));
