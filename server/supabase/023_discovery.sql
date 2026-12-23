-- Jace Social: Discovery (lib/socialDiscovery.ts) - find servers, bots and apps.
--  Servers and bots: the owner turns on "Show in Discovery" with a short summary and tags; Jace's auto
--  moderation checks it, and if it passes it's listed straight away. Jace staff mark them Verified (a
--  badge) or Featured (top of Discovery), and remove listings (also from a report: reports.item_id).
--  Apps: things Jace Social adds to a server (the Minecraft chat bridge, Minecraft server status);
--  a server's installed apps and their settings are in server_apps.
-- Run once in Supabase -> SQL Editor (after 022_themes.sql). Safe to re-run.

alter table servers  add column if not exists discovery        text not null default 'off';   -- off | listed | removed
alter table servers  add column if not exists discovery_summary text check (char_length(discovery_summary) <= 200);
alter table servers  add column if not exists discovery_tags    text[] not null default '{}';
alter table servers  add column if not exists listed_at         timestamptz;
alter table servers  add column if not exists verified          boolean not null default false;
alter table servers  add column if not exists featured          boolean not null default false;
alter table servers  add column if not exists official          boolean not null default false;   -- the official Jace Social server
create index if not exists servers_discovery on servers(listed_at desc) where discovery = 'listed';

alter table profiles add column if not exists bot_discovery     text not null default 'off';   -- off | listed | removed
alter table profiles add column if not exists bot_summary       text check (char_length(bot_summary) <= 200);
alter table profiles add column if not exists bot_tags          text[] not null default '{}';
alter table profiles add column if not exists bot_listed_at     timestamptz;
alter table profiles add column if not exists bot_verified      boolean not null default false;
alter table profiles add column if not exists bot_featured      boolean not null default false;
alter table profiles add column if not exists bot_servers       integer not null default 0;    -- how many servers it's in (shown in Discovery)
create index if not exists profiles_bot_discovery on profiles(bot_listed_at desc) where bot_discovery = 'listed';

create table if not exists server_apps (
  server_id    uuid not null references servers(id) on delete cascade,
  app          text not null,                              -- lib/apps.ts: minecraft-bridge | minecraft-status
  config       jsonb not null default '{}'::jsonb,
  secret       text,                                       -- (the bridge: what the Minecraft side signs in with)
  installed_by text references profiles(uuid) on delete set null on update cascade,
  created_at   timestamptz not null default now(),
  primary key (server_id, app)
);
alter table server_apps enable row level security;   -- the server only (no policies)

grant select, insert, update, delete on server_apps to service_role;
grant usage, select on all sequences in schema public to service_role;
revoke all on server_apps from anon, authenticated;

notify pgrst, 'reload schema';
