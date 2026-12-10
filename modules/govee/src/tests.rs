use super::*;
use breezone_module_sdk::testing;
use std::rc::Rc;

/// A Govee light at `ip`: it answers on port 4002 of the server, to every source listening there.
struct Light {
    state: RefCell<Value>,
    orders: RefCell<Vec<Value>>,
}

fn lights(list: Vec<(&'static str, &'static str, Rc<Light>)>) {
    testing::answer_sent(move |s, data| {
        let subscribed = testing::subscribed();
        let Some(url) = subscribed.get(s as usize - 1) else { return vec![] };
        let Some((ip, sku, light)) = list.iter().find(|(ip, ..)| url.starts_with(&format!("udp://{ip}:"))) else {
            return vec![];
        };
        let v: Value = serde_json::from_slice(data).unwrap();
        let cmd = v["msg"]["cmd"].as_str().unwrap();
        let answer = match (url.ends_with(":4001"), cmd) {
            (true, "scan") => Some(json!({"msg": {"cmd": "scan", "data": {
                "ip": ip, "device": format!("1F:80:C5:32:32:36:72:{}", &ip[ip.len() - 2..]), "sku": sku,
                "bleVersionHard": "3.01.01", "bleVersionSoft": "1.03.01", "wifiVersionHard": "1.00.10", "wifiVersionSoft": "1.02.03"
            }}})),
            (false, "devStatus") => Some(json!({"msg": {"cmd": "devStatus", "data": light.state.borrow().clone()}})),
            (false, _) => {
                light.orders.borrow_mut().push(v["msg"].clone());
                let mut st = light.state.borrow_mut();
                let d = &v["msg"]["data"];
                match cmd {
                    "turn" => st["onOff"] = d["value"].clone(),
                    "brightness" => st["brightness"] = d["value"].clone(),
                    "colorwc" => {
                        st["color"] = d["color"].clone();
                        st["colorTemInKelvin"] = d["colorTemInKelvin"].clone();
                    }
                    _ => {}
                }
                None
            }
            _ => None,
        };
        if let Some(a) = answer {
            let addr: Ipv4Addr = ip.parse().unwrap();
            let mut datagram = addr.octets().to_vec();
            datagram.extend(a.to_string().into_bytes());
            // Every source listening on 4002 hears it.
            for (n, u) in subscribed.iter().enumerate() {
                if u == "udp://0.0.0.0:4002" {
                    testing::incoming(n as u32 + 1, datagram.clone());
                }
            }
        }
        vec![]
    })
}

fn light(state: Value) -> Rc<Light> {
    Rc::new(Light { state: RefCell::new(state), orders: RefCell::default() })
}

fn open(host: &str) -> Govee {
    Govee::open(json!({"host": host}), None).unwrap()
}

fn set(v: Value) -> State {
    v.as_object().unwrap().clone()
}

#[test]
fn colours() {
    assert_eq!(hex(&json!({"r": 255, "g": 128, "b": 0})).as_deref(), Some("#ff8000"));
    assert_eq!(rgb("#00ff7f"), Some(json!({"r": 0, "g": 255, "b": 127})));
    assert_eq!(rgb("blue"), None);
}

#[test]
fn a_light_read_in_white_and_in_colour() {
    testing::reset();
    let l = light(json!({"onOff": 1, "brightness": 64, "color": {"r": 255, "g": 0, "b": 0}, "colorTemInKelvin": 0}));
    lights(vec![("10.0.0.50", "H6199", l.clone())]);
    let g = open("10.0.0.50");
    let d = g.describe().unwrap();
    assert_eq!((d.model.as_str(), d.firmware.as_deref(), d.identity.as_deref()), ("Govee H6199", Some("1.02.03"), Some("govee-1f80c53232367250")));
    assert_eq!(
        Value::Object(g.read().unwrap()[0].1.clone()),
        json!({"on": true, "brightness": 64, "color": "#ff0000", "mode": "color", "color_temp_min": 2000, "color_temp_max": 9000})
    );
    l.state.borrow_mut()["colorTemInKelvin"] = json!(3000);
    let s = &g.read().unwrap()[0].1;
    assert_eq!((s["mode"].clone(), s["color_temp"].clone(), s.get("color")), (json!("white"), json!(3000), None));
    assert!(testing::subscribed().contains(&"udp://0.0.0.0:4002".to_string()));
    assert_eq!(testing::subscribed().iter().filter(|u| *u == "udp://0.0.0.0:4002").count(), 1, "listened once");
}

#[test]
fn driven() {
    testing::reset();
    let l = light(json!({"onOff": 0, "brightness": 10, "color": {"r": 0, "g": 0, "b": 0}, "colorTemInKelvin": 4000}));
    lights(vec![("10.0.0.50", "H6008", l.clone())]);
    let g = open("10.0.0.50");
    g.act("light", "light", "set", &set(json!({"color": "#00ff00", "brightness": 80}))).unwrap();
    g.act("light", "light", "set", &set(json!({"color_temp": 12000}))).unwrap();
    g.act("light", "light", "set", &set(json!({"brightness": 0}))).unwrap();
    assert_eq!(
        *l.orders.borrow(),
        [
            json!({"cmd": "turn", "data": {"value": 1}}),
            json!({"cmd": "colorwc", "data": {"color": {"r": 0, "g": 255, "b": 0}, "colorTemInKelvin": 0}}),
            json!({"cmd": "brightness", "data": {"value": 80}}),
            json!({"cmd": "turn", "data": {"value": 1}}),
            json!({"cmd": "colorwc", "data": {"color": {"r": 0, "g": 0, "b": 0}, "colorTemInKelvin": 9000}}),
            json!({"cmd": "turn", "data": {"value": 0}}),
        ]
    );
    assert_eq!(testing::changed_count(), 3);
    assert!(matches!(g.act("light", "light", "set", &State::new()), Err(Error::Invalid(_))));
    assert!(matches!(g.act("light", "light", "set", &set(json!({"color": "vert"}))), Err(Error::Invalid(_))));
}

#[test]
fn a_light_without_lan_control_says_what_to_do() {
    testing::reset();
    lights(vec![]);
    let g = open("10.0.0.51");
    assert!(matches!(g.describe(), Err(Error::Unreachable(e)) if e.contains("Contrôle LAN")));
    assert!(matches!(Govee::open(json!({"host": "govee.local"}), None), Err(Error::Invalid(_))));
}

/// Two homes, each with its Govee light, both answering on the port 4002 every source listens
/// to: each source keeps its own light's answers, never the other's.
#[test]
fn nothing_leaks_between_two_installations() {
    testing::reset();
    let mine = light(json!({"onOff": 1, "brightness": 30, "color": {"r": 0, "g": 0, "b": 255}, "colorTemInKelvin": 0}));
    let theirs = light(json!({"onOff": 0, "brightness": 90, "color": {"r": 255, "g": 255, "b": 0}, "colorTemInKelvin": 0}));
    lights(vec![("10.0.0.50", "H6199", mine.clone()), ("10.0.0.60", "H6076", theirs.clone())]);
    let a = open("10.0.0.50");
    let b = open("10.0.0.60");
    // Both listen before either asks: each hears the other's answers too.
    a.describe().unwrap();
    b.describe().unwrap();
    for _ in 0..3 {
        let (ra, rb) = (a.read().unwrap(), b.read().unwrap());
        assert_eq!((ra[0].1["brightness"].clone(), ra[0].1["color"].clone()), (json!(30), json!("#0000ff")));
        assert_eq!((rb[0].1["brightness"].clone(), rb[0].1["color"].clone()), (json!(90), json!("#ffff00")));
    }
    assert_eq!(a.describe().unwrap().model, "Govee H6199");
    a.act("light", "light", "set", &set(json!({"on": false}))).unwrap();
    assert!(theirs.orders.borrow().is_empty());
    // Their light now at our address: refused once its id is known.
    let pinned = Govee::open(json!({"host": "10.0.0.60", "device_id": "1F:80:C5:32:32:36:72:50"}), None).unwrap();
    assert!(matches!(pinned.read(), Err(Error::Unreachable(e)) if e.contains("address changed")));
}

#[test]
fn the_manifest_is_valid() {
    let m: Value = serde_json::from_str(include_str!("../manifest.json")).unwrap();
    assert_eq!(m["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(m["permissions"]["network"]["udp_listen"], json!([ANSWER_PORT]));
}
