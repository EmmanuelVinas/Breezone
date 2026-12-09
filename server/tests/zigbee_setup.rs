//! Moving the Zigbee coordinator from Breezone: a request left in the folder shared with the radio
//! container, which rewrites the address alone.

mod support;

use reqwest::{Method, StatusCode};
use serde_json::{json, Value};

async fn serve(router: axum::Router) -> u16 {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    port
}

async fn token(http: &reqwest::Client, base: &str, path: &str, user: &str) -> String {
    let v: Value = http.post(format!("{base}{path}")).json(&json!({"username": user, "password": "motdepasse1"})).send().await.unwrap().json().await.unwrap();
    v["access_token"].as_str().unwrap_or_else(|| panic!("{v}")).to_string()
}

async fn call(http: &reqwest::Client, base: &str, token: &str, method: Method, path: &str, body: Option<Value>) -> (StatusCode, Value) {
    let mut req = http.request(method, format!("{base}{path}")).bearer_auth(token);
    if let Some(b) = body {
        req = req.json(&b);
    }
    let resp = req.send().await.unwrap();
    let status = resp.status();
    (status, serde_json::from_str(&resp.text().await.unwrap()).unwrap_or(Value::Null))
}

#[tokio::test]
async fn the_coordinator_moves_through_the_shared_folder_and_only_for_an_admin() {
    let dir = std::env::temp_dir().join(format!("breezone-zigbee-setup-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let shared = dir.join("radio-setup");
    std::fs::create_dir_all(&shared).unwrap();
    // The only test of this binary: the variable is read by the handlers.
    std::env::set_var("BREEZONE_ZIGBEE_SETUP", &shared);
    let state = breezone_server::init_state(support::config(&dir.join("data"))).await.unwrap();
    let base = format!("http://127.0.0.1:{}", serve(breezone_server::app(state)).await);
    let http = reqwest::Client::new();
    let admin = token(&http, &base, "/api/setup", "admin").await;
    let path = "/api/zigbee/setup/coordinator";
    let to = |a: &str| Some(json!({"coordinator": a}));

    // No container yet.
    let (s, _) = call(&http, &base, &admin, Method::PUT, path, to("192.168.1.77")).await;
    assert_eq!(s, StatusCode::CONFLICT);

    // The container is there, configured, with a coordinator on the network.
    for (name, text) in [("ready", ""), ("configured", ""), ("coordinator", "COORDINATOR=192.168.1.40:6638\n")] {
        std::fs::write(shared.join(name), text).unwrap();
    }
    let (s, v) = call(&http, &base, &admin, Method::GET, "/api/zigbee/setup", None).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!((&v["coordinator"], &v["moving"]), (&json!("192.168.1.40:6638"), &json!(false)), "{v}");

    for bad in ["", "a b", "x\nTOKEN=y", "$(id)", ":6638"] {
        let (s, v) = call(&http, &base, &admin, Method::PUT, path, to(bad)).await;
        assert_eq!(s, StatusCode::BAD_REQUEST, "{bad:?}: {v}");
    }
    assert!(!shared.join("move").exists());

    let (s, v) = call(&http, &base, &admin, Method::PUT, path, to(" slzb-mr1.local:7638 ")).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["moving"], json!(true), "{v}");
    assert_eq!(std::fs::read_to_string(shared.join("move")).unwrap(), "COORDINATOR=slzb-mr1.local:7638\n");

    // Someone who is not an admin neither reads nor moves it.
    let (s, v) = call(&http, &base, &admin, Method::POST, "/api/users", Some(json!({"username": "tom", "password": "motdepasse1", "role": "user"}))).await;
    assert_eq!(s, StatusCode::CREATED, "{v}");
    let tom = token(&http, &base, "/api/auth/login", "tom").await;
    let (s, _) = call(&http, &base, &tom, Method::GET, "/api/zigbee/setup", None).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, _) = call(&http, &base, &tom, Method::PUT, path, to("10.0.0.1")).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    assert_eq!(std::fs::read_to_string(shared.join("move")).unwrap(), "COORDINATOR=slzb-mr1.local:7638\n");

    // A USB stick: nothing to move.
    std::fs::write(shared.join("coordinator"), "COORDINATOR=\n").unwrap();
    let (s, _) = call(&http, &base, &admin, Method::PUT, path, to("10.0.0.1")).await;
    assert_eq!(s, StatusCode::CONFLICT);
    let _ = std::fs::remove_dir_all(&dir);
}
