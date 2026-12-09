use super::*;
use breezone_module_sdk::testing;

const MANIFEST: &str = include_str!("../manifest.json");
const IDENTIFIER: &str = "1234abcd-0000-4000-8000-00000000beef";
const USER: &str = "1234abcd00004000800000000000beef";
const GIVEN: &str = "feedfacefeedfacefeedfacefeedface";

fn opened(product_type: u8, device: &str) -> Vec<u8> {
    let mut m = vec![protocol::OPENED_CLIENT, 0, 0, 0, 0, 0, 0, 0, product_type, 2, 8, 0, 0, 0];
    m.extend_from_slice(device.as_bytes());
    m.extend_from_slice(&[0x00, 0x02]);
    assert_eq!(m.len(), protocol::OPENED_LEN);
    m
}

/// The 20 registers of a stove burning at 60 %, 21.5 °C in the room for 19 °C wanted.
fn registers() -> Vec<u16> {
    let mut r = vec![0u16; 20];
    r[0] = 1; // automatic, on
    r[1] = 190;
    r[4] = 1; // silence
    r[6] = (60 << 8) | 5; // 60 %, burning
    r[7] = 215;
    r[8] = 190;
    r[15] = 214;
    r[16] = 180;
    r[17] = 1424;
    r[19] = 0x0FFF; // no radio probe
    r
}

fn answer(kind: u8, transaction: u16, pdu: &[u8]) -> Vec<u8> {
    let mut m = vec![kind];
    m.extend_from_slice(&transaction.to_be_bytes());
    m.extend_from_slice(&[0, 0]);
    m.extend_from_slice(&(pdu.len() as u16 + 1).to_be_bytes());
    m.push(1);
    m.extend_from_slice(pdu);
    m
}

fn read_answer(regs: &[u16]) -> Vec<u8> {
    let mut pdu = vec![0x04, (regs.len() * 2) as u8];
    for r in regs {
        pdu.extend_from_slice(&r.to_be_bytes());
    }
    answer(protocol::DATA_RESPONSE_CLIENT, protocol::READ_TRANSACTION, &pdu)
}

/// A MyHoben service that opens the stove `product_type`, answers its readings and echoes its
/// commands; its answers cut in pieces of `piece` bytes, after a ping.
fn service(product_type: u8, piece: usize) {
    testing::answer_sent(move |_, data| {
        let whole = match data[0] {
            protocol::OPEN_CLIENT => [vec![protocol::PING], opened(product_type, GIVEN)].concat(),
            protocol::DATA_REQUEST_CLIENT if data[8] == 0x04 => read_answer(&registers()),
            protocol::DATA_REQUEST_CLIENT if data[8] == 0x06 => answer(protocol::DATA_RESPONSE_CLIENT, protocol::COMMAND_TRANSACTION, &data[8..]),
            _ => return vec![],
        };
        whole.chunks(piece).map(<[u8]>::to_vec).collect()
    });
}

fn stove(extra: Value) -> Stove {
    let mut config = json!({"override_minutes": null, "code": null});
    if let (Some(c), Some(e)) = (config.as_object_mut(), extra.as_object()) {
        c.extend(e.clone());
    }
    testing::open(config, Some(json!({"identifier": IDENTIFIER})))
}

fn sent_of(kind: u8) -> Vec<Vec<u8>> {
    testing::sent().into_iter().map(|(_, d)| d).filter(|d| d[0] == kind).collect()
}

#[test]
fn a_v4_stove_is_read_and_fits_its_traits() {
    testing::reset();
    service(5, 1000);
    let s = stove(json!({}));
    let states = testing::check(&s, MANIFEST);
    let stove = &states[STOVE];
    assert_eq!(stove["on"], true);
    assert_eq!(stove["mode"], "heating");
    assert_eq!(stove["demand"], true);
    assert_eq!(stove["room_temp"], 21.5);
    assert_eq!(stove["setpoint"], 19.0);
    assert_eq!(states[POWER]["value"], 60.0);
    assert_eq!(states[SMOKE]["value"], 142.4);
    assert_eq!(states[STATE]["text"], "Combustion");
    assert_eq!(states[VENTILATION]["text"], "Silence");
    assert_eq!(states[MODE]["text"], "Automatique");
    assert_eq!(states[FAULT]["text"], "Aucun");
    let read = protocol::read_input(1024, 20);
    assert_eq!(read, [0x0D, 0xFF, 0xFF, 0, 0, 0, 6, 1, 0x04, 0x04, 0x00, 0x00, 0x14]);
    assert!(testing::sent().iter().any(|(_, d)| *d == read));
}

#[test]
fn the_client_id_the_service_gives_is_kept_for_the_next_openings() {
    testing::reset();
    service(5, 1000);
    let s = stove(json!({}));
    s.read().unwrap();
    s.read().unwrap();
    let opens = sent_of(protocol::OPEN_CLIENT);
    assert_eq!(opens.len(), 2);
    // The identifier without dashes, the app's build, the client: 32 zeros the first time.
    assert_eq!(&opens[0][1..33], USER.as_bytes());
    assert_eq!(&opens[0][33..37], &[0x00, 0x01, 34, 0]);
    assert_eq!(&opens[0][37..69], "0".repeat(32).as_bytes());
    assert_eq!(&opens[1][37..69], GIVEN.as_bytes());
}

#[test]
fn answers_in_pieces_are_put_back_together_and_pings_answered() {
    testing::reset();
    service(5, 3);
    let states: std::collections::HashMap<_, _> = stove(json!({})).read().unwrap().into_iter().collect();
    assert_eq!(states[STOVE]["room_temp"], 21.5);
    assert_eq!(sent_of(protocol::PONG).len(), 1);
}

#[test]
fn the_service_asks_a_code_to_authorise_breezone() {
    testing::reset();
    testing::answer_sent(|_, data| match data[0] {
        protocol::OPEN_CLIENT => vec![vec![protocol::DEVICE_AUTH_REQ]],
        protocol::DEVICE_AUTH_RES => vec![opened(5, GIVEN)],
        protocol::DATA_REQUEST_CLIENT => vec![read_answer(&registers())],
        _ => vec![],
    });
    let Err(Error::Invalid(m)) = stove(json!({})).read() else { panic!("a code is wanted") };
    assert!(m.contains("code d'autorisation"), "{m}");
    stove(json!({"code": 4321})).read().unwrap();
    assert_eq!(sent_of(protocol::DEVICE_AUTH_RES), [vec![0x30, 0xE1, 0x10]]);
}

#[test]
fn a_refusal_of_the_service_says_why() {
    testing::reset();
    testing::answer_sent(|_, _| vec![vec![protocol::CLOSE_CLIENT, 2]]);
    let Err(Error::Invalid(m)) = stove(json!({})).read() else { panic!("refused") };
    assert!(m.contains("identifiant"), "{m}");
}

#[test]
fn a_stove_of_another_profile_is_not_read_and_says_what_it_is() {
    testing::reset();
    service(3, 1000);
    let Err(Error::Unsupported(m)) = stove(json!({})).read() else { panic!("not V4") };
    assert!(m.contains("type 3") && m.contains("8.2"), "{m}");
    assert!(sent_of(protocol::DATA_REQUEST_CLIENT).is_empty(), "nothing asked of a stove it does not know");
}

#[test]
fn a_setpoint_is_an_override_of_the_app() {
    testing::reset();
    service(5, 1000);
    let s = stove(json!({"override_minutes": 120}));
    let params = json!({"setpoint": 21.3});
    s.act(STOVE, "climate.zone", "set", params.as_object().unwrap()).unwrap();
    let writes = sent_of(protocol::DATA_REQUEST_CLIENT);
    assert_eq!(
        writes,
        [
            protocol::write_single(1281, 215), // half a degree steps
            protocol::write_single(1282, 0),
            protocol::write_single(1283, 120),
        ]
    );
    assert_eq!(writes[0], [0x0D, 0xFF, 0xF0, 0, 0, 0, 6, 1, 0x06, 0x05, 0x01, 0x00, 0xD7]);
    assert_eq!(testing::changed_count(), 1);
}

#[test]
fn switching_the_stove_on_or_off_is_not_offered_yet() {
    testing::reset();
    service(5, 1000);
    let s = stove(json!({}));
    for params in [json!({"on": false}), json!({"mode": "stop"})] {
        assert!(matches!(s.act(STOVE, "climate.zone", "set", params.as_object().unwrap()), Err(Error::Unsupported(_))));
    }
    assert!(matches!(s.act(STOVE, "climate.zone", "set", json!({"setpoint": 35.0}).as_object().unwrap()), Err(Error::Invalid(_))));
    assert!(testing::sent().is_empty(), "nothing sent");
}

#[test]
fn a_command_the_stove_refuses_is_an_error() {
    testing::reset();
    testing::answer_sent(|_, data| match data[0] {
        protocol::OPEN_CLIENT => vec![opened(5, GIVEN)],
        protocol::DATA_REQUEST_CLIENT => vec![answer(protocol::DATA_RESPONSE_CLIENT, protocol::COMMAND_TRANSACTION, &[0x86, 0x02])],
        _ => vec![],
    });
    let Err(Error::Invalid(m)) = stove(json!({})).act(STOVE, "climate.zone", "set", json!({"setpoint": 20.0}).as_object().unwrap()) else { panic!("refused") };
    assert!(m.contains("exception Modbus 2"), "{m}");
}

#[test]
fn the_identifier_is_checked() {
    assert_eq!(protocol::user_guid(IDENTIFIER).as_deref(), Some(USER));
    assert_eq!(protocol::user_guid(&IDENTIFIER.to_uppercase()).as_deref(), Some(USER));
    assert_eq!(protocol::user_guid("1234"), None);
    assert!(Stove::open(json!({}), Some(json!({"identifier": "pas un identifiant"}))).is_err());
    assert!(Stove::open(json!({"override_minutes": 5}), Some(json!({"identifier": IDENTIFIER}))).is_err());
}

#[test]
fn a_probe_without_a_value_and_a_stove_that_is_off() {
    let mut r = registers();
    r[0] = 0;
    r[6] = 0;
    r[7] = 0x0FFF;
    let v = V4::parse(&r).unwrap();
    let states: std::collections::HashMap<_, _> = states(&v).into_iter().collect();
    assert_eq!(states[STOVE]["on"], false);
    assert_eq!(states[STOVE]["mode"], "stop");
    assert_eq!(states[STOVE]["demand"], false);
    assert!(!states[STOVE].contains_key("room_temp"));
    assert_eq!(states[STATE]["text"], "Arrêt");
}

#[test]
fn a_notification_of_the_service_is_read_past() {
    let mut buf = answer(protocol::DATA_UPDATED, 0x1234, &[0x04, 0x02, 0x00, 0x01]);
    // DataUpdated has four bytes of its own before its frame.
    buf.splice(1..1, [9, 9, 9, 9]);
    let (m, len) = protocol::next(&buf).unwrap().unwrap();
    assert_eq!(len, buf.len());
    let Message::Data(a) = m else { panic!("data") };
    assert_eq!(a.transaction, 0x1234);
    assert_eq!(a.registers(), Some(vec![1]));
    assert_eq!(protocol::next(&[0x42]), Err(0x42));
}
