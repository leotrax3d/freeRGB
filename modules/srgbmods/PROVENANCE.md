# Provenance: freeRGB module `srgbmods`

SPDX-License-Identifier: GPL-2.0-or-later

GPL-2.0-or-later port from OpenRGB. No GPL code is copied into `crates/`.
Upstream commit: `bbc77470a7cba56af60989e54ba910d5ac66a3ac`.

| Upstream (`Controllers/SRGBmodsController/`) | Ported behaviour |
|---|---|
| `SRGBmodsControllerDetect.cpp` | VID 16D0, PIDs 1123 (Pico) and 1205 (V1) |
| `SRGBmodsPicoController.cpp` | 65-byte colour packets of 20 LEDs, two channels |
| `SRGBmodsLEDControllerV1.cpp` | 65-byte colour packets (`AA`), one channel |

Changes: upstream also checks the USB product string; here the two USB ids
decide. LED counts are set by the user (default 120 per header, maximum 512 or
800). The V1 configuration message (`BB`), which stores hardware effects, is
never sent. The Pico keepalive is not needed: the daemon sends every frame.

Status: ported and simulation-tested; not confirmed on hardware.
