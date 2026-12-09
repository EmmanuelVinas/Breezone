//! The webOS module on the testing bench, against a TV played by `answer_sent`.

use super::*;
use breezone_module_sdk::testing;

const MANIFEST: &str = include_str!("../manifest.json");

fn params(v: Value) -> State {
    v.as_object().unwrap().clone()
}

/// A TV that knows the key `key`, and answers each request by its uri.
fn tv(key: &'static str, power: &'static str) {
    testing::answer_sent(move |_, data| {
        let Ok(m) = breezone_module_sdk::serde_json::from_slice::<Value>(data) else { return vec![] };
        let reply = |v: Value| vec![v.to_string().into_bytes()];
        if m["type"] == "register" {
            return match m["payload"]["client-key"].as_str() {
                Some(k) if k == key => reply(json!({"type": "registered", "id": "register_0", "payload": {"client-key": key}})),
                Some(_) => reply(json!({"type": "response", "id": "register_0", "payload": {"pairingType": "PROMPT", "returnValue": true}})),
                // No key: the prompt, then the user accepts.
                None => vec![
                    json!({"type": "response", "id": "register_0", "payload": {"pairingType": "PROMPT", "returnValue": true}}).to_string().into_bytes(),
                    json!({"type": "registered", "id": "register_0", "payload": {"client-key": key}}).to_string().into_bytes(),
                ],
            };
        }
        let uri = m["uri"].as_str().unwrap_or_default().trim_start_matches("ssap://");
        let payload = match uri {
            "com.webos.service.tvpower/power/getPowerState" => json!({"state": power}),
            "audio/getVolume" => json!({"volumeStatus": {"volume": 14, "muteStatus": false}}),
            "com.webos.applicationManager/listLaunchPoints" => {
                json!({"launchPoints": [{"id": "netflix", "title": "Netflix"}, {"id": "youtube.leanback.v4", "title": "YouTube"}, {"id": "com.webos.app.livetv", "title": "Live TV"}]})
            }
            "tv/getExternalInputList" => {
                json!({"devices": [{"id": "HDMI_1", "label": "HDMI 1", "appId": "com.webos.app.hdmi1"}, {"id": "HDMI_2", "label": "PlayStation", "appId": "com.webos.app.hdmi2"}]})
            }
            "com.webos.applicationManager/getForegroundAppInfo" => json!({"appId": "netflix"}),
            "system/getSystemInfo" => json!({"modelName": "OLED55C3"}),
            "com.webos.service.update/getCurrentSWInformation" => json!({"device_id": "A8:23:FE:01:02:03", "major_ver": "23", "minor_ver": "20"}),
            "com.webos.service.connectionmanager/getinfo" => {
                json!({"wiredInfo": {"macAddress": "A8:23:FE:00:00:01", "state": "disconnected"}, "wifiInfo": {"macAddress": "A8:23:FE:00:00:02", "state": "connected"}})
            }
            "com.webos.service.networkinput/getPointerInputSocket" => json!({"socketPath": "ws://192.168.1.70:3000/resources/abc/netinput.pointer.sock"}),
            "tv/switchInput" | "com.webos.applicationManager/launch" | "audio/setVolume" | "audio/setMute" | "system/turnOff" | "media.controls/pause" => json!({}),
            _ => return reply(json!({"type": "error", "id": m["id"], "error": "404 no such service"})),
        };
        let mut payload = payload;
        payload["returnValue"] = json!(true);
        reply(json!({"type": "response", "id": m["id"], "payload": payload}))
    });
}

fn source(host: &str, key: &str) -> WebOs {
    testing::open(json!({"host": host}), Some(json!(key)))
}

fn sent_json() -> Vec<(u32, Value)> {
    testing::sent().into_iter().filter_map(|(s, d)| Some((s, breezone_module_sdk::serde_json::from_slice::<Value>(&d).ok()?))).collect()
}

#[test]
fn a_tv_shows_its_app_volume_and_lists() {
    testing::reset();
    tv("key-1", "Active");
    let t = source("192.168.1.70", "key-1");
    let states = testing::check(&t, MANIFEST);
    let d = t.describe().unwrap();
    assert_eq!((d.model.as_str(), d.identity.as_deref(), d.firmware.as_deref()), ("LG OLED55C3", Some("a8:23:fe:01:02:03"), Some("23.20")));
    assert_eq!((d.devices[0].reference.as_str(), d.devices[0].kind.as_str()), ("tv", "media.tv"));
    let s = &states["tv"];
    assert_eq!((s["on"].clone(), s["volume"].clone(), s["muted"].clone(), s["app"].clone()), (json!(true), json!(14), json!(false), json!("Netflix")));
    assert_eq!(s["inputs"], json!(["HDMI 1", "PlayStation"]));
    assert_eq!(s["apps"], json!(["Netflix", "YouTube", "Live TV"]));
    // Registered once, with its key; the lists asked once in ten minutes.
    let registers = sent_json().into_iter().filter(|(_, m)| m["type"] == "register").collect::<Vec<_>>();
    assert_eq!(registers.len(), 1);
    assert_eq!(registers[0].1["payload"]["client-key"], "key-1");
    assert_eq!(registers[0].1["payload"]["manifest"]["signed"]["appId"], "com.lge.test");
    t.read().unwrap();
    let lists = sent_json().iter().filter(|(_, m)| m["uri"] == "ssap://com.webos.applicationManager/listLaunchPoints").count();
    assert_eq!(lists, 1);
}

#[test]
fn it_is_driven_like_a_remote() {
    testing::reset();
    tv("key-1", "Active");
    let t = source("192.168.1.70", "key-1");
    t.act("tv", "media.tv", "set", &params(json!({"volume": 30, "muted": true}))).unwrap();
    t.act("tv", "media.tv", "select_input", &params(json!({"input": "PlayStation"}))).unwrap();
    t.act("tv", "media.tv", "launch_app", &params(json!({"app": "YouTube"}))).unwrap();
    t.act("tv", "media.tv", "key", &params(json!({"key": "ok"}))).unwrap();
    t.act("tv", "media.tv", "key", &params(json!({"key": "volume_up"}))).unwrap();
    t.act("tv", "media.tv", "key", &params(json!({"key": "play_pause"}))).unwrap();
    let sent = sent_json();
    let asked = |uri: &str| sent.iter().find(|(_, m)| m["uri"] == format!("ssap://{uri}")).map(|(_, m)| m["payload"].clone());
    assert_eq!(asked("audio/setVolume"), Some(json!({"volume": 30})));
    assert_eq!(asked("audio/setMute"), Some(json!({"mute": true})));
    assert_eq!(asked("tv/switchInput"), Some(json!({"inputId": "HDMI_2"})));
    assert_eq!(asked("com.webos.applicationManager/launch"), Some(json!({"id": "youtube.leanback.v4"})));
    assert!(asked("media.controls/pause").is_some());
    // The keys go through the pointer socket, opened once.
    let buttons: Vec<String> = testing::sent().iter().map(|(_, d)| String::from_utf8_lossy(d).to_string()).filter(|d| d.starts_with("type:button")).collect();
    assert_eq!(buttons, vec!["type:button\nname:ENTER\n\n", "type:button\nname:VOLUMEUP\n\n"]);
    assert!(t.act("tv", "media.tv", "launch_app", &params(json!({"app": "Inconnue"}))).is_err());
    assert!(t.act("tv", "media.tv", "key", &params(json!({"key": "eject"}))).is_err());
    t.act("tv", "media.tv", "set", &params(json!({"on": false}))).unwrap();
    assert!(sent_json().iter().any(|(_, m)| m["uri"] == "ssap://system/turnOff"));
}

#[test]
fn off_it_is_in_standby_and_a_forgotten_key_says_so() {
    testing::reset();
    tv("key-1", "Active Standby");
    let t = source("192.168.1.70", "key-1");
    assert_eq!(t.read().unwrap()[0].1, params(json!({"on": false})));
    // A TV reset no longer knows Breezone.
    testing::reset();
    tv("key-2", "Active");
    let t = source("192.168.1.70", "key-1");
    assert!(matches!(t.describe(), Err(Error::Invalid(m)) if m.contains("no longer knows")));
    // No key at all: the source has to be added again.
    assert!(WebOs::open(json!({"host": "192.168.1.70"}), None).is_err());
    assert!(WebOs::open(json!({"host": "evil/x"}), Some(json!("k"))).is_err());
}

#[test]
fn pairing_waits_for_the_user_on_the_tv() {
    testing::reset();
    tv("key-9", "Active");
    match WebOs::pair("link", json!({"host": "192.168.1.70", "lang": "fr"})) {
        Ok(Paired::Done(s)) => {
            assert_eq!(s.secret, "key-9");
            assert_eq!(s.name, "LG OLED55C3");
            assert_eq!(breezone_module_sdk::serde_json::from_str::<Value>(&s.config).unwrap(), json!({"host": "192.168.1.70", "device_id": "a8:23:fe:01:02:03"}));
        }
        _ => panic!("not paired"),
    }
    // Nobody accepts: the TV only shows its prompt.
    testing::reset();
    testing::answer_sent(|_, _| vec![json!({"type": "response", "id": "register_0", "payload": {"pairingType": "PROMPT", "returnValue": true}}).to_string().into_bytes()]);
    assert!(matches!(WebOs::pair("link", json!({"host": "192.168.1.70", "lang": "en"})), Ok(Paired::Waiting(m)) if m.contains("Accept")));
    assert!(WebOs::pair("start", json!({"host": "192.168.1.70"})).is_err());
}

#[test]
fn nothing_of_another_installation_shows() {
    testing::reset();
    tv("key-mine", "Active");
    let mine = source("192.168.1.70", "key-mine");
    mine.read().unwrap();
    let theirs = source("192.168.1.80", "key-theirs");
    // Their key is not the one this TV knows: refused, and nothing of theirs is sent to mine.
    assert!(theirs.describe().is_err());
    mine.act("tv", "media.tv", "key", &params(json!({"key": "home"}))).unwrap();
    let mine_socket = sent_json().iter().find(|(_, m)| m["payload"]["client-key"] == "key-mine").map(|(s, _)| *s).unwrap();
    for (s, m) in sent_json() {
        if m["payload"]["client-key"] == "key-theirs" {
            assert_ne!(s, mine_socket, "their registration went on its own socket");
        }
        if s == mine_socket {
            assert_ne!(m["payload"]["client-key"], "key-theirs");
        }
    }
    // The pointer socket of a TV is only opened at the TV's own address.
    testing::reset();
    testing::answer_sent(|_, data| {
        let m: Value = breezone_module_sdk::serde_json::from_slice(data).unwrap_or_default();
        if m["type"] == "register" {
            return vec![json!({"type": "registered", "id": "register_0", "payload": {}}).to_string().into_bytes()];
        }
        vec![json!({"type": "response", "id": m["id"], "payload": {"returnValue": true, "socketPath": "ws://10.0.0.9:3000/x"}}).to_string().into_bytes()]
    });
    let t = source("192.168.1.70", "k");
    assert!(matches!(t.act("tv", "media.tv", "key", &params(json!({"key": "up"}))), Err(Error::Invalid(m)) if m.contains("another address")));
}

#[test]
fn a_key_of_digits_is_kept_as_it_is() {
    let t = WebOs::open(json!({"host": "192.168.1.70"}), Some(json!(4242))).unwrap();
    assert_eq!(t.key, "4242");
}

#[test]
fn in_standby_it_is_woken_on_its_mac() {
    testing::reset();
    // This TV does not wake its screen over the network: only Wake-on-LAN turns it on.
    tv("key-1", "Active");
    let t = source("192.168.1.70", "key-1");
    t.describe().unwrap();
    t.act("tv", "media.tv", "set", &params(json!({"on": true}))).unwrap();
    let wol = testing::subscribed().iter().position(|u| u == "udp://255.255.255.255:9").map(|i| i as u32 + 1).expect("a broadcast");
    let packet = testing::sent().into_iter().find(|(s, _)| *s == wol).map(|(_, d)| d).unwrap();
    assert_eq!(packet, host::magic_packet("a8:23:fe:00:00:02").unwrap(), "the MAC of the connected link (Wi-Fi)");
    assert_eq!((packet.len(), &packet[..6], &packet[6..12]), (102, &[0xff_u8; 6][..], &[0xa8_u8, 0x23, 0xfe, 0, 0, 2][..]));
}
