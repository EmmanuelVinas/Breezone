//! The routes to Thread networks kept by the `thread` service of the radio image, as Breezone
//! reads them from the folder they share: for an admin only.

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
async fn the_thread_routes_are_read_from_the_shared_folder_by_an_admin_only() {
    let dir = std::env::temp_dir().join(format!("breezone-thread-setup-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let shared = dir.join("thread");
    std::fs::create_dir_all(&shared).unwrap();
    // The only test of this binary: the variable is read by the handler.
    std::env::set_var("BREEZONE_THREAD_SETUP", &shared);
    let state = breezone_server::init_state(support::config(&dir.join("data"))).await.unwrap();
    let base = format!("http://127.0.0.1:{}", serve(breezone_server::app(state)).await);
    let http = reqwest::Client::new();
    let admin = token(&http, &base, "/api/setup", "admin").await;

    // No service: nothing, and no error.
    let (s, v) = call(&http, &base, &admin, Method::GET, "/api/thread", None).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v, json!({"available": false, "routes": []}));

    // A file left without the service running is not believed.
    std::fs::write(shared.join("routes"), "fd12::/64 fe80::1 eth0 1800\n").unwrap();
    let (_, v) = call(&http, &base, &admin, Method::GET, "/api/thread", None).await;
    assert_eq!(v["routes"], json!([]), "{v}");

    // Running, with no route yet, then with two.
    std::fs::write(shared.join("ready"), "").unwrap();
    std::fs::write(shared.join("routes"), "").unwrap();
    let (_, v) = call(&http, &base, &admin, Method::GET, "/api/thread", None).await;
    assert_eq!(v, json!({"available": true, "routes": []}));
    std::fs::write(shared.join("routes"), "fd12:3456:789a:1::/64 fe80::1c2 eth0 1800\nnot a route\nfd34::/64 fe80::2 eth0 -\n").unwrap();
    let (_, v) = call(&http, &base, &admin, Method::GET, "/api/thread", None).await;
    assert_eq!(
        v["routes"],
        json!([
            {"prefix": "fd12:3456:789a:1::/64", "router": "fe80::1c2", "interface": "eth0", "expires_in": 1800},
            {"prefix": "fd34::/64", "router": "fe80::2", "interface": "eth0", "expires_in": null}
        ]),
        "{v}"
    );

    // Someone who is not an admin does not read them.
    let (s, v) = call(&http, &base, &admin, Method::POST, "/api/users", Some(json!({"username": "tom", "password": "motdepasse1", "role": "user"}))).await;
    assert_eq!(s, StatusCode::CREATED, "{v}");
    let tom = token(&http, &base, "/api/auth/login", "tom").await;
    let (s, _) = call(&http, &base, &tom, Method::GET, "/api/thread", None).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    let _ = std::fs::remove_dir_all(&dir);
}
