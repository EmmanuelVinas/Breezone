use super::*;
use breezone_module_sdk::testing;

const MANIFEST: &str = include_str!("../manifest.json");

/// The description of a WeMo, as the Insight of the `pywemo` tests gives it.
fn setup(udn: &str, model: &str, name: &str) -> String {
    format!(
        "<?xml version=\"1.0\"?><root xmlns=\"urn:Belkin:device-1-0\"><device><deviceType>urn:Belkin:device:{}:1</deviceType><friendlyName>{name}</friendlyName><manufacturer>Belkin International Inc.</manufacturer><modelName>{model}</modelName><serialNumber>SERIALNUMBER</serialNumber><UDN>{udn}</UDN><macAddress>001122334455</macAddress><firmwareVersion>WeMo_WW_2.00.11408.PVT-OWRT-{model}</firmwareVersion></device></root>",
        model.to_lowercase()
    )
}

fn soap(action: &str, inner: &str) -> String {
    format!("<s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\"><s:Body>\n<u:{action}Response xmlns:u=\"urn:Belkin:service:basicevent:1\">\r\n{inner}\r\n</u:{action}Response>\r\n</s:Body> </s:Envelope>")
}

fn source(at: &str) -> Wemo {
    testing::open(json!({"host": at}), None)
}

fn params(v: Value) -> State {
    v.as_object().unwrap().clone()
}

#[test]
fn reads_what_it_is() {
    let d = describe_xml(&setup("uuid:Insight-1_0-SERIALNUMBER", "Insight", "Bureau &amp; salon")).unwrap();
    assert_eq!((d.kind, d.name.as_str(), d.mac.as_deref()), (Some(Kind::Insight), "Bureau & salon", Some("001122334455")));
    assert_eq!(kind_of("uuid:Lightswitch-2_0-221"), Some(Kind::Switch));
    assert_eq!(kind_of("uuid:Dimmer-1_0-221"), Some(Kind::Dimmer));
    assert_eq!(kind_of("uuid:Maker-1_0-221"), None);
    assert!(describe_xml("<root><device><UDN>uuid:x</UDN></device></root>").is_none());
    // The measures the Insight of the `pywemo` tests gave.
    let m = measures("0|1611532924|231|300|183183|1209600|8|0|1164707|99830512.000000|8000").unwrap();
    assert_eq!(m, Measures { on: false, watts: 0.0, kwh: 1.664 });
    assert!(measures("1").is_none());
}

#[test]
fn an_insight_plug() {
    testing::reset();
    testing::answer("GET", "http://10.0.0.70:49153/setup.xml", 200, setup("uuid:Insight-1_0-AAA", "Insight", "Lave-linge"));
    testing::answer(
        "POST",
        "http://10.0.0.70:49153/upnp/control/insight1",
        200,
        soap("GetInsightParams", "<InsightParams>8|1611532924|231|300|183183|1209600|8|1520|1164707|99830512.000000|8000</InsightParams>"),
    );
    testing::answer("POST", "http://10.0.0.70:49153/upnp/control/basicevent1", 200, soap("SetBinaryState", "<BinaryState>0</BinaryState>"));
    let w = source("10.0.0.70");
    let d = w.describe().unwrap();
    assert_eq!(d.devices[0].traits, ["switch.relay@1", "energy.power@1", "energy.meter@1"]);
    assert_eq!(d.identity.as_deref(), Some("uuid:Insight-1_0-AAA"));
    let states = testing::check(&w, MANIFEST);
    // 8: on, its load asleep.
    assert_eq!(states["plug"], params(json!({"on": true, "power": 1.5, "energy_in": 1.664})));
    w.act("plug", "switch.relay", "set", &params(json!({"on": false}))).unwrap();
    let sent = testing::requests();
    assert!(sent.iter().any(|r| r.starts_with("POST http://10.0.0.70:49153/upnp/control/basicevent1")), "{sent:?}");
}

#[test]
fn a_dimmer_that_moved_its_port() {
    testing::reset();
    // Nothing on 49153 nor 49152: it answers on 49154.
    testing::answer("GET", "http://10.0.0.71:49154/setup.xml", 200, setup("uuid:Dimmer-1_0-BBB", "Dimmer", "Entrée"));
    testing::respond("POST", "http://10.0.0.71:49154/upnp/control/basicevent1", |headers, body| {
        let action = headers.iter().find(|(k, _)| k.eq_ignore_ascii_case("SOAPACTION")).map(|(_, v)| v.to_string()).unwrap_or_default();
        let body = String::from_utf8_lossy(body).into_owned();
        let inner = if action.contains("GetBinaryState") {
            "<BinaryState>1</BinaryState><brightness>45</brightness>".to_string()
        } else {
            format!("<echo>{}</echo>", body.replace('<', "["))
        };
        breezone_module_sdk::host::Answer { status: 200, headers: vec![], body: soap("X", &inner).into_bytes() }
    });
    let w = source("10.0.0.71");
    let states = testing::check(&w, MANIFEST);
    assert_eq!(states["light"], params(json!({"on": true, "brightness": 45})));
    w.act("light", "light", "set", &params(json!({"brightness": 0.4}))).unwrap();
    assert!(w.act("light", "light", "set", &params(json!({}))).is_err());
    assert!(w.act("plug", "switch.relay", "set", &params(json!({"on": true}))).is_err());
}

#[test]
fn a_plug_replaced_by_another_device() {
    testing::reset();
    testing::answer("GET", "http://10.0.0.72:49153/setup.xml", 200, setup("uuid:Socket-1_0-NEW", "Socket", "Lampe"));
    let w: Wemo = testing::open(json!({"host": "10.0.0.72", "device_id": "uuid:Socket-1_0-OLD"}), None);
    assert!(matches!(w.describe(), Err(Error::Unreachable(_))));

    testing::answer("POST", "http://10.0.0.72:49153/upnp/control/basicevent1", 200, soap("GetBinaryState", "<BinaryState>1|1492338954|0|922</BinaryState>"));
    let w = source("10.0.0.72:49153");
    assert_eq!(testing::check(&w, MANIFEST)["plug"], params(json!({"on": true})));
    // A refusal of the device is told, not taken for an absence.
    testing::answer("POST", "http://10.0.0.72:49153/upnp/control/basicevent1", 500, "<s:Fault><faultstring>UPnPError</faultstring></s:Fault>");
    assert!(matches!(w.act("plug", "switch.relay", "set", &params(json!({"on": false}))), Err(Error::Unsupported(_))));
}

#[test]
fn found_by_the_network_search() {
    testing::reset();
    testing::answer("GET", "http://10.0.0.73:49152/setup.xml", 200, setup("uuid:Lightswitch-1_0-CCC", "LightSwitch", "Cuisine"));
    let f = Wemo::identify("10.0.0.73", None).unwrap();
    assert_eq!((f.model.as_str(), f.device_id.as_deref(), f.unsupported), ("WeMo LightSwitch", Some("uuid:Lightswitch-1_0-CCC"), false));
    testing::answer("GET", "http://10.0.0.74:49153/setup.xml", 200, setup("uuid:CoffeeMaker-1_0-DDD", "CoffeeMaker", "Café"));
    assert!(Wemo::identify("10.0.0.74", None).unwrap().unsupported);
    assert!(Wemo::identify("10.0.0.75", None).is_none());
}

/// Two homes, each with its WeMo: each source asks only its own address and gives only its own
/// device.
#[test]
fn no_leak_between_installations() {
    testing::reset();
    for (at, udn, on) in [("10.1.0.9", "uuid:Socket-1_0-HOMEA", "1"), ("10.2.0.9", "uuid:Socket-1_0-HOMEB", "0")] {
        testing::answer("GET", &format!("http://{at}:49153/setup.xml"), 200, setup(udn, "Socket", udn));
        testing::answer("POST", &format!("http://{at}:49153/upnp/control/basicevent1"), 200, soap("GetBinaryState", &format!("<BinaryState>{on}</BinaryState>")));
    }
    let a: Wemo = testing::open(json!({"host": "10.1.0.9", "device_id": "uuid:Socket-1_0-HOMEA"}), None);
    let b: Wemo = testing::open(json!({"host": "10.2.0.9", "device_id": "uuid:Socket-1_0-HOMEB"}), None);
    assert_eq!(testing::check(&a, MANIFEST)["plug"]["on"], json!(true));
    assert_eq!(testing::check(&b, MANIFEST)["plug"]["on"], json!(false));
    assert_eq!(a.describe().unwrap().identity.as_deref(), Some("uuid:Socket-1_0-HOMEA"));
    assert_eq!(b.describe().unwrap().devices[0].name, "uuid:Socket-1_0-HOMEB");
    testing::reset();
    testing::answer("GET", "http://10.1.0.9:49153/setup.xml", 200, setup("uuid:Socket-1_0-HOMEA", "Socket", "A"));
    testing::answer("POST", "http://10.1.0.9:49153/upnp/control/basicevent1", 200, soap("SetBinaryState", ""));
    let a: Wemo = testing::open(json!({"host": "10.1.0.9", "device_id": "uuid:Socket-1_0-HOMEA"}), None);
    a.act("plug", "switch.relay", "set", &params(json!({"on": false}))).unwrap();
    assert!(testing::requests().iter().all(|r| r.contains("10.1.0.9")));
}
