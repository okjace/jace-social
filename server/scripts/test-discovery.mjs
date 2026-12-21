// Test of Server Discovery (lib/discovery.ts, lib/discoveryCore.ts, app/api/v1/discovery) with no
// real database or network: a stand-in for Supabase's REST API (just what Server Discovery uses),
// a stand-in Minecraft server for the server list ping, and the route handlers called directly.
//   cd server && npx tsx scripts/test-discovery.mjs
import assert from "node:assert/strict";
import http from "node:http";
import net from "node:net";

// ---- a Minecraft server that answers the server list ping ----
function varint(n) { const o = []; do { let b = n & 0x7f; n >>>= 7; if (n) b |= 0x80; o.push(b); } while (n); return Buffer.from(o); }
const mc = net.createServer((sock) => {
  let got = Buffer.alloc(0);
  sock.on("data", (d) => {
    got = Buffer.concat([got, d]);
    if (got.includes(Buffer.from([1, 0]), 3)) {          // handshake, then the status request
      const json = Buffer.from(JSON.stringify({
        version: { name: "Paper 26.4", protocol: 775 }, players: { max: 50, online: 7 },
        description: { text: "§aHello ", extra: [{ text: "world" }] },
      }));
      const body = Buffer.concat([varint(0), varint(json.length), json]);
      sock.write(Buffer.concat([varint(body.length), body]));
    }
  });
  sock.on("error", () => {});
});
await new Promise((r) => mc.listen(0, "127.0.0.1", r));
const mcPort = mc.address().port;

// ---- Supabase's REST API, for the tables Server Discovery touches ----
const tables = { bot_storage: [], profiles: [] };
const KEYS = { bot_storage: ["bot", "scope", "key"] };
function matches(row, params) {
  for (const [k, v] of params) {
    if (["select", "offset", "limit", "order", "on_conflict", "columns"].includes(k)) continue;
    const [op, ...rest] = v.split(".");
    const want = rest.join(".");
    const have = row[k] == null ? "" : String(row[k]);
    if (op === "eq" && have !== want) return false;
    if (op === "like" || op === "ilike") {
      const re = new RegExp("^" + want.replace(/[.+?^${}()|[\]\\]/g, "\\$&").replace(/[%*]/g, ".*") + "$", op === "ilike" ? "i" : "");
      if (!re.test(have)) return false;
    }
  }
  return true;
}
const rest = http.createServer(async (req, res) => {
  const url = new URL(req.url, "http://x");
  const table = url.pathname.replace("/rest/v1/", "");
  const rows = tables[table] ?? (tables[table] = []);
  let body = "";
  for await (const c of req) body += c;
  const send = (status, data) => { res.writeHead(status, { "Content-Type": "application/json" }); res.end(JSON.stringify(data)); };
  const params = [...url.searchParams.entries()];
  const single = (req.headers.accept ?? "").includes("vnd.pgrst.object");
  if (req.method === "GET") {
    let out = rows.filter((r) => matches(r, params));
    const off = Number(url.searchParams.get("offset") ?? 0), lim = url.searchParams.get("limit");
    out = out.slice(off, lim ? off + Number(lim) : undefined);
    if (single) return out.length ? send(200, out[0]) : send(406, { code: "PGRST116", message: "0 rows" });
    return send(200, out);
  }
  if (req.method === "POST") {
    const items = [].concat(JSON.parse(body));
    for (const item of items) {
      const k = KEYS[table];
      const i = k ? rows.findIndex((r) => k.every((f) => r[f] === item[f])) : -1;
      if (i >= 0) rows[i] = { ...rows[i], ...item }; else rows.push(item);
    }
    return send(201, items);
  }
  if (req.method === "DELETE") {
    const gone = rows.filter((r) => matches(r, params));
    tables[table] = rows.filter((r) => !gone.includes(r));
    return send(200, gone);
  }
  send(405, {});
});
await new Promise((r) => rest.listen(0, "127.0.0.1", r));
process.env.SUPABASE_URL = `http://127.0.0.1:${rest.address().port}`;
process.env.SUPABASE_SECRET_KEY = "test-secret";

const core = await import("../lib/discoveryCore.ts");
const lib = await import("../lib/discovery.ts");
const list = await import("../app/api/v1/discovery/route.ts");
const one = await import("../app/api/v1/discovery/[id]/route.ts");
const reportRoute = await import("../app/api/v1/discovery/[id]/report/route.ts");
const decisionRoute = await import("../app/api/v1/discovery/[id]/decision/route.ts");
const reportsRoute = await import("../app/api/v1/discovery/reports/route.ts");

// ---- the parts with no database ----
assert.deepEqual(core.parseAddress("Play.Example.COM"), { host: "play.example.com", port: 25565, text: "play.example.com" });
assert.deepEqual(core.parseAddress("play.example.com:25566"), { host: "play.example.com", port: 25566, text: "play.example.com:25566" });
assert.equal(core.parseAddress("play.example.com:25565").text, "play.example.com");
assert.equal(core.parseAddress("1.2.3.4").text, "1.2.3.4");
for (const bad of ["", "localhost", "my server", "a:99999", "x.local", "http://a.com/x", "a..b", "-a.com", "a.com:", 5, null])
  assert.equal(core.parseAddress(bad), null, `should refuse ${bad}`);
for (const ip of ["127.0.0.1", "10.1.2.3", "192.168.1.1", "172.20.0.1", "169.254.1.1", "::1", "fd00::1", "::ffff:10.0.0.1", "0.0.0.0", "100.64.0.1"])
  assert.equal(core.isPublicIp(ip), false, ip);
for (const ip of ["8.8.8.8", "172.32.0.1", "2606:4700::1", "::ffff:1.1.1.1"]) assert.equal(core.isPublicIp(ip), true, ip);

const fakeLookup = (ips) => async () => ips.map((address) => ({ address, family: net.isIP(address) }));
const noSrv = async () => { throw new Error("none"); };
assert.equal(await core.resolve(core.parseAddress("evil.example.com"), fakeLookup(["127.0.0.1"]), noSrv), null);
assert.equal(await core.resolve(core.parseAddress("mixed.example.com"), fakeLookup(["8.8.8.8", "10.0.0.1"]), noSrv), null);
assert.deepEqual(await core.resolve(core.parseAddress("ok.example.com"), fakeLookup(["8.8.8.8"]), noSrv), { ip: "8.8.8.8", port: 25565, host: "ok.example.com" });
const srv = async () => [{ name: "node1.example.net.", port: 25570, priority: 0, weight: 5 }];
assert.deepEqual(await core.resolve(core.parseAddress("srv.example.com"), fakeLookup(["8.8.4.4"]), srv), { ip: "8.8.4.4", port: 25570, host: "node1.example.net" });
assert.equal(await core.resolve(core.parseAddress("10.0.0.5"), fakeLookup([]), noSrv), null);

const status = await core.ping({ ip: "127.0.0.1", port: mcPort, host: "localhost" });
assert.equal(status.online, true);
assert.equal(status.motd, "Hello world");
assert.equal(status.players, 7);
assert.equal(status.max, 50);
assert.equal(status.version, "Paper 26.4");
const closed = net.createServer(); await new Promise((r) => closed.listen(0, "127.0.0.1", r));
const closedPort = closed.address().port; closed.close();
assert.equal((await core.ping({ ip: "127.0.0.1", port: closedPort, host: "x" }, 2000)).online, false);
const silent = net.createServer((s) => s.on("error", () => {})); await new Promise((r) => silent.listen(0, "127.0.0.1", r));
assert.equal((await core.ping({ ip: "127.0.0.1", port: silent.address().port, host: "x" }, 500)).online, false);
silent.close();

const t = core.makeToken("k", { uuid: "abc", name: "Steve" });
assert.deepEqual(core.readToken("k", t.token), { uuid: "abc", name: "Steve" });
assert.equal(core.readToken("other", t.token), null);
assert.equal(core.readToken("k", t.token.slice(0, -2) + "xx"), null);
assert.equal(core.readToken("k", t.token, Date.now() + 31 * 86400_000), null);
assert.equal(core.cleanLine("  a\u0000b  §lc ", 1, 10), "a b c");
assert.equal(core.cleanLine("x".repeat(11), 1, 10), null);
console.log("core: ok");

// ---- the API, with the database stand-in ----
// every address resolves to the stand-in server, except ones with "down" or "private" in them
lib.network.resolve = async (addr) => addr.host.includes("private") ? null : { ip: "127.0.0.1", port: addr.host.includes("down") ? closedPort : mcPort, host: addr.host };

const tok = (uuid, name) => lib.tokenFor({ uuid, name }).token;
const steve = tok("11111111111111111111111111111111", "Steve");
const alex = tok("22222222222222222222222222222222", "Alex");
const sam = tok("33333333333333333333333333333333", "Sam");
const jace = tok("44444444444444444444444444444444", "okjacee");
async function call(route, method, token, { id, body } = {}) {
  const req = new Request("http://x/api", {
    method, headers: { ...(token ? { Authorization: `Bearer ${token}` } : {}), "Content-Type": "application/json" },
    body: body ? JSON.stringify(body) : undefined,
  });
  const res = await route[method](req, { params: Promise.resolve({ id }) });
  return { status: res.status, data: await res.json() };
}

let r = await call(list, "GET", null);
assert.equal(r.status, 200);
assert.equal(r.data.you, null);
assert.ok(r.data.servers.length >= 10);
assert.ok(r.data.servers.some((s) => s.address === "mcplay.jace.company" && s.popular));
assert.ok(r.data.servers.every((s) => s.reports === undefined));
assert.equal((await call(list, "POST", null, { body: { name: "x", address: "a.com" } })).status, 401);
assert.equal((await call(list, "GET", "dsc1.bad.token")).data.you, null);

// adding servers
r = await call(list, "POST", steve, { body: { name: "Steve's SMP", address: "smp.steve.net", description: "Survival with friends" } });
assert.equal(r.status, 200, JSON.stringify(r.data));
const steveId = r.data.server.id;
assert.equal(r.data.server.by, "Steve");
assert.equal(r.data.status.players, 7);
r = await call(list, "POST", steve, { body: { name: "Another", address: "two.steve.net" } });
assert.equal(r.status, 409, "one server each");
r = await call(list, "POST", alex, { body: { name: "Copy", address: "SMP.steve.net:25565" } });
assert.equal(r.status, 409, "same address");
r = await call(list, "POST", alex, { body: { name: "Hypixel again", address: "mc.hypixel.net" } });
assert.equal(r.status, 409, "a popular server's address");
assert.equal((await call(list, "POST", alex, { body: { name: "Down", address: "down.alex.net" } })).status, 400);
assert.equal((await call(list, "POST", alex, { body: { name: "Home", address: "private.alex.net" } })).status, 400);
assert.equal((await call(list, "POST", alex, { body: { name: "Home", address: "localhost" } })).status, 400);
assert.equal((await call(list, "POST", alex, { body: { name: "A", address: "alex.net" } })).status, 400, "name too short");
r = await call(list, "POST", alex, { body: { name: "Alex Land", address: "alex.net" } });
assert.equal(r.status, 200);
const alexId = r.data.server.id;

r = await call(list, "GET", steve);
assert.equal(r.data.you.listed, steveId);
assert.equal(r.data.you.moderator, false);
assert.ok(r.data.servers.some((s) => s.id === steveId && !s.popular));

// reports
assert.equal((await call(reportRoute, "POST", steve, { id: steveId, body: { reason: "broken" } })).status, 400, "not your own");
assert.equal((await call(reportRoute, "POST", alex, { id: steveId, body: { reason: "nope" } })).status, 400);
assert.equal((await call(reportRoute, "POST", alex, { id: steveId, body: { reason: "scam", details: "they took my stuff" } })).status, 200);
assert.equal((await call(reportRoute, "POST", alex, { id: steveId, body: { reason: "scam" } })).status, 409, "one report each");
assert.equal((await call(reportRoute, "POST", sam, { id: steveId, body: { reason: "inappropriate" } })).status, 200);
assert.equal((await call(reportRoute, "POST", sam, { id: "hypixel", body: { reason: "broken" } })).status, 200);
assert.equal((await call(reportRoute, "POST", sam, { id: "nosuch", body: { reason: "broken" } })).status, 404);
assert.deepEqual((await call(list, "GET", sam)).data.you.reported.sort(), [steveId, "hypixel"].sort());

// only Jace sees and decides
assert.equal((await call(reportsRoute, "GET", steve)).status, 403);
assert.equal((await call(decisionRoute, "POST", steve, { id: steveId, body: { choice: "remove" } })).status, 403);
r = await call(list, "GET", jace);
assert.equal(r.data.you.moderator, true);
assert.equal(r.data.open_reports, 2);
assert.equal(r.data.servers.find((s) => s.id === steveId).reports, 2);
r = await call(reportsRoute, "GET", jace);
assert.equal(r.status, 200);
assert.equal(r.data.servers[0].server.id, steveId);
assert.equal(r.data.servers[0].reports.length, 2);
assert.equal(r.data.servers[0].reports.find((x) => x.name === "Alex").details, "they took my stuff");

// keep Hypixel: its report goes, it stays
assert.equal((await call(decisionRoute, "POST", jace, { id: "hypixel", body: { choice: "keep" } })).status, 200);
r = await call(list, "GET", jace);
assert.equal(r.data.open_reports, 1);
assert.ok(r.data.servers.some((s) => s.id === "hypixel"));
// take Steve's out: gone from the list, its address can't come back, Steve can add another
assert.equal((await call(decisionRoute, "POST", jace, { id: steveId, body: { choice: "remove" } })).status, 200);
r = await call(list, "GET", steve);
assert.ok(!r.data.servers.some((s) => s.id === steveId));
assert.equal(r.data.you.listed, null);
assert.equal((await call(list, "POST", sam, { body: { name: "Steve's SMP 2", address: "smp.steve.net" } })).status, 403);
assert.equal((await call(reportRoute, "POST", sam, { id: steveId, body: { reason: "broken" } })).status, 404);
assert.equal((await call(list, "POST", steve, { body: { name: "Steve's New", address: "new.steve.net" } })).status, 200);
assert.equal((await call(reportsRoute, "GET", jace)).data.servers.length, 0);

// taking out your own server; someone else can't
assert.equal((await call(one, "DELETE", steve, { id: alexId })).status, 403);
assert.equal((await call(one, "DELETE", alex, { id: alexId })).status, 200);
r = await call(list, "GET", alex);
assert.ok(!r.data.servers.some((s) => s.id === alexId));
assert.equal(r.data.you.listed, null);
assert.equal((await call(list, "POST", alex, { body: { name: "Alex Land", address: "alex.net" } })).status, 200, "can add it again");

// Jace removes a popular one, and adds servers of his own as popular ones
assert.equal((await call(one, "DELETE", jace, { id: "minemen" })).status, 200);
r = await call(list, "GET", null);
assert.ok(!r.data.servers.some((s) => s.id === "minemen"));
r = await call(list, "POST", jace, { body: { name: "Jace Pick", address: "pick.jace.net" } });
assert.equal(r.status, 200);
assert.equal(r.data.server.popular, true);
assert.equal(r.data.server.by, "Jace");
assert.equal((await call(list, "POST", jace, { body: { name: "Jace Pick 2", address: "pick2.jace.net" } })).status, 200, "Jace has no limit");

// Jace edits Popular servers: name, address, description, Popular or not; nobody else can
assert.equal((await call(one, "PATCH", steve, { id: "hypixel", body: { name: "Hacked" } })).status, 403);
assert.equal((await call(one, "PATCH", null, { id: "hypixel", body: { name: "Hacked" } })).status, 401);
r = await call(one, "PATCH", jace, { id: "hypixel", body: { name: "Hypixel Network", description: "Minigames!" } });
assert.equal(r.status, 200, JSON.stringify(r.data));
r = await call(list, "GET", null);
let hy = r.data.servers.find((s) => s.id === "hypixel");
assert.equal(hy.name, "Hypixel Network");
assert.equal(hy.description, "Minigames!");
assert.equal(hy.address, "mc.hypixel.net");
assert.equal(hy.popular, true);
assert.equal((await call(one, "PATCH", jace, { id: "hypixel", body: { address: "down.hypixel.net" } })).status, 400, "new address must answer");
assert.equal((await call(one, "PATCH", jace, { id: "hypixel", body: { address: "play.wynncraft.com" } })).status, 409, "another server's address");
assert.equal((await call(one, "PATCH", jace, { id: "hypixel", body: { name: "x" } })).status, 400);
assert.equal((await call(one, "PATCH", jace, { id: "hypixel", body: { popular: "yes" } })).status, 400);
r = await call(one, "PATCH", jace, { id: "hypixel", body: { address: "hypixel.net" } });
assert.equal(r.status, 200);
assert.equal((await call(list, "GET", null)).data.servers.find((s) => s.id === "hypixel").address, "hypixel.net");
// a player's server made Popular, and a Popular one moved to From players
r = await call(list, "GET", null);
const alexNow = r.data.servers.find((s) => s.by === "Alex");
assert.equal((await call(one, "PATCH", jace, { id: alexNow.id, body: { popular: true } })).status, 200);
assert.equal((await call(one, "PATCH", jace, { id: "opblocks", body: { popular: false } })).status, 200);
r = await call(list, "GET", null);
assert.equal(r.data.servers.find((s) => s.id === alexNow.id).popular, true);
assert.equal(r.data.servers.find((s) => s.id === "opblocks").popular, false);
assert.equal((await call(list, "GET", alex)).data.you.listed, alexNow.id, "still Alex's own");
// Jace adds one straight to From players; he sees what's taken out and can put it back
r = await call(list, "POST", jace, { body: { name: "Not popular", address: "plain.jace.net", popular: false } });
assert.equal(r.data.server.popular, false);
r = await call(list, "GET", jace);
assert.ok(r.data.removed.some((s) => s.id === "minemen"));
assert.equal((await call(list, "GET", steve)).data.removed, undefined);
assert.equal((await call(one, "PATCH", jace, { id: "minemen", body: { name: "Minemen" } })).status, 404, "put it back first");
assert.equal((await call(decisionRoute, "POST", jace, { id: "minemen", body: { choice: "keep" } })).status, 200);
r = await call(list, "GET", jace);
assert.ok(r.data.servers.some((s) => s.id === "minemen" && s.popular));
assert.ok(!r.data.removed.some((s) => s.id === "minemen"));

console.log("api: ok");
mc.close(); rest.close();
console.log("Server Discovery: all passed");
