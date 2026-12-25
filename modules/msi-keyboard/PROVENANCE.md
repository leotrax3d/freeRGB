# Provenance: freeRGB module `msi-keyboard`

SPDX-License-Identifier: GPL-2.0-or-later

GPL-2.0-or-later port from OpenRGB. No GPL code is copied into `crates/`.
Upstream commit: `bbc77470a7cba56af60989e54ba910d5ac66a3ac`.

| Upstream (`Controllers/MSIKeyboardController/`) | Ported behaviour |
|---|---|
| `*ControllerDetect.cpp` | four detectors, usage 00FF:01 |
| `MSIKeyboard1565Controller.cpp`, `RGBController_MSIMysticLightKB.cpp` | four zones in static mode |
| `MSIMysticLight64Controller.cpp`, `RGBController_MSIMysticLight64.cpp` | one LED in static mode |

Changes: the devices have no per-LED direct mode; the static mode carries the
colour. Upstream marks none of these modes as saving. Animated modes are not
ported.

Status: ported and simulation-tested; not confirmed on hardware.
