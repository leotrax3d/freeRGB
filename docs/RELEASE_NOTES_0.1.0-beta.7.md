# freeRGB 0.1.0-beta.7

Test release on top of [0.1.0-beta.5](RELEASE_NOTES_0.1.0-beta.5.md). This is a beta:
most hardware support has **not** been tested on real devices. The "Untested
hardware" section of the beta.5 notes still applies unchanged.

## Highlights since beta.5

- **Native Rust GUI replaces the Tauri/web desktop app.** `freergb-gui` (egui) now
  uses the web app's design (shadcn/ui-style dark theme, Inter font, grouped
  sidebar) and is the only client. Launcher, tray and installer start it; the
  old `freergb-desktop.exe` and the "Classic" shortcut are removed on upgrade.
- New native pages: Marketplace (install, update, open, enable/disable,
  uninstall, privacy settings), Devices, Layout and Profiles as their own pages,
  and a first-run setup wizard with the unchanged safety notice (version 3,
  English only).
- Translations from the former web app's locale files. Languages in Latin,
  Cyrillic or Greek script; others fall back to English for now. So far only
  navigation, page titles, marketplace and setup are translated.
- Self-written installer for Windows and Linux replaces Inno Setup.
- Shared, GUI-neutral session layer (`freergb-session`), faster CI.
- Website: the interactive web demo was retired; screenshots now show the
  native GUI.

## Known gaps

- Pages other than marketplace and setup are still English only.
- CJK, Arabic and Indic languages are not offered yet (fonts missing).
- The motherboard fan identification step of the old wizard is not ported; fan
  headers are assigned under Cooling.
