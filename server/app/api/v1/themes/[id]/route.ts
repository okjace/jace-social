// One theme (lib/themes.ts). PATCH {name?, description?, base?, vars?, css?, published?}: your theme.
// DELETE: your theme (or Jace staff: any).
import { body, handler, me } from "@/lib/server";
import { remove, update } from "@/lib/themes";

export const PATCH = handler(async (req, ctx) => update(await me(req), (await ctx.params).id, await body(req)));
export const DELETE = handler(async (req, ctx) => remove(await me(req), (await ctx.params).id));
