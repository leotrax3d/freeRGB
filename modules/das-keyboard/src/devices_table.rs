// SPDX-License-Identifier: GPL-2.0-or-later
// Hand-written from OpenRGB bbc77470a7cba56af60989e54ba910d5ac66a3ac,
// Controllers/DasKeyboardController/DasKeyboardControllerDetect.cpp.
use crate::table::Detector;

pub const DETECTORS: &[Detector] = &[
    Detector {
        name: "Das Keyboard Q4 RGB",
        vid: 0x24f0,
        pid: 0x2037,
        interface: 1,
        usage_page: 0x01,
        usage: 0x80,
    },
    Detector {
        name: "Das Keyboard Q5 RGB",
        vid: 0x24f0,
        pid: 0x2020,
        interface: 1,
        usage_page: 0,
        usage: 0,
    },
    Detector {
        name: "Das Keyboard Q5S RGB",
        vid: 0x24f0,
        pid: 0x209a,
        interface: 1,
        usage_page: 0,
        usage: 0,
    },
];
