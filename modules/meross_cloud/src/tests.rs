use super::*;
use breezone_module_sdk::host::Answer;
use breezone_module_sdk::testing;

/// What the app sends: its `params` decoded, after checking the signature of the call.
fn params_of(body: &[u8]) -> Value {
    let v: Value = breezone_module_sdk::serde_json::from_slice(body).unwrap();
    let (ts, nonce, params) = (v["timestamp"].as_i64().unwrap(), v["nonce"].as_str().unwrap(), v["params"].as_str().unwrap());
    assert_eq!(v["sign"], json!(md5_hex(&format!("{SECRET}{ts}{nonce}{params}"))), "signed as the app signs");
    breezone_module_sdk::serde_json::from_slice(&STANDARD.decode(params).unwrap()).unwrap()
}

fn answer(v: Value) -> Answer {
    Answer { status: 200, headers: vec![], body: v.to_string().into_bytes() }
}

fn cloud(expect_code: Option<&'static str>) {
    // The legacy domain sends the account to its region.
    testing::respond("POST", "iot.meross.com/v1/Auth/signIn", |_, _| answer(json!({"apiStatus": 1030, "data": {"domain": "https://iotx-eu.meross.com"}})));
    testing::respond("POST", "iotx-eu.meross.com/v1/Auth/signIn", move |_, body| {
        let p = params_of(body);
        if p["email"] != "lea@example.com" || p["password"] != json!(md5_hex("secret")) {
            return answer(json!({"apiStatus": 1004, "info": "wrong"}));
        }
        if let Some(code) = expect_code {
            match p["mfaCode"].as_str() {
                None => return answer(json!({"apiStatus": 1033})),
                Some(c) if c != code => return answer(json!({"apiStatus": 1032})),
                _ => {}
            }
        }
        answer(json!({"apiStatus": 0, "data": {"userid": "42", "email": "lea@example.com", "key": "devkey", "token": "tok", "domain": "https://iotx-eu.meross.com"}}))
    });
    testing::respond("POST", "iotx-eu.meross.com/v1/Device/devList", |headers, _| {
        let auth = headers.iter().any(|(k, v)| k.eq_ignore_ascii_case("authorization") && *v == "Basic tok");
        if !auth {
            return answer(json!({"apiStatus": 1019}));
        }
        answer(json!({"apiStatus": 0, "data": [
            {"uuid": "1912", "devName": "Lampe salon", "deviceType": "mss310", "channels": [{}]},
            {"uuid": "2010", "devName": "Multiprise", "deviceType": "mss425f", "channels": [{}, {"devName": "Télé"}, {"devName": "Box"}]}
        ]}))
    });
}

#[test]
fn the_account_keeps_the_key_and_the_names_never_the_password() {
    testing::reset();
    testing::account("meross_cloud", &json!({"email": "lea@example.com", "password": "secret"}));
    cloud(None);
    Account::check().unwrap();
    let kept = host::account("meross_cloud").unwrap();
    assert_eq!((kept["key"].clone(), kept["token"].clone(), kept["domain"].clone()), (json!("devkey"), json!("tok"), json!("https://iotx-eu.meross.com")));
    assert!(kept.get("password").is_none(), "only its hash is kept: {kept}");
    assert_eq!(kept["password_md5"], json!(md5_hex("secret")));
    assert_eq!(kept["devices"]["2010"]["channels"], json!(["", "Télé", "Box"]));
    assert_eq!(kept["devices"]["1912"]["name"], json!("Lampe salon"));
    assert_eq!(kept["shown"]["devices"], json!(["Lampe salon", "Multiprise"]));
    // Checked again later: from the hash.
    Account::check().unwrap();
    assert_eq!(host::account("meross_cloud").unwrap()["key"], json!("devkey"));
}

#[test]
fn a_wrong_password_is_the_user_s_to_fix() {
    testing::reset();
    testing::account("meross_cloud", &json!({"email": "lea@example.com", "password": "faux"}));
    cloud(None);
    assert!(matches!(Account::check(), Err(Error::Invalid(m)) if m.contains("mot de passe")));
    assert!(host::account("meross_cloud").unwrap().get("key").is_none());
}

#[test]
fn the_two_factor_code_is_asked_then_given() {
    testing::reset();
    testing::account("meross_cloud", &json!({"email": "lea@example.com", "password": "secret"}));
    cloud(Some("123456"));
    assert!(matches!(Account::check(), Err(Error::Invalid(m)) if m.contains("« Code »")));
    testing::account("meross_cloud", &json!({"email": "lea@example.com", "password": "secret", "code": "000000"}));
    assert!(matches!(Account::check(), Err(Error::Invalid(m)) if m.contains("refusé")));
    testing::account("meross_cloud", &json!({"email": "lea@example.com", "password": "secret", "code": "123456"}));
    Account::check().unwrap();
    let kept = host::account("meross_cloud").unwrap();
    assert!(kept.get("code").is_none(), "a code serves once");
    assert_eq!(kept["key"], json!("devkey"));
}

#[test]
fn a_listing_refused_still_connects_the_account() {
    testing::reset();
    testing::account("meross_cloud", &json!({"email": "lea@example.com", "password": "secret"}));
    cloud(None);
    testing::respond("POST", "iotx-eu.meross.com/v1/Device/devList", |_, _| answer(json!({"apiStatus": 1043})));
    Account::check().unwrap();
    assert_eq!(host::account("meross_cloud").unwrap()["devices"], json!({}));
}

#[test]
fn too_many_tries_is_not_the_user_s_fault() {
    testing::reset();
    testing::account("meross_cloud", &json!({"email": "lea@example.com", "password": "secret"}));
    testing::respond("POST", "iot.meross.com/v1/Auth/signIn", |_, _| answer(json!({"apiStatus": 1028})));
    assert!(matches!(Account::check(), Err(Error::Unreachable(_))));
}

#[test]
fn the_manifest_is_valid() {
    let m: Value = breezone_module_sdk::serde_json::from_str(include_str!("../manifest.json")).unwrap();
    assert_eq!(m["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(m["roles"], json!(["account"]));
}
