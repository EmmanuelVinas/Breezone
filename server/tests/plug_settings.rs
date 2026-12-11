//! The settings of a plug: what is plugged in, kept on, a safety stop, a favourite.

mod support;

use axum::extract::{Query, State};
use axum::routing::get;
use axum::{Json, Router};
use reqwest::{Method, StatusCode};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

async fn serve(router: Router) -> u16 {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    port
}

/// A Shelly Pro 3EM: an energy meter and a relay.
async fn fake_shelly(relay: Arc<Mutex<bool>>) -> u16 {
    let router = Router::new()
        .route("/rpc/Shelly.GetDeviceInfo", get(|| async { Json(json!({"id": "shellypro3em-c3d4", "app": "Pro3EM", "ver": "1.4.4", "gen": 2})) }))
        .route(
            "/rpc/Shelly.GetStatus",
            get(|State(r): State<Arc<Mutex<bool>>>| async move {
                Json(json!({
                    "em:0": {"id": 0, "a_act_power": 100.0, "b_act_power": 100.0, "c_act_power": 100.0, "total_act_power": 300.0},
                    "emdata:0": {"id": 0, "total_act": 1000.0, "total_act_ret": 0.0},
                    "switch:0": {"id": 0, "output": *r.lock().unwrap(), "apower": 0.0, "aenergy": {"total": 0.0}},
                    "sys": {"uptime": 10}
                }))
            }),
        )
        .route(
            "/rpc/Switch.Set",
            get(|State(r): State<Arc<Mutex<bool>>>, Query(q): Query<HashMap<String, String>>| async move {
                *r.lock().unwrap() = q.get("on").map(String::as_str) == Some("true");
                Json(json!({"was_on": false}))
            }),
        )
        .with_state(relay);
    serve(router).await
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

/// A device as this user sees it in the list (null: not seen).
async fn read(c: &Client, id: i64) -> Value {
    let (_, list) = c.call(Method::GET, "/api/devices", None).await;
    list.as_array().unwrap().iter().find(|d| d["id"] == id).cloned().unwrap_or(Value::Null)
}

#[tokio::test]
async fn a_plug_kept_on_stays_on_through_scenes_and_its_settings_stay_with_who_may_see_it() {
    let dir = std::env::temp_dir().join(format!("breezone-plug-settings-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut cfg = support::config(&dir);
    cfg.scan_port = 9;
    let state = breezone_server::init_state(cfg).await.unwrap();
    let base = format!("http://127.0.0.1:{}", serve(breezone_server::app(state)).await);
    let http = reqwest::Client::new();
    let admin = Client { token: token(&http, &base, "/api/setup", "admin").await, base: base.clone(), http: http.clone() };
    let relay = Arc::new(Mutex::new(true));
    let port = fake_shelly(relay.clone()).await;
    let (s, v) = admin.call(Method::POST, "/api/sources", Some(json!({"driver": "shelly", "name": "Tableau", "config": {"host": format!("127.0.0.1:{port}")}}))).await;
    assert_eq!(s, StatusCode::CREATED, "{v}");
    let (_, devices) = admin.call(Method::GET, "/api/devices", None).await;
    let id_of = |kind: &str| devices.as_array().unwrap().iter().find(|d| d["kind"] == kind).unwrap_or_else(|| panic!("{devices}"))["id"].as_i64().unwrap();
    let plug = id_of("switch.relay");
    let meter = id_of("energy.power");
    let path = format!("/api/devices/{plug}");

    // Nothing said yet.
    let v = read(&admin, plug).await;
    assert_eq!((&v["usage"], &v["keep_on"], &v["auto_off"], &v["favorite"]), (&Value::Null, &json!(false), &Value::Null, &json!(false)), "{v}");

    // Set, then read back.
    let (s, v) = admin.call(Method::PUT, &path, Some(json!({"usage": "fridge", "keep_on": true, "auto_off": 120, "favorite": true}))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!((&v["usage"], &v["keep_on"], &v["auto_off"], &v["favorite"]), (&json!("fridge"), &json!(true), &json!(120), &json!(true)), "{v}");
    // Only what is given changes.
    let (_, v) = admin.call(Method::PUT, &path, Some(json!({"auto_off": null}))).await;
    assert_eq!((&v["usage"], &v["keep_on"], &v["auto_off"]), (&json!("fridge"), &json!(true), &Value::Null), "{v}");

    // What does not fit is refused.
    for bad in [json!({"usage": "toaster"}), json!({"auto_off": 0}), json!({"auto_off": 24 * 60 + 1})] {
        let (s, v) = admin.call(Method::PUT, &path, Some(bad.clone())).await;
        assert_eq!(s, StatusCode::BAD_REQUEST, "{bad}: {v}");
    }
    let (s, _) = admin.call(Method::PUT, &format!("/api/devices/{meter}"), Some(json!({"keep_on": true}))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "a meter is not switched");
    let (s, _) = admin.call(Method::PUT, &path, Some(json!({"apart": true}))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "only an opening is set apart");
    assert_eq!(read(&admin, plug).await["apart"], json!(false));

    // A scene switching it off leaves it on; a hand on its switch still turns it off.
    let off = json!({"trait": "switch.relay", "action": "set", "params": {"on": false}});
    let (s, routine) = admin
        .call(Method::POST, "/api/routines", Some(json!({"name": "Départ", "actions": [{"device_id": plug, "trait": "switch.relay", "action": "set", "params": {"on": false}}]})))
        .await;
    assert_eq!(s, StatusCode::CREATED, "{routine}");
    let (s, run) = admin.call(Method::POST, &format!("/api/routines/{}/run", routine["id"]), None).await;
    assert_eq!(s, StatusCode::OK, "{run}");
    assert!(*relay.lock().unwrap(), "kept on by the scene");
    let (s, v) = admin.call(Method::POST, &format!("/api/devices/{plug}/actions"), Some(off)).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert!(!*relay.lock().unwrap(), "switched off by hand");

    // Someone given nothing neither sees the plug nor changes its settings; someone who only sees
    // it does not change them either.
    let user = |name: &'static str, devices: Value| {
        let admin = &admin;
        async move {
            let (s, v) = admin.call(Method::POST, "/api/users", Some(json!({"username": name, "password": "motdepasse1", "role": "user", "devices": devices}))).await;
            assert_eq!(s, StatusCode::CREATED, "{v}");
            Client { token: token(&admin.http, &admin.base, "/api/auth/login", name).await, base: admin.base.clone(), http: admin.http.clone() }
        }
    };
    let tom = user("tom", json!([])).await;
    let (_, list) = tom.call(Method::GET, "/api/devices", None).await;
    assert!(list.as_array().unwrap().iter().all(|d| d["id"] != plug), "{list}");
    let (s, _) = tom.call(Method::PUT, &path, Some(json!({"keep_on": false}))).await;
    assert!(s == StatusCode::FORBIDDEN || s == StatusCode::NOT_FOUND, "{s}");
    let ana = user("ana", json!([{"scope": "all", "permission": "control"}])).await;
    let (s, _) = ana.call(Method::PUT, &path, Some(json!({"keep_on": false}))).await;
    assert_eq!(s, StatusCode::FORBIDDEN, "settings are for the administrators");
    let v = read(&admin, plug).await;
    assert_eq!(v["keep_on"], json!(true), "{v}");
}
