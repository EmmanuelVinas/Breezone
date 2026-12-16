//! End-to-end test: a real Breezone server talking to the fake Airzone WebServer.

mod support;

use breezone_server::mock::{self, MockState};
use futures_util::{SinkExt, StreamExt};
use reqwest::StatusCode;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio_tungstenite::tungstenite::Message;

type Ws = tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

async fn next_json(ws: &mut Ws) -> Value {
    loop {
        let msg = tokio::time::timeout(Duration::from_secs(5), ws.next()).await.unwrap().unwrap().unwrap();
        if let Message::Text(t) = msg {
            return serde_json::from_str::<Value>(&t).unwrap();
        }
    }
}

struct Env {
    base: String,
    http: reqwest::Client,
    mock: MockState,
    mock_port: u16,
}

async fn start() -> Env {
    // Fake Airzone WebServer.
    let mock_state: MockState = Arc::new(Mutex::new(mock::preset("maison")));
    let mock_listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mock_port = mock_listener.local_addr().unwrap().port();
    let router = mock::router(mock_state.clone());
    tokio::spawn(async move { axum::serve(mock_listener, router).await.unwrap() });

    // Breezone server with a throw-away data directory.
    let dir = std::env::temp_dir().join(format!("breezone-test-{}-{}", std::process::id(), rand_suffix()));
    let state = breezone_server::init_state(support::config(&dir)).await.unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let app = breezone_server::app(state);
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

    Env { base: format!("http://127.0.0.1:{port}"), http: reqwest::Client::new(), mock: mock_state, mock_port }
}

/// Unique per test in this process (tests run in parallel: a clock-based name could collide).
fn rand_suffix() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos() as u64;
    t.wrapping_add(n << 48)
}

impl Env {
    async fn call(&self, method: &str, path: &str, token: Option<&str>, body: Option<Value>) -> (StatusCode, Value) {
        let url = format!("{}{}", self.base, path);
        let mut req = match method {
            "GET" => self.http.get(url),
            "POST" => self.http.post(url),
            "PUT" => self.http.put(url),
            "PATCH" => self.http.patch(url),
            "DELETE" => self.http.delete(url),
            _ => unreachable!(),
        };
        if let Some(t) = token {
            req = req.bearer_auth(t);
        }
        if let Some(b) = body {
            req = req.json(&b);
        }
        let resp = req.send().await.unwrap();
        let status = resp.status();
        let text = resp.text().await.unwrap();
        (status, serde_json::from_str(&text).unwrap_or(Value::Null))
    }

    fn mock_zone(&self, zone_id: i64) -> breezone_server::airzone::ZoneData {
        self.mock.lock().unwrap().iter().find(|z| z.zone_id == zone_id).cloned().unwrap()
    }
}

#[tokio::test]
async fn full_flow() {
    let env = start().await;

    // --- First start: setup creates the admin -------------------------------------------
    let (s, v) = env.call("GET", "/api/setup", None, None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(v["needs_setup"], true);

    let (s, v) = env.call("POST", "/api/setup", None, Some(json!({"username":"admin","password":"motdepasse1","device_name":"Test"}))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let token = v["access_token"].as_str().unwrap().to_string();
    let refresh = v["refresh_token"].as_str().unwrap().to_string();
    assert_eq!(v["user"]["role"], "admin");

    let (s, _) = env.call("POST", "/api/setup", None, Some(json!({"username":"x","password":"motdepasse1"}))).await;
    assert_eq!(s, StatusCode::CONFLICT);

    // --- Auth is required --------------------------------------------------------------
    let (s, _) = env.call("GET", "/api/status", None, None).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
    let (s, _) = env.call("GET", "/api/status", Some("garbage"), None).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
    let (s, v) = env.call("GET", "/api/nope", Some(&token), None).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    assert_eq!(v["error"], "not found");

    // --- Test connection then add the installation ---------------------------------------
    let (s, v) = env.call("POST", "/api/installations/test", Some(&token), Some(json!({"host":"127.0.0.1","port":env.mock_port}))).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(v["ok"], true);
    assert_eq!(v["zones"].as_array().unwrap().len(), 5);

    let (s, v) = env.call("POST", "/api/installations", Some(&token), Some(json!({"name":"Maison","host":"127.0.0.1","port":env.mock_port}))).await;
    assert_eq!(s, StatusCode::CREATED, "{v}");
    let inst = v["id"].as_i64().unwrap();
    assert_eq!(v["connection"]["state"], "online");
    let zones = v["zones"].as_array().unwrap();
    assert_eq!(zones.len(), 5);
    let salon = zones.iter().find(|z| z["name"] == "Salon").unwrap();
    assert_eq!(salon["is_master"], true);
    assert_eq!(salon["mode"], "heating");
    assert_eq!(salon["modes"].as_array().unwrap().len(), 5);
    let bureau = zones.iter().find(|z| z["name"] == "Bureau").unwrap();
    assert_eq!(bureau["is_master"], false);
    assert_eq!(bureau["modes"].as_array().unwrap().len(), 5, "slave zones expose the system modes");

    // --- City and country, set by hand ----------------------------------------------------
    let path = format!("/api/installations/{inst}");
    let (s, _) = env.call("PUT", &path, Some(&token), Some(json!({"name":"Maison","host":"127.0.0.1","port":env.mock_port,"country":"France"}))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "a two-letter code");
    let (s, v) =
        env.call("PUT", &path, Some(&token), Some(json!({"name":"Maison","host":"127.0.0.1","port":env.mock_port,"location":"Annecy, Haute-Savoie","country":"fr"}))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!((v["location"].clone(), v["country"].clone()), (json!("Annecy, Haute-Savoie"), json!("FR")));
    // Not given: unchanged.
    let (_, v) = env.call("PUT", &path, Some(&token), Some(json!({"name":"Maison","host":"127.0.0.1","port":env.mock_port}))).await;
    assert_eq!(v["location"], "Annecy, Haute-Savoie");

    // --- WebSocket: auth, hello, snapshot, live update -----------------------------------
    let ws_url = env.base.replace("http://", "ws://") + "/api/ws";
    let (mut ws, _) = tokio_tungstenite::connect_async(ws_url.as_str()).await.unwrap();
    ws.send(Message::Text(json!({"type":"auth","token":token}).to_string().into())).await.unwrap();
    assert_eq!(next_json(&mut ws).await["type"], "hello");
    let snap = next_json(&mut ws).await;
    assert_eq!(snap["type"], "snapshot");
    assert_eq!(snap["installations"][0]["zones"].as_array().unwrap().len(), 5);

    // --- Commands -------------------------------------------------------------------------
    let (s, v) = env.call("PATCH", &format!("/api/installations/{inst}/zones/1/4"), Some(&token), Some(json!({"on":true,"setpoint":20.5}))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["on"], true);
    assert_eq!(v["setpoint"], 20.5);
    let m = env.mock_zone(4);
    assert_eq!(m.on, Some(1));
    assert_eq!(m.setpoint, Some(20.5));

    // The WebSocket receives the change (skip activity-feed events).
    let mut got_update = false;
    for _ in 0..10 {
        let msg = next_json(&mut ws).await;
        if msg["type"] == "installation" {
            let z = msg["installation"]["zones"].as_array().unwrap().iter().find(|z| z["zone_id"] == 4).cloned().unwrap();
            assert_eq!(z["setpoint"], 20.5);
            got_update = true;
            break;
        }
    }
    assert!(got_update, "websocket did not push the update");

    // Mode change requested on a slave zone is redirected to the master zone.
    let (s, v) = env.call("PATCH", &format!("/api/installations/{inst}/zones/1/2"), Some(&token), Some(json!({"mode":"cooling"}))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["mode"], "cooling");
    assert!(env.mock.lock().unwrap().iter().all(|z| z.mode == Some(2)));

    // Validation.
    let (s, _) = env.call("PATCH", &format!("/api/installations/{inst}/zones/1/4"), Some(&token), Some(json!({"setpoint":45}))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, _) = env.call("PATCH", &format!("/api/installations/{inst}/zones/1/99"), Some(&token), Some(json!({"on":true}))).await;
    assert_eq!(s, StatusCode::NOT_FOUND);

    // Zone metadata (group by floor, custom name).
    let (s, v) = env.call("PUT", &format!("/api/installations/{inst}/zones/1/4/meta"), Some(&token), Some(json!({"group":"Étage","display_name":"Chambre d'amis"}))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["group"], "Étage");
    assert_eq!(v["name"], "Chambre d'amis");
    assert_eq!(v["airzone_name"], "Chambre 2");

    // Batch (switch a whole floor off).
    let (s, v) = env
        .call(
            "POST",
            "/api/control/batch",
            Some(&token),
            Some(json!({"actions":[{"installation_id":inst,"system_id":1,"zone_id":3,"on":false},{"installation_id":inst,"system_id":1,"zone_id":4,"on":false}]})),
        )
        .await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert!(v["results"].as_array().unwrap().iter().all(|r| r["ok"] == true));
    assert_eq!(env.mock_zone(3).on, Some(0));

    // History has been recorded.
    let (s, v) = env.call("GET", &format!("/api/installations/{inst}/zones/1/4/history?hours=1"), Some(&token), None).await;
    assert_eq!(s, StatusCode::OK);
    assert!(!v.as_array().unwrap().is_empty());

    // --- Routines (local, no subscription) -------------------------------------------------
    let (s, v) = env
        .call(
            "POST",
            "/api/routines",
            Some(&token),
            Some(json!({
                "name": "Tout éteindre",
                "actions": (1..=5).map(|z| json!({"installation_id":inst,"system_id":1,"zone_id":z,"on":false})).collect::<Vec<_>>()
            })),
        )
        .await;
    assert_eq!(s, StatusCode::CREATED, "{v}");
    let routine = v["id"].as_i64().unwrap();

    let (s, v) = env.call("POST", &format!("/api/routines/{routine}/run"), Some(&token), None).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert!(env.mock.lock().unwrap().iter().all(|z| z.on == Some(0)));

    // A fixed time is refused: schedules are the Airzone ones.
    let (s, _) = env
        .call(
            "PUT",
            &format!("/api/routines/{routine}"),
            Some(&token),
            Some(json!({"name":"Matin","time":"06:45","actions":[{"installation_id":inst,"system_id":1,"zone_id":1,"on":true}]})),
        )
        .await;
    assert_eq!(s, StatusCode::BAD_REQUEST);

    // --- Activity feed -------------------------------------------------------------------
    let (s, v) = env.call("GET", "/api/events?limit=50", Some(&token), None).await;
    assert_eq!(s, StatusCode::OK);
    let kinds: Vec<&str> = v.as_array().unwrap().iter().map(|e| e["kind"].as_str().unwrap()).collect();
    assert!(kinds.contains(&"command"));
    assert!(kinds.contains(&"routine"));
    assert!(kinds.contains(&"connection"));

    // --- Users & permissions -----------------------------------------------------------------
    let (s, _) = env.call("POST", "/api/users", Some(&token), Some(json!({"username":"marie","password":"motdepasse2"}))).await;
    assert_eq!(s, StatusCode::CREATED);
    let (s, v) = env.call("POST", "/api/auth/login", None, Some(json!({"username":"Marie","password":"motdepasse2","device_name":"iPhone de Marie"}))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let marie = v["access_token"].as_str().unwrap().to_string();
    let (s, _) = env.call("POST", "/api/installations", Some(&marie), Some(json!({"name":"X","host":"1.2.3.4"}))).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, _) = env.call("PATCH", &format!("/api/installations/{inst}/zones/1/1"), Some(&marie), Some(json!({"on":true}))).await;
    assert_eq!(s, StatusCode::NOT_FOUND, "a new user sees no installation until one is given");
    let (_, users) = env.call("GET", "/api/users", Some(&token), None).await;
    let marie_id = users.as_array().unwrap().iter().find(|u| u["username"] == "marie").unwrap()["id"].as_i64().unwrap();
    let (s, _) = env.call("PUT", &format!("/api/users/{marie_id}"), Some(&token), Some(json!({"grants":[{"scope": "part", "ref": "climate", "permission": "control"}]}))).await;
    assert_eq!(s, StatusCode::OK);
    let (s, _) = env.call("PATCH", &format!("/api/installations/{inst}/zones/1/1"), Some(&marie), Some(json!({"on":true}))).await;
    assert_eq!(s, StatusCode::OK, "regular users drive the installations given to them");
    let (s, _) = env.call("POST", "/api/auth/login", None, Some(json!({"username":"marie","password":"wrong-password"}))).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);

    // --- Refresh tokens: rotation, grace window, revocation ---------------------------------
    let (s, v) = env.call("POST", "/api/auth/refresh", None, Some(json!({"refresh_token":refresh}))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let refresh2 = v["refresh_token"].as_str().unwrap().to_string();
    assert_ne!(refresh2, refresh);
    let token2 = v["access_token"].as_str().unwrap().to_string();
    let (s, _) = env.call("GET", "/api/me", Some(&token2), None).await;
    assert_eq!(s, StatusCode::OK);

    // A client that lost the response retries with the previous token: still accepted.
    let (s, v) = env.call("POST", "/api/auth/refresh", None, Some(json!({"refresh_token":refresh}))).await;
    assert_eq!(s, StatusCode::OK, "grace window: {v}");
    let refresh3 = v["refresh_token"].as_str().unwrap().to_string();

    let (s, _) = env.call("POST", "/api/auth/refresh", None, Some(json!({"refresh_token":"not-a-token"}))).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);

    // Devices list, then revoke this device: access token and refresh token stop working.
    let (s, v) = env.call("GET", "/api/sessions", Some(&token2), None).await;
    assert_eq!(s, StatusCode::OK);
    let current = v.as_array().unwrap().iter().find(|s| s["current"] == true).unwrap();
    assert_eq!(current["device_name"], "Test");
    let (s, _) = env.call("POST", "/api/auth/logout", None, Some(json!({"refresh_token":refresh3}))).await;
    assert_eq!(s, StatusCode::NO_CONTENT);
    let (s, _) = env.call("GET", "/api/me", Some(&token2), None).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED, "revoked device is cut off immediately");
    let (s, _) = env.call("POST", "/api/auth/refresh", None, Some(json!({"refresh_token":refresh3}))).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn offline_installation_is_reported() {
    let env = start().await;
    let (_, v) = env.call("POST", "/api/setup", None, Some(json!({"username":"admin","password":"motdepasse1"}))).await;
    let token = v["access_token"].as_str().unwrap().to_string();
    // Nothing listens on port 9 → unreachable.
    let (s, v) = env.call("POST", "/api/installations", Some(&token), Some(json!({"name":"Absente","host":"127.0.0.1","port":9}))).await;
    assert_eq!(s, StatusCode::CREATED);
    let id = v["id"].as_i64().unwrap();
    assert!(v["connection"]["last_error"].is_string());
    let (_, v) = env.call("POST", &format!("/api/installations/{id}/refresh"), Some(&token), None).await;
    assert_eq!(v["connection"]["state"], "offline");
    let (s, _) = env.call("PATCH", &format!("/api/installations/{id}/zones/1/1"), Some(&token), Some(json!({"on":true}))).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn airzone_is_added_to_the_home_and_removed_from_it() {
    let env = start().await;
    let (_, v) = env.call("POST", "/api/setup", None, Some(json!({"username":"admin","password":"motdepasse1"}))).await;
    let token = v["access_token"].as_str().unwrap().to_string();
    let t = Some(token.as_str());

    // A new server has a home, without Airzone: its devices come from the modules.
    let (_, list) = env.call("GET", "/api/status", t, None).await;
    let home = &list.as_array().unwrap()[0];
    assert_eq!((list.as_array().unwrap().len(), home["name"].clone(), home["airzone"].clone()), (1, json!("Maison"), json!(false)), "{list}");
    let id = home["id"].as_i64().unwrap();

    // The WebServer joins that home, with its name.
    let (s, v) = env.call("POST", "/api/installations", t, Some(json!({"name":"Chalet","host":"127.0.0.1","port":env.mock_port}))).await;
    assert_eq!(s, StatusCode::CREATED, "{v}");
    assert_eq!((v["id"].as_i64(), v["name"].clone(), v["airzone"].clone(), v["zones"].as_array().map(Vec::len)), (Some(id), json!("Chalet"), json!(true), Some(5)));

    // Deleting the last home only removes its WebServer.
    let (s, _) = env.call("DELETE", &format!("/api/installations/{id}"), t, None).await;
    assert_eq!(s, StatusCode::NO_CONTENT);
    let (_, list) = env.call("GET", "/api/status", t, None).await;
    let home = &list.as_array().unwrap()[0];
    assert_eq!((home["id"].as_i64(), home["airzone"].clone(), home["zones"].as_array().map(Vec::len)), (Some(id), json!(false), Some(0)), "{list}");
}

#[tokio::test]
async fn trends_daily_comfort_and_demand_recording() {
    let env = start().await;
    let (_, v) = env.call("POST", "/api/setup", None, Some(json!({"username":"admin","password":"motdepasse1"}))).await;
    let token = v["access_token"].as_str().unwrap().to_string();
    let t = Some(token.as_str());

    // Not recorded unless asked.
    let (s, v) = env.call("POST", "/api/installations", t, Some(json!({"name":"Maison","host":"127.0.0.1","port":env.mock_port}))).await;
    assert_eq!(s, StatusCode::CREATED, "{v}");
    assert_eq!(v["record_demand"], false);
    let inst = v["id"].as_i64().unwrap();
    let (_, history) = env.call("GET", &format!("/api/installations/{inst}/zones/1/1/history"), t, None).await;
    assert_eq!(history[0]["demand_secs"], Value::Null, "{history}");

    let body = json!({"name":"Maison","host":"127.0.0.1","port":env.mock_port,"record_demand":true});
    let (s, v) = env.call("PUT", &format!("/api/installations/{inst}"), t, Some(body)).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["record_demand"], true);
    // Leaving it out keeps it.
    let (_, v) = env.call("PUT", &format!("/api/installations/{inst}"), t, Some(json!({"name":"Maison","host":"127.0.0.1","port":env.mock_port}))).await;
    assert_eq!(v["record_demand"], true);
    let (_, list) = env.call("GET", "/api/installations", t, None).await;
    assert_eq!(list[0]["record_demand"], true);

    // One temperature trend per zone.
    let (s, trends) = env.call("GET", &format!("/api/installations/{inst}/trends?hours=24"), t, None).await;
    assert_eq!(s, StatusCode::OK, "{trends}");
    let trends = trends.as_array().unwrap();
    assert_eq!(trends.len(), 5);
    let salon = trends.iter().find(|z| z["zone_id"] == 1).unwrap();
    assert_eq!(salon["points"][0][1], 19.5);

    // Today's comfort.
    let (s, days) = env.call("GET", &format!("/api/installations/{inst}/zones/1/1/daily?days=7"), t, None).await;
    assert_eq!(s, StatusCode::OK, "{days}");
    let today = &days.as_array().unwrap()[0];
    assert_eq!(today["min_temp"], 19.5);
    assert_eq!(today["day"].as_str().unwrap().len(), 10, "{today}");

    // Air quality of the thermostats that measure it.
    let (_, inst_view) = env.call("GET", &format!("/api/installations/{inst}"), t, None).await;
    let zones = inst_view["zones"].as_array().unwrap();
    let salon = zones.iter().find(|z| z["zone_id"] == 1).unwrap();
    assert_eq!(salon["air_quality"], json!({"level":"good","value":1,"mode":"auto","threshold_low":25,"threshold_high":50}));
    assert_eq!(zones.iter().find(|z| z["zone_id"] == 3).unwrap()["air_quality"], Value::Null);
    let (_, history) = env.call("GET", &format!("/api/installations/{inst}/zones/1/1/history"), t, None).await;
    assert_eq!(history[0]["air_quality"], 1);
    assert!(today["air_quality_secs"].is_object(), "{today}");
}

#[tokio::test]
async fn self_update_is_for_administrators_and_needs_a_newer_release() {
    let env = start().await;
    let (_, v) = env.call("POST", "/api/setup", None, Some(json!({"username":"admin","password":"motdepasse1"}))).await;
    let token = v["access_token"].as_str().unwrap().to_string();
    let t = Some(token.as_str());

    let (s, v) = env.call("GET", "/api/system/update", t, None).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["current"], env!("CARGO_PKG_VERSION"));
    assert_eq!(v["available"], false, "not checked yet: {v}");
    assert_eq!(v["state"], "idle");
    // Nothing to install: refused, nothing downloaded.
    let (s, v) = env.call("POST", "/api/system/update", t, None).await;
    assert_eq!(s, StatusCode::CONFLICT, "{v}");

    // What the server knows (ADR 0012): for signed-in clients, fingerprint in /api/version.
    let (s, caps) = env.call("GET", "/api/capabilities", t, None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(caps["traits"]["climate.zone"], json!([1]));
    let (_, version) = env.call("GET", "/api/version", None, None).await;
    assert_eq!(version["caps_rev"], caps["caps_rev"]);
    let (s, _) = env.call("GET", "/api/capabilities", None, None).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);

    // The beta channel is opt-in, and kept.
    let (_, v) = env.call("GET", "/api/system/update", t, None).await;
    assert_eq!(v["beta"], false);
    let (s, v) = env.call("PUT", "/api/system/update/channel", t, Some(json!({"beta": true}))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["beta"], true);
    let (_, v) = env.call("GET", "/api/system/update", t, None).await;
    assert_eq!(v["beta"], true);
    let (_, v) = env.call("PUT", "/api/system/update/channel", t, Some(json!({"beta": false}))).await;
    assert_eq!(v["beta"], false);

    // How long the history is kept: from the environment, then from here.
    let (s, v) = env.call("GET", "/api/system/history", t, None).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["history_days"], v["defaults"]["history_days"]);
    assert!(v["size"]["file_bytes"].as_u64().unwrap() > 0, "{v}");
    let (s, v) = env.call("PUT", "/api/system/history", t, Some(json!({"history_days": 730, "events_days": 90}))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!((v["history_days"].as_i64(), v["events_days"].as_i64(), v["hourly_days"].as_i64()), (Some(730), Some(90), Some(1825)), "hourly summaries kept five years");
    let (s, _) = env.call("PUT", "/api/system/history", t, Some(json!({"history_days": 1, "events_days": 90}))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    let (_, v) = env.call("GET", "/api/system/history", t, None).await;
    assert_eq!(v["history_days"], 730, "kept");

    // A user with access to an installation is not an administrator.
    let (s, _) = env.call("POST", "/api/users", t, Some(json!({"username":"alice","password":"motdepasse1","role":"user"}))).await;
    assert!(s.is_success());
    let (_, v) = env.call("POST", "/api/auth/login", None, Some(json!({"username":"alice","password":"motdepasse1"}))).await;
    let alice = v["access_token"].as_str().unwrap().to_string();
    for (method, path) in [
        ("GET", "/api/system/update"),
        ("POST", "/api/system/update"),
        ("POST", "/api/system/update/check"),
        ("PUT", "/api/system/update/channel"),
        ("GET", "/api/system/history"),
        ("PUT", "/api/system/history"),
    ] {
        let (s, _) = env.call(method, path, Some(&alice), Some(json!({"beta": true, "history_days": 30, "events_days": 30}))).await;
        assert_eq!(s, StatusCode::FORBIDDEN, "{method} {path}");
    }
}

#[tokio::test]
async fn zones_are_devices_in_rooms() {
    let env = start().await;
    let (_, v) = env.call("POST", "/api/setup", None, Some(json!({"username":"admin","password":"motdepasse1"}))).await;
    let token = v["access_token"].as_str().unwrap().to_string();
    let t = Some(token.as_str());
    let (_, inst) = env.call("POST", "/api/installations", t, Some(json!({"name":"Maison","host":"127.0.0.1","port":env.mock_port}))).await;
    let inst = inst["id"].as_i64().unwrap();

    // The catalog describes the trait the zones have.
    let (s, traits) = env.call("GET", "/api/traits", t, None).await;
    assert_eq!(s, StatusCode::OK);
    let climate = traits.as_array().unwrap().iter().find(|t| t["trait"] == "climate.zone").unwrap();
    assert_eq!(climate["version"], 1);
    assert_eq!(climate["label"]["fr"], "Confort thermique");

    // Every zone is a device of that trait, with its state.
    let (s, devices) = env.call("GET", "/api/devices", t, None).await;
    assert_eq!(s, StatusCode::OK, "{devices}");
    let (_, status) = env.call("GET", "/api/status", t, None).await;
    let zone_count = status[0]["zones"].as_array().unwrap().len();
    let devices = devices.as_array().unwrap().clone();
    assert_eq!(devices.len(), zone_count);
    let salon = devices.iter().find(|d| d["reference"]["zone_id"] == 1).unwrap().clone();
    assert_eq!(salon["kind"], "climate.zone");
    assert_eq!(salon["traits"], json!(["climate.zone@1"]));
    assert_eq!(salon["installation_id"], inst);
    assert_eq!(salon["available"], true);
    assert!(salon["state"]["on"].is_boolean() && salon["state"]["setpoint"].is_number(), "{salon}");
    // Ids are stable.
    let (_, again) = env.call("GET", "/api/devices", t, None).await;
    assert_eq!(again.as_array().unwrap().iter().map(|d| d["id"].clone()).collect::<Vec<_>>(), devices.iter().map(|d| d["id"].clone()).collect::<Vec<_>>());

    // Rooms: created by an administrator, a device is named and placed in one.
    let (s, room) = env.call("POST", "/api/rooms", t, Some(json!({"name":"  Salon  "}))).await;
    assert_eq!(s, StatusCode::CREATED);
    assert_eq!(room["name"], "Salon");
    let (s, _) = env.call("POST", "/api/rooms", t, Some(json!({"name":" "}))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    // Its icon: chosen, kept when not given, cleared when empty.
    assert_eq!(room["icon"], Value::Null, "guessed by the clients");
    let room_path = format!("/api/rooms/{}", room["id"]);
    let (s, r) = env.call("PUT", &room_path, t, Some(json!({"name":"Salon","icon":"sofa"}))).await;
    assert_eq!((s, r["icon"].clone()), (StatusCode::OK, json!("sofa")));
    let (_, r) = env.call("PUT", &room_path, t, Some(json!({"name":"Salon"}))).await;
    assert_eq!(r["icon"], "sofa");
    let (s, _) = env.call("PUT", &room_path, t, Some(json!({"name":"Salon","icon":"<svg>"}))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    let (_, r) = env.call("PUT", &room_path, t, Some(json!({"name":"Salon","icon":""}))).await;
    assert_eq!(r["icon"], Value::Null);
    let id = salon["id"].as_i64().unwrap();
    let (s, d) = env.call("PUT", &format!("/api/devices/{id}"), t, Some(json!({"name":"Séjour","room_id": room["id"]}))).await;
    assert_eq!(s, StatusCode::OK, "{d}");
    assert_eq!(d["name"], "Séjour");
    assert_eq!(d["room_id"], room["id"]);
    let (s, _) = env.call("PUT", &format!("/api/devices/{id}"), t, Some(json!({"room_id": 999}))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "unknown room");
    // Without a custom name, the zone's name comes back.
    let (_, d) = env.call("PUT", &format!("/api/devices/{id}"), t, Some(json!({"name":"", "room_id": room["id"]}))).await;
    assert_eq!(d["name"], salon["name"]);
    // Deleting the room keeps the device, without a room.
    let (s, _) = env.call("DELETE", &format!("/api/rooms/{}", room["id"]), t, None).await;
    assert_eq!(s, StatusCode::NO_CONTENT);
    let (_, devices) = env.call("GET", "/api/devices", t, None).await;
    assert_eq!(devices.as_array().unwrap().iter().find(|d| d["id"] == id).unwrap()["room_id"], Value::Null);

    // A user sees only the devices of the installations open to them, and cannot manage rooms.
    let (s, _) = env.call("POST", "/api/users", t, Some(json!({"username":"bob","password":"motdepasse1","role":"user"}))).await;
    assert!(s.is_success());
    let (_, v) = env.call("POST", "/api/auth/login", None, Some(json!({"username":"bob","password":"motdepasse1"}))).await;
    let bob = v["access_token"].as_str().unwrap().to_string();
    let (_, devices) = env.call("GET", "/api/devices", Some(&bob), None).await;
    assert_eq!(devices, json!([]), "no installation open to bob");
    let (s, _) = env.call("POST", "/api/rooms", Some(&bob), Some(json!({"name":"Garage"}))).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    // An installation that is not open to bob does not exist for him (same as its zones).
    let (s, _) = env.call("PUT", &format!("/api/devices/{id}"), Some(&bob), Some(json!({"name":"x"}))).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn the_profile_of_a_song_is_only_of_one_this_server_serves() {
    let env = start().await;
    let (_, v) = env.call("POST", "/api/setup", None, Some(json!({"username":"admin","password":"motdepasse1"}))).await;
    let token = v["access_token"].as_str().unwrap().to_string();
    let path = "/api/media/profile?url=http%3A%2F%2Fexample.org%2Fsong.mp3";
    let (s, _) = env.call("GET", path, None, None).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
    let (s, _) = env.call("GET", path, Some(&token), None).await;
    assert_eq!(s, StatusCode::NOT_FOUND, "a song of somewhere else");
}
