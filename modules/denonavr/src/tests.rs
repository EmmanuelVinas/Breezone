use super::*;
use breezone_module_sdk::testing;

const MANIFEST: &str = include_str!("../manifest.json");
// An AVR-X2000 (before 2016), recorded by `denonavr` (MIT licence).
const X2000_STATUS: &str = include_str!("../testdata/x2000-status.xml");
const X2000_MAIN: &str = include_str!("../testdata/x2000-mainzone.xml");
const X2000_INFO: &str = include_str!("../testdata/x2000-deviceinfo.xml");

fn answer(body: &str) -> host::Answer {
    host::Answer { status: 200, headers: vec![], body: body.as_bytes().to_vec() }
}

fn params(v: Value) -> State {
    v.as_object().unwrap().clone()
}

fn old_receiver(at: &str) {
    testing::answer("GET", &format!("http://{at}/goform/formMainZone_MainZoneXml.xml"), 200, X2000_MAIN);
    testing::answer("GET", &format!("http://{at}/goform/formMainZone_MainZoneXmlStatus.xml"), 200, X2000_STATUS);
    testing::answer("GET", &format!("http://{at}/goform/Deviceinfo.xml"), 200, X2000_INFO);
    testing::answer("GET", &format!("http://{at}/goform/formiPhoneAppDirect.xml"), 200, "");
}

/// A receiver of 2016 or later on port 8080, its main zone on and on « Apple TV ».
fn new_receiver(at: &str, serial: &str) {
    testing::answer(
        "GET",
        &format!("http://{at}:8080/goform/Deviceinfo.xml"),
        200,
        format!("<Device_Info><ModelName>AVC-X3700H</ModelName><SerialNumber>{serial}</SerialNumber></Device_Info>"),
    );
    testing::answer("GET", &format!("http://{at}:8080/goform/formiPhoneAppDirect.xml"), 200, "");
    testing::respond("POST", &format!("http://{at}:8080/goform/AppCommand.xml"), |_, body| {
        let body = String::from_utf8_lossy(body);
        if body.contains("GetFriendlyName") {
            answer(concat!(
                "<rx><cmd><friendlyname>Salon</friendlyname></cmd>",
                "<cmd><functionrename><list><name>CBL/SAT</name><rename>CBL/SAT    </rename></list><list><name>Blu-ray</name><rename>BD Player  </rename></list>",
                "<list><name>Media Player</name><rename>Apple TV   </rename></list><list><name>PHONO</name><rename>PHONO</rename></list></functionrename></cmd>",
                "<cmd><functiondelete><list><name>PHONO</name><use>0</use></list><list><name>Blu-ray</name><use>1</use></list></functiondelete></cmd></rx>"
            ))
        } else {
            assert!(body.contains("<cmd id=\"1\">GetAllZonePowerStatus</cmd><cmd id=\"1\">GetAllZoneVolume</cmd>"), "{body}");
            answer(concat!(
                "<rx><cmd><zone1>ON</zone1><zone2>OFF</zone2></cmd>",
                "<cmd><zone1><volume>-35.0</volume><limit>OFF</limit></zone1></cmd>",
                "<cmd><zone1>off</zone1></cmd>",
                "<cmd><zone1><source>MPLAY</source></zone1><zone2><source>SOURCE</source></zone2></cmd></rx>"
            ))
        }
    });
}

fn source(at: &str) -> Denon {
    testing::open(json!({"host": at}), None)
}

#[test]
fn a_receiver_before_2016() {
    testing::reset();
    old_receiver("10.0.0.20");
    let d = source("10.0.0.20");
    let described = d.describe().unwrap();
    assert_eq!(described.model, "AVR-X2000");
    assert_eq!(described.identity.as_deref(), Some("denonavr-0123456789ab"));
    assert_eq!(described.devices[0].name, "Denon AVR-X2000");
    let states = testing::check(&d, MANIFEST);
    let main = &states["main"];
    assert_eq!(main["on"], json!(true));
    assert_eq!(main["volume"], json!(26), "-55 dB");
    assert_eq!(main["muted"], json!(false));
    assert_eq!(main["input"], json!("HTPC"), "SAT/CBL, renamed");
    assert_eq!(main["inputs"], json!(["TUNER", "CCAUX", "NETWORK", "DVD", "Chromecast", "TV AUDIO", "HTPC", "GAME", "AUX", "ROKU", "iPod/USB"]));

    d.act("main", "media.tv", "select_input", &params(json!({"input": "chromecast"}))).unwrap();
    d.act("main", "media.tv", "set", &params(json!({"volume": 50, "muted": true}))).unwrap();
    d.act("main", "media.tv", "set", &params(json!({"on": false}))).unwrap();
    let sent: Vec<String> = testing::requests().into_iter().filter(|r| r.contains("formiPhoneAppDirect")).collect();
    assert_eq!(
        sent,
        [
            "GET http://10.0.0.20/goform/formiPhoneAppDirect.xml?SIBD",
            "GET http://10.0.0.20/goform/formiPhoneAppDirect.xml?MV49",
            "GET http://10.0.0.20/goform/formiPhoneAppDirect.xml?MUON",
            "GET http://10.0.0.20/goform/formiPhoneAppDirect.xml?ZMOFF",
        ]
    );
    assert!(matches!(d.act("main", "media.tv", "select_input", &params(json!({"input": "Phono"}))), Err(Error::Invalid(_))));
    assert!(matches!(d.act("main", "media.tv", "key", &params(json!({"key": "up"}))), Err(Error::Unsupported(_))));
}

#[test]
fn a_receiver_of_2016_or_later() {
    testing::reset();
    new_receiver("10.0.0.21", "BBN36191008822");
    let d = source("10.0.0.21");
    let described = d.describe().unwrap();
    assert_eq!(described.model, "AVC-X3700H");
    assert_eq!(described.devices[0].name, "Salon");
    let states = testing::check(&d, MANIFEST);
    assert_eq!(states["main"]["volume"], json!(46));
    assert_eq!(states["main"]["input"], json!("Apple TV"));
    assert_eq!(states["main"]["inputs"], json!(["CBL/SAT", "BD Player", "Apple TV"]), "PHONO is deleted");
    d.act("main", "media.tv", "select_input", &params(json!({"input": "CBL/SAT"}))).unwrap();
    assert!(testing::requests().contains(&"GET http://10.0.0.21:8080/goform/formiPhoneAppDirect.xml?SISAT%2FCBL".to_string()), "{:?}", testing::requests());
}

#[test]
fn not_a_receiver_or_another_one() {
    testing::reset();
    testing::answer("GET", "http://10.0.0.22/goform/formMainZone_MainZoneXml.xml", 200, "<html>router</html>");
    assert!(matches!(source("10.0.0.22").describe(), Err(Error::Invalid(_))));
    new_receiver("10.0.0.23", "AAA");
    let moved: Denon = testing::open(json!({"host": "10.0.0.23", "device_id": "bbb"}), None);
    assert!(matches!(moved.describe(), Err(Error::Unreachable(m)) if m.contains("another")));
    assert!(Denon::open(json!({"host": "http://x"}), None).is_err());
}

#[test]
fn found_by_its_heos_announce() {
    testing::reset();
    new_receiver("10.0.0.24", "CCC");
    let f = Denon::identify("10.0.0.24", Some(&json!({"service": "_heos-audio._tcp", "name": "Salon"}))).unwrap();
    assert_eq!(f.model, "AVC-X3700H");
    assert_eq!(f.device_id.as_deref(), Some("ccc"));
    // A HEOS speaker answers no receiver page.
    assert!(Denon::identify("10.0.0.25", Some(&json!({"service": "_heos-audio._tcp"}))).is_none());
}

#[test]
fn nothing_of_another_installation_shows() {
    testing::reset();
    old_receiver("10.0.1.20");
    new_receiver("10.0.2.20", "THEIRS");
    let mine = source("10.0.1.20");
    mine.describe().unwrap();
    mine.read().unwrap();
    mine.act("main", "media.tv", "set", &params(json!({"muted": false}))).unwrap();
    assert!(testing::requests().iter().all(|r| r.contains("10.0.1.20")), "{:?}", testing::requests());
}
