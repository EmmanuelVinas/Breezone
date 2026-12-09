//! The Samsung module on the testing bench, against a TV played by the bench (REST, UPnP and the
//! remote's socket).

use super::*;
use breezone_module_sdk::host::Answer;
use breezone_module_sdk::testing;
use std::cell::RefCell;
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");

fn params(v: Value) -> State {
    v.as_object().unwrap().clone()
}

fn xml(body: &str) -> Answer {
    Answer { status: 200, headers: vec![], body: format!("<s:Envelope><s:Body>{body}</s:Body></s:Envelope>").into_bytes() }
}

/// A TV at `host_`, on (UPnP answers) or in standby. Returns what UPnP was asked to do.
fn tv(host_: &'static str, mac: &str, on: bool) -> Rc<RefCell<Vec<String>>> {
    testing::answer_json(
        "GET",
        &format!("{host_}:8001/api/v2/"),
        &json!({"device": {"type": "Samsung SmartTV", "OS": "Tizen", "modelName": "UE65NU7405", "name": "[TV] Samsung 7 Series (65)", "wifiMac": mac, "firmwareVersion": "Unknown"}}),
    );
    testing::answer_json("GET", &format!("{host_}:8001/api/v2/applications/111299001912"), &json!({"id": "111299001912", "name": "YouTube", "running": true, "visible": true}));
    testing::answer_json("GET", &format!("{host_}:8001/api/v2/applications/3201907018807"), &json!({"running": false}));
    testing::answer_json("GET", &format!("{host_}:8001/api/v2/applications/3201512006785"), &json!({"running": false}));
    testing::answer_json("POST", &format!("{host_}:8001/api/v2/applications/"), &json!({}));
    let upnp = Rc::new(RefCell::new(vec![]));
    let seen = upnp.clone();
    // The volume the TV has: applied after the second reading, as a real TV takes a moment.
    let volume = Rc::new(std::cell::Cell::new((17_i64, 17_i64, 0_u32)));
    testing::respond("POST", &format!("{host_}:9197/upnp/control/RenderingControl1"), move |headers, body| {
        if !on {
            return Answer { status: 503, headers: vec![], body: vec![] };
        }
        let action = headers.iter().find(|(n, _)| *n == "SOAPAction").map(|(_, v)| v.rsplit('#').next().unwrap_or_default().trim_matches('"').to_string()).unwrap_or_default();
        seen.borrow_mut().push(format!("{action} {}", String::from_utf8_lossy(body).split("</Channel>").nth(1).unwrap_or_default().split("</u:").next().unwrap_or_default()));
        match action.as_str() {
            "GetVolume" => {
                let (shown, wanted, reads) = volume.get();
                let shown = if reads >= 1 { wanted } else { shown };
                volume.set((shown, wanted, reads + 1));
                xml(&format!("<u:GetVolumeResponse><CurrentVolume>{shown}</CurrentVolume></u:GetVolumeResponse>"))
            }
            "SetVolume" => {
                let wanted = String::from_utf8_lossy(body).split("<DesiredVolume>").nth(1).and_then(|r| r.split('<').next()?.parse().ok()).unwrap_or(0);
                volume.set((volume.get().0, wanted, 0));
                xml("")
            }
            "GetMute" => xml("<u:GetMuteResponse><CurrentMute>0</CurrentMute></u:GetMuteResponse>"),
            _ => xml(""),
        }
    });
    upnp
}

/// The remote's socket: answers the list of apps.
fn remote() {
    testing::answer_sent(move |_, data| {
        let m: Value = breezone_module_sdk::serde_json::from_slice(data).unwrap_or_default();
        if m["params"]["event"] == "ed.installedApp.get" {
            let apps = json!({"event": "ed.installedApp.get", "from": "host", "data": {"data": [
                {"appId": "3201907018807", "name": "Netflix", "app_type": 2},
                {"appId": "111299001912", "name": "YouTube", "app_type": 2},
                {"appId": "3201512006785", "name": "Prime Video", "app_type": 2}
            ]}});
            return vec![apps.to_string().into_bytes()];
        }
        vec![]
    });
}

/// What the remote's socket is told when it opens (the bench cannot see the URL).
fn connect(subscription: u32, token: &str) {
    testing::incoming(subscription, json!({"event": "ms.channel.connect", "data": {"token": token, "clients": []}}).to_string());
}

fn keys() -> Vec<String> {
    testing::sent()
        .iter()
        .filter_map(|(_, d)| breezone_module_sdk::serde_json::from_slice::<Value>(d).ok())
        .filter(|m| m["method"] == "ms.remote.control")
        .map(|m| m["params"]["DataOfCmd"].as_str().unwrap_or_default().to_string())
        .collect()
}

fn source(host_: &str, token: &str) -> SamsungTv {
    testing::open(json!({"host": host_, "device_id": "64:1c:ae:41:6a:fc"}), Some(json!(token)))
}

#[test]
fn a_tv_shows_its_volume_app_and_lists() {
    testing::reset();
    tv("192.168.1.61", "64:1C:AE:41:6A:FC", true);
    remote();
    connect(1, "tok-1");
    let t = source("192.168.1.61", "tok-1");
    let states = testing::check(&t, MANIFEST);
    let d = t.describe().unwrap();
    assert_eq!((d.model.as_str(), d.identity.as_deref(), d.firmware.as_deref()), ("Samsung UE65NU7405", Some("64:1c:ae:41:6a:fc"), None));
    assert_eq!(d.devices[0].name, "Téléviseur Samsung 7 Series (65)");
    let s = &states["tv"];
    assert_eq!((s["on"].clone(), s["volume"].clone(), s["muted"].clone()), (json!(true), json!(17), json!(false)));
    assert_eq!(s["apps"], json!(["Netflix", "YouTube", "Prime Video"]));
    assert_eq!(s["app"], "YouTube");
    assert_eq!(s["inputs"], json!(["TV", "HDMI 1", "HDMI 2", "HDMI 3", "HDMI 4"]));
    // The list asked once in ten minutes; the app seen running asked first.
    t.read().unwrap();
    let lists = testing::sent().iter().filter(|(_, d)| String::from_utf8_lossy(d).contains("ed.installedApp.get")).count();
    assert_eq!(lists, 1);
}

#[test]
fn in_standby_the_rest_api_still_answers_but_not_upnp() {
    testing::reset();
    tv("192.168.1.61", "64:1C:AE:41:6A:FC", false);
    let t = source("192.168.1.61", "tok-1");
    assert_eq!(t.read().unwrap()[0].1, params(json!({"on": false})));
    assert!(t.describe().is_ok(), "still described in standby");
    // Nothing on the remote while it sleeps.
    assert!(testing::sent().is_empty());
}

#[test]
fn it_is_driven_like_a_remote() {
    testing::reset();
    let upnp = tv("192.168.1.61", "64:1C:AE:41:6A:FC", true);
    remote();
    connect(1, "tok-1");
    let t = source("192.168.1.61", "tok-1");
    t.act("tv", "media.tv", "set", &params(json!({"volume": 30, "muted": true}))).unwrap();
    assert!(upnp.borrow().iter().any(|a| a == "SetVolume <DesiredVolume>30</DesiredVolume>"));
    // Read back until the TV shows it, so the reading after the action is not the former one.
    assert!(testing::waited_ms() > 0);
    assert_eq!(t.read().unwrap()[0].1["volume"], json!(30));
    assert!(upnp.borrow().iter().any(|a| a == "SetMute <DesiredMute>1</DesiredMute>"));
    for key in ["ok", "back", "volume_up", "play_pause", "play_pause"] {
        t.act("tv", "media.tv", "key", &params(json!({"key": key}))).unwrap();
    }
    t.act("tv", "media.tv", "select_input", &params(json!({"input": "HDMI 2"}))).unwrap();
    assert_eq!(keys(), vec!["KEY_ENTER", "KEY_RETURN", "KEY_VOLUP", "KEY_PAUSE", "KEY_PLAY", "KEY_HDMI2"]);
    t.act("tv", "media.tv", "launch_app", &params(json!({"app": "Netflix"}))).unwrap();
    assert!(testing::requests().iter().any(|r| r == "POST http://192.168.1.61:8001/api/v2/applications/3201907018807"));
    assert!(t.act("tv", "media.tv", "launch_app", &params(json!({"app": "Inconnue"}))).is_err());
    assert!(t.act("tv", "media.tv", "select_input", &params(json!({"input": "HDMI 9"}))).is_err());
    assert!(t.act("tv", "media.tv", "key", &params(json!({"key": "eject"}))).is_err());
    // Already on: no KEY_POWER; off: KEY_POWER once.
    t.act("tv", "media.tv", "set", &params(json!({"on": true}))).unwrap();
    assert!(!keys().contains(&"KEY_POWER".to_string()));
    connect(2, "tok-1");
    t.act("tv", "media.tv", "set", &params(json!({"on": false}))).unwrap();
    assert_eq!(keys().iter().filter(|k| *k == "KEY_POWER").count(), 1);
    // On a socket of its own; then off at once, and no key turns it on again by mistake.
    let power_on = testing::sent().iter().find(|(_, d)| String::from_utf8_lossy(d).contains("KEY_POWER")).map(|(s, _)| *s);
    assert_eq!(power_on, Some(2));
    assert_eq!(t.read().unwrap()[0].1, params(json!({"on": false})));
    assert!(t.act("tv", "media.tv", "key", &params(json!({"key": "ok"}))).is_err());
    t.act("tv", "media.tv", "set", &params(json!({"on": false}))).unwrap();
    assert_eq!(keys().iter().filter(|k| *k == "KEY_POWER").count(), 1, "already off: nothing sent");
}

#[test]
fn a_forgotten_token_and_a_refusal_say_so() {
    testing::reset();
    tv("192.168.1.61", "64:1C:AE:41:6A:FC", true);
    // The TV shows its prompt again: nothing comes before the time runs out.
    let t = source("192.168.1.61", "tok-1");
    assert!(matches!(t.act("tv", "media.tv", "key", &params(json!({"key": "ok"}))), Err(Error::Invalid(m)) if m.contains("no longer knows")));
    testing::reset();
    tv("192.168.1.61", "64:1C:AE:41:6A:FC", true);
    testing::incoming(1, json!({"event": "ms.channel.unauthorized"}).to_string());
    let t = source("192.168.1.61", "tok-1");
    assert!(matches!(t.act("tv", "media.tv", "key", &params(json!({"key": "ok"}))), Err(Error::Invalid(m)) if m.contains("refused")));
    assert!(SamsungTv::open(json!({"host": "192.168.1.61"}), None).is_err());
    assert!(SamsungTv::open(json!({"host": "evil/x"}), Some(json!("t"))).is_err());
}

#[test]
fn pairing_waits_for_the_user_on_the_tv() {
    testing::reset();
    tv("192.168.1.61", "64:1C:AE:41:6A:FC", true);
    connect(1, "tok-9");
    match SamsungTv::pair("link", json!({"host": "192.168.1.61", "lang": "fr"})) {
        Ok(Paired::Done(s)) => {
            assert_eq!((s.secret.as_str(), s.name.as_str()), ("tok-9", "Samsung UE65NU7405"));
            assert_eq!(breezone_module_sdk::serde_json::from_str::<Value>(&s.config).unwrap(), json!({"host": "192.168.1.61", "device_id": "64:1c:ae:41:6a:fc"}));
        }
        _ => panic!("not paired"),
    }
    testing::reset();
    tv("192.168.1.61", "64:1C:AE:41:6A:FC", true);
    assert!(matches!(SamsungTv::pair("link", json!({"host": "192.168.1.61", "lang": "en"})), Ok(Paired::Waiting(m)) if m.contains("Allow")));
    assert!(SamsungTv::pair("start", json!({"host": "192.168.1.61"})).is_err());
    // Found by the scan, with its MAC as what tells it apart.
    let f = SamsungTv::identify("192.168.1.61", None).unwrap();
    assert_eq!((f.model.as_str(), f.device_id.as_deref(), f.unsupported), ("Samsung UE65NU7405", Some("64:1c:ae:41:6a:fc"), false));
}

#[test]
fn nothing_of_another_installation_shows() {
    testing::reset();
    // Two TVs, one per installation, each with its own token.
    tv("192.168.1.61", "64:1C:AE:41:6A:FC", true);
    tv("10.0.0.61", "AA:BB:CC:00:11:22", true);
    let mine = source("192.168.1.61", "tok-mine");
    // A source kept for one TV refuses another one answering at its address.
    let elsewhere: SamsungTv = testing::open(json!({"host": "10.0.0.61", "device_id": "64:1c:ae:41:6a:fc"}), Some(json!("tok-mine")));
    assert!(matches!(elsewhere.describe(), Err(Error::Invalid(m)) if m.contains("another TV")));
    assert!(mine.describe().is_ok());
    // Only the address of the source is ever asked.
    mine.read().unwrap();
    assert!(testing::requests().iter().filter(|r| r.contains("10.0.0.61")).all(|r| r.ends_with("10.0.0.61:8001/api/v2/")));
    assert!(testing::requests().iter().any(|r| r.contains("192.168.1.61:9197")));
    assert!(!testing::requests().iter().any(|r| r.contains("10.0.0.61:9197")));
    // The token goes only in the URL of its own TV.
    assert_eq!(remote_url("192.168.1.61", Some("tok-mine")), "wss://192.168.1.61:8002/api/v2/channels/samsung.remote.control?name=QnJlZXpvbmU%3D&token=tok-mine");
    assert!(!remote_url("192.168.1.61", Some("x&host=10.0.0.61")).contains("10.0.0.61"));
}

#[test]
fn a_token_of_digits_is_kept_as_it_is() {
    // The secret « 12345678 » is read back as a JSON number.
    let t = SamsungTv::open(json!({"host": "192.168.1.61"}), Some(json!(12345678))).unwrap();
    assert_eq!(t.token, "12345678");
    assert!(remote_url(&t.host, Some(&t.token)).ends_with("&token=12345678"));
}

#[test]
fn in_standby_it_is_woken_on_its_mac() {
    testing::reset();
    tv("192.168.1.61", "64:1C:AE:41:6A:FC", false);
    let t = source("192.168.1.61", "tok-1");
    t.act("tv", "media.tv", "set", &params(json!({"on": true}))).unwrap();
    // No remote socket: the broadcast, to the whole network and to the TV's own (out of Docker).
    assert_eq!(testing::subscribed(), vec!["udp://255.255.255.255:9".to_string(), "udp://192.168.1.255:9".to_string()]);
    assert!(testing::sent().iter().all(|(_, d)| *d == host::magic_packet("64:1c:ae:41:6a:fc").unwrap()));
    // Already off: turning it off sends nothing.
    t.act("tv", "media.tv", "set", &params(json!({"on": false}))).unwrap();
    assert_eq!(testing::sent().len(), 2);
    // Without its MAC (an old source), it says so.
    let old: SamsungTv = testing::open(json!({"host": "192.168.1.61"}), Some(json!("tok-1")));
    assert!(matches!(old.act("tv", "media.tv", "set", &params(json!({"on": true}))), Err(Error::Unsupported(m)) if m.contains("MAC")));
}
