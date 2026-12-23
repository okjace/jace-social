-- Jace Social: Poly+ (Polyfrost's friends and chat service) inside Jace Social (lib/polyplus.ts).
-- A player links Poly+ once from a device that has their Minecraft account (the desktop app):
-- that device proves the account to Mojang itself, and Poly+ then gives Jace Social a Poly+
-- token. Only that token is kept, encrypted with the server's key; never a Microsoft or
-- Minecraft token. The 5-minute job (api/v1/jace/cron) renews it before it runs out.
-- Run once in Supabase -> SQL Editor (after 019_channel_types.sql). Safe to re-run.

create table if not exists polyplus_links (
  uuid        text primary key references profiles(uuid) on delete cascade,
  mc_uuid     text not null,                 -- the Minecraft account Poly+ knows them by
  mc_name     text not null,
  token       text not null,                 -- the Poly+ token, sealed (AES-256-GCM)
  issued_at   timestamptz not null default now(),
  linked_at   timestamptz not null default now()
);
create index if not exists polyplus_links_issued on polyplus_links(issued_at);

alter table polyplus_links enable row level security;   -- the server only (no policies)

grant select, insert, update, delete on polyplus_links to service_role;
grant usage, select on all sequences in schema public to service_role;
revoke all on polyplus_links from anon, authenticated;

notify pgrst, 'reload schema';
