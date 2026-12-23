-- Jace Social: room for long messages. Jace staff and their bots (the official Jace bot, the Jace Server
-- bot) have no message length limit in the app (lib/limits.ts); everyone else still has 2000 characters,
-- checked by the server. The database now keeps up to 100,000 characters per message.
-- Run once in Supabase -> SQL Editor (after 025_bridge.sql). Safe to re-run.

alter table channel_messages drop constraint if exists channel_messages_body_check;
alter table channel_messages add constraint channel_messages_body_check check (char_length(body) <= 100000);
alter table messages drop constraint if exists messages_body_check;
alter table messages add constraint messages_body_check check (char_length(body) <= 100000);

notify pgrst, 'reload schema';
