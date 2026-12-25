# Provenance: freeRGB module `redsquare-keyrox`

SPDX-License-Identifier: GPL-2.0-or-later

GPL-2.0-or-later port from OpenRGB. No GPL code is copied into `crates/`.
Upstream commit: `bbc77470a7cba56af60989e54ba910d5ac66a3ac`.

| Upstream (`Controllers/RedSquareKeyroxController/`) | Ported behaviour |
|---|---|
| `RedSquareKeyroxControllerDetect.cpp` | two detectors, interface 3, usage FF00:02 |
| `RedSquareKeyroxController.cpp` | custom-mode selection, 521-byte colour report |
| `RGBController_RedSquareKeyrox.cpp` | key matrix and buffer positions |

Changes: only the custom (per-key) mode; keys are numbered.

Status: ported and simulation-tested; not confirmed on hardware.
