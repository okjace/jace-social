// GET (anyone with the link): the call's name, who made it, how many are in it now.
// DELETE: the person who made it deletes the link (and its room and guests).
import { handler, me } from "@/lib/server";
import { deleteLink, linkInfo } from "@/lib/callLinks";

export const GET = handler(async (_req, ctx) => linkInfo((await ctx.params).code));

export const DELETE = handler(async (req, ctx) => {
  await deleteLink((await ctx.params).code, await me(req));
  return { ok: true };
});
