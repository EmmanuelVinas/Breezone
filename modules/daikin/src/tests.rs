use super::*;
use breezone_module_sdk::testing;

const MANIFEST: &str = include_str!("../manifest.json");

const CONTROL: &str = "ret=OK,pow=1,mode=4,adv=,stemp=21.0,shum=0,dt1=25.0,dt2=M,dt3=24.0,dt4=21.0,dt5=21.0,dt7=25.0,dh1=AUTO,dh2=50,dh3=0,dh4=0,dh5=0,dh7=AUTO,dhh=50,b_mode=4,b_stemp=21.0,b_shum=0,alert=255,f_rate=5,f_dir=0,b_f_rate=5,b_f_dir=0,dfr1=5,dfr2=5,dfr3=5,dfr4=5,dfr5=5,dfr6=5,dfr7=5,dfrh=5,dfd1=0,dfd2=0,dfd3=0,dfd4=0,dfd5=0,dfd6=0,dfd7=0,dfdh=0";

fn at(host_: &str, mac: &str, name: &str, control: &str) {
    let encoded: String = name.bytes().map(|b| format!("%{b:02x}")).collect();
    testing::answer(
        "GET",
        &format!("http://{host_}/common/basic_info"),
        200,
        format!("ret=OK,type=aircon,reg=eu,dst=1,ver=1_14_68,rev=C3FF8A6,pow=1,err=0,location=0,name={encoded},icon=0,method=home only,port=30050,id=,pw=,lpw_flag=0,adp_kind=3,pv=3.20,cpv=3,cpv_minor=20,led=1,en_setzone=1,mac={mac},adp_mode=run,en_hol=0,grp_name=,en_grp=0"),
    );
    testing::answer("GET", &format!("http://{host_}/aircon/get_control_info"), 200, control.to_string());
    testing::answer("GET", &format!("http://{host_}/aircon/get_sensor_info"), 200, "ret=OK,htemp=19.5,hhum=-,otemp=7.0,err=0,cmpfreq=32");
    testing::answer("GET", &format!("http://{host_}/aircon/set_control_info"), 200, "ret=OK,adv=");
}

fn source(host_: &str) -> Daikin {
    testing::open(json!({"host": host_}), None)
}

fn params(v: Value) -> State {
    v.as_object().unwrap().clone()
}

fn last_order(host_: &str) -> String {
    testing::requests().into_iter().rev().find(|r| r.contains(host_) && r.contains("set_control_info")).unwrap().rsplit('?').next().unwrap().to_string()
}

#[test]
fn answers_and_speeds() {
    let f = fields("ret=OK,name=%53%61%6c%6f%6e,x=%zz");
    assert_eq!((f["name"].as_str(), f["x"].as_str()), ("Salon", "%zz"));
    assert_eq!((speed_of("A"), speed_of("5"), speed_of("9")), (Some(0), Some(60), None));
    assert_eq!((rate_of(0), rate_of(60), rate_of(100), rate_of(30)), ("A".to_string(), "5".to_string(), "7".to_string(), "4".to_string()));
}

#[test]
fn a_unit_heating() {
    testing::reset();
    at("10.0.0.80", "A408EA000001", "Séjour", CONTROL);
    let d = source("10.0.0.80");
    let desc = d.describe().unwrap();
    assert_eq!((desc.identity.as_deref(), desc.devices[0].name.as_str(), desc.firmware.as_deref()), (Some("daikin-a408ea000001"), "Séjour", Some("1.14.68")));
    let states = testing::check(&d, MANIFEST);
    assert_eq!(states["unit"], params(json!({"on": true, "mode": "heating", "room_temp": 19.5, "setpoint": 21.0, "speed": 60, "demand": true})));
}

#[test]
fn orders_send_the_whole_state() {
    testing::reset();
    at("10.0.0.81", "A1", "x", CONTROL);
    let d = source("10.0.0.81");
    d.act("unit", "climate.zone", "set", &params(json!({"setpoint": 22.3}))).unwrap();
    assert_eq!(last_order("10.0.0.81"), "pow=1&mode=4&stemp=22.5&shum=0&f_rate=5&f_dir=0");
    // Cooling takes the setpoint the unit keeps for cooling.
    d.act("unit", "climate.zone", "set", &params(json!({"mode": "cooling", "speed": 0}))).unwrap();
    assert_eq!(last_order("10.0.0.81"), "pow=1&mode=3&stemp=24.0&shum=0&f_rate=A&f_dir=0");
    d.act("unit", "climate.zone", "set", &params(json!({"mode": "dry"}))).unwrap();
    assert_eq!(last_order("10.0.0.81"), "pow=1&mode=2&stemp=M&shum=50&f_rate=5&f_dir=0");
    d.act("unit", "climate.zone", "set", &params(json!({"mode": "stop"}))).unwrap();
    assert_eq!(last_order("10.0.0.81"), "pow=0&mode=4&stemp=21.0&shum=0&f_rate=5&f_dir=0");
    assert!(matches!(d.act("unit", "climate.zone", "set", &params(json!({"mode": "aux_heating"}))), Err(Error::Unsupported(_))));
}

#[test]
fn off_and_found_on_the_network() {
    testing::reset();
    at("10.0.0.82", "A408EA000002", "Chambre", &CONTROL.replace("pow=1", "pow=0"));
    let states = testing::check(&source("10.0.0.82"), MANIFEST);
    assert_eq!((states["unit"]["mode"].clone(), states["unit"]["demand"].clone()), (json!("stop"), json!(false)));
    let found = Daikin::identify("10.0.0.82", None).unwrap();
    assert_eq!((found.device_id.as_deref(), found.note.as_deref()), (Some("a408ea000002"), Some("« Chambre »")));
    assert!(Daikin::identify("10.0.0.99", None).is_none());
    let other: Daikin = testing::open(json!({"host": "10.0.0.82", "device_id": "A408EA0000FF"}), None);
    assert!(other.describe().is_err());
}

#[test]
fn two_installations_see_only_their_own_unit() {
    testing::reset();
    at("10.0.0.83", "AA", "Maison A", CONTROL);
    at("10.0.0.84", "BB", "Maison B", CONTROL);
    let a = source("10.0.0.83");
    assert_eq!(a.describe().unwrap().devices[0].name, "Maison A");
    assert_eq!(source("10.0.0.84").describe().unwrap().devices[0].name, "Maison B");
    a.act("unit", "climate.zone", "set", &params(json!({"on": false}))).unwrap();
    assert!(testing::requests().iter().all(|r| !(r.contains("10.0.0.84") && r.contains("set_control_info"))));
}
