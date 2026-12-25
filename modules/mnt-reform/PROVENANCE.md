# Provenance: freeRGB module `mnt-reform`

SPDX-License-Identifier: GPL-2.0-or-later

GPL-2.0-or-later port from OpenRGB. No GPL code is copied into `crates/`.
Upstream commit: `bbc77470a7cba56af60989e54ba910d5ac66a3ac`.

| Upstream (`Controllers/MNTKeyboardController/`) | Ported behaviour |
|---|---|
| `MNTKeyboardControllerDetect.cpp` | VID 1209, PIDs 6D02/6D06, interface 0, usage 01:06 |
| `MNTKeyboardController.cpp` | one write per row: `xXRGB`, row, colours |
| `RGBController_MNT*.cpp` | BGR order, 6 rows of 14 or 12 LEDs |

Changes: LEDs are numbered, not named; unused matrix positions stay as LEDs.
On Windows the keyboard collection is held by the system, so writing is
expected to fail there.

Status: ported and simulation-tested; not confirmed on hardware.
