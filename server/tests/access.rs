//! A user (role "user") only sees what is given to them, home by home: the zones of Airzone are
//! devices of the part "climate" like the others.

mod support;

use breezone_server::mock::{self, MockState};
use reqwest::{Method, StatusCode};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

async fn serve(router: axum::Router) -> u16 {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    port
}

struct Client {
    base: String,
    http: reqwest::Client,
    token: String,
}

impl Client {
    async fn call(&self, method: Method, path: &str, body: Option<Value>) -> (StatusCode, Value) {
        let mut req = self.http.request(method, format!("{}{}", self.base, path)).bearer_auth(&self.token);
        if let Some(b) = body {
            req = req.json(&b);
        }
        let resp = req.send().await.unwrap();
        let status = resp.status();
        (status, serde_json::from_str(&resp.text().await.unwrap()).unwrap_or(Value::Null))
    }
}

async fn token(http: &reqwest::Client, base: &str, path: &str, user: &str) -> String {
    let v: Value = http.post(format!("{base}{path}")).json(&json!({"username": user, "password": "motdepasse1"})).send().await.unwrap().json().await.unwrap();
    v["access_token"].as_str().unwrap_or_else(|| panic!("{v}")).to_string()
}

/// The zones of an installation, given device by device.
async fn zones(admin: &Client, installation: i64, permission: &str) -> Value {
    let (_, devices) = admin.call(Method::GET, "/api/devices", None).await;
    let grants: Vec<Value> = devices
        .as_array()
        .unwrap()
        .iter()
        .filter(|d| d["installation_id"] == installation)
        .map(|d| json!({"scope": "device", "ref": d["id"].as_i64().unwrap().to_string(), "permission": permission}))
        .collect();
    assert!(!grants.is_empty(), "the zones are recorded as devices");
    Value::Array(grants)
}

/// The device of a zone.
async fn zone_device(admin: &Client, installation: i64, system: i64, zone: i64) -> i64 {
    let (_, devices) = admin.call(Method::GET, "/api/devices", None).await;
    devices.as_array().unwrap().iter().find(|d| d["installation_id"] == installation && d["reference"] == json!({"system_id": system, "zone_id": zone})).unwrap()["id"]
        .as_i64()
        .unwrap()
}

fn ids(v: &Value) -> Vec<i64> {
    v.as_array().unwrap().iter().map(|i| i["id"].as_i64().unwrap()).collect()
}

#[tokio::test]
async fn users_only_see_and_drive_the_installations_given_to_them() {
    let dir = std::env::temp_dir().join(format!("breezone-access-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut cfg = support::config(&dir);
    cfg.scan_port = 9;
    let state = breezone_server::init_state(cfg).await.unwrap();
    let base = format!("http://127.0.0.1:{}", serve(breezone_server::app(state)).await);
    let http = reqwest::Client::new();
    let admin = Client { token: token(&http, &base, "/api/setup", "admin").await, base: base.clone(), http: http.clone() };

    let mut inst = vec![];
    for (name, mac) in [("Maison", mock::MOCK_MAC), ("Bureau", "AA:BB:CC:DD:EE:FF")] {
        let ws = serve(mock::router_with_mac(Arc::new(Mutex::new(mock::preset("maison"))) as MockState, mac)).await;
        let (s, v) = admin.call(Method::POST, "/api/installations", Some(json!({"name": name, "host": "127.0.0.1", "port": ws}))).await;
        assert_eq!(s, StatusCode::CREATED, "{v}");
        inst.push(v["id"].as_i64().unwrap());
    }
    let (home, office) = (inst[0], inst[1]);

    // A user who can only look at the zones of the home installation.
    let (s, v) =
        admin.call(Method::POST, "/api/users", Some(json!({"username":"camille","password":"motdepasse1","role":"user","grants": zones(&admin, home, "read").await}))).await;
    assert_eq!(s, StatusCode::CREATED, "{v}");
    assert_eq!(v["access"][0]["permission"], "read", "{v}");
    let user_id = v["id"].as_i64().unwrap();
    let user = Client { token: token(&http, &base, "/api/auth/login", "camille").await, base: base.clone(), http: http.clone() };

    let (_, me) = user.call(Method::GET, "/api/me", None).await;
    assert_eq!(me["access"][0]["installation_id"], home, "{me}");
    let (_, me) = admin.call(Method::GET, "/api/me", None).await;
    assert_eq!(me["access"], Value::Null, "administrators see everything");

    let (_, status) = user.call(Method::GET, "/api/status", None).await;
    assert_eq!(ids(&status), vec![home]);
    assert_eq!(status[0]["controllable"], false, "read-only for this user");
    assert!(status[0]["zones"].as_array().unwrap().iter().all(|z| z["controllable"] == false));
    let (_, list) = user.call(Method::GET, "/api/installations", None).await;
    assert_eq!(ids(&list), vec![home]);
    let (s, _) = user.call(Method::GET, &format!("/api/installations/{office}"), None).await;
    assert_eq!(s, StatusCode::NOT_FOUND, "another installation is not revealed");
    let (s, _) = user.call(Method::GET, &format!("/api/installations/{office}/zones/1/1/history"), None).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    let (s, _) = user.call(Method::GET, &format!("/api/installations/{home}/zones/1/1/history"), None).await;
    assert_eq!(s, StatusCode::OK);
    for path in ["trends", "zones/1/1/daily"] {
        let (s, _) = user.call(Method::GET, &format!("/api/installations/{office}/{path}"), None).await;
        assert_eq!(s, StatusCode::NOT_FOUND, "{path}");
        let (s, _) = user.call(Method::GET, &format!("/api/installations/{home}/{path}"), None).await;
        assert_eq!(s, StatusCode::OK, "{path}");
    }
    let (_, devices) = user.call(Method::GET, "/api/devices", None).await;
    assert!(devices.as_array().unwrap().iter().all(|d| d["installation_id"] == home), "nothing of the office: {devices}");

    // Read only: no command, no batch, no timer.
    let (s, v) = user.call(Method::PATCH, &format!("/api/installations/{home}/zones/1/1"), Some(json!({"on": false}))).await;
    assert_eq!(s, StatusCode::FORBIDDEN, "{v}");
    let (s, _) = user.call(Method::POST, "/api/control/batch", Some(json!({"actions":[{"installation_id": home, "system_id":1, "zone_id":1, "on": false}]}))).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, _) =
        user.call(Method::POST, "/api/timers", Some(json!({"delay_minutes": 60, "target": {"kind":"installation","installation_id": home}, "command": {"on": false}}))).await;
    assert_eq!(s, StatusCode::FORBIDDEN);

    // Events: only those of the installations the user sees (no system events).
    let (_, events) = user.call(Method::GET, "/api/events?limit=100", None).await;
    assert!(events.as_array().unwrap().iter().all(|e| e["installation_id"] == home), "{events}");

    // Control given: commands work; "all installations" stays reserved to administrators.
    let (s, v) = admin.call(Method::PUT, &format!("/api/users/{user_id}"), Some(json!({"grants": zones(&admin, home, "control").await}))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let (s, v) = user.call(Method::PATCH, &format!("/api/installations/{home}/zones/1/1"), Some(json!({"on": false}))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let (s, _) = user.call(Method::POST, "/api/timers", Some(json!({"delay_minutes": 60, "target": {"kind":"all"}, "command": {"on": false}}))).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, _) =
        user.call(Method::POST, "/api/timers", Some(json!({"delay_minutes": 60, "target": {"kind":"installation","installation_id": home}, "command": {"on": false}}))).await;
    assert_eq!(s, StatusCode::CREATED);
    let (s, _) = user.call(Method::POST, "/api/routines", Some(json!({"name":"Bureau","actions":[{"installation_id": office, "system_id":1, "zone_id":1, "on": false}]}))).await;
    assert_eq!(s, StatusCode::NOT_FOUND, "a routine cannot drive an installation the user does not see");

    // Routines and timers of other installations stay hidden.
    let (s, _) = admin.call(Method::POST, "/api/routines", Some(json!({"name":"Bureau","actions":[{"installation_id": office, "system_id":1, "zone_id":1, "on": false}]}))).await;
    assert_eq!(s, StatusCode::CREATED);
    let (_, routines) = user.call(Method::GET, "/api/routines", None).await;
    assert!(routines.as_array().unwrap().is_empty(), "{routines}");
    let (_, routines) = admin.call(Method::GET, "/api/routines", None).await;
    assert_eq!(routines.as_array().unwrap().len(), 1);

    // A zone hidden from the whole climate: not shown, not driven, and the installation is no
    // longer driven as a whole.
    let hidden = zone_device(&admin, home, 1, 2).await;
    let grants = json!({"grants": [{"scope": "part", "ref": "climate", "permission": "control"}, {"scope": "device", "ref": hidden.to_string(), "permission": "none"}]});
    let (s, v) = admin.call(Method::PUT, &format!("/api/users/{user_id}"), Some(grants)).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let (_, status) = user.call(Method::GET, "/api/status", None).await;
    let shown: Vec<(i64, i64, i64)> = status
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|i| i["zones"].as_array().unwrap().iter().map(|z| (z["installation_id"].as_i64().unwrap(), z["system_id"].as_i64().unwrap(), z["zone_id"].as_i64().unwrap())))
        .collect();
    assert!(!shown.contains(&(home, 1, 2)) && shown.contains(&(home, 1, 1)) && shown.contains(&(office, 1, 1)), "{shown:?}");
    let (s, _) = user.call(Method::PATCH, &format!("/api/installations/{home}/zones/1/2"), Some(json!({"on": false}))).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    let (s, _) =
        user.call(Method::POST, "/api/timers", Some(json!({"delay_minutes": 60, "target": {"kind":"installation","installation_id": home}, "command": {"on": false}}))).await;
    assert_eq!(s, StatusCode::FORBIDDEN, "not every zone of the installation");
    let (s, _) =
        user.call(Method::POST, "/api/timers", Some(json!({"delay_minutes": 60, "target": {"kind":"installation","installation_id": office}, "command": {"on": false}}))).await;
    assert_eq!(s, StatusCode::CREATED);

    // A new installation of the home comes with its climate; given zone by zone, it would not.
    let ws = serve(mock::router_with_mac(Arc::new(Mutex::new(mock::preset("bureau"))) as MockState, "11:22:33:44:55:66")).await;
    let (_, v) = admin.call(Method::POST, "/api/installations", Some(json!({"name":"Atelier","host":"127.0.0.1","port": ws}))).await;
    let atelier = v["id"].as_i64().unwrap();
    let (_, status) = user.call(Method::GET, "/api/status", None).await;
    assert!(ids(&status).contains(&atelier));
    let (s, v) = admin.call(Method::PUT, &format!("/api/users/{user_id}"), Some(json!({"grants": zones(&admin, home, "control").await}))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let (_, status) = user.call(Method::GET, "/api/status", None).await;
    assert_eq!(ids(&status), vec![home]);

    // Unknown devices, homes and permissions are refused.
    for bad in [
        json!({"scope": "device", "ref": "999", "permission": "read"}),
        json!({"home": 3, "scope": "all", "permission": "read"}),
        json!({"scope": "part", "ref": "climate", "permission": "owner"}),
    ] {
        let (s, _) = admin.call(Method::PUT, &format!("/api/users/{user_id}"), Some(json!({"grants": [bad]}))).await;
        assert_eq!(s, StatusCode::BAD_REQUEST, "{bad}");
    }
}

#[tokio::test]
async fn driving_the_climate_gives_its_schedules_and_zone_names_and_routines_are_given_apart() {
    let dir = std::env::temp_dir().join(format!("breezone-rights-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut cfg = support::config(&dir);
    cfg.scan_port = 9;
    let state = breezone_server::init_state(cfg).await.unwrap();
    let base = format!("http://127.0.0.1:{}", serve(breezone_server::app(state)).await);
    let http = reqwest::Client::new();
    let admin = Client { token: token(&http, &base, "/api/setup", "admin").await, base: base.clone(), http: http.clone() };
    let ws = serve(mock::router(Arc::new(Mutex::new(mock::preset("maison"))) as MockState)).await;
    let (_, v) = admin.call(Method::POST, "/api/installations", Some(json!({"name": "Maison", "host": "127.0.0.1", "port": ws}))).await;
    let home = v["id"].as_i64().unwrap();

    // The climate driven, with the routines: everything but the installation's settings.
    let climate = json!([{"scope": "part", "ref": "climate", "permission": "control"}]);
    let (s, v) = admin.call(Method::POST, "/api/users", Some(json!({"username":"camille","password":"motdepasse1","grants": climate, "routines": [0]}))).await;
    assert_eq!(s, StatusCode::CREATED, "{v}");
    assert_eq!(v["access"][0]["rights"], json!({"zones": true, "routines": true, "schedules": true}));
    assert_eq!(v["routines"], json!([0]));
    let user_id = v["id"].as_i64().unwrap();
    let user = Client { token: token(&http, &base, "/api/auth/login", "camille").await, base: base.clone(), http: http.clone() };
    let (_, me) = admin.call(Method::GET, "/api/me", None).await;
    assert_eq!(me["rights"], json!({"zones": true, "routines": true, "schedules": true}));

    let meta = format!("/api/installations/{home}/zones/1/1/meta");
    let (s, v) = user.call(Method::PUT, &meta, Some(json!({"display_name": "Salon"}))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let routine = json!({"name":"Nuit","actions":[{"installation_id": home, "system_id":1, "zone_id":1, "on": false}]});
    let (s, v) = user.call(Method::POST, "/api/routines", Some(routine.clone())).await;
    assert_eq!(s, StatusCode::CREATED, "{v}");
    let routine_id = v["id"].as_i64().unwrap();
    let (s, _) = user.call(Method::PUT, &format!("/api/installations/{home}"), Some(json!({"name": "Maison 2", "host": "127.0.0.1", "port": ws}))).await;
    assert_eq!(s, StatusCode::FORBIDDEN, "the settings are the administrators'");

    // The routines taken away: driving and running them still work, editing does not.
    let (s, v) = admin.call(Method::PUT, &format!("/api/users/{user_id}"), Some(json!({"routines": []}))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["grants"].as_array().unwrap().len(), 1, "the grants are kept: {v}");
    let (_, status) = user.call(Method::GET, "/api/status", None).await;
    assert_eq!(status[0]["rights"], json!({"zones": true, "routines": false, "schedules": true, "admin": false}));
    let (s, _) = user.call(Method::POST, "/api/routines", Some(routine.clone())).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, _) = user.call(Method::PUT, &format!("/api/routines/{routine_id}"), Some(routine.clone())).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, _) = user.call(Method::DELETE, &format!("/api/routines/{routine_id}"), None).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, v) = user.call(Method::POST, &format!("/api/routines/{routine_id}/run"), None).await;
    assert_eq!(s, StatusCode::OK, "{v}");

    // One zone only: driven, but neither the names of the zones nor the schedules.
    let zone = zone_device(&admin, home, 1, 1).await;
    let (s, v) = admin.call(Method::PUT, &format!("/api/users/{user_id}"), Some(json!({"grants": [{"scope": "device", "ref": zone.to_string(), "permission": "control"}]}))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let (s, v) = user.call(Method::PATCH, &format!("/api/installations/{home}/zones/1/1"), Some(json!({"on": true}))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let (s, v) = user.call(Method::PUT, &meta, Some(json!({"display_name": "Séjour"}))).await;
    assert_eq!(s, StatusCode::FORBIDDEN, "{v}");
    let (_, status) = user.call(Method::GET, "/api/status", None).await;
    assert_eq!(status[0]["rights"], json!({"zones": false, "routines": false, "schedules": false, "admin": false}));
    assert_eq!(status[0]["zones"].as_array().unwrap().len(), 1, "only the zone given");

    // Administrator of the climate: the installation's settings too, never the users.
    let (s, v) = admin.call(Method::PUT, &format!("/api/users/{user_id}"), Some(json!({"grants": [{"scope": "part", "ref": "climate", "permission": "admin"}]}))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let (s, v) = user.call(Method::PUT, &format!("/api/installations/{home}"), Some(json!({"name": "Maison 2", "host": "127.0.0.1", "port": ws}))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let (s, _) = user.call(Method::GET, "/api/users", None).await;
    assert_eq!(s, StatusCode::FORBIDDEN, "users stay reserved to the server's administrators");

    // Administrators keep every right, whatever is stored for them.
    let (s, v) = admin.call(Method::PUT, &meta, Some(json!({"display_name": "Séjour"}))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let (s, _) = admin.call(Method::DELETE, &format!("/api/routines/{routine_id}"), None).await;
    assert_eq!(s, StatusCode::NO_CONTENT);
}
