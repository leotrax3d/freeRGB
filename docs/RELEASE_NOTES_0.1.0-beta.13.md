# freeRGB 0.1.0-beta.13

> [!WARNING]
> **Test version. For testing only, and at your own risk.**
>
> - freeRGB is unfinished beta software. Do not rely on it for a computer you need.
> - Most of it was tested **only in simulation, not on real hardware**.
> - An earlier beta froze a laptop at startup. The cause is not proven, and the
>   protection added since then was not tested on a real computer.
> - Fan and pump control can overheat or damage hardware if something goes wrong.
> - There is no warranty. Save your work and make a backup before you install it.

Beta on top of
[0.1.0-beta.12](https://github.com/leotrax3d/freeRGB/blob/main/docs/RELEASE_NOTES_0.1.0-beta.12.md). It brings a quiet
mode, effects you draw yourself and many more devices.

## Updating

- **Windows, from beta.9 or later:** the app offers this version by itself. If that does
  not work, run the installer below over the existing installation.
- **Windows, from beta.5 to beta.8:** run the installer below once by hand.
- **Linux:** run the [install command](https://github.com/leotrax3d/freeRGB#install) again
  or install the new package.

Profiles and settings are kept. The Windows setup is about 50 MB.

## Fans

- **Quiet mode:** the speaker button on the Cooling page, or the tray menu on Windows, runs
  the fans as quietly as is safe for one hour. Then your normal settings return by
  themselves. It ends early when something gets too warm, and pumps are never slowed down.
- **Fans on a Corsair iCUE LINK hub** now appear with their speed. They are shown, not
  controlled. The hub is read when you open the page, at most once a minute, because each
  reading can make its lights flicker briefly.

## Lighting

- **Draw your own effects:** paint colours along a repeating timeline and the devices show
  them right away. Saved effects appear as tiles like the others.
- The dot in front of device names is gone.
- **Motherboard RGB:** the switch is saved at once and starts the search by itself.

## Also new

- **Monitoring:** smoother curves without gaps, and your own fan names. The numbers stay the
  measured ones.
- **Marketplace:** no error message any more only because there is no online effect list yet.
- **More than 60 more USB devices**, among them Corsair receivers, ASUS and Dell gaming laptops, MSI
  laptop keyboards, Razer mice and keypads, Mountain Everest and Keychron keyboards.
- **MSI motherboards:** colours for 94 models. freeRGB reads the settings of the board first
  and stops if they look unusual.
- **Gigabyte motherboards on Linux:** the headers for addressable RGB strips now work with
  all five supported controllers.

The new devices use modules that are downloaded in the app. All of them were tested in
simulation only.

## Known gaps

- Quiet mode, the fan display for the iCUE LINK hub and drawn effects have not run in the
  app on a real computer yet, only with simulated devices. Reading the speeds from a real
  hub was tested with a separate command.
- An early test build of beta.12 ran on one real Windows PC: installing, naming fans, "Spin
  faster" and the ready-made fan profiles worked there. Your own fan curves were not tested
  on real hardware.
- Quiet mode does not change fixed speeds and RPM targets of motherboard fans on Windows, or
  lighting hubs that control their own fans.
- On Linux, fan control was tested only with simulated fans.
- The automatic update inside the app has never run as a whole.
- The protection against freezes does not detect freezes later than a few minutes after
  the start.
- Most translations are machine-made.
- The Windows installer is not signed, so SmartScreen may warn.
