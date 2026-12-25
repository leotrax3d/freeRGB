# Provenance: freeRGB module `robobloq`

SPDX-License-Identifier: GPL-2.0-or-later

GPL-2.0-or-later port from OpenRGB. No GPL code is copied into `crates/`.
Upstream commit: `bbc77470a7cba56af60989e54ba910d5ac66a3ac`.

| Upstream (`Controllers/RobobloqLightStripController/`) | Ported behaviour |
|---|---|
| `RobobloqLightStripControllerDetect.cpp` | VID 1A86, PID FE07, usage FF00:01 |
| `RobobloqLightStripController.cpp` | device-info read for the LED count, brightness, screen-sync message |
| `RobobloqRangeMerger.cpp` | merging the LEDs into at most 34 colour ranges |

Changes: Direct only, brightness 255. Effects and their speed are not ported;
the serial and firmware strings are not used.

Status: ported and simulation-tested; not confirmed on hardware.
