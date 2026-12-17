// POST {accept: true|false}: answer a Poly+ friend request.
import { body, handler, me } from "@/lib/server";
import { polyplusAnswer } from "@/lib/polyplus";

export const POST = handler(async (req, ctx) => {
  const p = await me(req);
  const { accept } = await body<{ accept?: boolean }>(req);
  return polyplusAnswer(p.uuid, (await ctx.params).id, accept !== false);
});
