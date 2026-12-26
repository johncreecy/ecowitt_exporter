//! Renders a snapshot in the Prometheus text exposition format.

use std::fmt::Write;

use crate::collector::{Snapshot, SoilSensor};

type Field = fn(&SoilSensor) -> Option<f64>;

const SOIL_GAUGES: &[(&str, &str, Field)] = &[
    (
        "ecowitt_soil_moisture_percent",
        "Soil moisture, 0-100.",
        |s| s.moisture_percent,
    ),
    (
        "ecowitt_soil_battery_level",
        "Sensor battery level, 0-5.",
        |s| s.battery_level,
    ),
    (
        "ecowitt_soil_battery_volts",
        "Sensor battery voltage.",
        |s| s.battery_volts,
    ),
    (
        "ecowitt_soil_rssi_dbm",
        "Sensor radio signal strength.",
        |s| s.rssi_dbm,
    ),
    (
        "ecowitt_soil_signal_level",
        "Sensor signal bars, 0-4.",
        |s| s.signal_level,
    ),
    ("ecowitt_soil_raw_ad", "Raw soil sensor AD reading.", |s| {
        s.raw_ad
    }),
    (
        "ecowitt_soil_calibration_min_ad",
        "AD value configured as 0% moisture.",
        |s| s.calibration_min_ad,
    ),
    (
        "ecowitt_soil_calibration_max_ad",
        "AD value configured as 100% moisture.",
        |s| s.calibration_max_ad,
    ),
    (
        "ecowitt_soil_custom_calibration",
        "Whether custom calibration is enabled for the channel.",
        |s| s.custom_calibration.map(f64::from),
    ),
];

pub fn render(snap: &Snapshot) -> String {
    let mut out = String::new();
    gauge(
        &mut out,
        "ecowitt_up",
        "Whether live data could be read from the gateway.",
    );
    sample(&mut out, "ecowitt_up", &[], f64::from(snap.up));

    let name = "ecowitt_collection_duration_seconds";
    gauge(&mut out, name, "Time taken to read the gateway.");
    sample(&mut out, name, &[], snap.duration.as_secs_f64());

    let name = "ecowitt_endpoint_up";
    gauge(
        &mut out,
        name,
        "Whether a gateway API endpoint was read successfully.",
    );
    for (endpoint, ok) in &snap.endpoints {
        sample(&mut out, name, &[("endpoint", endpoint)], f64::from(*ok));
    }

    if let Some(version) = &snap.gateway_version {
        let name = "ecowitt_gateway_info";
        gauge(&mut out, name, "Gateway firmware version.");
        sample(&mut out, name, &[("version", version)], 1.0);
    }

    let name = "ecowitt_soil_sensor_info";
    gauge(
        &mut out,
        name,
        "Identity of the sensor paired to a channel.",
    );
    for (channel, s) in &snap.soil {
        if let (Some(id), Some(model)) = (&s.id, &s.model) {
            let labels = [
                ("channel", &*channel.to_string()),
                ("id", id),
                ("model", model),
            ];
            sample(&mut out, name, &labels, 1.0);
        }
    }

    for (name, help, field) in SOIL_GAUGES {
        gauge(&mut out, name, help);
        for (channel, s) in &snap.soil {
            if let Some(value) = field(s) {
                let labels = [("channel", &*channel.to_string()), ("name", &s.name)];
                sample(&mut out, name, &labels, value);
            }
        }
    }
    out
}

fn gauge(out: &mut String, name: &str, help: &str) {
    writeln!(out, "# HELP {name} {help}\n# TYPE {name} gauge").unwrap();
}

fn sample(out: &mut String, name: &str, labels: &[(&str, &str)], value: f64) {
    out.push_str(name);
    if !labels.is_empty() {
        let labels: Vec<_> = labels
            .iter()
            .map(|(k, v)| format!("{k}=\"{}\"", escape(v)))
            .collect();
        write!(out, "{{{}}}", labels.join(",")).unwrap();
    }
    writeln!(out, " {value}").unwrap();
}

fn escape(value: &str) -> String {
    value
        .replace('\\', r"\\")
        .replace('"', "\\\"")
        .replace('\n', r"\n")
}
