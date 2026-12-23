// "Sign in with Jace" (OAuth 2 authorization code flow against jace.company).
// The client secret stays on this server: browsers and apps only ever see our own session tokens.
import { ApiError, siteUrl } from "./server";

/** Jace itself. JACE_URL points it elsewhere for testing (scripts/mock-jace.mjs); never in production. */
export const JACE = (process.env.JACE_URL || "https://jace.company").replace(/\/+$/, "");   // (jaceo.vercel.app until December 2026)

export const jaceConfigured = () => !!(process.env.JACE_OAUTH_CLIENT_ID && process.env.JACE_OAUTH_CLIENT_SECRET);

/** The one redirect URI to register with Jace. */
// The callback address registered for Jace Social at Jace, which Jace's settings can't change: it stays on
// the old address (which still serves the API) after the move to social.jace.company; the callback then
// sends people on to siteUrl(). JACE_CALLBACK_URL overrides it (local testing).
export const jaceCallbackUrl = () => (process.env.JACE_CALLBACK_URL
  || (/^http:\/\/(localhost|127\.0\.0\.1)\b/.test(siteUrl()) ? `${siteUrl()}/api/v1/auth/jace/callback` : "https://jace-social.vercel.app/api/v1/auth/jace/callback"));

export function jaceAuthorizeUrl(state: string) {
  if (!jaceConfigured()) throw new ApiError(503, "Sign in with Jace isn't set up on this server yet");
  return `${JACE}/oauth/authorize?` + new URLSearchParams({
    response_type: "code", client_id: process.env.JACE_OAUTH_CLIENT_ID!, redirect_uri: jaceCallbackUrl(),
    // messages: Jace Social is an official Jace app, so this asks nothing extra (no consent
    // screen) and lets it sync people's Jace messages (lib/jaceSync.ts)
    scope: "profile messages", state,
  });
}

export type JaceUser = {
  sub: string; username: string; picture: string | null; banned: boolean; muted: boolean;
  /** the access token (365 days, no refresh): kept encrypted for syncing messages */
  token: string; scope: string;
};

/** Trade the code from the redirect for the Jace account it belongs to (and its access token). */
export async function jaceUserFromCode(code: string): Promise<JaceUser> {
  const r = await fetch(`${JACE}/api/oauth/token`, {
    method: "POST",
    headers: { "Content-Type": "application/x-www-form-urlencoded" },
    body: new URLSearchParams({
      grant_type: "authorization_code", code, redirect_uri: jaceCallbackUrl(),
      client_id: process.env.JACE_OAUTH_CLIENT_ID!, client_secret: process.env.JACE_OAUTH_CLIENT_SECRET!,
    }),
  });
  const t = await r.json().catch(() => ({}));
  if (!r.ok || !t.access_token) throw new ApiError(401, `Jace sign-in failed (${t.error_description || t.error || r.status})`);
  return jaceUserFromToken(String(t.access_token), String(t.scope ?? ""));
}

/** Who a Jace access token (issued to Jace Social) belongs to, from Jace's userinfo. */
export async function jaceUserFromToken(accessToken: string, scope: string): Promise<JaceUser> {
  const u = await fetch(`${JACE}/api/oauth/userinfo`, { cache: "no-store", headers: { Authorization: `Bearer ${accessToken}` } });
  const d = await u.json().catch(() => ({}));
  if (!u.ok) throw new ApiError(401, "Couldn't read your Jace account");
  // accept the usual OpenID-style names for each field
  const sub = String(d.sub ?? d.id ?? "");
  const username = String(d.preferred_username ?? d.username ?? d.name ?? "").slice(0, 32);
  if (!sub) throw new ApiError(502, "Jace didn't say who you are");
  const picture = typeof (d.picture ?? d.avatar_url ?? d.image) === "string" ? String(d.picture ?? d.avatar_url ?? d.image) : null;
  return { sub, username: username || "Jace user", picture, banned: d.banned === true, muted: d.muted === true,
           token: accessToken, scope };
}

export type JaceModeration = {
  user_id: string; username: string; banned: boolean; ban_reason: string | null; banned_at: string | null; ban_until?: string | null;
  muted: boolean; mute_reason?: string | null; mute_until?: string | null;        // (mute details: Jace from 2026-10-28)
};

/** Jace's moderation API (server to server, with Jace Social's own client id and secret - never a
 *  person's token). Jace logs every ban and unban with the app's name, and won't ban its staff.
 *  -> {ok, data} or {ok: false, error}. Callers must check the person asking is allowed first. */
export async function jaceModeration(action: "ban" | "unban" | "mute" | "unmute" | "status", jaceUserId: string, reason = "",
  minutes?: number | null): Promise<{ ok: true; data: JaceModeration } | { ok: false; status: number; error: string }> {
  const id = process.env.JACE_OAUTH_CLIENT_ID, secret = process.env.JACE_OAUTH_CLIENT_SECRET;
  if (!id || !secret) return { ok: false, status: 0, error: "Jace sign-in isn't set up on this server" };
  try {
    const r = await fetch(`${JACE}/api/oauth/moderation`, {
      method: "POST", cache: "no-store", signal: AbortSignal.timeout(15_000),
      headers: { "Content-Type": "application/json", Authorization: `Basic ${Buffer.from(`${id}:${secret}`).toString("base64")}` },
      body: JSON.stringify({ action, user_id: jaceUserId, reason, ...(minutes ? { duration_minutes: Math.round(minutes) } : {}) }),
    });
    const d = await r.json().catch(() => ({})) as JaceModeration & { error_description?: string; error?: string };
    if (r.ok) return { ok: true, data: d };
    return { ok: false, status: r.status, error: d.error_description || d.error || `Jace answered ${r.status}` };
  } catch {
    return { ok: false, status: 0, error: "Couldn't reach Jace" };
  }
}
