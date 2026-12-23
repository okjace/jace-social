-- Jace Social: let the server use the tables 020-023 made. This database doesn't give new tables to the
-- server's role by itself (every earlier migration grants them), and 020_polyplus, 022_themes and
-- 023_discovery forgot to - so Poly+, the Theme Store and server apps answered "permission denied".
-- Run once in Supabase -> SQL Editor (after 023_discovery.sql). Safe to re-run.

grant select, insert, update, delete on polyplus_links, themes, server_apps to service_role;
grant usage, select on all sequences in schema public to service_role;
revoke all on polyplus_links, themes, server_apps from anon, authenticated;

notify pgrst, 'reload schema';
