// POST {name, server_id}: link Poly+. The player's own device (the desktop app) has just "joined"
// server_id with Mojang using its Minecraft token; Poly+ checks that with Mojang and gives a Poly+
// token, which is kept encrypted. The Minecraft and Microsoft tokens never come here.
import { ApiError, body, handler, me } from "@/lib/server";
import { polyplusLink } from "@/lib/polyplus";

export const POST = handler(async (req) => {
  const p = await me(req);
  const { name, server_id } = await body<{ name?: string; server_id?: string }>(req);
  if (!name || !server_id) throw new ApiError(400, "name and server_id are required");
  return polyplusLink(p.uuid, name, server_id);
});
