//! « Quoi de neuf » after an update and the « Premiers pas » card: each user's own.

mod support;

use reqwest::StatusCode;
use serde_json::{json, Value};

async fn serve(router: axum::Router) -> u16 {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    port
}

#[tokio::test]
async fn each_user_sees_the_news_once_and_hides_their_own_first_steps() {
    let dir = std::env::temp_dir().join(format!("breezone-news-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let state = breezone_server::init_state(support::config(&dir)).await.unwrap();
    let db = state.db.clone();
    let base = format!("http://127.0.0.1:{}", serve(breezone_server::app(state)).await);
    let http = reqwest::Client::new();
    let login = |path: &'static str, user: &'static str| {
        let (http, base) = (http.clone(), base.clone());
        async move {
            let v: Value = http.post(format!("{base}{path}")).json(&json!({"username": user, "password": "motdepasse1"})).send().await.unwrap().json().await.unwrap();
            v["access_token"].as_str().unwrap_or_else(|| panic!("{v}")).to_string()
        }
    };
    let admin = login("/api/setup", "admin").await;
    let s = http
        .post(format!("{base}/api/users"))
        .bearer_auth(&admin)
        .json(&json!({"username":"camille","password":"motdepasse1","role":"user","access":[]}))
        .send()
        .await
        .unwrap()
        .status();
    assert_eq!(s, StatusCode::CREATED);
    let camille = login("/api/auth/login", "camille").await;
    let get = |token: String, path: &'static str| {
        let (http, base) = (http.clone(), base.clone());
        async move { http.get(format!("{base}{path}")).bearer_auth(&token).header("Accept-Language", "fr").send().await.unwrap().json::<Value>().await.unwrap() }
    };
    let put = |token: String, path: &'static str, body: Value| {
        let (http, base) = (http.clone(), base.clone());
        async move { http.put(format!("{base}{path}")).bearer_auth(&token).json(&body).send().await.unwrap().status() }
    };

    // New users have nothing to catch up on, but can read every news again.
    assert_eq!(get(admin.clone(), "/api/news").await["releases"], json!([]));
    let all = get(admin.clone(), "/api/news?all=true").await;
    assert_eq!(all["version"], env!("CARGO_PKG_VERSION"));
    let release = |news: &Value, version: &str| news["releases"].as_array().unwrap().iter().find(|r| r["version"] == version).cloned();
    assert_eq!(release(&all, "0.17.1").unwrap()["items"][0]["title"], "Choisissez votre thème");

    // A user who last saw 0.17.0 (updated from it) gets the news since, until they say so.
    sqlx::query("UPDATE users SET news_seen = '0.17.0' WHERE username = 'camille'").execute(&db).await.unwrap();
    let news = get(camille.clone(), "/api/news").await;
    assert!(release(&news, "0.17.1").is_some(), "{news}");
    assert!(release(&news, "0.17.0").is_none(), "{news}");
    assert_eq!(get(camille.clone(), "/api/me").await["news_seen"], "0.17.0");
    // Another user's news stay as they were.
    assert_eq!(get(admin.clone(), "/api/news").await["releases"], json!([]));
    assert_eq!(put(camille.clone(), "/api/me/news-seen", json!({})).await, StatusCode::NO_CONTENT);
    assert_eq!(get(camille.clone(), "/api/news").await["releases"], json!([]));
    assert_eq!(get(camille.clone(), "/api/me").await["news_seen"], env!("CARGO_PKG_VERSION"));

    // The « Premiers pas » card is hidden for the one who hides it only.
    assert_eq!(get(admin.clone(), "/api/me").await["first_steps_hidden"], false);
    assert_eq!(put(admin.clone(), "/api/me/first-steps", json!({"hidden": true})).await, StatusCode::NO_CONTENT);
    assert_eq!(get(admin.clone(), "/api/me").await["first_steps_hidden"], true);
    assert_eq!(get(camille.clone(), "/api/me").await["first_steps_hidden"], false);
    assert_eq!(put(admin.clone(), "/api/me/first-steps", json!({"hidden": false})).await, StatusCode::NO_CONTENT);
    assert_eq!(get(admin.clone(), "/api/me").await["first_steps_hidden"], false);
}
