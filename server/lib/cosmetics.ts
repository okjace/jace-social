// Your own cosmetics in Minecraft (supabase/021_cosmetics.sql): a cape for now. The picture is a
// Minecraft cape texture: a PNG twice as wide as it is tall, 64x32 up to 2048x1024 (HD capes),
// or a strip of frames for an animated one (64x32 frames stacked, up to 16).
import { randomBytes } from "node:crypto";
import { ApiError } from "./server";
import { putFile } from "./storage";

const MAX_BYTES = 1024 * 1024;

/** Width and height of a PNG, from its header; null when it isn't a PNG. */
export function pngSize(bytes: Uint8Array): { width: number; height: number } | null {
  const sig = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];
  if (bytes.length < 24 || sig.some((b, i) => bytes[i] !== b)) return null;
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  if (String.fromCharCode(...bytes.slice(12, 16)) !== "IHDR") return null;
  return { width: view.getUint32(16), height: view.getUint32(20) };
}

/** Why this isn't a cape picture, or null when it is one. */
export function capeProblem(width: number, height: number): string | null {
  const ok = width >= 64 && width <= 2048 && (width & (width - 1)) === 0;
  if (!ok) return "A cape is 64, 128, 256, 512, 1024 or 2048 pixels wide";
  const frame = width / 2;
  if (height % frame !== 0 || height / frame < 1 || height / frame > 16)
    return "A cape is twice as wide as it is tall (like 64x32), or up to 16 of those stacked for an animated cape";
  return null;
}

/** Saves the request body (a PNG cape) and returns its public URL. */
export async function uploadCape(req: Request, uuid: string) {
  const type = (req.headers.get("content-type") ?? "").split(";")[0].trim();
  if (type !== "image/png") throw new ApiError(400, "Capes are PNG pictures");
  const bytes = new Uint8Array(await req.arrayBuffer());
  if (!bytes.length) throw new ApiError(400, "The picture is empty");
  if (bytes.length > MAX_BYTES) throw new ApiError(413, "Capes can be up to 1 MB");
  const size = pngSize(bytes);
  if (!size) throw new ApiError(400, "That isn't a PNG picture");
  const problem = capeProblem(size.width, size.height);
  if (problem) throw new ApiError(400, problem);
  return putFile(uuid, "avatars", `capes/${uuid}/${randomBytes(8).toString("hex")}.png`, bytes, type);
}

/** Jace Social writes IDs without dashes, in lower case. */
export const plainId = (id: string) => id.replace(/-/g, "").toLowerCase();
