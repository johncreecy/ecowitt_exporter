//! Reads soil moisture data from an Ecowitt gateway's local HTTP API.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde::de::DeserializeOwned;

// Gateway API endpoints.
const LIVE_DATA: &str = "get_livedata_info";
const SOIL_AD: &str = "get_cli_soilad";
const VERSION: &str = "get_version";
const SENSORS_INFO: &str = "get_sensors_info";

/// Sensor pages to read when the gateway does not say how many it has.
const DEFAULT_SENSOR_PAGES: u32 = 2;

/// IDs the gateway gives to sensor slots with no sensor in use.
const UNPAIRED_ID: &str = "FFFFFFFF";
const DISABLED_ID: &str = "FFFFFFFE";

/// Precedes the channel number in the name of a soil sensor.
const SOIL_NAME_PREFIX: &str = "Soil moisture CH";

/// Precedes the firmware version in the version response.
const VERSION_PREFIX: &str = "Version:";

type Result<T> = std::result::Result<T, String>;

/// Everything known about one soil channel. Fields the gateway did not report
/// (for example `--` while a sensor is offline) are `None`.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct SoilSensor {
    pub name: String,
    pub id: Option<String>,
    pub model: Option<String>,
    pub moisture_percent: Option<f64>,
    pub battery_level: Option<f64>,
    pub battery_volts: Option<f64>,
    pub rssi_dbm: Option<f64>,
    pub signal_level: Option<f64>,
    pub raw_ad: Option<f64>,
    pub calibration_min_ad: Option<f64>,
    pub calibration_max_ad: Option<f64>,
    pub custom_calibration: Option<bool>,
}

#[derive(Debug, Default, Clone)]
pub struct Snapshot {
    /// Whether the live data, i.e. the moisture readings, could be read.
    pub up: bool,
    pub duration: Duration,
    pub gateway_version: Option<String>,
    /// Keyed by channel number.
    pub soil: BTreeMap<u32, SoilSensor>,
    /// Outcome of each endpoint that was attempted.
    pub endpoints: BTreeMap<&'static str, bool>,
}

#[derive(Deserialize)]
struct LiveData {
    /// Absent when no soil sensors are paired.
    #[serde(default)]
    ch_soil: Vec<LiveSoil>,
}

#[derive(Deserialize)]
struct LiveSoil {
    channel: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    humidity: String,
    #[serde(default)]
    battery: String,
    #[serde(default)]
    voltage: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SoilAd {
    ch: String,
    #[serde(default)]
    now_ad: String,
    #[serde(default)]
    min_val: String,
    #[serde(default)]
    max_val: String,
    checked: Option<bool>,
}

#[derive(Deserialize)]
struct SensorInfo {
    #[serde(default)]
    img: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    id: String,
    #[serde(default)]
    rssi: String,
    #[serde(default)]
    signal: String,
}

#[derive(Deserialize)]
struct Version {
    version: String,
    sensorid_page: Option<String>,
}

pub struct Collector {
    base_url: String,
    timeout: Duration,
    /// Friendly names by channel, overriding those set on the gateway.
    names: BTreeMap<u32, String>,
    agent: ureq::Agent,
}

impl Collector {
    /// `timeout` bounds a whole collection, not each individual request.
    pub fn new(base_url: &str, timeout: Duration, names: BTreeMap<u32, String>) -> Self {
        let agent = ureq::Agent::config_builder()
            // The gateway is on the LAN; ignore any HTTP_PROXY in the environment.
            .proxy(None)
            .build()
            .into();
        Self {
            base_url: base_url.trim_end_matches('/').to_owned(),
            timeout,
            names,
            agent,
        }
    }

    /// Never fails: problems are logged and reflected in the snapshot. Only
    /// live data is essential, the other endpoints just add detail.
    pub fn collect(&self) -> Snapshot {
        let start = Instant::now();
        let deadline = start + self.timeout;
        let mut snap = Snapshot::default();

        let live = self.get::<LiveData>(LIVE_DATA, deadline);
        if let Some(live) = record(&mut snap, LIVE_DATA, live) {
            snap.up = true;
            apply_live(&mut snap.soil, live);
            apply_names(&mut snap.soil, &self.names);

            let ad = self.get::<Vec<SoilAd>>(SOIL_AD, deadline);
            if let Some(ad) = record(&mut snap, SOIL_AD, ad) {
                apply_ad(&mut snap.soil, ad);
            }

            let version = self.get::<Version>(VERSION, deadline);
            let mut pages = DEFAULT_SENSOR_PAGES;
            if let Some(v) = record(&mut snap, VERSION, version) {
                pages = v
                    .sensorid_page
                    .and_then(|p| p.parse().ok())
                    .unwrap_or(pages);
                snap.gateway_version = Some(
                    v.version
                        .trim_start_matches(VERSION_PREFIX)
                        .trim()
                        .to_owned(),
                );
            }

            let info = self.sensor_info(pages, snap.soil.len(), deadline);
            if let Some(info) = record(&mut snap, SENSORS_INFO, info) {
                apply_info(&mut snap.soil, info);
            }
        }

        snap.duration = start.elapsed();
        snap
    }

    /// Fetches sensor pages until all `wanted` soil sensors have been seen.
    fn sensor_info(&self, pages: u32, wanted: usize, deadline: Instant) -> Result<Vec<SensorInfo>> {
        let mut found = Vec::new();
        for page in 1..=pages {
            if found.len() >= wanted {
                break;
            }
            let path = format!("{SENSORS_INFO}?page={page}");
            let sensors: Vec<SensorInfo> = self.get(&path, deadline)?;
            found.extend(sensors.into_iter().filter(|s| soil_channel(s).is_some()));
        }
        Ok(found)
    }

    fn get<T: DeserializeOwned>(&self, path: &str, deadline: Instant) -> Result<T> {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err("collection timeout exceeded".into());
        }
        let body = self
            .agent
            .get(format!("{}/{path}", self.base_url))
            .config()
            .timeout_global(Some(remaining))
            .build()
            .call()
            .and_then(|mut r| r.body_mut().read_to_vec())
            .map_err(|e| e.to_string())?;
        serde_json::from_str(&String::from_utf8_lossy(&body))
            .map_err(|e| format!("unexpected response: {e}"))
    }
}

fn record<T>(snap: &mut Snapshot, endpoint: &'static str, result: Result<T>) -> Option<T> {
    snap.endpoints.insert(endpoint, result.is_ok());
    result
        .inspect_err(|e| eprintln!("error: {endpoint}: {e}"))
        .ok()
}

fn apply_live(soil: &mut BTreeMap<u32, SoilSensor>, live: LiveData) {
    for s in live.ch_soil {
        let Ok(channel) = s.channel.parse() else {
            continue;
        };
        let sensor = soil.entry(channel).or_default();
        sensor.name = s.name;
        sensor.moisture_percent = number(&s.humidity);
        sensor.battery_level = number(&s.battery);
        sensor.battery_volts = number(&s.voltage);
    }
}

fn apply_names(soil: &mut BTreeMap<u32, SoilSensor>, names: &BTreeMap<u32, String>) {
    for (channel, name) in names {
        if let Some(sensor) = soil.get_mut(channel) {
            sensor.name.clone_from(name);
        }
    }
}

/// Only enriches channels present in the live data, as does `apply_info`.
fn apply_ad(soil: &mut BTreeMap<u32, SoilSensor>, ad: Vec<SoilAd>) {
    for s in ad {
        let Some(sensor) = s.ch.parse().ok().and_then(|ch| soil.get_mut(&ch)) else {
            continue;
        };
        sensor.raw_ad = number(&s.now_ad);
        sensor.calibration_min_ad = number(&s.min_val);
        sensor.calibration_max_ad = number(&s.max_val);
        sensor.custom_calibration = s.checked;
    }
}

fn apply_info(soil: &mut BTreeMap<u32, SoilSensor>, info: Vec<SensorInfo>) {
    for s in info {
        let Some(sensor) = soil_channel(&s).and_then(|ch| soil.get_mut(&ch)) else {
            continue;
        };
        sensor.rssi_dbm = number(&s.rssi);
        sensor.signal_level = number(&s.signal);
        sensor.id = Some(s.id);
        sensor.model = Some(s.img);
    }
}

/// Channel of a paired soil sensor, whose name looks like "Soil moisture CH3".
fn soil_channel(s: &SensorInfo) -> Option<u32> {
    if matches!(s.id.as_str(), UNPAIRED_ID | DISABLED_ID) {
        return None;
    }
    s.name.strip_prefix(SOIL_NAME_PREFIX)?.trim().parse().ok()
}

/// Parses "76%", "1.60" or "-81"; placeholders such as "--" yield `None`.
fn number(s: &str) -> Option<f64> {
    let value: f64 = s.trim().trim_end_matches('%').trim_end().parse().ok()?;
    value.is_finite().then_some(value)
}
