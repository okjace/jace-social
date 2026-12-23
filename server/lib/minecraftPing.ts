// Ask a Minecraft: Java Edition server how it's doing - the same "server list ping" the game's server
// list uses: TCP, a handshake, a status request, and a JSON answer (players, version, MOTD, icon).
// Addresses without a port use the _minecraft._tcp SRV record like the game, then 25565.
// Used by the Minecraft Server Status app (lib/apps.ts). Answers are kept for a minute per address.
import net from "node:net";
import { promises as dns } from "node:dns";

export type McStatus = {
  online: boolean; address: string; version?: string; protocol?: number;
  players?: { online: number; max: number; sample: string[] }; motd?: string; icon?: string | null; latency?: number; error?: string;
};

const cache = new Map<string, { at: number; status: McStatus }>();
const FRESH = 60_000;

function varint(n: number) {
  const out: number[] = [];
  do { let b = n & 0x7f; n >>>= 7; if (n) b |= 0x80; out.push(b); } while (n);
  return Buffer.from(out);
}
function readVarint(buf: Buffer, at: number): [number, number] | null {
  let n = 0, shift = 0;
  for (let i = at; i < buf.length && i < at + 5; i++) {
    n |= (buf[i] & 0x7f) << shift; shift += 7;
    if (!(buf[i] & 0x80)) return [n >>> 0, i + 1];
  }
  return null;
}
const packet = (id: number, ...parts: Buffer[]) => { const body = Buffer.concat([varint(id), ...parts]); return Buffer.concat([varint(body.length), body]); };
const mcString = (s: string) => { const b = Buffer.from(s, "utf8"); return Buffer.concat([varint(b.length), b]); };

/** "host", "host:port" -> where to connect (SRV first, like the game). */
async function resolve(address: string): Promise<{ host: string; port: number }> {
  const m = /^(\[[^\]]+\]|[^:]+)(?::(\d{1,5}))?$/.exec(address.trim());
  if (!m) throw new Error("That isn't a server address");
  const host = m[1].replace(/^\[|\]$/g, "");
  if (m[2]) return { host, port: Number(m[2]) };
  try {
    const srv = await dns.resolveSrv(`_minecraft._tcp.${host}`);
    if (srv[0]) return { host: srv[0].name, port: srv[0].port };
  } catch { /* no SRV record */ }
  return { host, port: 25565 };
}

/** Text from a Minecraft chat component (the MOTD), without formatting codes. */
function plain(c: unknown): string {
  if (typeof c === "string") return c.replace(/§./g, "");
  if (!c || typeof c !== "object") return "";
  const o = c as { text?: string; extra?: unknown[] };
  return (plain(o.text ?? "") + (o.extra ?? []).map(plain).join("")).replace(/§./g, "");
}

function ping(host: string, port: number, hostname: string): Promise<McStatus & { raw?: unknown }> {
  return new Promise((done) => {
    const started = Date.now();
    const sock = net.connect({ host, port });
    let buf = Buffer.alloc(0);
    const finish = (s: McStatus) => { sock.destroy(); done(s); };
    sock.setTimeout(5000, () => finish({ online: false, address: hostname, error: "It didn't answer" }));
    sock.on("error", () => finish({ online: false, address: hostname, error: "Couldn't connect" }));
    sock.on("connect", () => {
      const portBuf = Buffer.alloc(2); portBuf.writeUInt16BE(port);
      sock.write(packet(0x00, varint(767), mcString(hostname), portBuf, varint(1)));   // handshake -> status
      sock.write(packet(0x00));                                                         // status request
    });
    sock.on("data", (chunk) => {
      buf = Buffer.concat([buf, chunk]);
      const len = readVarint(buf, 0);
      if (!len || buf.length < len[1] + len[0]) return;                                 // not all of it yet
      const id = readVarint(buf, len[1]);
      const strLen = id && readVarint(buf, id[1]);
      if (!id || !strLen) return finish({ online: false, address: hostname, error: "A strange answer" });
      try {
        const d = JSON.parse(buf.subarray(strLen[1], strLen[1] + strLen[0]).toString("utf8")) as {
          version?: { name?: string; protocol?: number }; players?: { online?: number; max?: number; sample?: { name?: string }[] };
          description?: unknown; favicon?: string;
        };
        finish({
          online: true, address: hostname, latency: Date.now() - started,
          version: d.version?.name?.slice(0, 60), protocol: d.version?.protocol,
          players: { online: d.players?.online ?? 0, max: d.players?.max ?? 0, sample: (d.players?.sample ?? []).map((p) => String(p.name ?? "")).filter((n) => /^\w{1,16}$/.test(n)).slice(0, 12) },
          motd: plain(d.description).slice(0, 200),
          icon: typeof d.favicon === "string" && d.favicon.startsWith("data:image/png;base64,") && d.favicon.length < 40_000 ? d.favicon : null,
        });
      } catch { finish({ online: false, address: hostname, error: "A strange answer" }); }
    });
  });
}

/** A server's status (from the cache if it's under a minute old). */
export async function minecraftStatus(address: string): Promise<McStatus> {
  const key = address.trim().toLowerCase();
  if (!/^[a-z0-9.\-[\]:]{3,100}$/.test(key)) return { online: false, address, error: "That isn't a server address" };
  const hit = cache.get(key);
  if (hit && Date.now() - hit.at < FRESH) return hit.status;
  let status: McStatus;
  try {
    const { host, port } = await resolve(key);
    // no private networks: this runs on Jace Social's server, so it must only reach public servers
    if (/^(localhost|127\.|10\.|192\.168\.|169\.254\.|172\.(1[6-9]|2\d|3[01])\.|0\.|::1|fc|fd)/i.test(host)) throw new Error("Only public servers can be checked");
    const [{ address: ip }] = await dns.lookup(host, { all: true }).catch(() => [{ address: host }]);
    if (/^(127\.|10\.|192\.168\.|169\.254\.|172\.(1[6-9]|2\d|3[01])\.|0\.|::1|f[cd])/i.test(ip)) throw new Error("Only public servers can be checked");
    status = await ping(ip, port, key.split(":")[0]);
  } catch (e) {
    status = { online: false, address, error: (e as Error).message };
  }
  status.address = address.trim();
  cache.set(key, { at: Date.now(), status });
  if (cache.size > 500) cache.delete(cache.keys().next().value!);
  return status;
}
