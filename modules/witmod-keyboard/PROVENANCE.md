# Provenance: freeRGB module `witmod-keyboard`

SPDX-License-Identifier: GPL-2.0-or-later

GPL-2.0-or-later port from OpenRGB. No GPL code is copied into `crates/`.
Upstream commit: `bbc77470a7cba56af60989e54ba910d5ac66a3ac`.

| Upstream (`Controllers/WitmodKeyboardController/`) | Ported behaviour |
|---|---|
| `WitmodKeyboardControllerDetect.cpp` | VID 0416, PID C345, interface 2 |
| `WitmodKeyboardController.cpp` | model query, custom-mode packet, eight colour packets |
| `RGBController_WitmodKeyboard.cpp` | key offsets for both sizes |

Changes: only the custom (per-key) mode; keys are numbered and placed by their
row in the upstream table.

Status: ported and simulation-tested; not confirmed on hardware.
