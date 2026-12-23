// Message limits: people can send up to 2000 characters, 30 messages a minute in channels and 20 in
// direct messages. Jace staff and their bots - the official Jace bot, the Jace Server bot (owned by
// @okjace), Jace staff themselves - have none (up to what the database keeps: 100,000 characters,
// supabase/026_long_messages.sql).
import { db, JACE_BOT, type Profile } from "./server";

export const MAX_TEXT = 2000;
export const MAX_TEXT_UNLIMITED = 100_000;

const cache = new Map<string, { at: number; yes: boolean }>();

/** Jace staff, or a bot a Jace staff member owns (the Jace bot too): no message limits. */
export async function unlimited(p: Profile): Promise<boolean> {
  if (p.uuid === JACE_BOT) return true;
  const hit = cache.get(p.uuid);
  if (hit && Date.now() - hit.at < 60_000) return hit.yes;
  const { isJaceStaff } = await import("./jaceBot");
  let yes = false;
  if (p.is_bot) {
    if (p.bot_owner) {
      const { data: owner } = await db().from("profiles").select("*").eq("uuid", p.bot_owner).maybeSingle();
      yes = !!owner && await isJaceStaff(owner as Profile);
    }
  } else {
    yes = await isJaceStaff(p);
  }
  cache.set(p.uuid, { at: Date.now(), yes });
  return yes;
}

/** The longest message this person may send. */
export async function maxText(p: Profile) {
  return (await unlimited(p)) ? MAX_TEXT_UNLIMITED : MAX_TEXT;
}
