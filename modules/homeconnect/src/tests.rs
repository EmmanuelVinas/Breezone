use super::*;
use breezone_module_sdk::host::Answer;
use breezone_module_sdk::testing;

const WASHER: &str = "BOSCH-WAT28400FF-68A40E000001";
const OVEN: &str = "SIEMENS-HB676G0S1-68A40E000002";

fn ok(body: Value) -> Answer {
    Answer { status: 200, headers: vec![], body: body.to_string().into_bytes() }
}

/// The account's appliances: a washing machine running and an oven off.
fn cloud() {
    testing::access_token("tok");
    testing::answer_json(
        "GET",
        "/api/homeappliances",
        &json!({"data": {"homeappliances": [
            {"haId": WASHER, "name": "Lave-linge", "type": "Washer", "brand": "Bosch", "connected": true},
            {"haId": OVEN, "name": "Four", "type": "Oven", "brand": "Siemens", "connected": true}
        ]}}),
    );
    testing::answer_json(
        "GET",
        &format!("{WASHER}/status"),
        &json!({"data": {"status": [
            {"key": OPERATION, "value": "BSH.Common.EnumType.OperationState.Run"},
            {"key": DOOR, "value": "BSH.Common.EnumType.DoorState.Locked"},
            {"key": REMOTE_START, "value": true}
        ]}}),
    );
    testing::answer_json("GET", &format!("{WASHER}/settings"), &json!({"data": {"settings": [{"key": POWER, "value": "BSH.Common.EnumType.PowerState.On"}]}}));
    testing::answer_json(
        "GET",
        &format!("{WASHER}/programs/active"),
        &json!({"data": {"key": "LaundryCare.Washer.Program.Cotton", "options": [{"key": REMAINING, "value": 5400, "unit": "seconds"}]}}),
    );
    testing::answer_json(
        "GET",
        &format!("{WASHER}/programs/available"),
        &json!({"data": {"programs": [{"key": "LaundryCare.Washer.Program.Cotton", "name": "Coton"}, {"key": "LaundryCare.Washer.Program.EasyCare", "name": "Synthétiques"}]}}),
    );
    testing::answer_json(
        "GET",
        &format!("{OVEN}/status"),
        &json!({"data": {"status": [{"key": OPERATION, "value": "BSH.Common.EnumType.OperationState.Inactive"}, {"key": DOOR, "value": "BSH.Common.EnumType.DoorState.Closed"}, {"key": CAVITY, "value": 21.0}]}}),
    );
    testing::answer_json("GET", &format!("{OVEN}/settings"), &json!({"data": {"settings": [{"key": POWER, "value": "BSH.Common.EnumType.PowerState.Standby"}]}}));
    testing::answer_json("GET", &format!("{OVEN}/programs/available"), &json!({"data": {"programs": []}}));
}

fn state<'a>(read: &'a [(String, State)], reference: &str) -> &'a State {
    &read.iter().find(|(r, _)| r == reference).unwrap_or_else(|| panic!("{reference} in {read:?}")).1
}

fn params(v: Value) -> State {
    breezone_module_sdk::serde_json::from_value(v).unwrap()
}

/// Bytes of the stream in HTTP chunks.
fn chunked(text: &str) -> Vec<u8> {
    format!("{:x}\r\n{text}\r\n", text.len()).into_bytes()
}

#[test]
fn the_code_of_an_authorisation_is_read_from_its_address() {
    assert_eq!(code_of("https://localhost/breezone?code=abc%3D&state=x").as_deref(), Some("abc="));
    assert_eq!(code_of("  abc123 ").as_deref(), Some("abc123"));
    assert!(code_of("").is_none());
    let url = authorize_url("ID 1");
    assert!(url.contains("client_id=ID%201") && url.contains("scope=IdentifyAppliance%20Monitor%20Settings%20Control"), "{url}");
}

#[test]
fn the_account_trades_the_code_once_for_a_refresh_token() {
    testing::reset();
    cloud();
    testing::account("homeconnect", &json!({"client_id": "cid", "client_secret": "sec"}));
    assert!(matches!(Account::check(), Err(Error::Invalid(m)) if m.contains("/security/oauth/authorize?") && m.contains("« Code »")));

    testing::respond("POST", "/security/oauth/token", |_, body| {
        let form = String::from_utf8_lossy(body).to_string();
        if !form.contains("code=good") || !form.contains("client_secret=sec") || !form.contains("grant_type=authorization_code") {
            return Answer { status: 400, headers: vec![], body: br#"{"error":"invalid_grant","error_description":"expired"}"#.to_vec() };
        }
        ok(json!({"access_token": "at", "refresh_token": "rt", "expires_in": 86400}))
    });
    testing::account("homeconnect", &json!({"client_id": "cid", "client_secret": "sec", "code": "https://localhost/breezone?code=bad"}));
    assert!(matches!(Account::check(), Err(Error::Invalid(m)) if m.contains("expired")));
    testing::account("homeconnect", &json!({"client_id": "cid", "client_secret": "sec", "code": "https://localhost/breezone?code=good&state=1"}));
    Account::check().unwrap();
    let kept = host::account("homeconnect").unwrap();
    assert_eq!((kept["refresh_token"].clone(), kept["access_token"].clone()), (json!("rt"), json!("at")));
    assert!(kept.get("code").is_none(), "the code served once");
    assert_eq!(kept["shown"]["devices"], json!(["Lave-linge", "Four"]));
    // Checked again later: with the refresh token, no code.
    Account::check().unwrap();
}

#[test]
fn the_appliances_and_their_state() {
    testing::reset();
    cloud();
    let h = HomeConnect::open(json!({}), None).unwrap();
    let d = h.describe().unwrap();
    let refs: Vec<&str> = d.devices.iter().map(|d| d.reference.as_str()).collect();
    assert!(refs.contains(&WASHER) && refs.contains(&format!("{WASHER}/program").as_str()) && refs.contains(&format!("{OVEN}/temperature").as_str()), "{refs:?}");
    assert!(!refs.contains(&format!("{OVEN}/program").as_str()), "no program to start from Breezone: no select");
    let names: Vec<&str> = d.devices.iter().map(|d| d.name.as_str()).collect();
    assert!(names.contains(&"Lave-linge – porte") && names.contains(&"Four – marche"), "{names:?}");

    let r = h.read().unwrap();
    let w = state(&r, WASHER);
    assert_eq!((w["text"].clone(), w["value"].clone(), w["unit"].clone()), (json!("En cours"), json!(90.0), json!("min")));
    assert_eq!(state(&r, &format!("{WASHER}/door"))["open"], json!(false), "locked is closed");
    assert_eq!(state(&r, &format!("{WASHER}/program"))["value"], json!("Coton"));
    assert_eq!(state(&r, &format!("{WASHER}/program"))["options"], json!(["Coton", "Synthétiques"]));
    assert_eq!(state(&r, &format!("{OVEN}/power"))["on"], json!(false));
    assert_eq!(state(&r, &format!("{OVEN}/temperature"))["value"], json!(21.0));
    assert!(testing::subscribed().contains(&"tls://api.home-connect.com:443".to_string()), "the stream of events is opened");
    let sent = String::from_utf8(testing::sent()[0].1.clone()).unwrap();
    assert!(sent.starts_with("GET /api/homeappliances/events HTTP/1.1") && sent.contains("Authorization: Bearer tok"), "{sent}");

    // Read again: from what is known, without calls (1000 a day).
    let before = testing::requests().len();
    h.read().unwrap();
    assert_eq!(testing::requests().len(), before);
}

#[test]
fn the_stream_follows_the_appliances_and_says_when_a_program_ends() {
    testing::reset();
    cloud();
    let h = HomeConnect::open(json!({}), None).unwrap();
    h.read().unwrap();
    let sub = h.stream.borrow().as_ref().unwrap().0;
    h.on_message(sub, b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nTransfer-Encoding: chunked\r\n\r\n").unwrap();
    // An event cut across two chunks, and across two reads.
    let event = format!(
        "event: STATUS\ndata: {{\"items\":[{{\"key\":\"{DOOR}\",\"value\":\"BSH.Common.EnumType.DoorState.Open\"}},{{\"key\":\"{OPERATION}\",\"value\":\"BSH.Common.EnumType.OperationState.Finished\"}}]}}\nid: {WASHER}\n\n"
    );
    let (a, b) = event.split_at(30);
    let mut bytes = chunked(a);
    bytes.extend(chunked(b));
    let (first, second) = bytes.split_at(20);
    h.on_message(sub, first).unwrap();
    h.on_message(sub, second).unwrap();
    h.on_message(
        sub,
        &chunked(&format!("event: EVENT\ndata: {{\"items\":[{{\"key\":\"{FINISHED}\",\"value\":\"BSH.Common.EnumType.EventPresentState.Present\"}}]}}\nid: {WASHER}\n\n")),
    )
    .unwrap();
    h.on_message(sub, &chunked("event: KEEP-ALIVE\ndata: \n\n")).unwrap();
    h.on_message(sub, &chunked(&format!("event: DISCONNECTED\ndata: \nid: {OVEN}\n\n"))).unwrap();
    let r = h.read().unwrap();
    assert_eq!(state(&r, WASHER)["text"], json!("Terminé"));
    assert!(state(&r, WASHER).get("value").is_none(), "no time left once finished");
    assert_eq!(state(&r, &format!("{WASHER}/door"))["open"], json!(true));
    assert_eq!(state(&r, OVEN)["text"], json!("Déconnecté"));
    assert_eq!(testing::presses(), vec![(format!("{WASHER}/finished"), 1, "single".to_string())]);
    assert!(testing::changed_count() >= 3);
}

#[test]
fn a_refused_or_silent_stream_is_opened_again() {
    testing::reset();
    cloud();
    testing::set_now(1_000_000);
    let h = HomeConnect::open(json!({}), None).unwrap();
    h.read().unwrap();
    let sub = h.stream.borrow().as_ref().unwrap().0;
    h.on_message(sub, b"HTTP/1.1 401 Unauthorized\r\n\r\n").unwrap();
    assert!(h.stream.borrow().is_none());
    h.read().unwrap();
    assert_eq!(testing::subscribed().len(), 2, "opened again at the next read");
    let calls = testing::requests().len();
    testing::set_now(1_000_000 + STREAM_SILENT_S + 1);
    h.read().unwrap();
    assert_eq!(testing::subscribed().len(), 3, "silent too long: opened again");
    assert!(testing::requests().len() > calls, "and the appliances read again, as nothing was heard meanwhile");
}

#[test]
fn a_program_started_and_stopped_and_the_power() {
    testing::reset();
    cloud();
    testing::answer("PUT", &format!("{WASHER}/programs/active"), 204, "");
    testing::answer("DELETE", &format!("{WASHER}/programs/active"), 204, "");
    testing::answer("PUT", &format!("{OVEN}/settings/{POWER}"), 204, "");
    let h = HomeConnect::open(json!({}), None).unwrap();
    h.read().unwrap();
    h.act(&format!("{WASHER}/program"), "generic.select", "set", &params(json!({"value": "Synthétiques"}))).unwrap();
    assert_eq!(state(&h.read().unwrap(), &format!("{WASHER}/program"))["value"], json!("Synthétiques"));
    h.act(&format!("{WASHER}/stop"), "generic.button", "press", &State::new()).unwrap();
    h.act(&format!("{OVEN}/power"), "generic.switch", "set", &params(json!({"on": false}))).unwrap();
    assert_eq!(state(&h.read().unwrap(), &format!("{OVEN}/power"))["on"], json!(false));
    let asked = testing::requests();
    assert!(asked.iter().any(|r| r.starts_with("PUT ") && r.contains("/programs/active")));
    assert!(asked.iter().any(|r| r.starts_with("DELETE ") && r.contains("/programs/active")));
    assert!(matches!(h.act(&format!("{WASHER}/program"), "generic.select", "set", &params(json!({"value": "Laine"}))), Err(Error::Invalid(_))));

    // Remote start off on the appliance: said so before asking.
    let sub = h.stream.borrow().as_ref().unwrap().0;
    h.on_message(sub, b"HTTP/1.1 200 OK\r\n\r\n").unwrap();
    h.on_message(sub, format!("event: STATUS\ndata: {{\"items\":[{{\"key\":\"{REMOTE_START}\",\"value\":false}}]}}\nid: {WASHER}\n\n").as_bytes()).unwrap();
    assert!(
        matches!(h.act(&format!("{WASHER}/program"), "generic.select", "set", &params(json!({"value": "Coton"}))), Err(Error::Invalid(m)) if m.contains("démarrage à distance"))
    );
}

#[test]
fn too_many_calls_is_not_the_user_s_fault() {
    testing::reset();
    testing::access_token("tok");
    testing::answer("GET", "/api/homeappliances", 429, r#"{"error":{"key":"429","description":"rate limit"}}"#);
    let h = HomeConnect::open(json!({}), None).unwrap();
    assert!(matches!(h.describe(), Err(Error::Unreachable(m)) if m.contains("1000")));
}

/// Two homes (two installations), each with its Home Connect account: each source lists and reads
/// the appliances of its own account only, with its own access; no access in the diagnostic.
#[test]
fn nothing_leaks_between_two_installations() {
    testing::reset();
    cloud();
    let mine = HomeConnect::open(json!({}), None).unwrap();
    mine.read().unwrap();

    testing::reset();
    testing::access_token("other-token");
    testing::respond("GET", "/api/homeappliances", |headers, _| {
        assert!(headers.iter().any(|(k, v)| *k == "Authorization" && *v == "Bearer other-token"), "its own access");
        ok(json!({"data": {"homeappliances": [{"haId": "NEFF-1", "name": "Lave-vaisselle", "type": "Dishwasher", "connected": false}]}}))
    });
    let theirs = HomeConnect::open(json!({}), None).unwrap();
    let d = theirs.describe().unwrap();
    assert!(d.devices.iter().all(|x| x.reference.starts_with("NEFF-1")), "{:?}", d.devices);
    assert!(theirs.read().unwrap().iter().all(|(r, _)| !r.contains(WASHER) && !r.contains(OVEN)));
    // An appliance of the other account is not driven from this one.
    assert!(theirs.act(&format!("{WASHER}/stop"), "generic.button", "press", &State::new()).is_err());
    let diag = theirs.diagnostic().unwrap().to_string();
    assert!(!diag.contains("other-token") && !diag.contains("tok\""), "{diag}");
    // Mine kept its own.
    assert!(mine.diagnostic().unwrap().to_string().contains("Washer"));
}

#[test]
fn the_manifest_is_valid() {
    let m: Value = breezone_module_sdk::serde_json::from_str(include_str!("../manifest.json")).unwrap();
    assert_eq!(m["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(m["roles"], json!(["account", "driver"]));
    assert_eq!(m["oauth"]["token_url"], json!(TOKEN_URL));
}
