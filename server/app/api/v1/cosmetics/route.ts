// GET ?players=<id>,<id>,... (Minecraft IDs, with or without dashes, up to 100):
//   { capes: { <id without dashes>: <cape picture URL> } } - only players who have one.
// The Jace Social mod asks this (through Jace OneClient) for the players around you in game.
import { plainId } from "@/lib/cosmetics";
import { ApiError, db, handler, me } from "@/lib/server";

export const GET = handler(async (req) => {
  await me(req);
  const raw = new URL(req.url).searchParams.get("players") ?? "";
  const ids = [...new Set(raw.split(",").map((id) => plainId(id.trim())).filter((id) => /^[0-9a-f]{32}$/.test(id)))];
  if (ids.length > 100) throw new ApiError(400, "Ask for up to 100 players at a time");
  if (!ids.length) return { capes: {} };
  const { data } = await db().from("profiles").select("uuid, cape_url").in("uuid", ids).not("cape_url", "is", null);
  const capes: Record<string, string> = {};
  for (const row of data ?? []) if (row.cape_url) capes[plainId(row.uuid)] = row.cape_url;
  return { capes };
});
