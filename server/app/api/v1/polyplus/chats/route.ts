// GET: Poly+ conversations, most recent first {chats: [{id, kind, name, members, unread, last_message}]}.
import { handler, me } from "@/lib/server";
import { polyplusChats } from "@/lib/polyplus";

export const dynamic = "force-dynamic";
export const GET = handler(async (req) => polyplusChats((await me(req)).uuid));
