// The Minecraft Chat Bridge (lib/bridge.ts). Sign in with a bridge key (Authorization: Bearer jsb_...) or
// as someone who can manage the server (?server=<id>).
// POST {kind: chat|join|leave|death|advancement, player, uuid?, text?}: from Minecraft to the channel
// GET ?after=<id> -> {after, channel, messages: [{id, name, text}]}: from the channel to Minecraft
import { body, handler } from "@/lib/server";
import { bridgeFor, fromMinecraft, toMinecraft } from "@/lib/bridge";

export const POST = handler(async (req) => fromMinecraft(await bridgeFor(req), await body(req)));
export const GET = handler(async (req) => {
  const after = Number(new URL(req.url).searchParams.get("after") ?? "") || null;
  return toMinecraft(await bridgeFor(req), after);
});
