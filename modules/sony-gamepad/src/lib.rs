// SPDX-License-Identifier: GPL-2.0-or-later
//! Sony DualShock 4 light bar, ported from OpenRGB `SonyDS4Controller` at
//! bbc77470a7cba56af60989e54ba910d5ac66a3ac. DualSense stays unsupported.
pub mod devices_table;
pub mod table;

use freergb_core::{Led, LedLayout, Rgb};
use freergb_module_api::sdk::{Hid, Module};
use freergb_module_api::{
    Capabilities, DeviceKind, ErrorCode, Identification, InterfaceInfo, ModuleError, ModuleInfo,
    Restore, Zone, MODULE_API,
};

pub const MODULE_ID: &str = "sony-gamepad";

/// CRC-32 as used by CRCPP `CRC_32()`: reflected, poly 0xEDB88320, init and xorout 0xFFFFFFFF.
pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

/// USB light-bar report (`sendReportUSB`).
pub fn usb_report(r: u8, g: u8, b: u8) -> Vec<u8> {
    vec![0x05, 0x07, 0x00, 0x00, 0x00, 0x00, r, g, b, 0x00, 0x00]
}

/// Bluetooth light-bar report (`sendReportBT`): built as 79 bytes, the leading
/// 0xA2 removed (hidapi adds it), and CRC-32 of the first 75 bytes appended.
pub fn bt_report(r: u8, g: u8, b: u8) -> Vec<u8> {
    let mut buf = vec![0u8; 79];
    buf[..12].copy_from_slice(&[
        0xa2, 0x11, 0xC0, 0x00, 0x07, 0x00, 0x00, 0x00, 0x00, r, g, b,
    ]);
    let crc = crc32(&buf[..75]);
    let mut out = buf[1..].to_vec();
    out[74..78].copy_from_slice(&crc.to_le_bytes());
    out
}

fn err(e: impl std::fmt::Display) -> ModuleError {
    ModuleError::new(ErrorCode::Protocol, e.to_string())
}

#[derive(Default)]
pub struct SonyGamepad {
    active: bool,
    bluetooth: bool,
}

impl Module for SonyGamepad {
    fn info(&self) -> ModuleInfo {
        ModuleInfo {
            id: MODULE_ID.into(),
            version: env!("CARGO_PKG_VERSION").into(),
            family: "SonyGamepadController".into(),
            api: MODULE_API,
        }
    }

    fn identify(&self, i: &InterfaceInfo) -> Identification {
        table::identify(i)
    }

    /// Upstream constructor: request feature report 0x02, then look for a
    /// Bluetooth input report (ID 0x11) among the next five reads.
    fn initialize(
        &mut self,
        i: &InterfaceInfo,
        hid: &mut dyn Hid,
    ) -> Result<Capabilities, ModuleError> {
        let id = table::identify(i);
        if !id.supported {
            return Err(ModuleError::new(
                ErrorCode::Unsupported,
                id.reason.unwrap_or_else(|| "unsupported".into()),
            ));
        }
        let _ = hid.get_feature(&[0x02], 64);
        self.bluetooth = false;
        for _ in 0..5 {
            if let Ok(buf) = hid.read(64, -1) {
                if buf.first() == Some(&0x11) {
                    self.bluetooth = true;
                    break;
                }
            }
        }
        self.active = true;
        Ok(Capabilities {
            name: id.model.unwrap_or_else(|| "Sony DualShock 4".into()),
            kind: DeviceKind::Accessory,
            layout: LedLayout {
                width: 1,
                height: 1,
                leds: vec![Led {
                    name: "Light bar".into(),
                    pos: (0, 0),
                }],
            },
            firmware: None,
            restore: Restore::LastFrame,
            zones: vec![Zone {
                name: "Light bar".into(),
                leds: 1,
            }],
        })
    }

    fn frame(&mut self, colors: &[Rgb], hid: &mut dyn Hid) -> Result<(), ModuleError> {
        if !self.active {
            return Err(err("Sony DualShock 4 module is not initialized"));
        }
        let [c] = colors else {
            return Err(err("DualShock 4 needs exactly one light bar colour"));
        };
        let report = if self.bluetooth {
            bt_report(c.r, c.g, c.b)
        } else {
            usb_report(c.r, c.g, c.b)
        };
        hid.write(&report)?;
        Ok(())
    }

    fn shutdown(&mut self, _: Option<Rgb>, _: &mut dyn Hid) -> Result<(), ModuleError> {
        // Upstream destructor only closes the device; no restore report.
        self.active = false;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
