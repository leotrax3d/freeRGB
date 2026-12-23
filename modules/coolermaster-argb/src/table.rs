// SPDX-License-Identifier: GPL-2.0-or-later
use crate::devices_table::DETECTORS;
use freergb_module_api::{DeviceKind, Identification, InterfaceInfo};

pub fn identify(i: &InterfaceInfo) -> Identification {
    // Table lookup only. The firmware serial gate runs in `probe`.
    let d = DETECTORS.iter().find(|d| {
        d.vid == i.vid
            && d.pid == i.pid
            && d.interface == i.interface
            && d.usage_page == i.usage_page
            && d.usage == i.usage
    });
    Identification {
        supported: false,
        model: d.map(|x| x.name.into()),
        kind: d.map(|_| DeviceKind::Accessory),
        reason: Some(if d.is_some() {
            "Cooler Master ARGB needs a firmware serial check before it can be used".into()
        } else {
            "no Cooler Master ARGB detector for this interface".into()
        }),
    }
}
