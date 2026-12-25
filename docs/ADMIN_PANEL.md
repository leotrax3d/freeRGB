# Admin page

<https://leotrax3d.github.io/freeRGB/admin/> (`apps/admin`, in German) shows how
freeRGB is used and the reports users sent. The page itself is public and holds no
data; the database only answers an account that is listed as an admin and signed in
with a second factor (see [ONLINE_SERVICES.md](ONLINE_SERVICES.md)).

- **Übersicht:** new installations, active today, active this month, open crashes;
  active installations per day; shares of versions and systems; crashes grouped by
  cause. Only users who agreed are counted.
- **Berichte:** read a report, set its status, add a private note, delete it. Reports
  carry no address, so they cannot be answered. They are deleted after 90 days.
- **Effekte:** ratings and downloads.

## Set up an admin (once)

1. Supabase dashboard, Authentication, Users, "Add user": e-mail address and a long
   password of its own.
2. Authentication, Sign In / Providers: switch off "Allow new users to sign up".
3. SQL editor, with the ID shown for the new user:
   `insert into private.admins (user_id) values ('<user id>');`
4. Sign in on the admin page right away and scan the code with an authenticator app.
   Until this is done, the password alone would be enough to set up the second factor.

If the authenticator is lost, delete the factor of the user in the dashboard and
scan a new code. Removing the row from `private.admins` ends access immediately.

The Supabase account of the owner can read everything as well. Protect it with a
second factor too.

## Development

`npm ci && npm run dev` in `apps/admin`. The sign-in lasts as long as the browser tab.
