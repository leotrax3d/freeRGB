# Provenance: freeRGB module `lg-monitor`

SPDX-License-Identifier: GPL-2.0-or-later

GPL-2.0-or-later port from OpenRGB. No GPL code is copied into `crates/`.
Upstream commit: `bbc77470a7cba56af60989e54ba910d5ac66a3ac`.

| Upstream (`Controllers/LGMonitorController/`) | Ported behaviour |
|---|---|
| `LGMonitorControllerDetect.cpp` | VID 043E, PID 9A8A, interface 1, usage FF01:01 (38GL950G is disabled upstream) |
| `LGMonitorController.cpp` | power on, direct mode, 192-byte colour message with XOR checksum |
| `RGBController_LGMonitor.cpp` | 48 LEDs |

Changes: the static and animated modes, which save to the monitor, are not
ported. The keepalive thread is not needed: the daemon sends every frame.

Status: ported and simulation-tested; not confirmed on hardware.
