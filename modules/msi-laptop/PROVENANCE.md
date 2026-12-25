# Provenance: freeRGB module `msi-laptop`

SPDX-License-Identifier: GPL-2.0-or-later

GPL-2.0-or-later port from OpenRGB. No GPL code is copied into `crates/`.
Upstream commit: `bbc77470a7cba56af60989e54ba910d5ac66a3ac`.

| Upstream (`Controllers/MSILaptopController/`) | Ported behaviour |
|---|---|
| `MSILaptopControllerDetect.cpp` | four detectors, LED ids, keyboard matrix |
| `MSILaptopController.cpp` | 525-byte feature reports; GE68HX lightbar form with commit |
| `RGBController_MSILaptop.cpp` | zones, Direct only |

Changes: upstream picks the model from the DMI name. All models share the
keyboard table and the lightbar tables follow the USB product id, so the DMI
name is not needed. The USB vendor id is SteelSeries'; the code is OpenRGB's
MSI laptop controller, not the locked SteelSeries controllers.

Status: ported and simulation-tested; not confirmed on hardware.
