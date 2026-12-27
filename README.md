# ecowitt_exporter

Prometheus exporter for Ecowitt soil moisture sensors. It reads the gateway's
local HTTP API (no cloud account needed) each time Prometheus scrapes it.

I only have the soil moisture sensors at home, so they are the only ones I have
used and tested this with so far: WH51 sensors on a GW3000B gateway, firmware
V1.2.1. Other Ecowitt sensors are not exported.

```sh
cargo run --release -- --url http://192.168.1.50
curl localhost:9877/metrics
```

| Flag | Environment | Default |
| --- | --- | --- |
| `--url` | `ECOWITT_URL` | required |
| `--listen` | `ECOWITT_LISTEN` | `0.0.0.0:9877` |
| `--timeout` (seconds, whole collection) | `ECOWITT_TIMEOUT` | `8` |
| `--cache` (seconds) | `ECOWITT_CACHE` | `5` |
| `--names` (e.g. `"1=Back lawn,2=Roses"`) | `ECOWITT_NAMES` | names set on the gateway |

The endpoint has no authentication, so keep it on a trusted network, or set
`--listen 127.0.0.1:9877` if Prometheus runs on the same machine.

## Install

Prebuilt binaries for Linux (amd64, arm64, armv7) and Windows (amd64) are on the
[Releases page](https://github.com/johncreecy/ecowitt_exporter/releases), with a
`SHA256SUMS` file to check them against.

### Docker

The image is on GitHub Container Registry:

```sh
docker run -d --name ecowitt_exporter --restart unless-stopped \
  -p 127.0.0.1:9877:9877 -e ECOWITT_URL=http://192.168.1.50 \
  ghcr.io/johncreecy/ecowitt_exporter:latest
```

`127.0.0.1:` publishes the port on this machine only. If Prometheus runs on
another host, publish on that machine's LAN address instead. `latest` is the
newest release.

### systemd

Set your gateway's address in `ecowitt-exporter.service`, then copy it and the
binary to the host:

```sh
sudo install -m 755 ecowitt_exporter-linux-amd64 /usr/local/bin/ecowitt_exporter
sudo install -m 644 ecowitt-exporter.service /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable --now ecowitt-exporter
```

When upgrading, finish with `sudo systemctl restart ecowitt-exporter`.

## Prometheus

```yaml
scrape_configs:
  - job_name: ecowitt
    scrape_interval: 60s
    scrape_timeout: 10s
    static_configs:
      - targets: ["localhost:9877"]
```

## Grafana dashboard

Import [`grafana/ecowitt-soil-moisture.json`](grafana/ecowitt-soil-moisture.json)
with **Dashboards → New → Import**, then pick your Prometheus datasource. The
Gateway tile expects the scrape job to be named `ecowitt`, as above.

## Metrics

Soil metrics have `channel` and `name` labels; `name` is the one set in the
gateway's UI unless overridden with `--names`, and is empty if neither is set.
Renaming a channel starts a new series in Prometheus.

| Metric | Meaning |
| --- | --- |
| `ecowitt_soil_moisture_percent` | Soil moisture, 0-100 |
| `ecowitt_soil_battery_level`, `_battery_volts` | Battery level (0-5) and voltage |
| `ecowitt_soil_rssi_dbm`, `_signal_level` | Radio signal strength and bars (0-4) |
| `ecowitt_soil_raw_ad` | Raw AD reading |
| `ecowitt_soil_calibration_min_ad`, `_max_ad` | Configured AD values for 0% and 100% |
| `ecowitt_soil_custom_calibration` | 1 if custom calibration is enabled |
| `ecowitt_soil_sensor_info` | Sensor `id` and `model` per channel |
| `ecowitt_gateway_info` | Gateway firmware version |
| `ecowitt_up` | 0 if the gateway could not be read |
| `ecowitt_endpoint_up` | Success per gateway API endpoint |
| `ecowitt_collection_duration_seconds` | Time taken to read the gateway |

If the gateway is unreachable, `/metrics` still answers with `ecowitt_up 0` and
no soil values. Values the gateway reports as `--` are left out.

## Development

`cargo test` runs the tests. These need only Docker, and are what CI runs:

```sh
scripts/build.sh test       # fmt, clippy, tests and the dependency check
scripts/build.sh binaries   # every release binary into ./out
scripts/build.sh image      # runtime image for this machine
```

The tests need no gateway: `tests/common` has a fake one that serves the
responses in `tests/data`, captured from a GW3000B with the sensor IDs changed.

## How it is built

AI tooling is used heavily in the development of this project. The maintainer
still drives the design, reviews and refines every set of changes, and validates
them against the Ecowitt gateway and soil sensors in the maintainer's own yard.

See [CONTRIBUTING.md](CONTRIBUTING.md) for sending a change, and how AI tools fit
in.

## License

[Apache License 2.0](LICENSE). This project is not affiliated with Ecowitt.
