// Jace only: every reported server in Server Discovery and what players said about it.
import { handler } from "@/lib/server";
import { reportsPage, requireWho } from "@/lib/discovery";

export const GET = handler(async (req) => reportsPage(requireWho(req)));
