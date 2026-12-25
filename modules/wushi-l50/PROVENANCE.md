# Provenance: freeRGB module `wushi-l50`

SPDX-License-Identifier: GPL-2.0-or-later

GPL-2.0-or-later port from OpenRGB. No GPL code is copied into `crates/`.
Upstream commit: `bbc77470a7cba56af60989e54ba910d5ac66a3ac`.

| Upstream (`Controllers/WushiController/`) | Ported behaviour |
|---|---|
| `WushiL50USBDetect.cpp` | VID 306F, PID 1234 |
| `WushiL50USBController.cpp` | 65-byte feature report, `0xCC` prefix on Windows only |
| `RGBController_WushiL50USB.cpp` | static effect, speed 1, brightness 2, four zones |

Changes: only per-zone colour; the hardware effects are not ported.

Status: ported and simulation-tested; not confirmed on hardware.
