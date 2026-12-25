-- Runs in one transaction against platform.sql plus the migrations.
begin;

create function pg_temp.fails(statement text, code text) returns void language plpgsql as $$
begin
  begin
    execute statement;
  exception when others then
    if sqlstate = code then return; end if;
    raise exception 'expected %, got % (%): %', code, sqlstate, sqlerrm, statement;
  end;
  raise exception 'expected %, but it worked: %', code, statement;
end $$;
create function pg_temp.caller(ip text) returns void language sql as
  $$ select set_config('request.headers', json_build_object('cf-connecting-ip', ip)::text, false) $$;

insert into auth.users values ('00000000-0000-0000-0000-000000000001'), ('00000000-0000-0000-0000-000000000002');
insert into private.admins values ('00000000-0000-0000-0000-000000000001');

-- The app cannot read anything it is not meant to.
set local role anon;
select pg_temp.fails('select * from private.usage', '42501');
select pg_temp.fails('select private.cleanup()', '42501');
select pg_temp.fails('select public.admin_overview(30)', '42501');

-- Usage: counts add up, single events count once, nonsense is refused.
select pg_temp.caller('192.0.2.1');
select public.report_usage('0.1.0-beta.12', 'windows', '{"install":1,"autostart":2,"active_day":1,"active_month":1}');
select public.report_usage('0.1.0-beta.12', 'windows', '{"autostart":1,"install":9000,"open":0}');
select pg_temp.fails($$select public.report_usage('my name', 'windows', '{}')$$, 'PT400');
select pg_temp.fails($$select public.report_usage('1.0.0', 'macos', '{}')$$, 'PT400');
select pg_temp.fails($$select public.report_usage('1.0.0', 'linux', '{"serial":1}')$$, 'PT400');
select pg_temp.fails($$select public.report_usage('1.0.0', 'linux', '{"open":-1}')$$, 'PT400');
select pg_temp.fails($$select public.report_usage('1.0.0', 'linux', '{"open":"x"}')$$, 'PT400');
reset role;
do $$ begin
  assert (select count from private.usage where event = 'autostart') = 3;
  assert (select count from private.usage where event = 'install') = 2;
  assert not exists (select 1 from private.usage where event = 'open');
end $$;

-- Limits apply per network, not to everyone.
set local role anon;
select pg_temp.caller('2001:db8:1:2::1');
do $$ begin for i in 1..20 loop perform public.report_usage('1.0.0', 'linux', '{"open":1}'); end loop; end $$;
select pg_temp.fails($$select public.report_usage('1.0.0', 'linux', '{"open":1}')$$, 'PT429');
select pg_temp.caller('2001:db8:1:2:ffff::9');
select pg_temp.fails($$select public.report_usage('1.0.0', 'linux', '{"open":1}')$$, 'PT429');
select pg_temp.caller('192.0.2.2');
select public.report_usage('1.0.0', 'linux', '{"open":1}');

-- Reports: only the code from the answer deletes one.
select set_config('test.code', public.send_report('0.1.0-beta.12', 'linux', true, 'freergbd engine.rs:10', 'hi', 'text'), true);
select pg_temp.fails($$select public.send_report('1.0.0', 'linux', false, '', '', repeat('x', 70000))$$, 'PT400');
select pg_temp.fails($$select public.send_report('1.0.0', 'linux', null, '', '', 'x')$$, 'PT400');
do $$ begin
  assert not public.delete_report('wrong');
  assert not public.delete_report(null);
end $$;

-- Ratings: one vote per key, visible to the owner of the key only.
select public.rate_effect(repeat('a', 64), 'aurora', 5);
select public.rate_effect(repeat('a', 64), 'aurora', 1);
select public.rate_effect(repeat('b', 64), 'aurora', 4);
select pg_temp.fails($$select public.rate_effect(repeat('b', 64), 'aurora', 6)$$, 'PT400');
select pg_temp.fails($$select public.rate_effect('short', 'aurora', 5)$$, 'PT400');
select public.count_download('aurora', '1.0.0');
select public.count_download('aurora', '1.1.0');
do $$ begin
  assert public.effect_summary('{aurora,none}') =
    '{"aurora":{"average":2.50,"count":2,"downloads":2},"none":{"average":0,"count":0,"downloads":0}}';
  assert public.my_ratings(repeat('a', 64)) = '{"aurora":1}';
end $$;
select public.delete_my_ratings(repeat('a', 64));
select public.rate_effect(repeat('b', 64), 'aurora', null);
reset role;
do $$ begin assert not exists (select 1 from private.ratings); end $$;

-- Admin page: neither signed in as someone else nor a password alone is enough.
set local role authenticated;
select set_config('request.jwt.claim.sub', '00000000-0000-0000-0000-000000000001', true);
select set_config('request.jwt.claim.aal', 'aal1', true);
select pg_temp.fails('select public.admin_overview(30)', 'PT403');
select pg_temp.fails('select * from private.reports', '42501');
select set_config('request.jwt.claim.aal', 'aal2', true);
select set_config('request.jwt.claim.sub', '00000000-0000-0000-0000-000000000002', true);
select pg_temp.fails('select public.admin_overview(30)', 'PT403');
select pg_temp.fails('select public.admin_reports(null, null, null)', 'PT403');
select pg_temp.fails('select public.admin_report(gen_random_uuid())', 'PT403');
select pg_temp.fails('select public.admin_update_report(gen_random_uuid(), null, null)', 'PT403');
select pg_temp.fails('select public.admin_delete_report(gen_random_uuid())', 'PT403');
select pg_temp.fails('select public.admin_effects()', 'PT403');
select set_config('request.jwt.claim.sub', '00000000-0000-0000-0000-000000000001', true);
do $$
declare o jsonb := public.admin_overview(7); r jsonb := public.admin_reports('new', null, null);
begin
  assert jsonb_array_length(o -> 'per_day') = 7, o::text;
  assert (o ->> 'active_today')::int = 1 and (o ->> 'open_crashes')::int = 1, o::text;
  assert o -> 'versions' = '[{"name":"0.1.0-beta.12","count":1}]', o::text;
  assert o #>> '{causes,0,cause}' = 'freergbd engine.rs:10', o::text;
  assert (o #>> '{per_day,6,opens}')::int = 21, o::text;
  assert jsonb_array_length(r) = 1 and not (r -> 0) ? 'body', r::text;
  assert public.admin_report((r #>> '{0,id}')::uuid) ->> 'body' = 'text';
  assert not public.admin_report((r #>> '{0,id}')::uuid) ? 'code_hash';
  perform public.admin_update_report((r #>> '{0,id}')::uuid, 'resolved', 'fixed');
  assert public.admin_reports('resolved', null, null) #>> '{0,note}' = 'fixed';
  assert public.admin_effects() #>> '{0,downloads}' = '2';
end $$;

-- The sender's code deletes the report; old data goes by itself.
set local role anon;
do $$ begin assert public.delete_report(current_setting('test.code')); end $$;
select public.send_report('1.0.0', 'linux', false, '', '', 'old');
select public.rate_effect(repeat('c', 64), 'aurora', 3);
reset role;
update private.reports set created_at = now() - interval '91 days';
update private.ratings set updated_at = now() - interval '366 days';
update private.quota set expires = now() - interval '1 second';
insert into private.salts values ('2020-01-01', '\x00');
select private.cleanup();
do $$ begin
  assert not exists (select 1 from private.reports) and not exists (select 1 from private.ratings);
  assert not exists (select 1 from private.quota);
  assert (select count(*) from private.salts) = 1;
end $$;
rollback;
\echo ok
