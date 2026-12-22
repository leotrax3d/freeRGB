# freeRGB 0.1.0-beta.9

Beta on top of [0.1.0-beta.8](RELEASE_NOTES_0.1.0-beta.8.md). Most hardware support
has **not** been tested on real devices.

## Install this version by hand once

**freeRGB 0.1.0-beta.5 to 0.1.0-beta.8 cannot update to this version by themselves.**
Download the installer below and run it over the existing installation; profiles are
kept. The release key had to be replaced because the old one was lost, and those
versions only trust the old key. Automatic updates work again from beta.9 on.

## Highlights since beta.8

- **Signed releases.** A release now goes public only after the updater's own check
  has accepted the installer signature.
- **Linux packages:** `.deb` and AppImage, for Ubuntu 24.04, Debian 13 or newer.
- **28 effects built in** instead of 3; they work offline.
- **Fan guard:** an independent process hands Linux hwmon and GPU fans back when the
  background service crashes or hangs. SIGTERM now also returns them. Assigning GPU
  fans through the local API works again.
- **Application rules and global shortcuts** run in the background service, so they
  keep working when the window is closed. Both are off by default. New on Linux with
  X11; Wayland is not supported.
- `freergb stop-installed-daemon` no longer reports a stopped service as still running when the user
  cannot write to the installation directory.
- The compatibility list counts only devices the hardware modules really accept:
  510 instead of 1084 entries are marked as implemented.

## Known gaps

- The fan guard was tested with simulated fans on Linux only, not with real fans, a
  BIOS or a GPU driver, and not on Windows. It does not cover Windows motherboard
  channels, cooling plugins or the iCUE LINK hub.
- Application rules and shortcuts were not tested on a real Windows or Linux desktop.
- The Windows installer has no Authenticode signature, so SmartScreen may warn.
- Upgrading from beta.8 by hand and updating from beta.9 to a later version have not
  been tested on a real computer.
