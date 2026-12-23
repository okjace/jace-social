-- Jace Social: the Theme Store (lib/themes.ts). Anyone can make a theme in Settings -> Appearance ->
-- Theme editor (every colour, the glass, the glows, sizes, fonts, plus their own CSS) and publish it;
-- publishing goes through Jace's auto moderation. Others browse the store and install themes; Jace
-- staff can mark themes Verified, or take them down. Reports on a theme use reports.item_id.
-- Run once in Supabase -> SQL Editor (after 021_cosmetics.sql). Safe to re-run.

create table if not exists themes (
  id          uuid primary key default gen_random_uuid(),
  author      text not null references profiles(uuid) on delete cascade on update cascade,
  name        text not null check (char_length(name) between 1 and 40),
  description text not null default '' check (char_length(description) <= 300),
  base        text not null default 'dark',               -- the built-in theme it starts from
  vars        jsonb not null default '{}'::jsonb,         -- {"--bg": "#0b0d10", "--panel-radius": "20px", ...}
  css         text not null default '' check (char_length(css) <= 20000),
  published   boolean not null default false,             -- in the store
  verified    boolean not null default false,             -- Jace staff: a Verified badge
  removed     boolean not null default false,             -- Jace staff took it down (the author still sees it)
  installs    integer not null default 0,
  created_at  timestamptz not null default now(),
  updated_at  timestamptz not null default now()
);
create index if not exists themes_store on themes(installs desc) where published and not removed;
create index if not exists themes_author on themes(author);

-- reports on things that aren't a message, person, server or channel (a theme; Discovery listings)
alter table reports add column if not exists item_id text;

alter table themes enable row level security;   -- the server only (no policies)

grant select, insert, update, delete on themes to service_role;
grant usage, select on all sequences in schema public to service_role;
revoke all on themes from anon, authenticated;

notify pgrst, 'reload schema';
