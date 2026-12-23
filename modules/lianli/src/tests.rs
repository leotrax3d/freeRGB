// SPDX-License-Identifier: GPL-2.0-or-later
use freergb_module_api::sdk::{Hid, Module};
use freergb_module_api::{InterfaceInfo, ModuleError};

#[derive(Default)]
struct Fake {
    writes: Vec<Vec<u8>>,
    features: Vec<Vec<u8>>,
}
impl Fake {}
impl Hid for Fake {
    fn write(&mut self, b: &[u8]) -> Result<usize, ModuleError> {
        self.writes.push(b.to_vec());
        Ok(b.len())
    }
    fn read(&mut self, len: usize, _: i32) -> Result<Vec<u8>, ModuleError> {
        Ok(vec![0; len])
    }
    fn send_feature(&mut self, b: &[u8]) -> Result<usize, ModuleError> {
        self.features.push(b.to_vec());
        Ok(b.len())
    }
    fn get_feature(&mut self, _: &[u8], _: usize) -> Result<Vec<u8>, ModuleError> {
        unreachable!()
    }
}

#[test]
fn inventory_is_complete() {
    // upstream: 9 USB-HID detector rows; the branch version listed 18 (duplicated)
    // and skipped the IPU/usage-page qualifications.
    assert_eq!(crate::devices_table::DETECTORS.len(), 9);
    // ENE (0x0CF2) UniHubs + Strimer, Nuvoton (0x0416) GA II
    assert_eq!(
        crate::devices_table::DETECTORS
            .iter()
            .filter(|d| d.vid == 0x0cf2)
            .count(),
        7
    );
    assert_eq!(
        crate::devices_table::DETECTORS
            .iter()
            .filter(|d| d.vid == 0x0416)
            .count(),
        2
    );
}

fn info_for(row: usize) -> InterfaceInfo {
    let d = &crate::devices_table::DETECTORS[row];
    InterfaceInfo {
        vid: d.vid,
        pid: d.pid,
        interface: d.interface as i32,
        usage_page: d.usage_page,
        usage: d.usage,
        product: None,
    }
}

fn is_trinity(row: usize) -> bool {
    crate::devices_table::DETECTORS[row].handler == "DetectLianLiGAIITrinity"
}

#[test]
fn only_the_trinity_rows_are_supported() {
    let mut trinity_rows = 0;
    for row in 0..crate::devices_table::DETECTORS.len() {
        let id = crate::table::identify(&info_for(row));
        if is_trinity(row) {
            trinity_rows += 1;
            assert!(id.supported, "trinity row {row} must be supported");
        } else {
            assert!(!id.supported, "row {row} must not claim support");
            assert!(id.reason.as_deref().unwrap().contains("not ported"));
        }
    }
    assert_eq!(trinity_rows, 2);
}

#[test]
fn wrong_interface_is_not_supported() {
    let row = (0..crate::devices_table::DETECTORS.len())
        .find(|r| is_trinity(*r))
        .unwrap();
    let mut i = info_for(row);
    i.interface = 1; // upstream registers interface 2 for the Trinity rows
    assert!(!crate::table::identify(&i).supported);
}

#[test]
fn trinity_firmware_query_then_two_reads_then_static_frame() {
    let row = (0..crate::devices_table::DETECTORS.len())
        .find(|r| is_trinity(*r))
        .unwrap();
    let mut m = crate::LianLi::default();
    let mut h = Fake::default();
    let caps = m.initialize(&info_for(row), &mut h).unwrap();
    assert_eq!(caps.layout.leds.len(), 2);
    assert_eq!(h.writes.len(), 1);
    let q = &h.writes[0];
    assert_eq!(q.len(), 64);
    assert_eq!((q[0], q[1]), (0x01, 0x86));
    assert!(q[2..].iter().all(|b| *b == 0));

    let inner = freergb_core::Rgb { r: 1, g: 2, b: 3 };
    let outer = freergb_core::Rgb { r: 4, g: 5, b: 6 };
    m.frame(&[inner, outer], &mut h).unwrap();
    let w = &h.writes[1];
    assert_eq!(w.len(), 64);
    assert_eq!(&w[..9], &[0x01, 0x83, 0, 0, 0, 0x13, 0x02, 0x03, 0x02]);
    assert_eq!(&w[0x0A..0x0D], &[1, 2, 3]);
    assert_eq!(&w[0x0D..0x10], &[4, 5, 6]);
    assert!(w[0x10..].iter().all(|b| *b == 0));
}

#[test]
fn trinity_frame_needs_two_colours_and_init_first() {
    let row = (0..crate::devices_table::DETECTORS.len())
        .find(|r| is_trinity(*r))
        .unwrap();
    let mut m = crate::LianLi::default();
    let mut h = Fake::default();
    assert!(m.frame(&[], &mut h).is_err());
    m.initialize(&info_for(row), &mut h).unwrap();
    let c = freergb_core::Rgb { r: 0, g: 0, b: 0 };
    assert!(m.frame(&[c], &mut h).is_err());
}

#[test]
fn unsupported_initialize_fails_without_io() {
    let mut m = crate::LianLi::default();
    let mut h = Fake::default();
    assert!(m.initialize(&info_for(0), &mut h).is_err());
    assert!(h.writes.is_empty() && h.features.is_empty());
}
