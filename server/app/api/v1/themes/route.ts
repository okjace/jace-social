// The Theme Store (lib/themes.ts).
// GET ?q=&sort=popular|new|verified -> {themes, staff}: published themes       GET ?mine=1 -> {themes}: yours
// POST {name, description?, base?, vars?, css?, published?} -> {theme}: make a theme (publishing: auto moderation)
import { body, handler, me } from "@/lib/server";
import { create, listMine, listStore } from "@/lib/themes";

export const GET = handler(async (req) => {
  const p = await me(req);
  const sp = new URL(req.url).searchParams;
  return sp.get("mine") ? listMine(p) : listStore(p, sp.get("q") ?? "", sp.get("sort") ?? "popular");
});

export const POST = handler(async (req) => create(await me(req), await body(req)));
