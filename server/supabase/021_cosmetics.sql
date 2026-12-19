-- Jace Social: your own cosmetics in Minecraft. A player uploads a cape picture (me/cape); anyone
-- with Jace Social and Poly+ sees it on them in game (the Jace Social mod asks api/v1/cosmetics
-- through Jace OneClient). Keyed by the profile's uuid, which is the Minecraft ID for Minecraft players.
-- Run once in Supabase -> SQL Editor (after 020_polyplus.sql). Safe to re-run.

alter table profiles add column if not exists cape_url text;
create index if not exists profiles_cape on profiles(uuid) where cape_url is not null;

notify pgrst, 'reload schema';
