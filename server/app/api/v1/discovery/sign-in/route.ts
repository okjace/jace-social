// Sign in to Server Discovery the way joining a Minecraft server works: POST /api/v1/auth/start
// gives a server id, the game tells Mojang it joined it, then this asks Mojang (hasJoined).
// No Jace Social account is made: the answer is only a token saying who this player is.
import { ApiError, body, db, handler } from "@/lib/server";
import { isModerator, tokenFor } from "@/lib/discovery";

export const POST = handler(async (req) => {
  const { name, server_id } = await body<{ name?: string; server_id?: string }>(req);
  if (!name || !server_id) throw new ApiError(400, "name and server_id are required");
  const { data: challenge } = await db().from("auth_challenges").delete().eq("server_id", server_id)
    .select("created_at").maybeSingle();
  if (!challenge || Date.now() - new Date(challenge.created_at).getTime() > 5 * 60_000)
    throw new ApiError(400, "Sign-in expired - try again");
  const r = await fetch("https://sessionserver.mojang.com/session/minecraft/hasJoined?" +
    new URLSearchParams({ username: name, serverId: server_id }));
  if (r.status !== 200) throw new ApiError(401, "Minecraft couldn't confirm this account. Start the game from your launcher again.");
  const mc = await r.json() as { id: string; name: string };
  const who = { uuid: mc.id, name: mc.name };
  return { ...tokenFor(who), uuid: who.uuid, name: who.name, moderator: isModerator(who) };
});
