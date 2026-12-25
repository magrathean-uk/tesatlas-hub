// SPDX-License-Identifier: AGPL-3.0-only

//! Tesla's stand-in: the token endpoint, the Owner API for the one car of the
//! recorder fixture, and a stream that accepts and closes. The test says
//! whether the car drives.

use std::{
    net::{SocketAddr, TcpListener},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};

use axum::{
    Router,
    extract::State,
    http::Uri,
    routing::{get, post},
};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};

/// Car 101 of `fixtures/history-recorder/two-car.sql`.
const PRODUCT_ID: u64 = 10_101;
const VEHICLE_ID: u64 = 20_101;
const VIN: &str = "TEST0000X00000101";

pub fn now_ms() -> i64 {
    i64::try_from(SystemTime::now().duration_since(UNIX_EPOCH).expect("clock").as_millis()).expect("milliseconds")
}

/// A synthetic access token with Tesla's issuer.
pub fn access_token() -> String {
    let header = URL_SAFE_NO_PAD.encode(br#"{"alg":"none","typ":"JWT"}"#);
    let claims = format!(r#"{{"iss":"https://auth.tesla.com/oauth2/v3","exp":{}}}"#, now_ms() / 1000 + 86_400);
    format!("{header}.{}.c3ludGhldGlj", URL_SAFE_NO_PAD.encode(claims))
}

#[derive(Default)]
struct Car {
    requests: Mutex<Vec<String>>,
    driving: AtomicBool,
    reads: AtomicUsize,
    /// The car's time of every answer given while it drove.
    driven: Mutex<Vec<i64>>,
}

async fn token(State(car): State<Arc<Car>>) -> String {
    car.requests.lock().expect("requests").push("POST /oauth2/v3/token".to_owned());
    serde_json::json!({
        "access_token": access_token(),
        "refresh_token": "switch-refreshed-0002",
        "expires_in": 28_800,
        "token_type": "Bearer",
    })
    .to_string()
}

fn product() -> serde_json::Value {
    serde_json::json!({
        "id": PRODUCT_ID, "vehicle_id": VEHICLE_ID, "vin": VIN,
        "state": "online", "in_service": false, "display_name": "Fixture 101",
    })
}

async fn api(State(car): State<Arc<Car>>, uri: Uri) -> String {
    let path = uri.path();
    car.requests.lock().expect("requests").push(format!("GET {path}"));
    if path == "/api/1/products" {
        return serde_json::json!({"response": [product()], "count": 1}).to_string();
    }
    if !path.ends_with("/vehicle_data") {
        return serde_json::json!({"response": product()}).to_string();
    }
    let time = now_ms();
    let driving = car.driving.load(Ordering::SeqCst);
    car.reads.fetch_add(1, Ordering::SeqCst);
    if driving {
        car.driven.lock().expect("driven").push(time);
    }
    // Invented coordinates, moving a little with every read of a drive.
    let driven = car.driven.lock().expect("driven").len();
    let step = f64::from(u32::try_from(driven).unwrap_or(u32::MAX));
    let mut body = product();
    body["drive_state"] = serde_json::json!({
        "timestamp": time, "latitude": -38.030 - step * 0.002, "longitude": -15.004,
        "shift_state": driving.then_some("D"), "speed": driving.then_some(30),
        "power": if driving { 15 } else { 0 }, "heading": 90,
    });
    body["charge_state"] = serde_json::json!({"timestamp": time, "charging_state": "Disconnected", "battery_level": 50});
    body["vehicle_state"] = serde_json::json!({"timestamp": time, "odometer": 100.0 + step * 0.15});
    body["climate_state"] = serde_json::json!({"timestamp": time});
    serde_json::json!({"response": body}).to_string()
}

pub struct Tesla {
    car: Arc<Car>,
    pub http: SocketAddr,
    pub stream: SocketAddr,
}

impl Tesla {
    pub fn spawn(runtime: &tokio::runtime::Runtime) -> Self {
        let car = Arc::new(Car::default());
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        listener.set_nonblocking(true).expect("nonblocking");
        let http = listener.local_addr().expect("address");
        let router = Router::new()
            .route("/oauth2/v3/token", post(token))
            .route("/api/1/{*rest}", get(api))
            .with_state(car.clone());
        runtime.spawn(async move {
            let listener = tokio::net::TcpListener::from_std(listener).expect("listener");
            let _ = axum::serve(listener, router).await;
        });
        let stream_listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let stream = stream_listener.local_addr().expect("address");
        std::thread::spawn(move || {
            for connection in stream_listener.incoming().flatten() {
                drop(connection);
            }
        });
        Self { car, http, stream }
    }

    pub fn requests(&self) -> usize {
        self.car.requests.lock().expect("requests").len()
    }

    pub fn count(&self, part: &str) -> usize {
        self.car.requests.lock().expect("requests").iter().filter(|line| line.contains(part)).count()
    }

    pub fn drive(&self, driving: bool) {
        self.car.driving.store(driving, Ordering::SeqCst);
    }

    pub fn reads(&self) -> usize {
        self.car.reads.load(Ordering::SeqCst)
    }

    /// The car's times of the drive under way or last driven.
    pub fn driven(&self) -> Vec<i64> {
        self.car.driven.lock().expect("driven").clone()
    }

    pub fn forget_driven(&self) {
        self.car.driven.lock().expect("driven").clear();
    }
}
