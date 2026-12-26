-- Jace Social: call links - a video room anyone with the link can join (even without an account).
-- A call link is a hidden group-style channel (channels.call_code); guests are short-lived accounts
-- (profiles.guest) that can only use that call (lib/server.ts me).
alter table profiles add column if not exists guest boolean not null default false;
alter table channels add column if not exists call_code text unique check (call_code ~ '^[a-z0-9]{8,16}$');
create index if not exists channels_call_code on channels(call_code) where call_code is not null;
notify pgrst, 'reload schema';
