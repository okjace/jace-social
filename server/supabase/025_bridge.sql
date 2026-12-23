-- Jace Social: the Minecraft Chat Bridge app (lib/bridge.ts). Messages from Minecraft are posted by the
-- Jace bot "as" the player: persona = {name, avatar_url, source: "minecraft"} shows their name and head.
-- The bridge key's hash is in server_apps.secret (023_discovery.sql).
-- Run once in Supabase -> SQL Editor (after 024_grants.sql). Safe to re-run.

alter table channel_messages add column if not exists persona jsonb;

notify pgrst, 'reload schema';
