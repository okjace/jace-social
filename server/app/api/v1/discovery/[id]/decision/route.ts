// POST {choice: "keep" | "remove"}: Jace decides whether a reported server stays in Server Discovery.
import { body, handler } from "@/lib/server";
import { decide, requireWho } from "@/lib/discovery";

export const POST = handler(async (req, ctx) =>
  decide(requireWho(req), (await ctx.params).id, (await body<{ choice?: string }>(req)).choice));
