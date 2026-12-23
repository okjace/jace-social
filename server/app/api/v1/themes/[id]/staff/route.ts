// POST {verified?, removed?}: Jace staff - the Verified badge, or take a theme out of the store (lib/themes.ts)
import { body, handler, me } from "@/lib/server";
import { staffSet } from "@/lib/themes";

export const POST = handler(async (req, ctx) => staffSet(await me(req), (await ctx.params).id, await body(req)));
