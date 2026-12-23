// POST {file}: make a new server from a server file -> {server} (lib/serverFile.ts; the format: /server-file)
import { body, handler, me } from "@/lib/server";
import { importServer } from "@/lib/serverFile";

export const POST = handler(async (req) => importServer(await me(req), (await body<{ file?: unknown }>(req)).file));
