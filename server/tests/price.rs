//! The price of electricity: the contract and the tariffs administrators set, the price everyone
//! reads.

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

/// An installation (a simulated WebServer): the contract and the prices are its own.
async fn installation(admin: &Client) -> i64 {
    let ws = serve(mock::router(Arc::new(Mutex::new(mock::preset("maison"))) as MockState)).await;
    let (_, v) = admin.call(Method::POST, "/api/installations", Some(json!({"name": "Maison", "host": "127.0.0.1", "port": ws}))).await;
    v["id"].as_i64().unwrap_or_else(|| panic!("{v}"))
}

async fn token(http: &reqwest::Client, base: &str, path: &str, user: &str) -> String {
    let v: Value = http.post(format!("{base}{path}")).json(&json!({"username": user, "password": "motdepasse1"})).send().await.unwrap().json().await.unwrap();
    v["access_token"].as_str().unwrap_or_else(|| panic!("{v}")).to_string()
}

/// One price all day long: the price now is known whatever the time of the test.
fn flat(price: f64) -> Value {
    json!({
        "subscription": 12.5,
        "profiles": [{"id": "normal", "name": "Normal", "slots": [{"start": "00:00", "name": "Base", "price": price}]}],
        "calendar": {"weekdays": ["normal", "normal", "normal", "normal", "normal", "normal", "normal"]}
    })
}

#[tokio::test]
async fn administrators_set_the_prices_everyone_reads() {
    let dir = std::env::temp_dir().join(format!("breezone-price-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut cfg = support::config(&dir);
    cfg.scan_port = 9;
    let state = breezone_server::init_state(cfg).await.unwrap();
    let base = format!("http://127.0.0.1:{}", serve(breezone_server::app(state)).await);
    let http = reqwest::Client::new();
    let admin = Client { token: token(&http, &base, "/api/setup", "admin").await, base: base.clone(), http: http.clone() };
    let home = installation(&admin).await;
    let e = format!("/api/installations/{home}/electricity");
    admin
        .call(
            Method::POST,
            "/api/users",
            Some(json!({"username": "camille", "password": "motdepasse1", "role": "user", "access": [{"installation_id": home, "permission": "read"}]})),
        )
        .await;
    let user = Client { token: token(&http, &base, "/api/auth/login", "camille").await, base: base.clone(), http: http.clone() };

    let (status, v) = user.call(Method::GET, &format!("{e}/price"), None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(v["now"].is_null() && v["periods"] == json!([]), "no tariff yet: {v}");

    let contract = json!({"country": "FR", "supplier": "EDF", "offer": "custom", "power_kva": 9, "currency": "EUR"});
    let (status, _) = user.call(Method::PUT, &format!("{e}/contract"), Some(contract.clone())).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "only an administrator sets the contract");
    let (status, v) = admin.call(Method::PUT, &format!("{e}/contract"), Some(contract)).await;
    assert_eq!(status, StatusCode::OK, "{v}");
    assert_eq!(v["contract"]["supplier"], "EDF");

    let (status, v) = admin.call(Method::PUT, &format!("{e}/prices/2020-01-01"), Some(flat(0.25))).await;
    assert_eq!(status, StatusCode::OK, "{v}");
    let (status, v) = admin.call(Method::PUT, &format!("{e}/prices/2020-01-01"), Some(json!({"subscription": 1, "profiles": [], "calendar": {"weekdays": []}}))).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "a tariff without profiles: {v}");
    let (status, _) = admin.call(Method::PUT, &format!("{e}/prices/demain"), Some(flat(0.25))).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // A dearer tariff from a day already past: the price now is its own.
    admin.call(Method::PUT, &format!("{e}/prices/2024-02-01"), Some(flat(0.3))).await;
    let (_, v) = user.call(Method::GET, &e, None).await;
    assert_eq!(v["can_edit"], false);
    let from: Vec<&str> = v["versions"].as_array().unwrap().iter().map(|x| x["valid_from"].as_str().unwrap()).collect();
    assert_eq!(from, vec!["2020-01-01", "2024-02-01"]);
    let (_, v) = user.call(Method::GET, &format!("{e}/price?hours=12"), None).await;
    assert_eq!((v["now"]["price"].as_f64(), v["now"]["slot"].as_str(), v["currency"].as_str()), (Some(0.3), Some("Base"), Some("EUR")), "{v}");
    let periods = v["periods"].as_array().unwrap();
    assert_eq!(periods.len(), 1, "one price all along: {v}");
    assert_eq!(periods[0]["end"].as_i64().unwrap() - periods[0]["start"].as_i64().unwrap(), 12 * 3600);
    // The whole day, the hours gone included: it starts before now and ends after.
    let (_, v) = user.call(Method::GET, &format!("{e}/price?today=true"), None).await;
    let periods = v["periods"].as_array().unwrap();
    let now = chrono::Utc::now().timestamp();
    assert_eq!(periods.len(), 1, "{v}");
    assert!(periods[0]["start"].as_i64().unwrap() <= now && periods[0]["end"].as_i64().unwrap() > now, "{v}");
    assert!((23 * 3600..=25 * 3600).contains(&(periods[0]["end"].as_i64().unwrap() - periods[0]["start"].as_i64().unwrap())), "a day long: {v}");

    let (status, _) = admin.call(Method::DELETE, &format!("{e}/prices/2024-02-01"), None).await;
    assert_eq!(status, StatusCode::OK);
    let (_, v) = user.call(Method::GET, &format!("{e}/price"), None).await;
    assert_eq!(v["now"]["price"].as_f64(), Some(0.25), "back to the older one");
    let (status, _) = admin.call(Method::DELETE, &format!("{e}/prices/2024-02-01"), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // Another place has a contract of its own: none yet.
    let office = installation(&admin).await;
    let (_, v) = admin.call(Method::GET, &format!("/api/installations/{office}/electricity"), None).await;
    assert!(v["contract"].is_null() && v["versions"] == json!([]), "{v}");
    let (_, v) = admin.call(Method::GET, &format!("/api/installations/{office}/electricity/price"), None).await;
    assert!(v["now"].is_null(), "{v}");
    let (status, _) = user.call(Method::GET, &format!("/api/installations/{office}/electricity"), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "not an installation of this user");
}

#[cfg(feature = "wasm")]
const TEMPO: &str = "DATE_DEBUT;DATE_FIN;P_SOUSCRITE;PART_FIXE_HT;PART_FIXE_TTC;PART_VARIABLE_HCBleu_HT;PART_VARIABLE_HCBleu_TTC;PART_VARIABLE_HPBleu_HT;PART_VARIABLE_HPBleu_TTC;PART_VARIABLE_HCBlanc_HT;PART_VARIABLE_HCBlanc_TTC;PART_VARIABLE_HPBlanc_HT;PART_VARIABLE_HPBlanc_TTC;PART_VARIABLE_HCRouge_HT;PART_VARIABLE_HCRouge_TTC;PART_VARIABLE_HPRouge_HT;PART_VARIABLE_HPRouge_TTC\r\n\
01/02/2026;31/07/2026;9;174,36;233,44;0,0796;0,1325;0,1035;0,1612;0,0941;0,1499;0,1251;0,1871;0,1004;0,1575;0,5575;0,706\r\n\
01/08/2026;;9;177;237,3436191;0,0824;0,1356;0,1072;0,1654;0,0974;0,1536;0,1295;0,1921;0,1040;0,1615;0,5773;0,7295\r\n";

#[cfg(feature = "wasm")]
/// The CRE's files: Tempo, and no Base (out of reach).
fn cre() -> axum::Router {
    axum::Router::new().route("/fileadmin/Documents/Open_data/Marches_de_detail/Option_Tempo.csv", axum::routing::get(|| async { TEMPO }))
}

#[cfg(feature = "wasm")]
#[tokio::test]
async fn an_offer_of_a_module_takes_its_prices() {
    let redirect = breezone_server::modules::wasm::redirect_for_tests;
    redirect("www.cre.fr", &format!("127.0.0.1:{}", serve(cre()).await));
    let dir = std::env::temp_dir().join(format!("breezone-cre-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut cfg = support::config(&dir);
    cfg.scan_port = 9;
    let state = breezone_server::init_state(cfg).await.unwrap();
    let base = format!("http://127.0.0.1:{}", serve(breezone_server::app(state)).await);
    let http = reqwest::Client::new();
    let admin = Client { token: token(&http, &base, "/api/setup", "admin").await, base: base.clone(), http: http.clone() };
    let home = installation(&admin).await;
    let e = format!("/api/installations/{home}/electricity");

    // The offers of the modules, the regulated tariff's among them.
    let (status, offers) = admin.call(Method::GET, "/api/electricity/offers", None).await;
    assert_eq!(status, StatusCode::OK, "{offers}");
    let tempo = offers.as_array().unwrap().iter().find(|o| o["id"] == "tempo").unwrap_or_else(|| panic!("{offers}"));
    assert_eq!((tempo["module"].clone(), tempo["dynamic"].clone(), tempo["countries"].clone()), (json!("edf"), json!(false), json!(["FR"])));

    // A power the CRE has no price for, an offer no module gives, a file out of reach: nothing is changed.
    let (status, v) = admin.call(Method::PUT, &format!("{e}/contract"), Some(json!({"country": "FR", "offer": "tempo", "power_kva": 7}))).await;
    assert_eq!(status, StatusCode::BAD_GATEWAY, "{v}");
    let (status, v) = admin.call(Method::PUT, &format!("{e}/contract"), Some(json!({"country": "FR", "offer": "zen", "power_kva": 9}))).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{v}");
    let (status, v) = admin.call(Method::PUT, &format!("{e}/contract"), Some(json!({"country": "FR", "offer": "base", "power_kva": 9}))).await;
    assert_eq!(status, StatusCode::BAD_GATEWAY, "{v}");
    let (_, v) = admin.call(Method::GET, &e, None).await;
    assert!(v["contract"].is_null());

    // A buy-back price of one's own is kept over the grids of the module.
    let (status, v) = admin.call(Method::PUT, &format!("{e}/contract"), Some(json!({"offer": "custom", "power_kva": 9}))).await;
    assert_eq!(status, StatusCode::OK, "{v}");
    let flat = json!({"subscription": 10, "export_price": 0.04, "profiles": [{"id": "n", "name": "n", "slots": [{"start": "00:00", "name": "Base", "price": 0.2}]}], "calendar": {"weekdays": ["n","n","n","n","n","n","n"]}});
    let (status, v) = admin.call(Method::PUT, &format!("{e}/prices/2025-01-01"), Some(flat)).await;
    assert_eq!(status, StatusCode::OK, "{v}");

    // A contract kept before the modules gave the offers names no module: the one that has it.
    let (status, v) = admin.call(Method::PUT, &format!("{e}/contract"), Some(json!({"country": "FR", "supplier": "EDF", "offer": "tempo", "power_kva": 9}))).await;
    assert_eq!(status, StatusCode::OK, "{v}");
    assert_eq!(v["contract"]["module"], "edf");
    let from: Vec<&str> = v["versions"].as_array().unwrap().iter().map(|x| x["valid_from"].as_str().unwrap()).collect();
    assert_eq!(from, vec!["2026-02-01", "2026-08-01"], "the grids of the module replace those of before");
    let latest = &v["versions"][1]["tariff"];
    assert_eq!(latest["subscription"].as_f64(), Some(19.78));
    assert_eq!(latest["export_price"].as_f64(), Some(0.04));
    assert_eq!(latest["profiles"][2]["slots"][1]["price"].as_f64(), Some(0.7295), "{latest}");
    assert_eq!(latest["calendar"]["day_start"], "06:00");

    // Another place of the same server has nothing of it.
    let office = installation(&admin).await;
    let (_, v) = admin.call(Method::GET, &format!("/api/installations/{office}/electricity"), None).await;
    assert!(v["contract"].is_null() && v["versions"] == json!([]), "{v}");

    let (status, _) = admin.call(Method::PUT, &format!("{e}/contract"), Some(json!({"offer": "custom", "power_kva": 6, "offpeak": [{"from": "22:15", "to": "06:00"}]}))).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "off-peak hours on the half hour");
}

#[cfg(feature = "wasm")]
/// Nord Pool: each delivery day (Central Europe), 96 quarter hours at 100 €/MWh, 40 from 12:00 to 14:00.
fn nordpool() -> axum::Router {
    use chrono::TimeZone;
    axum::Router::new().route(
        "/api/DayAheadPrices",
        axum::routing::get(|axum::extract::Query(q): axum::extract::Query<std::collections::HashMap<String, String>>| async move {
            let day = chrono::NaiveDate::parse_from_str(&q["date"], "%Y-%m-%d").unwrap();
            let start = chrono_tz::Europe::Paris.from_local_datetime(&day.and_hms_opt(0, 0, 0).unwrap()).unwrap().to_utc();
            let entries: Vec<Value> = (0..96)
                .map(|i| {
                    let at = start + chrono::Duration::minutes(15 * i);
                    let price = if (48..56).contains(&i) { 40.0 } else { 100.0 };
                    json!({"deliveryStart": at.to_rfc3339_opts(chrono::SecondsFormat::Secs, true), "deliveryEnd": (at + chrono::Duration::minutes(15)).to_rfc3339_opts(chrono::SecondsFormat::Secs, true), "entryPerArea": {q["deliveryArea"].clone(): price}})
                })
                .collect();
            axum::Json(json!({"deliveryDateCET": q["date"], "multiAreaEntries": entries}))
        }),
    )
}

#[cfg(feature = "wasm")]
#[tokio::test]
async fn an_offer_of_daily_prices_gives_a_tariff_each_day() {
    breezone_server::modules::wasm::redirect_for_tests("dataportal-api.nordpoolgroup.com", &format!("127.0.0.1:{}", serve(nordpool()).await));
    let dir = std::env::temp_dir().join(format!("breezone-spot-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut cfg = support::config(&dir);
    cfg.scan_port = 9;
    let state = breezone_server::init_state(cfg).await.unwrap();
    let base = format!("http://127.0.0.1:{}", serve(breezone_server::app(state)).await);
    let http = reqwest::Client::new();
    let admin = Client { token: token(&http, &base, "/api/setup", "admin").await, base: base.clone(), http: http.clone() };
    let home = installation(&admin).await;
    let e = format!("/api/installations/{home}/electricity");

    // Its settings are the module's: the area is needed.
    let contract = json!({"country": "BE", "module": "nordpool", "offer": "day_ahead", "currency": "EUR"});
    let (status, v) = admin.call(Method::PUT, &format!("{e}/contract"), Some(contract.clone())).await;
    assert_eq!(status, StatusCode::BAD_GATEWAY, "{v}");
    let mut contract = contract;
    contract["params"] = json!({"area": "BE", "markup": 0.02, "vat": 6});
    let (status, v) = admin.call(Method::PUT, &format!("{e}/contract"), Some(contract)).await;
    assert_eq!(status, StatusCode::OK, "{v}");
    assert_eq!(v["contract"]["params"]["area"], "BE");
    // Yesterday, today and tomorrow: a tariff each, by the quarter hour, merged where alike.
    let versions = v["versions"].as_array().unwrap();
    assert_eq!(versions.len(), 3, "{v}");
    let slots = &versions[1]["tariff"]["profiles"][0]["slots"];
    let at = |s: &Value| (s["start"].as_str().unwrap().to_string(), s["price"].as_f64().unwrap());
    // (0.1 + 0.02) × 1.06 and (0.04 + 0.02) × 1.06.
    assert_eq!(slots.as_array().unwrap().iter().map(at).collect::<Vec<_>>(), vec![("00:00".into(), 0.1272), ("12:00".into(), 0.0636), ("14:00".into(), 0.1272)], "{slots}");

    let (_, v) = admin.call(Method::GET, &format!("{e}/price"), None).await;
    assert!(v["now"]["price"].as_f64().is_some(), "{v}");

    // Another place of the same server has nothing of it.
    let office = installation(&admin).await;
    let (_, v) = admin.call(Method::GET, &format!("/api/installations/{office}/electricity"), None).await;
    assert!(v["contract"].is_null() && v["versions"] == json!([]), "{v}");
}
