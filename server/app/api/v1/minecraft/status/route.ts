// GET ?address=play.example.net[:port] -> how a Minecraft server is doing (lib/minecraftPing.ts; kept a minute)
import { handler, me } from "@/lib/server";
import { minecraftStatus } from "@/lib/minecraftPing";

export const GET = handler(async (req) => {
  await me(req);
  return minecraftStatus(new URL(req.url).searchParams.get("address") ?? "");
});
