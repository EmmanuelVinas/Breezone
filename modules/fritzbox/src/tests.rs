use super::*;
use breezone_module_sdk::{host::Answer, testing, Map};
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");

const PLUG: &str = r#"<device identifier="08761 0000434" id="17" functionbitmask="35712" fwversion="04.16" manufacturer="AVM" productname="FRITZ!DECT 200"><present>1</present><txbusy>0</txbusy><name>Lave-linge</name><switch><state>1</state><mode>manuell</mode><lock>0</lock><devicelock>0</devicelock></switch><simpleonoff><state>1</state></simpleonoff><powermeter><voltage>230051</voltage><power>1250000</power><energy>45678</energy></powermeter><temperature><celsius>235</celsius><offset>-5</offset></temperature></device>"#;
const HEATER: &str = r#"<device identifier="13979 0878454" id="16" functionbitmask="320" fwversion="05.16" manufacturer="AVM" productname="FRITZ!DECT 301"><present>1</present><name>Salon</name><battery>80</battery><batterylow>0</batterylow><temperature><celsius>205</celsius><offset>0</offset></temperature><hkr><tist>41</tist><tsoll>42</tsoll><absenk>32</absenk><komfort>44</komfort><lock>0</lock><devicelock>0</devicelock><errorcode>0</errorcode><windowopenactiv>0</windowopenactiv><battery>80</battery><batterylow>0</batterylow></hkr></device>"#;
const HEATER_OFF: &str = r#"<device identifier="13979 0878455" id="18" functionbitmask="320" fwversion="05.16" manufacturer="AVM" productname="FRITZ!DECT 301"><present>1</present><name>Chambre</name><hkr><tist>36</tist><tsoll>253</tsoll><komfort>253</komfort></hkr></device>"#;
const BULB: &str = r#"<device identifier="12701 0001234-1" id="406" functionbitmask="237572" fwversion="34.10.16.16.009" manufacturer="AVM" productname="FRITZ!DECT 500"><present>1</present><name>Lampe</name><simpleonoff><state>1</state></simpleonoff><levelcontrol><level>128</level><levelpercentage>50</levelpercentage></levelcontrol><colorcontrol supported_modes="5" current_mode="1" fullcolorsupport="0" mapped="1"><hue>120</hue><saturation>255</saturation><unmapped_hue></unmapped_hue><unmapped_saturation></unmapped_saturation><temperature></temperature></colorcontrol></device>"#;
const BLIND: &str = r#"<device identifier="14276 0503450-1" id="2000" functionbitmask="335888" fwversion="0.0" manufacturer="0x0feb" productname="HAN-FUN"><present>1</present><name>Volet</name><alert><state>0</state></alert><blind><endpositionsset>1</endpositionsset><mode>manuell</mode></blind><levelcontrol><level>77</level><levelpercentage>30</levelpercentage></levelcontrol></device>"#;
const CONTACT: &str = r#"<device identifier="11934 0059978-1" id="2001" functionbitmask="8208" fwversion="0.0" manufacturer="0x0feb" productname="HAN-FUN"><present>1</present><name>Fenêtre</name><battery>90</battery><alert><state>1</state></alert></device>"#;
const AWAY: &str = r#"<device identifier="08761 0000999" id="19" functionbitmask="35712" fwversion="04.16" manufacturer="AVM" productname="FRITZ!DECT 210"><present>0</present><name>Jardin</name><switch><state></state></switch></device>"#;
const GROUP: &str = r#"<group identifier="grp303E4F-3F7D0A28C" id="900" functionbitmask="6784" fwversion="1.0" manufacturer="AVM" productname=""><present>1</present><name>Tout</name><switch><state>1</state></switch><groupinfo><masterdeviceid>0</masterdeviceid><members>17,19</members></groupinfo></group>"#;
const COLORS: &str = r#"<colordefaults><hsdefaults><hs hue_index="1"><name nameindex="269">Rot</name><color sat_index="1" hue="358" sat="180" val="230"/><color sat_index="2" hue="358" sat="112" val="237"/></hs><hs hue_index="2"><name nameindex="270">Orange</name><color sat_index="1" hue="35" sat="214" val="245"/></hs><hs hue_index="3"><name>Grün</name><color sat_index="1" hue="120" sat="160" val="220"/></hs></hsdefaults><temperaturedefaults><temp value="2700"/><temp value="6500"/></temperaturedefaults></colordefaults>"#;

const CHALLENGE: &str = "2$10000$5A1711$2000$5A1722";

/// A FRITZ!Box on the bench: it checks the answer to its challenge, gives a SID, answers the AHA
/// commands of that SID only, and keeps the commands it was given.
struct FakeBox {
    host: String,
    user: String,
    password: String,
    devices: String,
    sid: RefCell<Option<String>>,
    logins: RefCell<u32>,
    commands: RefCell<Vec<String>>,
    block: u64,
    rights: &'static str,
    challenge: &'static str,
}

fn query(url: &str) -> HashMap<String, String> {
    url.split_once('?')
        .map(|(_, q)| q.split('&').filter_map(|kv| kv.split_once('=')).map(|(k, v)| (k.to_string(), v.replace("%20", " ").replace("%24", "$"))).collect())
        .unwrap_or_default()
}

fn xml(sid: &str, challenge: &str, block: u64, rights: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?><SessionInfo><SID>{sid}</SID><Challenge>{challenge}</Challenge><BlockTime>{block}</BlockTime><Rights>{rights}</Rights><Users><User>admin</User><User last="1">fritz3456</User></Users></SessionInfo>"#
    )
}

fn answer(status: u16, body: impl Into<Vec<u8>>) -> Answer {
    Answer { status, headers: vec![], body: body.into() }
}

const SMART_HOME: &str = "<Name>Dial</Name><Access>2</Access><Name>HomeAuto</Name><Access>2</Access>";

fn fake(host: &str, user: &str, password: &str, devices: &[&str]) -> Rc<FakeBox> {
    fake_with(host, user, password, devices, |_| {})
}

fn fake_with(host: &str, user: &str, password: &str, devices: &[&str], tweak: impl FnOnce(&mut FakeBox)) -> Rc<FakeBox> {
    let mut b = FakeBox {
        host: host.into(),
        user: user.into(),
        password: password.into(),
        devices: format!(r#"<devicelist version="1" fwversion="7.57">{}</devicelist>"#, devices.concat()),
        sid: RefCell::default(),
        logins: RefCell::default(),
        commands: RefCell::default(),
        block: 0,
        rights: SMART_HOME,
        challenge: CHALLENGE,
    };
    tweak(&mut b);
    let b = Rc::new(b);
    serve(&b);
    b
}

fn serve(b: &Rc<FakeBox>) {
    let me = b.clone();
    testing::respond("GET", &format!("http://{}/login_sid.lua", b.host), move |_, _| {
        let q = query(testing::requests().last().unwrap());
        let Some(response) = q.get("response") else { return answer(200, xml(NO_SID, me.challenge, me.block, "")) };
        let good = q.get("username").map(String::as_str) == Some(me.user.as_str()) && login::response(me.challenge, &me.password).as_deref() == Some(response.as_str());
        if !good {
            return answer(200, xml(NO_SID, me.challenge, 10, ""));
        }
        *me.logins.borrow_mut() += 1;
        let sid = format!("{:016x}", 0xab00 + *me.logins.borrow() as u64 + me.host.len() as u64);
        me.sid.replace(Some(sid.clone()));
        answer(200, xml(&sid, me.challenge, 0, me.rights))
    });
    let me = b.clone();
    testing::respond("GET", &format!("http://{}/webservices/homeautoswitch.lua", b.host), move |_, _| {
        let url = testing::requests().last().unwrap().clone();
        let q = query(&url);
        if me.sid.borrow().as_deref() != q.get("sid").map(String::as_str) {
            return answer(403, "Forbidden");
        }
        let cmd = q.get("switchcmd").cloned().unwrap_or_default();
        match cmd.as_str() {
            "getdevicelistinfos" => answer(200, me.devices.clone()),
            "getcolordefaults" => answer(200, COLORS),
            _ => {
                let mut args: Vec<String> = q.iter().filter(|(k, _)| *k != "sid" && *k != "switchcmd").map(|(k, v)| format!("{k}={v}")).collect();
                args.sort();
                me.commands.borrow_mut().push(format!("{cmd} {}", args.join(" ")));
                answer(200, "1\n")
            }
        }
    });
}

fn open(host: &str, user: Option<&str>, password: &str) -> Fritz {
    testing::open(json!({"host": host, "username": user}), Some(json!({"password": password})))
}

fn params(v: Value) -> State {
    v.as_object().cloned().unwrap_or_default()
}

#[test]
fn the_answers_to_the_challenges_of_the_box() {
    // The examples of AVM's technical note on the session ids.
    assert_eq!(login::response(CHALLENGE, "1example!").as_deref(), Some("5A1722$1798a1672bca7c6463d6b245f82b53703b0f50813401b03e4045a5861e689adb"));
    assert_eq!(login::response("1234567z", "äbc").as_deref(), Some("1234567z-9e224a41eeefa284df7bb0f26c2913e2"));
    assert!(login::response("2$x$5A$1$5A", "p").is_none());
    let info = SessionInfo::parse(&xml(NO_SID, CHALLENGE, 0, "")).unwrap();
    assert_eq!((info.challenge.as_str(), info.last_user()), (CHALLENGE, Some("fritz3456")));
}

#[test]
fn the_devices_and_their_values() {
    testing::reset();
    fake("192.168.178.1", "fritz3456", "s3cret", &[PLUG, HEATER, HEATER_OFF, BULB, BLIND, CONTACT, AWAY, GROUP]);
    let f = open("192.168.178.1", Some("fritz3456"), "s3cret");
    let described = f.describe().unwrap();
    let kinds: Vec<(&str, &str)> = described.devices.iter().map(|d| (d.reference.as_str(), d.kind.as_str())).collect();
    assert_eq!(
        kinds,
        [
            ("08761 0000434", "switch.relay"),
            ("13979 0878454", "climate.zone"),
            ("13979 0878455", "climate.zone"),
            ("12701 0001234-1", "light"),
            ("14276 0503450-1", "shutter"),
            ("11934 0059978-1", "sensor"),
            ("08761 0000999", "switch.relay")
        ],
        "no group"
    );
    let s = testing::check(&f, MANIFEST);
    let plug = &s["08761 0000434"];
    assert_eq!(
        (&plug["on"], &plug["power"], &plug["voltage"], &plug["current"], &plug["energy_in"], &plug["temperature"]),
        (&json!(true), &json!(1250.0), &json!(230.1), &json!(5.434), &json!(45.68), &json!(23.5))
    );
    let heater = &s["13979 0878454"];
    assert_eq!((&heater["on"], &heater["room_temp"], &heater["setpoint"], &heater["battery"]), (&json!(true), &json!(20.5), &json!(21.0), &json!(80)));
    let off = &s["13979 0878455"];
    assert_eq!((&off["on"], &off["mode"]), (&json!(false), &json!("stop")));
    assert!(off.get("setpoint").is_none());
    let bulb = &s["12701 0001234-1"];
    assert_eq!((&bulb["on"], &bulb["brightness"], &bulb["mode"], &bulb["color"]), (&json!(true), &json!(50), &json!("color"), &json!("#00ff00")));
    assert_eq!(s["14276 0503450-1"]["position"], json!(70), "30 % closed");
    assert_eq!((&s["11934 0059978-1"]["open"], &s["11934 0059978-1"]["battery"]), (&json!(true), &json!(90)));
    assert!(!s.contains_key("08761 0000999"), "out of range: unavailable");
}

#[test]
fn the_orders_as_the_box_takes_them() {
    testing::reset();
    let b = fake("fritz.box", "fritz3456", "s3cret", &[PLUG, HEATER, HEATER_OFF, BULB, BLIND]);
    let f = open("fritz.box", None, "s3cret");
    f.act("08761 0000434", "switch.relay", "set", &params(json!({"on": false}))).unwrap();
    f.act("13979 0878454", "climate.zone", "set", &params(json!({"setpoint": 19.5}))).unwrap();
    f.act("13979 0878454", "climate.zone", "set", &params(json!({"setpoint": 35}))).unwrap();
    f.act("13979 0878454", "climate.zone", "set", &params(json!({"on": false}))).unwrap();
    f.act("13979 0878454", "climate.zone", "set", &params(json!({"on": true}))).unwrap();
    f.act("13979 0878455", "climate.zone", "set", &params(json!({"mode": "heating"}))).unwrap();
    f.act("14276 0503450-1", "cover.position", "set", &params(json!({"position": 100}))).unwrap();
    f.act("14276 0503450-1", "cover.position", "set", &params(json!({"position": 40}))).unwrap();
    f.act("14276 0503450-1", "cover.position", "stop", &Map::new()).unwrap();
    f.act("12701 0001234-1", "light", "set", &params(json!({"brightness": 80, "on": true}))).unwrap();
    f.act("12701 0001234-1", "light", "set", &params(json!({"color": "#ff3030"}))).unwrap();
    f.act("12701 0001234-1", "light", "set", &params(json!({"color_temp": 4000}))).unwrap();
    assert_eq!(
        *b.commands.borrow(),
        [
            "setswitchoff ain=08761 0000434",
            "sethkrtsoll ain=13979 0878454 param=39",
            "sethkrtsoll ain=13979 0878454 param=56",
            "sethkrtsoll ain=13979 0878454 param=253",
            "sethkrtsoll ain=13979 0878454 param=44",
            "sethkrtsoll ain=13979 0878455 param=42",
            "setblind ain=14276 0503450-1 target=open",
            "setlevelpercentage ain=14276 0503450-1 level=60",
            "setblind ain=14276 0503450-1 target=stop",
            "setlevelpercentage ain=12701 0001234-1 level=80",
            "setsimpleonoff ain=12701 0001234-1 onoff=1",
            "setcolor ain=12701 0001234-1 duration=0 hue=358 saturation=180",
            "setcolortemperature ain=12701 0001234-1 duration=0 temperature=3800",
        ]
    );
    assert!(testing::requests().iter().any(|r| r.contains("ain=08761%200000434")), "the AIN is encoded");
    assert!(testing::requests().iter().any(|r| r.contains("username=fritz3456")), "the last user of the box, none given");
    assert!(f.act("08761 0000434", "light", "set", &params(json!({"on": true}))).is_err());
    assert!(f.act("nope", "switch.relay", "set", &params(json!({"on": true}))).is_err());
    assert_eq!(*b.logins.borrow(), 1, "one session for all");
}

#[test]
fn an_expired_session_is_opened_again() {
    testing::reset();
    let b = fake("fritz.box", "u", "p", &[PLUG]);
    let f = open("fritz.box", Some("u"), "p");
    f.read().unwrap();
    b.sid.replace(Some("ffffffffffffffff".into()));
    assert_eq!(f.read().unwrap().len(), 1);
    assert_eq!(*b.logins.borrow(), 2);
}

#[test]
fn what_the_box_refuses_is_told() {
    testing::reset();
    fake("fritz.box", "u", "right", &[PLUG]);
    assert!(matches!(open("fritz.box", Some("u"), "wrong").read(), Err(Error::Invalid(m)) if m.contains("password")));

    testing::reset();
    fake_with("fritz.box", "u", "p", &[PLUG], |b| b.block = 32);
    assert!(matches!(open("fritz.box", Some("u"), "p").read(), Err(Error::Unreachable(m)) if m.contains("32 s")));

    testing::reset();
    fake_with("fritz.box", "u", "p", &[PLUG], |b| b.rights = "<Name>Dial</Name><Access>2</Access>");
    assert!(matches!(open("fritz.box", Some("u"), "p").read(), Err(Error::Invalid(m)) if m.contains("Smart Home")));

    // An old FRITZ!OS: the MD5 challenge.
    testing::reset();
    fake_with("fritz.box", "u", "äbc", &[PLUG], |b| b.challenge = "1234567z");
    assert_eq!(open("fritz.box", Some("u"), "äbc").read().unwrap().len(), 1);

    assert!(Fritz::open(json!({"host": "fritz.box"}), None).is_err(), "no password");
    assert!(Fritz::open(json!({}), Some(json!({"password": "p"}))).is_err(), "no address");
}

#[test]
fn found_by_its_description() {
    testing::reset();
    testing::answer(
        "GET",
        "http://192.168.178.1:49000/tr64desc.xml",
        200,
        r#"<root xmlns="urn:dslforum-org:device-1-0"><systemVersion><Display>154.07.57</Display></systemVersion><device><modelName>FRITZ!Box 7590</modelName><serialNumber>3810D5A1B2C3</serialNumber><serviceList><service><serviceType>urn:dslforum-org:service:X_AVM-DE_Homeauto:1</serviceType></service></serviceList></device></root>"#,
    );
    testing::answer("GET", "http://192.168.178.2:49000/tr64desc.xml", 200, r#"<root><device><modelName>FRITZ!Repeater 1200</modelName></device></root>"#);
    let found = Fritz::identify("192.168.178.1", None).unwrap();
    assert_eq!((found.model.as_str(), found.device_id.as_deref(), found.firmware.as_deref()), ("FRITZ!Box 7590", Some("3810D5A1B2C3"), Some("154.07.57")));
    assert!(Fritz::identify("192.168.178.2", None).is_none(), "no Smart Home");
}

/// Two homes, each with its box: each source logs in to its own box only, shows its devices only,
/// and its orders and diagnostic hold nothing of the other (no password, no session id).
#[test]
fn nothing_of_another_installation_shows() {
    testing::reset();
    let a = fake("10.1.0.1", "anna", "pass-a", &[PLUG]);
    let b = fake("10.2.0.1", "bob", "pass-b", &[HEATER, CONTACT]);
    let fa = open("10.1.0.1", Some("anna"), "pass-a");
    let fb = open("10.2.0.1", Some("bob"), "pass-b");
    let ra: Vec<String> = fa.read().unwrap().into_iter().map(|(r, _)| r).collect();
    let rb: Vec<String> = fb.read().unwrap().into_iter().map(|(r, _)| r).collect();
    assert_eq!(ra, ["08761 0000434"]);
    assert_eq!(rb, ["13979 0878454", "11934 0059978-1"]);
    assert!(fa.act("13979 0878454", "climate.zone", "set", &params(json!({"setpoint": 20}))).is_err(), "not a device of A's box");
    fa.act("08761 0000434", "switch.relay", "set", &params(json!({"on": false}))).unwrap();
    assert_eq!(a.commands.borrow().len(), 1);
    assert!(b.commands.borrow().is_empty());
    assert!(testing::requests().iter().filter(|r| r.contains("username=anna")).all(|r| r.contains("10.1.0.1")));
    for (f, other) in [(&fa, "pass-b"), (&fb, "pass-a")] {
        let d = f.diagnostic().unwrap().to_string();
        assert!(!d.contains("pass-") && !d.contains(other) && !d.contains("000000000000ab"), "{d}");
    }
    assert!(!fa.diagnostic().unwrap().to_string().contains("FRITZ!DECT 301"));
}
