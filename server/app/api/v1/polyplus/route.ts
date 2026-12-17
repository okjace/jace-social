// GET: is Poly+ linked ({linked, available, name?, uuid?, linked_at?}). DELETE: unlink it.
// Poly+ is Polyfrost's friends and chat service (lib/polyplus.ts).
import { handler, me } from "@/lib/server";
import { polyplusState, polyplusUnlink } from "@/lib/polyplus";

export const dynamic = "force-dynamic";
export const GET = handler(async (req) => polyplusState((await me(req)).uuid));
export const DELETE = handler(async (req) => polyplusUnlink((await me(req)).uuid));
