// Server Discovery (Jace OneClient's list of Minecraft servers), the parts that need no database:
// reading a server address, making sure it's a public one, asking the server whether it's up
// (Minecraft's own server list ping), and the sign-in tokens. Tested by scripts/test-discovery.mjs.
import { createHmac, timingSafeEqual } from "node:crypto";
import dns from "node:dns/promises";
import net from "node:net";

export const DEFAULT_PORT = 25565;

export type Address = { host: string; port: number; text: string };

const HOST_RE = /^(?=.{1,253}$)(?:[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?\.)+[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?$/;
const IPV4_RE = /^(?:25[0-5]|2[0-4]\d|1\d\d|[1-9]?\d)(?:\.(?:25[0-5]|2[0-4]\d|1\d\d|[1-9]?\d)){3}$/;

/** "Play.Example.com:25565" -> { host: "play.example.com", port: 25565, text: "play.example.com" }, or null. */
export function parseAddress(raw: unknown): Address | null {
  if (typeof raw !== "string") return null;
  let s = raw.trim().toLowerCase();
  s = s.replace(/^minecraft:\/\//, "").replace(/\/+$/, "");
  if (!s || s.length > 260 || /\s/.test(s)) return null;
  let host = s, port = DEFAULT_PORT;
  const colon = s.lastIndexOf(":");
  if (colon > 0) {
    const p = s.slice(colon + 1);
    if (!/^\d{1,5}$/.test(p)) return null;
    port = Number(p);
    host = s.slice(0, colon);
  }
  host = host.replace(/\.$/, "");
  if (port < 1 || port > 65535) return null;
  if (!IPV4_RE.test(host) && !HOST_RE.test(host)) return null;
  // a plain word or a made-up ending (".local", ".lan") can never be a public server
  if (!IPV4_RE.test(host) && /\.(local|lan|localhost|internal|home|arpa|invalid|test|example)$/.test(host)) return null;
  return { host, port, text: port === DEFAULT_PORT ? host : `${host}:${port}` };
}

// Addresses that are never a public server: this computer, home and office networks, and the like.
const PRIVATE = new net.BlockList();
for (const [a, bits] of [
  ["0.0.0.0", 8], ["10.0.0.0", 8], ["100.64.0.0", 10], ["127.0.0.0", 8], ["169.254.0.0", 16],
  ["172.16.0.0", 12], ["192.0.0.0", 24], ["192.0.2.0", 24], ["192.168.0.0", 16], ["198.18.0.0", 15],
  ["198.51.100.0", 24], ["203.0.113.0", 24], ["224.0.0.0", 4], ["240.0.0.0", 4],
] as const) PRIVATE.addSubnet(a, bits, "ipv4");
for (const [a, bits] of [["::", 128], ["::1", 128], ["fc00::", 7], ["fe80::", 10], ["ff00::", 8], ["64:ff9b::", 96], ["2001:db8::", 32]] as const)
  PRIVATE.addSubnet(a, bits, "ipv6");

export function isPublicIp(ip: string): boolean {
  const family = net.isIP(ip);
  if (family === 0) return false;
  if (family === 6) {
    const mapped = ip.toLowerCase().match(/^::ffff:(\d+\.\d+\.\d+\.\d+)$/);
    if (mapped) return !PRIVATE.check(mapped[1], "ipv4");
    return !PRIVATE.check(ip, "ipv6");
  }
  return !PRIVATE.check(ip, "ipv4");
}

export type Resolved = { ip: string; port: number; host: string };

/**
 * Where to connect, the way Minecraft finds it: a _minecraft._tcp SRV record when no port was
 * given, then the name's own address. Only public addresses: otherwise null.
 */
export async function resolve(addr: Address, lookup = dns.lookup, resolveSrv = dns.resolveSrv): Promise<Resolved | null> {
  let host = addr.host, port = addr.port;
  if (!net.isIP(host) && port === DEFAULT_PORT) {
    try {
      const srv = await resolveSrv(`_minecraft._tcp.${host}`);
      if (srv.length) {
        const best = [...srv].sort((a, b) => a.priority - b.priority || b.weight - a.weight)[0];
        const target = best.name.replace(/\.$/, "").toLowerCase();
        if (target && (HOST_RE.test(target) || IPV4_RE.test(target))) { host = target; port = best.port; }
      }
    } catch { /* no SRV record */ }
  }
  let ips: string[];
  try {
    ips = net.isIP(host) ? [host] : (await lookup(host, { all: true })).map((r) => r.address);
  } catch {
    return null;
  }
  // every address the name points to must be public (so it can't be switched to a private one)
  if (!ips.length || !ips.every(isPublicIp)) return null;
  return { ip: ips.find((ip) => net.isIPv4(ip)) ?? ips[0], port, host };
}

export type Status = { online: true; motd: string; players: number; max: number; version: string; ms: number } | { online: false };

function varint(n: number): Buffer {
  const out: number[] = [];
  do {
    let b = n & 0x7f;
    n >>>= 7;
    if (n) b |= 0x80;
    out.push(b);
  } while (n);
  return Buffer.from(out);
}

function str(s: string): Buffer {
  const b = Buffer.from(s, "utf8");
  return Buffer.concat([varint(b.length), b]);
}

function packet(id: number, ...parts: Buffer[]): Buffer {
  const body = Buffer.concat([varint(id), ...parts]);
  return Buffer.concat([varint(body.length), body]);
}

/** A varint at off: [value, bytes used], or null when more bytes are needed. */
function readVarint(buf: Buffer, off: number): [number, number] | null {
  let value = 0;
  for (let i = 0; i < 5; i++) {
    if (off + i >= buf.length) return null;
    const b = buf[off + i];
    value |= (b & 0x7f) << (7 * i);
    if (!(b & 0x80)) return [value, i + 1];
  }
  throw new Error("bad varint");
}

/** The server list's text: a plain string or Minecraft's text components, without § codes. */
export function plainText(c: unknown): string {
  if (c == null) return "";
  if (typeof c === "string") return c;
  if (Array.isArray(c)) return c.map(plainText).join("");
  if (typeof c === "object") {
    const o = c as { text?: unknown; extra?: unknown; translate?: unknown };
    return plainText(o.text ?? (typeof o.translate === "string" ? o.translate : "")) + plainText(o.extra);
  }
  return String(c);
}

/** Minecraft's server list ping (status only; nobody joins). */
export function ping(r: Resolved, timeoutMs = 6000, connect = net.connect): Promise<Status> {
  return new Promise((done) => {
    const started = Date.now();
    let buf = Buffer.alloc(0);
    let finished = false;
    const socket = connect({ host: r.ip, port: r.port });
    const end = (s: Status) => {
      if (finished) return;
      finished = true;
      clearTimeout(timer);
      socket.destroy();
      done(s);
    };
    const timer = setTimeout(() => end({ online: false }), timeoutMs);
    socket.on("error", () => end({ online: false }));
    socket.on("close", () => end({ online: false }));
    socket.on("connect", () => {
      const port = Buffer.alloc(2);
      port.writeUInt16BE(r.port);
      // handshake (protocol -1: "just asking"), next state 1 = status; then the status request
      socket.write(Buffer.concat([packet(0, varint(-1), str(r.host), port, varint(1)), packet(0)]));
    });
    socket.on("data", (chunk: Buffer) => {
      buf = Buffer.concat([buf, chunk]);
      if (buf.length > 256 * 1024) return end({ online: false });
      try {
        const len = readVarint(buf, 0);
        if (!len || buf.length < len[1] + len[0]) return;
        const id = readVarint(buf, len[1]);
        if (!id || id[0] !== 0) return end({ online: false });
        const sl = readVarint(buf, len[1] + id[1]);
        if (!sl) return;
        const at = len[1] + id[1] + sl[1];
        const json = JSON.parse(buf.subarray(at, at + sl[0]).toString("utf8"));
        end({
          online: true,
          motd: plainText(json.description).replace(/§./g, "").replace(/\s+/g, " ").trim().slice(0, 200),
          players: Number(json.players?.online) || 0,
          max: Number(json.players?.max) || 0,
          version: plainText(json.version?.name).replace(/§./g, "").slice(0, 60),
          ms: Date.now() - started,
        });
      } catch {
        end({ online: false });
      }
    });
  });
}

// ---- sign-in tokens: who a player is, checked with Mojang once (like joining a server) ----

export type Who = { uuid: string; name: string };
const TOKEN_DAYS = 30;

function sign(key: string, data: string) {
  return createHmac("sha256", `jace-server-discovery:${key}`).update(data).digest("base64url");
}

export function makeToken(key: string, who: Who, now = Date.now()): { token: string; expires_at: string } {
  const exp = now + TOKEN_DAYS * 86400_000;
  const data = Buffer.from(JSON.stringify({ u: who.uuid, n: who.name, e: exp })).toString("base64url");
  return { token: `dsc1.${data}.${sign(key, data)}`, expires_at: new Date(exp).toISOString() };
}

export function readToken(key: string, token: string | null | undefined, now = Date.now()): Who | null {
  if (!token || !token.startsWith("dsc1.")) return null;
  const [, data, mac] = token.split(".");
  if (!data || !mac) return null;
  const want = Buffer.from(sign(key, data)), got = Buffer.from(mac);
  if (want.length !== got.length || !timingSafeEqual(want, got)) return null;
  try {
    const o = JSON.parse(Buffer.from(data, "base64url").toString("utf8")) as { u?: string; n?: string; e?: number };
    if (!o.u || !o.n || !o.e || o.e < now) return null;
    return { uuid: o.u, name: o.n };
  } catch {
    return null;
  }
}

// ---- what players type ----

/** A server's name or description: one line, printable, trimmed; null when it's empty or too long. */
export function cleanLine(raw: unknown, min: number, max: number): string | null {
  if (typeof raw !== "string") return null;
  const s = raw.replace(/§./g, "").replace(/[\u0000-\u001f\u007f\u200b-\u200f\u202a-\u202e\u2066-\u2069]/g, " ").replace(/\s+/g, " ").trim();
  if (s.length < min || s.length > max) return null;
  return s;
}

export const REASONS = {
  broken: "Doesn't work",
  misleading: "Wrong or misleading",
  inappropriate: "Not appropriate",
  scam: "Scam, griefing or cheating",
  other: "Something else",
} as const;
export type Reason = keyof typeof REASONS;
