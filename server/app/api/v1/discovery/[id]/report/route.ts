// POST {reason, details}: report a server in Server Discovery (one report per player per server).
import { body, handler } from "@/lib/server";
import { report, requireWho } from "@/lib/discovery";

export const POST = handler(async (req, ctx) =>
  report(requireWho(req), (await ctx.params).id, await body<{ reason?: string; details?: string }>(req)));
