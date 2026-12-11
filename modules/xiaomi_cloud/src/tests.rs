use super::*;
use breezone_module_sdk::host::Answer;
use breezone_module_sdk::testing;
use breezone_module_sdk::Header;
use std::cell::RefCell;

thread_local! {
    /// The key of the last call of the API, for the bench to answer it as Xiaomi does.
    pub static KEY: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

const SSECURITY: &str = "c3NlY3VyaXR5LW9mLXRlc3Q=";

fn json_answer(v: Value) -> Answer {
    Answer { status: 200, headers: vec![], body: format!("&&&START&&&{v}").into_bytes() }
}

fn with_headers(status: u16, headers: &[(&str, &str)]) -> Answer {
    Answer { status, headers: headers.iter().map(|(n, v)| Header { name: n.to_string(), value: v.to_string() }).collect(), body: vec![] }
}

/// An answer of the API, encrypted with the key of the call.
fn api_answer(result: Value) -> Answer {
    let key = KEY.with(|k| k.borrow().clone());
    let body = STANDARD.encode(rc4(&key, json!({"code": 0, "message": "ok", "result": result}).to_string().as_bytes()));
    Answer { status: 200, headers: vec![], body: body.into_bytes() }
}

/// The `data` a call of the API sent, decrypted.
fn data_of(url: &str) -> Option<Value> {
    let q = url.split_once('?')?.1;
    let field = |name: &str| q.split('&').find_map(|p| p.strip_prefix(&format!("{name}="))).map(decode);
    let nonce = field("_nonce")?;
    let key = b64d(&signed_nonce(SSECURITY, &nonce));
    let clear = rc4(&key, &b64d(&field("data")?));
    breezone_module_sdk::serde_json::from_slice(&clear).ok()
}

fn decode(text: &str) -> String {
    let b = text.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() + 1 {
            out.push(u8::from_str_radix(&text[i + 1..i + 3], 16).unwrap());
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).unwrap()
}

fn sign_in_steps() {
    testing::respond("GET", "/pass/serviceLogin?", |headers, _| {
        let cookies = headers.iter().find(|(n, _)| *n == "Cookie").map(|(_, v)| v.to_string()).unwrap_or_default();
        assert!(cookies.contains("deviceId="), "a device id of its own: {cookies}");
        json_answer(json!({"_sign": "s1gn", "code": 70016}))
    });
    testing::respond("GET", "sts.api.io.mi.com/sts", |_, _| {
        with_headers(200, &[("Set-Cookie", "serviceToken=tok3n; Path=/; Domain=.sts.api.io.mi.com"), ("Set-Cookie", "userId=42; Path=/")])
    });
}

fn api_steps() {
    testing::respond("POST", "de.api.io.mi.com/app/v2/homeroom/gethome", |_, _| api_answer(json!({"homelist": [{"id": "1001", "name": "Maison"}]})));
    testing::respond("POST", "de.api.io.mi.com/app/v2/user/get_device_cnt", |_, _| api_answer(json!({"share": {"share_family": [{"home_id": 2002, "home_owner": 77}]}})));
    testing::respond("POST", "de.api.io.mi.com/app/v2/home/home_device_list", |_, _| {
        api_answer(json!({"device_info": [
            {"did": "123456789", "name": "Prise du salon", "model": "cuco.plug.v3", "token": "00112233445566778899aabbccddeeff", "localip": "192.168.1.20", "mac": "AA:BB:CC:00:11:22", "spec_type": "urn:miot-spec-v2:device:outlet:0000A002:cuco-v3:2"},
            {"did": "blt.3.abc", "name": "Thermomètre", "model": "miaomiaoce.sensor_ht.t2", "token": "", "localip": ""}
        ]}))
    });
}

#[test]
fn rc4_drops_its_first_bytes_and_comes_back() {
    let key = b"Key";
    let once = rc4(key, b"Plaintext");
    assert_ne!(once, b"Plaintext");
    // Without the 1024 bytes dropped, the classic vector would be BB F3 16 E8…
    assert_ne!(&once[..2], &[0xbb, 0xf3]);
    assert_eq!(rc4(key, &once), b"Plaintext");
}

#[test]
fn the_signature_is_the_one_of_the_app() {
    // sha1("POST&/v2/home/x&data={}&c2lnbmVk") in base64, from Python's hashlib.
    assert_eq!(signature("/v2/home/x", &[("data".into(), "{}".into())], "c2lnbmVk"), "AuSsel16VeIJLHBtVT22R4N5I5A=");
    assert_eq!(md5_hex(b"secret").to_uppercase(), "5EBE2294ECD0E0F08EAB7690D2A6EE69");
}

#[test]
fn the_account_keeps_the_tokens_and_the_names_never_the_password() {
    testing::reset();
    testing::account("xiaomi_cloud", &json!({"email": "lea@example.com", "password": "secret"}));
    sign_in_steps();
    testing::respond("POST", "/pass/serviceLoginAuth2?", |_, _| {
        json_answer(json!({"ssecurity": SSECURITY, "userId": 42, "location": "https://sts.api.io.mi.com/sts?d=x", "code": 0}))
    });
    api_steps();
    Account::check().unwrap();
    let asked = testing::requests();
    let auth = asked.iter().find(|r| r.contains("serviceLoginAuth2")).unwrap();
    assert!(auth.contains("hash=5EBE2294ECD0E0F08EAB7690D2A6EE69") && auth.contains("_sign=s1gn"), "{auth}");
    let shared = asked.iter().filter(|r| r.contains("home_device_list")).filter_map(|r| data_of(r)).collect::<Vec<_>>();
    assert!(shared.iter().any(|d| d["home_id"] == json!(1001) && d["home_owner"] == json!(42)), "{shared:?}");
    assert!(shared.iter().any(|d| d["home_id"] == json!(2002) && d["home_owner"] == json!(77)), "the shared home too");

    let kept = host::account("xiaomi_cloud").unwrap();
    assert!(kept.get("password").is_none(), "only its hash is kept: {kept}");
    assert_eq!(kept["password_md5"], json!("5EBE2294ECD0E0F08EAB7690D2A6EE69"));
    let plug = &kept["devices"]["123456789"];
    assert_eq!((plug["token"].clone(), plug["ip"].clone(), plug["server"].clone()), (json!("00112233445566778899aabbccddeeff"), json!("192.168.1.20"), json!("de")));
    assert_eq!(plug["spec_type"], json!("urn:miot-spec-v2:device:outlet:0000A002:cuco-v3:2"));
    assert_eq!(kept["devices"]["blt.3.abc"]["token"], Value::Null);
    assert_eq!(kept["shown"]["devices"].as_array().unwrap().len(), 2);
    // Checked again later: from the hash.
    Account::check().unwrap();
}

#[test]
fn a_wrong_password_is_the_user_s_to_fix() {
    testing::reset();
    testing::account("xiaomi_cloud", &json!({"email": "lea@example.com", "password": "faux"}));
    sign_in_steps();
    testing::respond("POST", "/pass/serviceLoginAuth2?", |_, _| json_answer(json!({"code": 70016, "desc": "wrong"})));
    assert!(matches!(Account::check(), Err(Error::Invalid(m)) if m.contains("mot de passe")));
    assert!(host::account("xiaomi_cloud").unwrap().get("devices").is_none());
}

#[test]
fn a_server_unknown_is_refused() {
    testing::reset();
    testing::account("xiaomi_cloud", &json!({"email": "lea@example.com", "password": "secret", "server": "fr"}));
    sign_in_steps();
    testing::respond("POST", "/pass/serviceLoginAuth2?", |_, _| json_answer(json!({"ssecurity": SSECURITY, "userId": 42, "location": "https://sts.api.io.mi.com/sts?d=x"})));
    assert!(matches!(Account::check(), Err(Error::Invalid(m)) if m.contains("« fr »")));
}

#[test]
fn the_code_sent_by_e_mail_is_asked_then_verified() {
    testing::reset();
    testing::account("xiaomi_cloud", &json!({"email": "lea@example.com", "password": "secret", "server": "de"}));
    sign_in_steps();
    let notification = "https://account.xiaomi.com/fe/service/identity/authStart?sid=xiaomiio&context=CTX42";
    testing::respond("POST", "/pass/serviceLoginAuth2?", move |_, _| json_answer(json!({"notificationUrl": notification, "code": 0})));
    testing::respond("GET", "identity/authStart", |_, _| with_headers(200, &[("Set-Cookie", "ick=ICK1; Path=/")]));
    testing::respond("GET", "/identity/list?", |_, _| with_headers(200, &[]));
    testing::respond("POST", "/identity/auth/sendEmailTicket?", |_, body| {
        assert!(String::from_utf8_lossy(body).contains("ick=ICK1"));
        json_answer(json!({"code": 0}))
    });
    assert!(matches!(Account::check(), Err(Error::Invalid(m)) if m.contains("« Code »")));
    assert!(testing::requests().iter().any(|r| r.contains("sendEmailTicket") && r.contains("context=CTX42")));

    testing::account("xiaomi_cloud", &json!({"email": "lea@example.com", "password": "secret", "server": "de", "code": "654321"}));
    testing::respond("POST", "/identity/auth/verifyEmail?", |_, body| {
        if !String::from_utf8_lossy(body).contains("ticket=654321") {
            return json_answer(json!({"code": 70014}));
        }
        json_answer(json!({"code": 0, "location": "https://account.xiaomi.com/identity/result/check?sid=xiaomiio&context=CTX42"}))
    });
    testing::respond("GET", "/identity/result/check?", |_, _| with_headers(302, &[("Location", "https://account.xiaomi.com/pass/serviceLoginAuth2/end?d=1")]));
    testing::respond("GET", "/pass/serviceLoginAuth2/end?", |_, _| {
        with_headers(302, &[("extension-pragma", &format!("{{\"ssecurity\":\"{SSECURITY}\",\"psecurity\":\"p\"}}")), ("Location", "https://sts.api.io.mi.com/sts?d=2")])
    });
    api_steps();
    Account::check().unwrap();
    let kept = host::account("xiaomi_cloud").unwrap();
    assert!(kept.get("code").is_none(), "the code is not kept");
    assert_eq!(kept["devices"]["123456789"]["name"], json!("Prise du salon"));
    assert!(!testing::requests().iter().any(|r| r.contains("us.api.io.mi.com")), "only the server chosen");

    // A wrong code: said so.
    testing::account("xiaomi_cloud", &json!({"email": "lea@example.com", "password": "secret", "server": "de", "code": "000000"}));
    assert!(matches!(Account::check(), Err(Error::Invalid(m)) if m.contains("refusé")));
}

#[test]
fn no_server_that_answers_is_not_the_user_s_fault() {
    testing::reset();
    testing::account("xiaomi_cloud", &json!({"email": "lea@example.com", "password": "secret"}));
    sign_in_steps();
    testing::respond("POST", "/pass/serviceLoginAuth2?", |_, _| json_answer(json!({"ssecurity": SSECURITY, "userId": 42, "location": "https://sts.api.io.mi.com/sts?d=x"})));
    assert!(matches!(Account::check(), Err(Error::Unreachable(_))));
}

#[test]
fn the_manifest_is_valid() {
    let m: Value = breezone_module_sdk::serde_json::from_str(include_str!("../manifest.json")).unwrap();
    assert_eq!(m["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(m["roles"], json!(["account"]));
}
