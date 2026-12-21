// DELETE: take a server out of Server Discovery (the player who added it, or Jace).
// PATCH {name?, address?, description?, popular?}: Jace changes a server (a Featured one, or any; Featured is popular: true).
import { body, handler } from "@/lib/server";
import { editServer, removeServer, requireWho } from "@/lib/discovery";

export const DELETE = handler(async (req, ctx) => removeServer(requireWho(req), (await ctx.params).id));

export const PATCH = handler(async (req, ctx) =>
  editServer(requireWho(req), (await ctx.params).id,
    await body<{ name?: string; address?: string; description?: string; popular?: boolean }>(req)));
