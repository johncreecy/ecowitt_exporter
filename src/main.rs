use std::error::Error;
use std::time::{Duration, Instant};

use clap::Parser;
use tiny_http::{Header, Method, Request, Response, Server};

use ecowitt_exporter::collector::{Collector, Snapshot};
use ecowitt_exporter::exporter;

/// Set by the release build, see the Dockerfile.
const VERSION: &str = match option_env!("ECOWITT_EXPORTER_VERSION") {
    Some(version) => version,
    None => env!("CARGO_PKG_VERSION"),
};

const DEFAULT_LISTEN: &str = "0.0.0.0:9877";
const DEFAULT_TIMEOUT_SECS: u64 = 8;
const MAX_TIMEOUT_SECS: u64 = 300;
const DEFAULT_CACHE_SECS: u64 = 5;

const METRICS_PATH: &str = "/metrics";
/// The Prometheus text format
const METRICS_CONTENT_TYPE: &str = "text/plain; version=0.0.4; charset=utf-8";
const HTML_CONTENT_TYPE: &str = "text/html; charset=utf-8";
const TEXT_CONTENT_TYPE: &str = "text/plain; charset=utf-8";

/// Prometheus exporter for Ecowitt soil moisture sensors.
#[derive(Parser)]
#[command(version = VERSION)]
struct Args {
    /// Base URL of the Ecowitt gateway, e.g. http://192.168.1.50
    #[arg(long, env = "ECOWITT_URL")]
    url: String,

    /// Address to serve metrics on
    #[arg(long, env = "ECOWITT_LISTEN", default_value = DEFAULT_LISTEN)]
    listen: String,

    /// Seconds allowed for reading the gateway; keep below Prometheus' scrape_timeout
    #[arg(long, env = "ECOWITT_TIMEOUT", default_value_t = DEFAULT_TIMEOUT_SECS, value_parser = clap::value_parser!(u64).range(1..=MAX_TIMEOUT_SECS))]
    timeout: u64,

    /// Seconds to reuse a reading, so several scrapers don't overload the gateway
    #[arg(long, env = "ECOWITT_CACHE", default_value_t = DEFAULT_CACHE_SECS)]
    cache: u64,

    /// Friendly channel names, e.g. "1=Back lawn,2=Roses"; overrides names set on the gateway
    #[arg(long, env = "ECOWITT_NAMES", value_delimiter = ',', value_parser = parse_name)]
    names: Vec<(u32, String)>,
}

fn parse_name(s: &str) -> Result<(u32, String), String> {
    let (channel, name) = s.split_once('=').ok_or("expected CHANNEL=NAME")?;
    let channel = channel
        .trim()
        .parse()
        .map_err(|_| format!("invalid channel {channel:?}"))?;
    Ok((channel, name.trim().to_owned()))
}

struct App {
    collector: Collector,
    cache_for: Duration,
    cached: Option<(Instant, Snapshot)>,
}

impl App {
    fn metrics(&mut self) -> String {
        if let Some((at, snap)) = &self.cached
            && at.elapsed() < self.cache_for
        {
            return exporter::render(snap);
        }
        let snap = self.collector.collect();
        let body = exporter::render(&snap);
        self.cached = Some((Instant::now(), snap));
        body
    }

    fn handle(&mut self, request: Request) {
        let path = request.url().split('?').next().unwrap_or_default();
        let (status, content_type, body) = match (request.method(), path) {
            (Method::Get | Method::Head, METRICS_PATH) => {
                (200, METRICS_CONTENT_TYPE, self.metrics())
            }
            (Method::Get | Method::Head, "/") => (
                200,
                HTML_CONTENT_TYPE,
                format!("<h1>ecowitt_exporter</h1><a href=\"{METRICS_PATH}\">metrics</a>\n"),
            ),
            _ => (404, TEXT_CONTENT_TYPE, "not found\n".to_owned()),
        };
        let header = Header::from_bytes("Content-Type", content_type).expect("valid header");
        let response = Response::from_string(body)
            .with_status_code(status)
            .with_header(header);
        if let Err(e) = request.respond(response) {
            eprintln!("error: sending response: {e}");
        }
    }
}

fn main() -> Result<(), Box<dyn Error + Send + Sync>> {
    let args = Args::parse();
    let server = Server::http(&args.listen)?;
    let mut app = App {
        collector: Collector::new(
            &args.url,
            Duration::from_secs(args.timeout),
            args.names.into_iter().collect(),
        ),
        cache_for: Duration::from_secs(args.cache),
        cached: None,
    };
    // The address actually bound, which differs from --listen when that asks for port 0.
    eprintln!(
        "serving {} on http://{}{METRICS_PATH}",
        args.url,
        server.server_addr()
    );

    for request in server.incoming_requests() {
        app.handle(request);
    }
    // Only reached when the server breaks; exit so a supervisor can restart it.
    Err("server stopped accepting requests".into())
}
