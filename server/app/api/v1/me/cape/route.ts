// POST (body = a PNG cape texture, Content-Type image/png, up to 1 MB): your cape in Minecraft,
//   seen by everyone with Jace Social and Poly+ (lib/cosmetics.ts)
// DELETE: no Jace Social cape (your Poly+ or Minecraft cape shows again)
import { checkPicture } from "@/lib/automod";
import { uploadCape } from "@/lib/cosmetics";
import { assertCanPost } from "@/lib/moderation";
import { db, handler, me } from "@/lib/server";
import { removeFile } from "@/lib/storage";

export const POST = handler(async (req) => {
  const p = await me(req);
  assertCanPost(p);
  await checkPicture(p, "a cape", "profile");           // Jace's auto moderation (lib/automod.ts)
  const url = await uploadCape(req, p.uuid);
  const old = (p as { cape_url?: string | null }).cape_url;
  await db().from("profiles").update({ cape_url: url }).eq("uuid", p.uuid);
  if (old) await removeFile(old).catch(() => {});
  return { cape_url: url };
});

export const DELETE = handler(async (req) => {
  const p = await me(req);
  const old = (p as { cape_url?: string | null }).cape_url;
  await db().from("profiles").update({ cape_url: null }).eq("uuid", p.uuid);
  if (old) await removeFile(old).catch(() => {});
  return { ok: true };
});
