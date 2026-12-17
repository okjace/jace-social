// POST {message_id}: mark a Poly+ chat read up to that message.
import { body, handler, me } from "@/lib/server";
import { polyplusRead } from "@/lib/polyplus";

export const POST = handler(async (req, ctx) => {
  const p = await me(req);
  const { message_id } = await body<{ message_id?: number }>(req);
  return polyplusRead(p.uuid, (await ctx.params).id, message_id);
});
