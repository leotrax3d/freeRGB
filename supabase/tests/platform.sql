-- The parts of a Supabase project the migration relies on, for a plain PostgreSQL.
create role anon nologin;
create role authenticated nologin;
create schema extensions;
create extension pgcrypto schema extensions;
create schema auth;
create table auth.users (id uuid primary key);
create function auth.uid() returns uuid language sql stable as
  $$ select nullif(current_setting('request.jwt.claim.sub', true), '')::uuid $$;
create function auth.jwt() returns jsonb language sql stable as
  $$ select jsonb_build_object('aal', current_setting('request.jwt.claim.aal', true)) $$;
grant usage on schema auth, public to anon, authenticated;
create schema cron;
create function cron.schedule(text, text, text) returns bigint language sql as 'select 1::bigint';
