// SPDX-License-Identifier: GPL-2.0-or-later
use freergb_core::Rgb;
use freergb_module_api::sdk::{Hid, Module};
use freergb_module_api::{InterfaceInfo, ModuleError};
use std::collections::VecDeque;

#[derive(Default)]
struct Dev {
    sent: Vec<Vec<u8>>,
    replies: VecDeque<[u8; 8]>,
}

impl Hid for Dev {
    fn delay_ms(&mut self, _: u64) -> Result<(), ModuleError> {
        Ok(())
    }
    fn write(&mut self, r: &[u8]) -> Result<usize, ModuleError> {
        Ok(r.len())
    }
    fn read(&mut self, _: usize, _: i32) -> Result<Vec<u8>, ModuleError> {
        Ok(vec![])
    }
    fn send_feature(&mut self, r: &[u8]) -> Result<usize, ModuleError> {
        self.sent.push(r.to_vec());
        Ok(r.len())
    }
    fn get_feature(&mut self, _: &[u8], _: usize) -> Result<Vec<u8>, ModuleError> {
        Ok(self.replies.pop_front().unwrap_or([0; 8]).to_vec())
    }
}

fn info(pid: u16, usage_page: u16, usage: u16) -> InterfaceInfo {
    InterfaceInfo {
        vid: 0x24f0,
        pid,
        interface: 1,
        usage_page,
        usage,
        product: None,
    }
}

/// One data report: flag 1 (more follows), size 4, payload "ABC", checksum byte.
fn handshake_reply() -> [u8; 8] {
    let mut r = [1u8, 4, b'A', b'B', b'C', 0, 0, 0];
    r[7] = r[..7].iter().fold(0u8, |a, b| a ^ b);
    r
}

#[test]
fn inventory_matches_upstream_detectors() {
    assert_eq!(crate::devices_table::DETECTORS.len(), 3);
    // Q4 needs usage page 1 / usage 0x80; Q5 and Q5S match on interface 1 alone.
    assert!(crate::table::identify(&info(0x2037, 1, 0x80)).supported);
    assert!(!crate::table::identify(&info(0x2037, 0x0c, 0x01)).supported);
    assert!(crate::table::identify(&info(0x2020, 0, 0)).supported);
    assert!(crate::table::identify(&info(0x209a, 0, 0)).supported);
}

#[test]
fn handshake_and_frame_send_changed_keys_then_apply() {
    let mut m = crate::A::default();
    let mut h = Dev::default();
    h.replies.push_back(handshake_reply());
    h.replies.push_back([0u8; 8]); // end flag for the handshake read
    let caps = m.initialize(&info(0x2020, 0, 0), &mut h).unwrap();
    assert_eq!(caps.layout.leds.len(), crate::LED_COUNT);
    assert_eq!(caps.firmware.as_deref(), Some("ABC"));
    h.sent.clear();

    let frame = vec![Rgb { r: 1, g: 2, b: 3 }; crate::LED_COUNT];
    // no replies queued: apply read returns zeros and is ignored
    m.frame(&frame, &mut h).unwrap();
    // 131 colour reports + 1 apply
    assert_eq!(h.sent.len(), crate::LED_COUNT + 1);
    assert_eq!(h.sent.last().unwrap()[1..5], [0xEA, 0x03, 0x78, 0x0A]);

    // same colours again: only the apply is sent
    h.sent.clear();
    m.frame(&frame, &mut h).unwrap();
    assert_eq!(h.sent.len(), 1);
}

#[test]
fn missing_handshake_is_an_error() {
    let mut m = crate::A::default();
    let mut h = Dev::default();
    assert!(m.initialize(&info(0x2020, 0, 0), &mut h).is_err());
}
