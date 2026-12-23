// SPDX-License-Identifier: GPL-2.0-or-later
use freergb_module_api::{DeviceKind, Identification, InterfaceInfo};

pub struct Detector {
    pub name: &'static str,
    pub vid: u16,
    pub pid: u16,
    pub dualsense: bool,
}

pub fn device(i: &InterfaceInfo) -> Option<&'static Detector> {
    crate::devices_table::DETECTORS
        .iter()
        .find(|d| d.vid == i.vid && d.pid == i.pid)
}

pub fn identify(i: &InterfaceInfo) -> Identification {
    let d = device(i);
    // Only the DualShock 4 light bar is ported. DualSense needs its own report
    // layout and stays inventoried.
    let supported = d.is_some_and(|x| !x.dualsense);
    Identification {
        supported,
        model: d.map(|x| x.name.into()),
        kind: d.map(|_| DeviceKind::Accessory),
        reason: Some(if supported {
            "DualShock 4 light bar (simulated only)".into()
        } else if d.is_some() {
            "Sony DualSense report layout is not ported".into()
        } else {
            "no Sony gamepad HID detector".into()
        }),
    }
}
