use ecowitt_exporter::collector::{Snapshot, SoilSensor};
use ecowitt_exporter::exporter::render;

#[test]
fn escapes_labels_and_omits_missing_values() {
    let mut snap = Snapshot {
        up: true,
        ..Default::default()
    };
    snap.soil.insert(
        3,
        SoilSensor {
            name: r#"the "big" bed"#.into(),
            moisture_percent: Some(61.0),
            ..Default::default()
        },
    );
    let out = render(&snap);

    assert!(out.contains("\necowitt_up 1\n"));
    assert!(
        out.contains(r#"ecowitt_soil_moisture_percent{channel="3",name="the \"big\" bed"} 61"#)
    );
    assert!(!out.contains("\necowitt_soil_battery_volts{"));
}

#[test]
fn down_gateway_reports_no_soil_values() {
    let out = render(&Snapshot::default());

    assert!(out.contains("\necowitt_up 0\n"));
    assert!(!out.contains("\necowitt_soil_moisture_percent{"));
}
