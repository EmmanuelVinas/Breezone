use super::*;
use breezone_module_sdk::host::Answer;
use breezone_module_sdk::testing;
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");
const NOW: i64 = 1_800_000_000;

fn answer(v: Value) -> Answer {
    Answer { status: 200, headers: vec![], body: v.to_string().into_bytes() }
}

/// An account with a first Pilote (salon) and a Pilote Pro that measures (chambre).
fn home() -> Rc<RefCell<Vec<(String, Value)>>> {
    testing::reset();
    testing::set_now(NOW);
    testing::account("heatzy", &json!({"email": "a@b.fr", "password": "secret"}));
    testing::answer_json("POST", "https://euapi.gizwits.com/app/login", &json!({"token": "t1", "uid": "u", "expire_at": NOW + 7 * 86400}));
    testing::answer_json(
        "GET",
        "https://euapi.gizwits.com/app/bindings?limit=100&skip=0",
        &json!({"devices": [
            {"did": "d1", "dev_alias": "Salon", "product_key": PILOTE_V1, "product_name": "Heatzy", "is_online": true},
            {"did": "d2", "dev_alias": "", "product_key": "4fc968a21e7243b390e9ede6f1c6465d", "product_name": "Pilote_Pro", "is_online": true}
        ]}),
    );
    testing::answer_json("GET", "https://euapi.gizwits.com/app/devdata/d1/latest", &json!({"attr": {"mode": "经济"}}));
    testing::answer_json("GET", "https://euapi.gizwits.com/app/devdata/d2/latest", &json!({"attr": {"mode": "cft1", "timer_switch": 0, "cur_temp": 195}}));
    let sent: Rc<RefCell<Vec<(String, Value)>>> = Rc::default();
    for did in ["d1", "d2"] {
        let keep = sent.clone();
        testing::respond("POST", &format!("https://euapi.gizwits.com/app/control/{did}"), move |headers, body| {
            let token = headers.iter().find(|(k, _)| *k == "X-Gizwits-User-token").map(|(_, v)| v.to_string()).unwrap_or_default();
            keep.borrow_mut().push((token, breezone_module_sdk::serde_json::from_slice(body).unwrap()));
            answer(json!({}))
        });
    }
    Account::check().unwrap();
    sent
}

#[test]
fn the_boxes_of_the_account_are_heaters_with_their_modes() {
    home();
    let h: Heatzy = testing::open(json!({}), None);
    let d = h.describe().unwrap();
    let names: Vec<(&str, &str, &str)> = d.devices.iter().map(|x| (x.reference.as_str(), x.kind.as_str(), x.name.as_str())).collect();
    assert_eq!(names, vec![("d1", "climate.heater", "Salon"), ("d2", "climate.heater", "Pilote_Pro")]);
    let s = testing::check(&h, MANIFEST);
    assert_eq!((&s["d1"]["mode"], &s["d1"]["modes"]), (&json!("eco"), &json!(["comfort", "eco", "frost", "off"])));
    assert_eq!(s["d2"]["mode"], json!("comfort_1"));
    assert_eq!(s["d2"]["modes"], json!(["schedule", "comfort", "eco", "frost", "off", "comfort_1", "comfort_2"]));
    assert_eq!(s["d2"]["room_temp"], json!(19.5));
}

#[test]
fn orders_by_name_by_frame_and_back_to_the_schedule() {
    let sent = home();
    let h: Heatzy = testing::open(json!({}), None);
    h.read().unwrap();
    let set = |did: &str, mode: &str| h.act(did, TRAIT, "set", json!({"mode": mode}).as_object().unwrap());
    set("d1", "frost").unwrap();
    set("d2", "eco").unwrap();
    set("d2", "schedule").unwrap();
    assert!(set("d1", "schedule").is_err(), "the first Pilote has no schedule");
    assert!(set("d1", "comfort_1").is_err());
    let sent: Vec<Value> = sent.borrow().iter().map(|(_, v)| v.clone()).collect();
    assert_eq!(sent, vec![json!({"raw": [1, 1, 2]}), json!({"attrs": {"mode": "eco", "timer_switch": 0}}), json!({"attrs": {"timer_switch": 1}})]);
}

#[test]
fn an_expired_session_signs_in_again() {
    let sent = home();
    testing::account(
        "heatzy",
        &json!({"email": "a@b.fr", "password": "secret", "token": "old", "expire_at": NOW + 3600, "devices": {"d2": {"name": "Chambre", "product_key": "x"}}}),
    );
    testing::respond("POST", "https://euapi.gizwits.com/app/control/d2", {
        let keep = sent.clone();
        move |headers, body| {
            let token = headers.iter().find(|(k, _)| *k == "X-Gizwits-User-token").map(|(_, v)| v.to_string()).unwrap_or_default();
            if token == "old" {
                return Answer { status: 400, headers: vec![], body: br#"{"error_code": 9004, "error_message": "token invalid!"}"#.to_vec() };
            }
            keep.borrow_mut().push((token, breezone_module_sdk::serde_json::from_slice(body).unwrap()));
            answer(json!({}))
        }
    });
    let h: Heatzy = testing::open(json!({}), None);
    h.act("d2", TRAIT, "set", json!({"mode": "comfort"}).as_object().unwrap()).unwrap();
    assert_eq!(sent.borrow().last().unwrap().0, "t1");
}

#[test]
fn a_wrong_password_says_so() {
    testing::reset();
    testing::account("heatzy", &json!({"email": "a@b.fr", "password": "faux"}));
    testing::answer("POST", "https://euapi.gizwits.com/app/login", 400, r#"{"error_code": 9020, "error_message": "username or password wrong!"}"#);
    assert!(matches!(Account::check(), Err(Error::Invalid(m)) if m.contains("mot de passe")));
}

#[test]
fn nothing_of_another_account_is_reached() {
    let sent = home();
    let h: Heatzy = testing::open(json!({}), None);
    assert!(h.act("d9", TRAIT, "set", json!({"mode": "eco"}).as_object().unwrap()).is_err());
    assert!(testing::requests().iter().all(|r| !r.contains("d9")));
    assert!(sent.borrow().is_empty());
}
