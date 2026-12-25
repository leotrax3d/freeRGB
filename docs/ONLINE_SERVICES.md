# Online services (Supabase)

Three things leave the computer, and only after the user agreed to each:

| What | Agreed to where | Function |
|---|---|---|
| Counts of installation, starts and crashes | Question at the end of the setup, or Settings, Privacy | `report_usage` |
| A problem or crash report | The user reads it and presses "Send report" | `send_report`, `delete_report` |
| Ratings and the number of effect downloads | Marketplace page, two switches | `effect_summary`, `my_ratings`, `rate_effect`, `delete_my_ratings`, `count_download` |

What is stored, for how long and why: [PRIVACY.md](PRIVACY.md). Up to 0.1.0-beta.12
the app used Appwrite for ratings and reports; that code is in the git history, and
older installed versions still use it.

## Project

- Supabase project `npmusnanktruifnvznyv`, region eu-west-1 (Ireland), free plan.
- The address and the publishable key are built into the app
  (`crates/freergb-effect-host/src/online.rs`) and the admin page
  (`apps/admin/supabase.js`). Both are public. Never put a secret key or the
  database password into the repository.
- `FREERGB_SUPABASE_URL` and `FREERGB_SUPABASE_KEY` point the app at another project;
  an empty address switches the services off. Debug builds do not count anything
  unless the address is set.
- Free plan: 500 MB database, no automatic backups, logs for one day. A project
  with hardly any traffic is paused after about a week; the app then behaves as if
  it were offline, and the owner gets an e-mail with a button to resume it.

## Who can read what

All tables are in the schema `private`, which the web API does not expose, with row
level security on and no policies. Access is only through the functions in
`supabase/migrations/`:

- The app's key (role `anon`) can add counts and reports and read the average rating
  and download total of an effect. It cannot list or read reports or usage counts. A
  report can be deleted with the code that only its sender has, and a vote only be
  read or changed with the random key of its voter.
- A signed-in account (role `authenticated`) can call the `admin_*` functions, but
  each of them first checks that the account is listed in `private.admins` and signed
  in with a second factor.

Supabase's security advisor warns that these functions run with the rights of their
owner ("security definer"). That is intended: it is what makes them the only way in.

Checked against the live project on 2026-12-25 over its public address: without
sign-in and with a signed-in account that is not an admin, every admin function, the
tables and the private schema were refused; adding a count, sending a report and
deleting it with its code worked. The second-factor check is covered by the tests
below, not yet by a real sign-in.

## Limits

Per network address and hour: 20 usage messages, 5 reports, 60 votes, 60 downloads.
The address is only used as a hash with a random salt that is deleted after a day.
Sizes and allowed values are checked in the functions. Counts can still be forged by
someone who wants to; treat them as estimates.

## Counting without an identifier

`usage.json` on the computer holds the last counted day and month and what has not
been sent yet. The service sends "active today" once a day and "active this month"
once a month, plus the numbers of starts and so on. The server adds them to daily
totals per version and system and stores nothing else. Sending happens in the
background about a minute after the start; failures are retried hourly and never
delay the app. Crashes are counted when a program of freeRGB ends with a Rust panic;
other kinds of crash are not noticed.

## Changing the database

Add a new file to `supabase/migrations/`, never edit one that has been applied, and
extend `supabase/tests/online_services.sql`. Then run the tests on a throwaway
database of a local PostgreSQL (CI does the same):

```bash
PGHOST=/var/run/postgresql bash supabase/tests/run.sh
```

After applying it to the project, run the security advisor.
