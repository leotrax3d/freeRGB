# Provenance: freeRGB module `nzxt-kraken`

SPDX-License-Identifier: GPL-2.0-or-later

GPL-2.0-or-later port from OpenRGB. No GPL code is copied into `crates/`.
Upstream commit: `bbc77470a7cba56af60989e54ba910d5ac66a3ac`.

| Upstream (`Controllers/NZXTKrakenController/`) | Ported behaviour |
|---|---|
| `NZXTKrakenControllerDetect.cpp` | VID 1E71, PIDs 170E and 1715 |
| `NZXTKrakenController.cpp` | 64-byte effect message, logo in GRB order |
| `RGBController_NZXTKraken.cpp` | Direct: fixed mode on the sync channel, 1 + 8 LEDs |

Changes: only Direct. The status report is not read and nothing that controls
pump or fan is ported.

Status: ported and simulation-tested; not confirmed on hardware.
