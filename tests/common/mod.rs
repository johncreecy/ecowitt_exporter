//! A fake Ecowitt gateway, serving the captured responses in `tests/data`.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use tiny_http::{Response, Server};

const CAPTURED: &[(&str, &str)] = &[
    ("/get_livedata_info", include_str!("../data/livedata.json")),
    ("/get_cli_soilad", include_str!("../data/soilad.json")),
    ("/get_version", include_str!("../data/version.json")),
    (
        "/get_sensors_info?page=1",
        include_str!("../data/sensors_page1.json"),
    ),
    (
        "/get_sensors_info?page=2",
        include_str!("../data/sensors_page2.json"),
    ),
    (
        "/get_sensors_info?page=3",
        include_str!("../data/sensors_page3.json"),
    ),
];

pub struct FakeGateway {
    pub url: String,
    server: Arc<Server>,
    requests: Arc<Mutex<Vec<String>>>,
    thread: Option<JoinHandle<()>>,
}

impl FakeGateway {
    /// Serves the captured responses, and a 404 for anything else.
    pub fn start() -> Self {
        Self::with_changes(&[])
    }

    /// As `start`, with the response of some paths replaced, or removed by `None`.
    pub fn with_changes(changes: &[(&str, Option<&str>)]) -> Self {
        let mut responses: HashMap<String, String> = CAPTURED
            .iter()
            .map(|(path, body)| (path.to_string(), body.to_string()))
            .collect();
        for (path, body) in changes {
            match body {
                Some(body) => responses.insert(path.to_string(), body.to_string()),
                None => responses.remove(*path),
            };
        }

        let server = Arc::new(Server::http("127.0.0.1:0").unwrap());
        let requests = Arc::new(Mutex::new(Vec::new()));
        let thread = std::thread::spawn({
            let (server, requests) = (server.clone(), requests.clone());
            move || {
                // Ends when `drop` unblocks the server.
                while let Ok(request) = server.recv() {
                    requests.lock().unwrap().push(request.url().to_owned());
                    let response = match responses.get(request.url()) {
                        Some(body) => Response::from_string(body),
                        None => Response::from_string("not found").with_status_code(404),
                    };
                    let _ = request.respond(response);
                }
            }
        });
        Self {
            url: format!("http://{}", server.server_addr()),
            server,
            requests,
            thread: Some(thread),
        }
    }

    /// Paths requested so far, in order.
    pub fn requests(&self) -> Vec<String> {
        self.requests.lock().unwrap().clone()
    }
}

impl Drop for FakeGateway {
    fn drop(&mut self) {
        self.server.unblock();
        let _ = self.thread.take().unwrap().join();
    }
}
