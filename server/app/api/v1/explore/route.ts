// Discovery (lib/socialDiscovery.ts): GET ?tab=servers|bots|apps&q=&tag= -> {servers | bots | apps, tags, staff}
import { handler, me } from "@/lib/server";
import { listApps, listBots, listServers } from "@/lib/socialDiscovery";

export const GET = handler(async (req) => {
  const p = await me(req);
  const sp = new URL(req.url).searchParams;
  const tab = sp.get("tab") ?? "servers", q = sp.get("q") ?? "", tag = sp.get("tag") ?? "";
  return tab === "bots" ? listBots(p, q, tag) : tab === "apps" ? listApps() : listServers(p, q, tag);
});
