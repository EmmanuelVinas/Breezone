use super::*;
use breezone_module_sdk::testing;
use std::collections::HashMap;
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");

type Map = Rc<RefCell<HashMap<(u8, u16), u16>>>;
/// A unit: its number, where its chain starts, and its models (id, registers).
type Unit = (u8, u16, Vec<(u16, Vec<u16>)>);

fn text(s: &str, regs: usize) -> Vec<u16> {
    let mut b = s.as_bytes().to_vec();
    b.resize(regs * 2, 0);
    b.chunks(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect()
}

fn acc32(v: u32) -> [u16; 2] {
    [(v >> 16) as u16, v as u16]
}

fn common(manufacturer: &str, model: &str, version: &str, serial: &str) -> Vec<u16> {
    let mut d = vec![];
    d.extend(text(manufacturer, 16));
    d.extend(text(model, 16));
    d.extend(text("", 8));
    d.extend(text(version, 8));
    d.extend(text(serial, 16));
    d.extend([1, 0x8000]);
    d
}

/// A Fronius Symo GEN24 with a BYD battery, at midday: inverter (103), MPPT with the battery's
/// inputs (160), storage (124); its smart meter on unit 200 (203).
fn gen24() -> Vec<Unit> {
    let mut inverter = vec![0u16; 50];
    inverter[0] = 1234; // A, scale -2
    inverter[4] = (-2i16) as u16;
    inverter[8] = 2312; // PhVphA, scale -1
    inverter[11] = (-1i16) as u16;
    inverter[12] = 4321; // W
    inverter[13] = 0;
    inverter[14] = 5001; // Hz, scale -2
    inverter[15] = (-2i16) as u16;
    inverter[22..24].copy_from_slice(&acc32(12_345_678)); // Wh
    inverter[24] = 0;
    inverter[31] = 412; // TmpCab, scale -1
    inverter[35] = (-1i16) as u16;
    inverter[36] = 4;

    let mut mppt = vec![0u16; 8 + 4 * 20];
    mppt[0] = (-2i16) as u16; // DCA_SF
    mppt[1] = (-1i16) as u16; // DCV_SF
    mppt[2] = 0; // DCW_SF
    mppt[3] = 0; // DCWH_SF
    mppt[6] = 4;
    for (k, (name, a, v, w, wh)) in
        [("PV1", 655, 4120, 2700, 9_000_000u32), ("PV2", 410, 3950, 1620, 6_000_000), ("StCha 3", 0, 0, 1500, 1_000_000), ("StDisCha 4", 0, 0, 0, 900_000)].into_iter().enumerate()
    {
        let at = 8 + k * 20;
        mppt[at] = k as u16 + 1;
        mppt[at + 1..at + 9].copy_from_slice(&text(name, 8));
        mppt[at + 9] = a;
        mppt[at + 10] = v;
        mppt[at + 11] = w;
        mppt[at + 12..at + 14].copy_from_slice(&acc32(wh));
    }

    let mut storage = vec![0u16; 24];
    storage[5] = 2000; // MinRsvPct, scale -2: 20 %
    storage[6] = 6450; // ChaState, scale -2
    storage[9] = 4; // charging
    storage[19] = (-2i16) as u16;
    storage[20] = (-2i16) as u16;

    let mut meter = vec![0u16; 105];
    meter[5] = 2305; // PhV, scale -1
    meter[13] = (-1i16) as u16;
    meter[16] = (-850i16) as u16; // W: exporting
    meter[17] = (-300i16) as u16;
    meter[18] = (-250i16) as u16;
    meter[19] = (-300i16) as u16;
    meter[20] = 0;
    meter[36..38].copy_from_slice(&acc32(3_456_789)); // TotWhExp
    meter[44..46].copy_from_slice(&acc32(7_654_321)); // TotWhImp
    meter[52] = 0;

    vec![
        (1, 40000, vec![(1, common("Fronius", "Symo GEN24 6.0", "1.28.7-1", "34187654")), (103, inverter), (160, mppt), (124, storage)]),
        (200, 40000, vec![(1, common("Fronius", "Smart Meter TS 65A-3", "1.3", "41234567")), (203, meter)]),
    ]
}

/// A Modbus TCP device holding these units' SunSpec chains, which answers reads and writes.
fn device_at(addr: &str, units: Vec<Unit>) -> Map {
    let map: Map = Rc::default();
    for (unit, base, models) in units {
        let mut m = map.borrow_mut();
        let mut at = base;
        for r in MARKER {
            m.insert((unit, at), r);
            at += 1;
        }
        for (id, data) in models {
            m.insert((unit, at), id);
            m.insert((unit, at + 1), data.len() as u16);
            at += 2;
            for r in data {
                m.insert((unit, at), r);
                at += 1;
            }
        }
        m.insert((unit, at), END);
        m.insert((unit, at + 1), 0);
    }
    let regs = map.clone();
    testing::respond_exchange(addr, move |req| {
        let (t, unit, f) = ([req[0], req[1]], req[6], req[7]);
        let a = u16::from_be_bytes([req[8], req[9]]);
        let n = u16::from_be_bytes([req[10], req[11]]);
        let pdu = match f {
            3 => match (0..n).map(|i| regs.borrow().get(&(unit, a + i)).copied()).collect::<Option<Vec<u16>>>() {
                Some(v) => [vec![3, (n * 2) as u8], v.iter().flat_map(|r| r.to_be_bytes()).collect()].concat(),
                None => vec![0x83, 2],
            },
            6 => {
                regs.borrow_mut().insert((unit, a), n);
                req[7..12].to_vec()
            }
            _ => vec![f | 0x80, 1],
        };
        [t.to_vec(), vec![0, 0], ((pdu.len() + 1) as u16).to_be_bytes().to_vec(), vec![unit], pdu].concat()
    });
    map
}

fn source(host_: &str) -> SunSpec {
    testing::open(json!({"host": host_, "meter_unit": "200", "timezone": "Europe/Paris"}), None)
}

#[test]
fn modbus_frames() {
    assert_eq!(read_request(7, 1, 40000, 2), vec![0, 7, 0, 0, 0, 6, 1, 3, 0x9c, 0x40, 0, 2]);
    assert_eq!(write_request(8, 126, 40100, 1500), vec![0, 8, 0, 0, 0, 6, 126, 6, 0x9c, 0xa4, 0x05, 0xdc]);
    let answer = [0, 7, 0, 0, 0, 7, 1, 3, 4, 0x53, 0x75, 0x6e, 0x53];
    assert_eq!(registers_of(pdu_of(&answer, 7).unwrap(), 2).unwrap(), MARKER.to_vec());
    assert!(pdu_of(&answer, 8).is_err(), "another transaction");
    assert!(pdu_of(&[0, 7, 0, 0, 0, 3, 1, 0x83, 2], 7).unwrap_err().to_string().contains("exception 2"));
    let b = Block(&[0x8000, 0xffff, 0, 0]);
    assert_eq!((b.i16(0), b.u16(1), b.acc32(2)), (None, None, None), "not implemented");
}

#[test]
fn a_gen24_with_its_battery_and_meter() {
    testing::reset();
    testing::set_now(1_765_450_800); // 2025-12-11 12:00 in Paris
    device_at("192.168.1.60:502", gen24());
    let s = source("192.168.1.60");
    let states = testing::check(&s, MANIFEST);
    let d = s.describe().unwrap();
    assert_eq!((d.model.as_str(), d.firmware.as_deref(), d.identity.as_deref()), ("Fronius Symo GEN24 6.0", Some("1.28.7-1"), Some("34187654")));
    let refs: Vec<&str> = d.devices.iter().map(|d| d.reference.as_str()).collect();
    assert_eq!(refs, ["inverter", "pv:1", "pv:2", "meter", "battery", "battery/reserve"]);

    let inv = &states["inverter"];
    assert_eq!((inv["power"].clone(), inv["frequency"].clone(), inv["temperature"].clone(), inv["voltage"].clone()), (json!(4321.0), json!(50.01), json!(41.2), json!(231.2)));
    assert_eq!((inv["energy_total"].clone(), inv["energy_today"].clone(), inv["panels"].clone()), (json!(12345.678), json!(0.0), json!(2)));
    let pv1 = &states["pv:1"];
    assert_eq!((pv1["power"].clone(), pv1["voltage"].clone(), pv1["current"].clone()), (json!(2700.0), json!(412.0), json!(6.55)));
    let m = &states["meter"];
    assert_eq!(
        (m["power"].clone(), m["power_b"].clone(), m["energy_in"].clone(), m["energy_out"].clone(), m["voltage"].clone()),
        (json!(-850.0), json!(-250.0), json!(7654.321), json!(3456.789), json!(230.5))
    );
    let b = &states["battery"];
    assert_eq!((b["soc"].clone(), b["status"].clone(), b["power"].clone()), (json!(65), json!("charging"), json!(1500.0)), "StCha minus StDisCha");
    assert_eq!(states["battery/reserve"]["value"], 20.0);
}

#[test]
fn today_counts_from_the_start_of_the_day() {
    testing::reset();
    testing::set_now(1_765_450_800);
    let map = device_at("192.168.1.60:502", gen24());
    let s = source("192.168.1.60");
    s.describe().unwrap();
    assert_eq!(s.read().unwrap().into_iter().find(|(r, _)| r == "inverter").unwrap().1["energy_today"], 0.0, "first read of the day");
    // Two hours later the inverter gave 3.5 kWh more.
    let wh_at = s.models().unwrap().into_iter().find(|m| m.id == 103).unwrap().at + 22;
    let [hi, lo] = acc32(12_345_678 + 3_500);
    map.borrow_mut().insert((1, wh_at), hi);
    map.borrow_mut().insert((1, wh_at + 1), lo);
    testing::set_now(1_765_450_800 + 7200);
    assert_eq!(s.read().unwrap().into_iter().find(|(r, _)| r == "inverter").unwrap().1["energy_today"], 3.5);
    // After midnight in Paris (23:00 UTC), the count starts again.
    testing::set_now(1_765_494_000 + 60);
    assert_eq!(s.read().unwrap().into_iter().find(|(r, _)| r == "inverter").unwrap().1["energy_today"], 0.0);
}

#[test]
fn sets_the_battery_reserve() {
    testing::reset();
    let map = device_at("192.168.1.60:502", gen24());
    let s = source("192.168.1.60");
    s.describe().unwrap();
    s.act("battery/reserve", "generic.number", "set", &State::from_iter([("value".to_string(), json!(35))])).unwrap();
    let at = s.models().unwrap().into_iter().find(|m| m.id == 124).unwrap().at + 5;
    assert_eq!(map.borrow()[&(1, at)], 3500, "35 % at the scale -2");
    assert!(s.act("battery/reserve", "generic.number", "set", &State::from_iter([("value".to_string(), json!(101))])).is_err());
    assert!(s.act("inverter", "energy.power", "set", &State::new()).is_err());
}

#[test]
fn a_chain_at_another_base_and_no_meter() {
    testing::reset();
    let mut units = gen24();
    units.truncate(1);
    units[0].1 = 0;
    units[0].2.retain(|(id, _)| *id != 124);
    device_at("192.168.1.61:1502", units);
    let s: SunSpec = testing::open(json!({"host": "192.168.1.61", "port": "1502", "meter_unit": 200}), None);
    let d = s.describe().unwrap();
    let refs: Vec<&str> = d.devices.iter().map(|d| d.reference.as_str()).collect();
    assert_eq!(refs, ["inverter", "pv:1", "pv:2"], "the battery's inputs are not panels; no meter answers on 200");
}

#[test]
fn not_sunspec() {
    testing::reset();
    device_at("192.168.1.62:502", vec![]);
    let s = source("192.168.1.62");
    assert!(s.describe().unwrap_err().to_string().contains("no SunSpec"));
    assert!(SunSpec::identify("192.168.1.62", None).is_none());
    assert!(SunSpec::open(json!({"host": "a b"}), None).is_err());
}

#[test]
fn identifies_on_the_network() {
    testing::reset();
    device_at("192.168.1.60:502", gen24());
    let f = SunSpec::identify("192.168.1.60", None).unwrap();
    assert_eq!((f.model.as_str(), f.device_id.as_deref()), ("Fronius Symo GEN24 6.0", Some("34187654")));
}

#[test]
fn nothing_of_another_installation() {
    testing::reset();
    testing::set_now(1_765_450_800);
    device_at("192.168.1.60:502", gen24());
    let mut other = gen24();
    other[0].2[0].1 = common("SolarEdge", "SE5000H", "4.18", "7E123456");
    device_at("10.0.0.60:502", other);
    let a = source("192.168.1.60");
    a.read().unwrap();
    let store_a = testing::swap_store(HashMap::new());
    assert!(store_a.keys().any(|k| k.starts_with("day:")));
    let before = testing::exchanged().len();
    let b = source("10.0.0.60");
    let d = b.describe().unwrap();
    assert_eq!(d.identity.as_deref(), Some("7E123456"));
    b.read().unwrap();
    assert!(testing::exchanged()[before..].iter().all(|(u, _)| u.contains("10.0.0.60")));
    let store_b = testing::swap_store(store_a);
    assert!(!store_b.is_empty() && store_b.keys().all(|k| k.starts_with("day:")), "B counts its own day, in its own store");
}
