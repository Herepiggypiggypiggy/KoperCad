//! Fieldbus line planning against hand-worked cases.

use novo_examples::lineup::{BusDevice, BusKind, BusLine};

fn line(kind: BusKind, baud: f64, lengths: &[f64]) -> BusLine {
    BusLine {
        kind,
        baud_kbit: baud,
        devices: lengths
            .iter()
            .enumerate()
            .map(|(i, m)| BusDevice {
                name: format!("Node {}", i + 1),
                cable_m: *m,
            })
            .collect(),
    }
}

#[test]
fn profibus_splits_segments_by_length_and_station_count() {
    // 1500 kbit/s: 200 m a segment. 90 + 90 fits, the third 90 m starts a new one.
    let p = line(BusKind::ProfibusDp, 1500.0, &[90.0, 90.0, 90.0])
        .plan()
        .unwrap();
    assert_eq!(p.repeaters, 1);
    assert_eq!(p.segment_m, vec![180.0, 90.0]);
    assert_eq!(p.devices[0].address, "3");
    // 40 short hops: the controller and 30 devices fill the first segment (one place kept for
    // the repeater), the rest follow it
    let p = line(BusKind::ProfibusDp, 93.75, &[1.0; 40]).plan().unwrap();
    assert_eq!(p.repeaters, 1);
    assert_eq!(p.devices.iter().filter(|d| d.segment == 0).count(), 30);
}

#[test]
fn modbus_length_limit_follows_the_rate() {
    assert_eq!(
        line(BusKind::ModbusRtu, 19.2, &[700.0])
            .plan()
            .unwrap()
            .repeaters,
        0
    );
    let e = line(BusKind::ModbusRtu, 115.2, &[700.0])
        .plan()
        .unwrap_err();
    assert!(e.to_string().contains("600 m"), "{e}");
    assert!(line(BusKind::ModbusRtu, 100.0, &[5.0]).plan().is_err());
}

#[test]
fn ethernet_hops_are_limited_to_100_m_and_get_addresses() {
    let p = line(BusKind::Profinet, 0.0, &[20.0, 100.0]).plan().unwrap();
    assert_eq!(p.devices[1].address, "192.168.0.12");
    assert_eq!(p.total_m, 120.0);
    assert!(line(BusKind::Ethercat, 0.0, &[101.0]).plan().is_err());
    let p = line(BusKind::Ethercat, 0.0, &[5.0, 5.0]).plan().unwrap();
    assert_eq!(p.devices[1].address, "1002");
}

#[test]
fn io_link_needs_a_master_per_eight_ports() {
    let p = line(BusKind::IoLink, 0.0, &[10.0; 9]).plan().unwrap();
    assert_eq!(p.repeaters, 2);
    assert_eq!(p.devices[8].address, "master 2 port 1");
    assert!(line(BusKind::IoLink, 0.0, &[21.0]).plan().is_err());
}

#[test]
fn bad_input_is_refused() {
    assert!(line(BusKind::Profinet, 0.0, &[]).plan().is_err());
    assert!(line(BusKind::Profinet, 0.0, &[0.0]).plan().is_err());
}

#[test]
fn the_report_lists_segments_and_addresses() {
    let l = line(BusKind::Profinet, 0.0, &[20.0, 35.0]);
    let text = l.plan().unwrap().report(&l);
    assert!(
        text.starts_with("PROFINET: 2 devices, 55 m of cable"),
        "{text}"
    );
    assert!(
        text.contains("Node 2: address 192.168.0.12, 35 m"),
        "{text}"
    );
}

/// The drawn topology marks only the cables over this.
#[test]
fn each_bus_has_its_own_cable_limit() {
    assert_eq!(
        line(BusKind::IoLink, 0.0, &[1.0]).cable_limit_m(),
        Some(20.0)
    );
    assert_eq!(
        line(BusKind::Ethernet, 0.0, &[1.0]).cable_limit_m(),
        Some(100.0)
    );
    assert_eq!(
        line(BusKind::EthernetIp, 0.0, &[1.0]).cable_limit_m(),
        Some(100.0)
    );
    assert_eq!(
        line(BusKind::ModbusRtu, 115.2, &[1.0]).cable_limit_m(),
        Some(600.0)
    );
    assert_eq!(
        line(BusKind::ModbusRtu, 100.0, &[1.0]).cable_limit_m(),
        None
    );
    let p = line(BusKind::Ethernet, 0.0, &[5.0, 5.0]).plan().unwrap();
    assert_eq!(p.devices[1].address, "192.168.0.12");
}
