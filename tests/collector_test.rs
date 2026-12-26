mod common;

use std::collections::BTreeMap;
use std::net::TcpListener;
use std::time::{Duration, Instant};

use common::FakeGateway;
use ecowitt_exporter::collector::{Collector, Snapshot, SoilSensor};

fn collect(gateway: &FakeGateway) -> Snapshot {
    Collector::new(&gateway.url, Duration::from_secs(5), BTreeMap::new()).collect()
}

#[test]
fn merges_all_endpoints_by_channel() {
    let snap = collect(&FakeGateway::start());

    assert!(snap.up);
    assert!(
        snap.endpoints.values().all(|ok| *ok),
        "{:?}",
        snap.endpoints
    );
    assert_eq!(snap.gateway_version.as_deref(), Some("GW3000B_V1.2.1"));
    assert_eq!(snap.soil.keys().copied().collect::<Vec<_>>(), [1, 2, 3, 4]);
    assert_eq!(
        snap.soil[&2],
        SoilSensor {
            name: String::new(),
            id: Some("A0002".into()),
            model: Some("wh51".into()),
            moisture_percent: Some(56.0),
            battery_level: Some(5.0),
            battery_volts: Some(1.6),
            rssi_dbm: Some(-73.0),
            signal_level: Some(4.0),
            raw_ad: Some(268.0),
            calibration_min_ad: Some(53.0),
            calibration_max_ad: Some(436.0),
            custom_calibration: Some(true),
        }
    );
}

#[test]
fn stops_paging_once_every_sensor_is_found() {
    let gateway = FakeGateway::start();
    collect(&gateway);

    // The gateway says it has 4 pages, and the soil sensors are on the third.
    let pages: Vec<_> = gateway
        .requests()
        .into_iter()
        .filter(|path| path.starts_with("/get_sensors_info"))
        .collect();
    assert_eq!(pages.len(), 3, "{pages:?}");
}

#[test]
fn configured_names_override_gateway_names() {
    let gateway = FakeGateway::with_changes(&[(
        "/get_livedata_info",
        Some(
            r#"{"ch_soil":[
                {"channel":"1","name":"from gateway","humidity":"40%"},
                {"channel":"2","name":"from gateway","humidity":"50%"}
            ]}"#,
        ),
    )]);
    let names = BTreeMap::from([(1, "Back lawn".to_owned()), (9, "Unpaired".to_owned())]);
    let snap = Collector::new(&gateway.url, Duration::from_secs(5), names).collect();

    assert_eq!(snap.soil[&1].name, "Back lawn");
    assert_eq!(snap.soil[&2].name, "from gateway");
    assert!(!snap.soil.contains_key(&9));
}

#[test]
fn placeholders_are_missing_values() {
    let gateway = FakeGateway::with_changes(&[(
        "/get_livedata_info",
        Some(
            r#"{"ch_soil":[
                {"channel":"1","humidity":"--%","battery":"--","voltage":""},
                {"channel":"2","humidity":"nan"}
            ]}"#,
        ),
    )]);
    let snap = collect(&gateway);

    assert_eq!(snap.soil[&1].moisture_percent, None);
    assert_eq!(snap.soil[&1].battery_level, None);
    assert_eq!(snap.soil[&1].battery_volts, None);
    assert_eq!(snap.soil[&2].moisture_percent, None);
}

#[test]
fn gateway_without_soil_sensors_is_up() {
    let live = Some(r#"{"common_list":[]}"#);
    let snap = collect(&FakeGateway::with_changes(&[("/get_livedata_info", live)]));

    assert!(snap.up);
    assert!(snap.soil.is_empty());
}

#[test]
fn moisture_survives_failing_detail_endpoints() {
    let snap = collect(&FakeGateway::with_changes(&[
        ("/get_cli_soilad", None),
        ("/get_version", Some("not json")),
    ]));

    assert!(snap.up);
    assert!(!snap.endpoints["get_cli_soilad"]);
    assert!(!snap.endpoints["get_version"]);
    assert_eq!(snap.soil[&1].moisture_percent, Some(76.0));
    assert_eq!(snap.soil[&1].raw_ad, None);
}

#[test]
fn failing_live_data_is_down() {
    let snap = collect(&FakeGateway::with_changes(&[("/get_livedata_info", None)]));

    assert!(!snap.up);
    assert!(snap.soil.is_empty());
}

#[test]
fn silent_gateway_times_out() {
    // Connections are queued but never answered.
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let start = Instant::now();
    let snap = Collector::new(&url, Duration::from_millis(300), BTreeMap::new()).collect();

    assert!(!snap.up);
    assert!(start.elapsed() < Duration::from_secs(3));
}
