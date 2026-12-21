// DELETE: take a server out of Server Discovery (the player who added it, or Jace).
import { handler } from "@/lib/server";
import { removeServer, requireWho } from "@/lib/discovery";

export const DELETE = handler(async (req, ctx) => removeServer(requireWho(req), (await ctx.params).id));
