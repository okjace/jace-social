// POST {name, type, size}: a one-time signed URL to upload a file for a message (see lib/uploads.ts)
//   -> {path, token, upload_url, url}; then send the message with attachments: [{url, name, type, size}]
import { ApiError, body, handler, me } from "@/lib/server";
import { signUpload } from "@/lib/uploads";

export const POST = handler(async (req) => {
  const p = await me(req);
  const b = await body<{ name?: string; type?: string; size?: number; avoid?: unknown }>(req);
  if (!b.name) throw new ApiError(400, "name is required");
  // avoid: storage services this browser couldn't upload to (e.g. one whose CORS doesn't allow this site yet)
  const avoid = Array.isArray(b.avoid) ? b.avoid.map(String).filter((x) => /^[a-z0-9]{1,12}$/.test(x)).slice(0, 5) : [];
  return signUpload(p.uuid, String(b.name), String(b.type ?? "application/octet-stream"), Number(b.size), avoid);
});
