// GET: Poly+ friends {friends, incoming, outgoing} with names and faces.
import { handler, me } from "@/lib/server";
import { polyplusFriends } from "@/lib/polyplus";

export const dynamic = "force-dynamic";
export const GET = handler(async (req) => polyplusFriends((await me(req)).uuid));
