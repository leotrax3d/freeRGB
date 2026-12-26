-- freeRGB online services: usage counts, problem reports, effect ratings.
--
-- Tables live in the schema "private", which the web API does not expose. The app
-- (role "anon") can only call the functions granted at the end of this file. The
-- admin page (role "authenticated") must also be listed in private.admins.
-- See docs/ONLINE_SERVICES.md and docs/PRIVACY.md.

create extension if not exists pg_cron;

create schema if not exists private;
revoke all on schema private from public;

-- Numbers only: no row belongs to a person or a computer.
create table private.usage (
  day date not null,
  event text not null check (event in
    ('install', 'start', 'autostart', 'open', 'crash', 'active_day', 'active_month')),
  version text not null,
  os text not null check (os in ('windows', 'linux')),
  count bigint not null check (count > 0),
  primary key (day, event, version, os)
);

create table private.reports (
  id uuid primary key default gen_random_uuid(),
  -- Known only to the sender, who can delete the report with it.
  code_hash bytea not null unique,
  created_at timestamptz not null default now(),
  crash boolean not null,
  -- Program and place in the source code, to group crashes.
  cause text not null,
  version text not null,
  os text not null check (os in ('windows', 'linux')),
  message text not null,
  body text not null,
  status text not null default 'new' check (status in ('new', 'in_progress', 'resolved', 'spam')),
  note text not null default ''
);
create index reports_created on private.reports (created_at desc, id desc);

create table private.ratings (
  effect text not null,
  -- SHA-256 of a random key that stays on the voter's computer.
  voter bytea not null,
  stars smallint not null check (stars between 1 and 5),
  updated_at timestamptz not null default now(),
  primary key (effect, voter)
);
create index ratings_voter on private.ratings (voter);

create table private.downloads (
  effect text not null,
  version text not null,
  count bigint not null check (count > 0),
  primary key (effect, version)
);

-- Abuse limits. The network address is hashed with a random salt that is deleted
-- after a day, and only the hash is kept, for at most the length of the limit.
create table private.salts (
  day date primary key,
  salt bytea not null
);
create table private.quota (
  slot bytea primary key,
  used integer not null,
  expires timestamptz not null
);
create index quota_expires on private.quota (expires);

create table private.admins (
  user_id uuid primary key references auth.users (id) on delete cascade
);

alter table private.usage enable row level security;
alter table private.reports enable row level security;
alter table private.ratings enable row level security;
alter table private.downloads enable row level security;
alter table private.salts enable row level security;
alter table private.quota enable row level security;
alter table private.admins enable row level security;

create function private.fail(status integer, message text) returns void
language plpgsql set search_path = '' as $$
begin
  -- PostgREST turns PTxyz into the HTTP status xyz.
  raise exception using errcode = 'PT' || status, message = message;
end $$;

create function private.valid_id(value text) returns boolean
language sql immutable set search_path = '' as $$
  select value is not null and value ~ '^[a-zA-Z0-9][a-zA-Z0-9_.-]{0,127}$' and value !~ '\.\.'
$$;

create function private.check_program(version text, os text) returns void
language plpgsql set search_path = '' as $$
begin
  if version is null or version !~ '^[0-9]{1,4}\.[0-9]{1,4}\.[0-9]{1,4}(-[a-z]{1,8}(\.[0-9]{1,4})?)?$'
     or os is null or os not in ('windows', 'linux') then
    perform private.fail(400, 'Unknown version or system');
  end if;
end $$;

-- Refuses a caller that used `action` more than `allowed` times in `period`.
create function private.limit_caller(action text, allowed integer, period interval) returns void
language plpgsql security definer set search_path = '' as $$
declare
  address inet;
  network text;
  today date := (now() at time zone 'utc')::date;
  day_salt bytea;
  bucket bigint := floor(extract(epoch from now()) / extract(epoch from period));
  uses integer;
begin
  begin
    -- Set by the provider's edge; a caller cannot choose it.
    address := (current_setting('request.headers', true)::json ->> 'cf-connecting-ip')::inet;
  exception when others then
    address := null;
  end;
  -- One IPv6 connection owns a whole /64.
  network := case
    when address is null then 'unknown'
    when family(address) = 6 then network(set_masklen(address, 64))::text
    else host(address)
  end;
  insert into private.salts values (today, extensions.gen_random_bytes(32)) on conflict do nothing;
  select salt into day_salt from private.salts where day = today;
  insert into private.quota as q
  values (
    sha256(day_salt || convert_to(action || '|' || bucket || '|' || network, 'utf8')),
    1,
    now() + period
  )
  on conflict (slot) do update set used = q.used + 1
  returning used into uses;
  if uses > allowed then
    perform private.fail(429, 'Too many requests');
  end if;
end $$;

create function private.require_admin() returns void
language plpgsql stable security definer set search_path = '' as $$
begin
  if not exists (select 1 from private.admins where user_id = (select auth.uid())) then
    perform private.fail(403, 'Admin membership required');
  end if;
  -- A stolen password alone must not open the page.
  if coalesce((select auth.jwt()) ->> 'aal', '') <> 'aal2' then
    perform private.fail(403, 'Second factor required');
  end if;
end $$;

---------------------------------------------------------------- called by the app

-- Adds to the daily counts. `counts` maps an event to how often it happened.
create function public.report_usage(version text, os text, counts jsonb) returns void
language plpgsql security definer set search_path = '' as $$
declare
  today date := (now() at time zone 'utc')::date;
  entry record;
  amount integer;
  known_version text := version;
begin
  perform private.check_program(version, os);
  if counts is null or jsonb_typeof(counts) <> 'object' or pg_column_size(counts) > 2000 then
    perform private.fail(400, 'Invalid counts');
  end if;
  perform private.limit_caller('usage', 20, interval '1 hour');
  -- Invented version numbers must not fill the table.
  if not exists (select 1 from private.usage u where u.day = today and u.version = report_usage.version)
     and (select count(distinct u.version) from private.usage u where u.day = today) >= 100 then
    known_version := '0.0.0';
  end if;
  for entry in select key, value from jsonb_each(counts) loop
    if entry.key not in ('install', 'start', 'autostart', 'open', 'crash', 'active_day', 'active_month')
       or jsonb_typeof(entry.value) <> 'number' or entry.value::text !~ '^[0-9]{1,4}$' then
      perform private.fail(400, 'Invalid counts');
    end if;
    amount := least(
      entry.value::text::integer,
      case when entry.key in ('install', 'active_day', 'active_month') then 1 else 200 end
    );
    if amount > 0 then
      insert into private.usage as u values (today, entry.key, known_version, os, amount)
      on conflict on constraint usage_pkey do update set count = u.count + excluded.count;
    end if;
  end loop;
end $$;

-- Stores a report the user has read and sent. Returns the code that deletes it.
create function public.send_report(
  version text, os text, crash boolean, cause text, message text, body text
) returns text
language plpgsql security definer set search_path = '' as $$
declare
  code text := encode(extensions.gen_random_bytes(16), 'hex');
begin
  perform private.check_program(version, os);
  if crash is null or cause is null or message is null or body is null
     or length(cause) > 200 or length(message) > 2000
     or octet_length(body) > 65536 or length(trim(body)) = 0 then
    perform private.fail(400, 'Invalid report or report too large');
  end if;
  perform private.limit_caller('report', 5, interval '1 hour');
  -- Keeps a flood of reports from filling the database.
  if (select count(*) from private.reports) >= 3000 then
    perform private.fail(429, 'No more reports are accepted at the moment');
  end if;
  insert into private.reports (code_hash, crash, cause, version, os, message, body)
  values (sha256(convert_to(code, 'utf8')), crash, cause, version, os, message, body);
  return code;
end $$;

create function public.delete_report(code text) returns boolean
language plpgsql security definer set search_path = '' as $$
begin
  perform private.limit_caller('delete-report', 60, interval '1 hour');
  delete from private.reports where code_hash = sha256(convert_to(coalesce(code, ''), 'utf8'));
  return found;
end $$;

create function private.voter(key text) returns bytea
language plpgsql set search_path = '' as $$
begin
  if key is null or key !~ '^[0-9a-f]{64}$' then
    perform private.fail(400, 'Invalid key');
  end if;
  return sha256(convert_to(key, 'utf8'));
end $$;

create function public.effect_summary(effects text[]) returns jsonb
language plpgsql stable security definer set search_path = '' as $$
begin
  if effects is null or cardinality(effects) > 64 then
    perform private.fail(400, 'Provide up to 64 effects');
  end if;
  return coalesce((
    select jsonb_object_agg(wanted.id, jsonb_build_object(
      'average', coalesce((select round(avg(r.stars), 2) from private.ratings r where r.effect = wanted.id), 0),
      'count', (select count(*) from private.ratings r where r.effect = wanted.id),
      'downloads', coalesce((select sum(d.count) from private.downloads d where d.effect = wanted.id), 0)
    ))
    from (select distinct unnest(effects) as id) wanted
    where private.valid_id(wanted.id)
  ), '{}'::jsonb);
end $$;

create function public.my_ratings(key text) returns jsonb
language sql stable security definer set search_path = '' as $$
  select coalesce(jsonb_object_agg(r.effect, r.stars), '{}'::jsonb)
  from private.ratings r where r.voter = private.voter(key)
$$;

-- One vote per key and effect; no stars withdraws it.
create function public.rate_effect(key text, effect text, stars integer) returns void
language plpgsql security definer set search_path = '' as $$
declare
  who bytea := private.voter(key);
begin
  if not private.valid_id(effect) or stars not between 1 and 5 then
    perform private.fail(400, 'Choose one to five stars');
  end if;
  if stars is null then
    delete from private.ratings r where r.effect = rate_effect.effect and r.voter = who;
    return;
  end if;
  perform private.limit_caller('rate', 60, interval '1 hour');
  if (select count(*) from private.ratings r where r.voter = who) >= 500 then
    perform private.fail(429, 'Too many ratings');
  end if;
  insert into private.ratings (effect, voter, stars) values (effect, who, stars)
  on conflict on constraint ratings_pkey do update set stars = excluded.stars, updated_at = now();
end $$;

create function public.delete_my_ratings(key text) returns void
language sql security definer set search_path = '' as $$
  delete from private.ratings where voter = private.voter(key)
$$;

create function public.count_download(effect text, version text) returns void
language plpgsql security definer set search_path = '' as $$
begin
  if not private.valid_id(effect) or not private.valid_id(version) then
    perform private.fail(400, 'Invalid download');
  end if;
  perform private.limit_caller('download', 60, interval '1 hour');
  if (select count(*) from private.downloads) >= 5000 and not exists (
    select 1 from private.downloads d
    where d.effect = count_download.effect and d.version = count_download.version
  ) then
    perform private.fail(429, 'Too many effects');
  end if;
  insert into private.downloads as d values (effect, version, 1)
  on conflict on constraint downloads_pkey do update set count = d.count + 1;
end $$;

---------------------------------------------------------- called by the admin page

create function public.admin_overview(days integer) returns jsonb
language plpgsql stable security definer set search_path = '' as $$
declare
  today date := (now() at time zone 'utc')::date;
  first_day date := today - (least(greatest(coalesce(days, 30), 1), 366) - 1);
  this_month date := date_trunc('month', today)::date;
begin
  perform private.require_admin();
  return jsonb_build_object(
    'today', today,
    'installs', (select coalesce(sum(count), 0) from private.usage where event = 'install' and day >= first_day),
    'installs_total', (select coalesce(sum(count), 0) from private.usage where event = 'install'),
    'active_today', (select coalesce(sum(count), 0) from private.usage where event = 'active_day' and day = today),
    'active_month', (select coalesce(sum(count), 0) from private.usage where event = 'active_month' and day >= this_month),
    'open_crashes', (select count(*) from private.reports where crash and status in ('new', 'in_progress')),
    'per_day', (
      select jsonb_agg(to_jsonb(p) order by p.day)
      from (
        select d.day::date as day,
          coalesce(sum(u.count) filter (where u.event = 'active_day'), 0) active,
          coalesce(sum(u.count) filter (where u.event = 'install'), 0) installs,
          coalesce(sum(u.count) filter (where u.event = 'start'), 0) starts,
          coalesce(sum(u.count) filter (where u.event = 'autostart'), 0) autostarts,
          coalesce(sum(u.count) filter (where u.event = 'open'), 0) opens,
          coalesce(sum(u.count) filter (where u.event = 'crash'), 0) crashes
        from generate_series(first_day, today, interval '1 day') d(day)
        left join private.usage u on u.day = d.day::date
        group by d.day
      ) p
    ),
    -- Shares of the computers seen this month.
    'versions', (
      select coalesce(jsonb_agg(jsonb_build_object('name', s.version, 'count', s.n) order by s.n desc, s.version), '[]')
      from (select version, sum(count) n from private.usage
            where event = 'active_month' and day >= this_month group by version) s
    ),
    'systems', (
      select coalesce(jsonb_agg(jsonb_build_object('name', s.os, 'count', s.n) order by s.n desc, s.os), '[]')
      from (select os, sum(count) n from private.usage
            where event = 'active_month' and day >= this_month group by os) s
    ),
    'causes', (
      select coalesce(jsonb_agg(to_jsonb(c) order by c.reports desc, c.last desc), '[]')
      from (
        select cause, count(*) reports, max(created_at) last,
               array_agg(distinct version) versions, array_agg(distinct os) systems
        from private.reports
        where crash and status in ('new', 'in_progress')
        group by cause
        order by count(*) desc, max(created_at) desc
        limit 50
      ) c
    )
  );
end $$;

create function public.admin_reports(status text, cause text, before timestamptz) returns jsonb
language plpgsql stable security definer set search_path = '' as $$
begin
  perform private.require_admin();
  return coalesce((
    select jsonb_agg(to_jsonb(p) order by p.created_at desc)
    from (
      select r.id, r.created_at, r.crash, r.cause, r.version, r.os, r.message, r.status, r.note
      from private.reports r
      where (admin_reports.status is null or r.status = admin_reports.status)
        and (admin_reports.cause is null or r.cause = admin_reports.cause)
        and (before is null or r.created_at < before)
      order by r.created_at desc
      limit 50
    ) p
  ), '[]'::jsonb);
end $$;

create function public.admin_report(id uuid) returns jsonb
language plpgsql stable security definer set search_path = '' as $$
begin
  perform private.require_admin();
  return (select to_jsonb(r) - 'code_hash' from private.reports r where r.id = admin_report.id);
end $$;

create function public.admin_update_report(id uuid, status text, note text) returns void
language plpgsql security definer set search_path = '' as $$
begin
  perform private.require_admin();
  update private.reports r
  set status = coalesce(admin_update_report.status, r.status),
      note = left(coalesce(admin_update_report.note, r.note), 6000)
  where r.id = admin_update_report.id;
end $$;

create function public.admin_delete_report(id uuid) returns void
language plpgsql security definer set search_path = '' as $$
begin
  perform private.require_admin();
  delete from private.reports r where r.id = admin_delete_report.id;
end $$;

create function public.admin_effects() returns jsonb
language plpgsql stable security definer set search_path = '' as $$
begin
  perform private.require_admin();
  return coalesce((
    select jsonb_agg(to_jsonb(e) order by e.downloads desc, e.effect)
    from (
      select effect, sum(votes)::bigint votes, max(average) average, sum(downloads)::bigint downloads
      from (
        select r.effect, count(*) votes, round(avg(r.stars), 2) average, 0::bigint downloads
        from private.ratings r group by r.effect
        union all
        select d.effect, 0, null, sum(d.count) from private.downloads d group by d.effect
      ) parts
      group by effect
      order by sum(downloads) desc
      limit 500
    ) e
  ), '[]'::jsonb);
end $$;

----------------------------------------------------------------------- retention

create function private.cleanup() returns void
language sql security definer set search_path = '' as $$
  delete from private.quota where expires < now();
  delete from private.salts where day < (now() at time zone 'utc')::date;
  delete from private.reports where created_at < now() - interval '90 days';
  delete from private.ratings where updated_at < now() - interval '365 days';
$$;

select cron.schedule('freergb-cleanup', '7 * * * *', 'select private.cleanup()');

------------------------------------------------------------------------- rights

revoke all on all tables in schema private from public, anon, authenticated;
revoke all on all functions in schema private from public, anon, authenticated;
revoke all on all functions in schema public from public, anon, authenticated;

grant execute on function
  public.report_usage(text, text, jsonb),
  public.send_report(text, text, boolean, text, text, text),
  public.delete_report(text),
  public.effect_summary(text[]),
  public.my_ratings(text),
  public.rate_effect(text, text, integer),
  public.delete_my_ratings(text),
  public.count_download(text, text)
to anon;

grant execute on function
  public.admin_overview(integer),
  public.admin_reports(text, text, timestamptz),
  public.admin_report(uuid),
  public.admin_update_report(uuid, text, text),
  public.admin_delete_report(uuid),
  public.admin_effects()
to authenticated;
