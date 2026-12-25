# Provenance: freeRGB module `oks-keyboard`

SPDX-License-Identifier: GPL-2.0-or-later

GPL-2.0-or-later port from OpenRGB. No GPL code is copied into `crates/`.
Upstream commit: `bbc77470a7cba56af60989e54ba910d5ac66a3ac`.

| Upstream (`Controllers/OKSController/`) | Ported behaviour |
|---|---|
| `OKSKeyboardControllerDetect.cpp` | VID 1C4F, PID EE88, interface 1 |
| `OKSKeyboardController.cpp` | checksummed 65-byte reports for mode and colours |
| `RGBController_OKSKeyboard.cpp` | 6 x 21 matrix slots |

Changes: upstream picks the 87-key or 108-key layout from the serial number,
which modules never read, so all 126 slots are exposed as a numbered grid. The
user modes and hardware effects are not ported.

Status: ported and simulation-tested; not confirmed on hardware.
