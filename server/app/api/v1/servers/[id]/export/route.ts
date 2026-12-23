// GET: this server's setup as a server file (people who can manage it; lib/serverFile.ts)
import { handler, me } from "@/lib/server";
import { exportServer } from "@/lib/serverFile";

export const GET = handler(async (req, ctx) => exportServer(await me(req), (await ctx.params).id));
