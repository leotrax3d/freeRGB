// SPDX-License-Identifier: GPL-2.0-or-later
//! Lian Li inventory module.
//!
//! The nine USB-HID detector rows (Uni Hub SL/AL, SL/AL V2, SL V2 v0.5, SL
//! Infinity, Strimer L Connect, GA II Trinity, GA II Trinity Performance) are
//! inventoried with interface/usage-page qualifications. The generic
//! REGISTER_DETECTOR rows (Uni Hub legacy, Universal Screen, AL10) are non-HID
//! USB transports and blocked under freeRGB policy. Each HID row dispatches to
//! its own controller; nothing is claimed as supported.
//!
//! Licensing note: the upstream LianLiUniHubSL sources carry
//! GPL-2.0-only SPDX headers; porting those paths would constrain the module
//! license accordingly.
pub mod devices_table;
pub mod table;
pub mod trinity;
use freergb_module_api::sdk::Hid;
use freergb_module_api::{
    Capabilities, ErrorCode, Identification, InterfaceInfo, ModuleError, ModuleInfo, MODULE_API,
};
pub const MODULE_ID: &str = "lianli";
fn err(e: impl std::fmt::Display) -> ModuleError {
    ModuleError::new(ErrorCode::Protocol, e.to_string())
}
#[derive(Default)]
pub struct LianLi {
    trinity: bool,
}
impl freergb_module_api::sdk::Module for LianLi {
    fn info(&self) -> ModuleInfo {
        ModuleInfo {
            id: MODULE_ID.into(),
            version: env!("CARGO_PKG_VERSION").into(),
            family: "LianLiController".into(),
            api: MODULE_API,
        }
    }
    fn identify(&self, i: &InterfaceInfo) -> Identification {
        table::identify(i)
    }
    fn initialize_with_zones(
        &mut self,
        i: &InterfaceInfo,
        _: Option<&[freergb_module_api::Zone]>,
        hid: &mut dyn Hid,
    ) -> Result<Capabilities, ModuleError> {
        let id = table::identify(i);
        if !id.supported {
            return Err(err(
                "the Lian Li protocol path is not ported; this device is unsupported",
            ));
        }
        // Upstream GetControllerInfo: one firmware request, then two reads.
        hid.write(&trinity::firmware_query())?;
        let _ = hid.read(64, -1);
        let _ = hid.read(64, -1);
        self.trinity = true;
        Ok(freergb_module_api::Capabilities {
            name: id.model.unwrap_or_else(|| "Lian Li GA II Trinity".into()),
            kind: freergb_module_api::DeviceKind::LightingController,
            layout: freergb_core::LedLayout {
                width: 2,
                height: 1,
                leds: vec![
                    freergb_core::Led {
                        name: "Inner Ring LEDs".into(),
                        pos: (0, 0),
                    },
                    freergb_core::Led {
                        name: "Outer Ring LEDs".into(),
                        pos: (1, 0),
                    },
                ],
            },
            firmware: None,
            restore: freergb_module_api::Restore::LastFrame,
            zones: vec![freergb_module_api::Zone {
                name: "Ring".into(),
                leds: 2,
            }],
        })
    }
    fn initialize(
        &mut self,
        i: &InterfaceInfo,
        h: &mut dyn Hid,
    ) -> Result<Capabilities, ModuleError> {
        self.initialize_with_zones(i, None, h)
    }
    fn frame(
        &mut self,
        colors: &[freergb_core::Rgb],
        hid: &mut dyn Hid,
    ) -> Result<(), ModuleError> {
        if !self.trinity {
            return Err(err("Lian Li module is not initialized"));
        }
        let [inner, outer] = colors else {
            return Err(err("GA II Trinity needs two colours: inner and outer ring"));
        };
        hid.write(&trinity::static_colour(
            (inner.r, inner.g, inner.b),
            (outer.r, outer.g, outer.b),
        ))?;
        Ok(())
    }
    fn shutdown(
        &mut self,
        _: Option<freergb_core::Rgb>,
        _: &mut dyn Hid,
    ) -> Result<(), ModuleError> {
        Ok(())
    }
}
#[cfg(test)]
mod tests;
