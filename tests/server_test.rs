//! Runs the built program against the fake gateway.

mod common;

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};

use common::FakeGateway;

struct Exporter {
    process: Child,
    url: String,
}

impl Exporter {
    fn start(gateway: &FakeGateway, args: &[&str]) -> Self {
        let mut process = Command::new(env!("CARGO_BIN_EXE_ecowitt_exporter"))
            .args(["--url", &gateway.url, "--listen", "127.0.0.1:0"])
            .args(args)
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        // "serving <gateway> on http://127.0.0.1:<port>/metrics"
        let mut line = String::new();
        BufReader::new(process.stderr.take().unwrap())
            .read_line(&mut line)
            .unwrap();
        let url = line.trim().rsplit(' ').next().unwrap();
        let url = url.strip_suffix("/metrics").expect(&line).to_owned();
        Self { process, url }
    }

    fn get(&self, path: &str) -> Result<String, ureq::Error> {
        ureq::get(format!("{}{path}", self.url))
            .call()?
            .body_mut()
            .read_to_string()
    }
}

impl Drop for Exporter {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

#[test]
fn serves_named_metrics_and_caches_them() {
    let gateway = FakeGateway::start();
    let exporter = Exporter::start(
        &gateway,
        &["--names", "1=Back lawn,2=Roses", "--cache", "60"],
    );

    let body = exporter.get("/metrics").unwrap();
    assert!(body.contains(r#"ecowitt_soil_moisture_percent{channel="1",name="Back lawn"} 76"#));
    assert!(body.contains(r#"ecowitt_soil_moisture_percent{channel="2",name="Roses"} 56"#));

    let requests = gateway.requests().len();
    assert_eq!(exporter.get("/metrics").unwrap(), body);
    assert_eq!(gateway.requests().len(), requests);
}

#[test]
fn unknown_path_is_not_found() {
    let exporter = Exporter::start(&FakeGateway::start(), &[]);
    let error = exporter.get("/nope").unwrap_err();
    assert!(matches!(error, ureq::Error::StatusCode(404)), "{error}");
}

#[test]
fn rejects_malformed_names() {
    let output = Command::new(env!("CARGO_BIN_EXE_ecowitt_exporter"))
        .args(["--url", "http://127.0.0.1:1", "--names", "Back lawn"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("CHANNEL=NAME"));
}
