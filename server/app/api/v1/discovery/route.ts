// Server Discovery (Jace OneClient's server list, lib/discovery.ts).
// GET: the servers (with "Authorization: Bearer <discovery token>", also what's yours).
// POST {name, address, description}: add your server (it must answer a server list ping).
// Jace can add more, as Featured ones (popular: true in the API) unless he sends popular: false.
import { body, handler } from "@/lib/server";
import { addServer, listFor, requireWho, who } from "@/lib/discovery";

export const GET = handler(async (req) => listFor(who(req)));

export const POST = handler(async (req) =>
  addServer(requireWho(req), await body<{ name?: string; address?: string; description?: string; popular?: boolean }>(req)));
