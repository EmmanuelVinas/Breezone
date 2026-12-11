//! Spain's regulated tariff, the PVPC 2.0TD (`tariff.offers@1`), without an account: the price of
//! each hour, published the day before (around 20:15) by REE, as Home Assistant's
//! `pvpc_hourly_pricing` reads it without a token.
//!
//!   GET https://api.esios.ree.es/archives/70/download_json?locale=es&date=2026-12-10
//!       → {"PVPC": [{"Dia": "10/12/2026", "Hora": "00-01", "PCB": "194,30", "CYM": "194,30", …}]}
//!
//! One row per hour of the local day (23 or 25 when the clocks change), in order; `PCB` is the
//! price of the peninsula, `CYM` of Ceuta and Melilla, per MWh, taxes excluded. The bill adds the
//! electricity tax (5.11269632 %) then the VAT (21 %; the IPSI of 1 % in Ceuta and Melilla).
//! Each hour is named after its period of the 2.0TD: punta (10–14 h, 18–22 h), llano (8–10 h,
//! 14–18 h, 22–24 h) and valle (the night, the week-ends; the national holidays are not known
//! here and keep the periods of their day of the week).

use breezone_module_sdk::{host, json, module, Error, Result, Service, Value};
use chrono::{Datelike, Days, Duration, NaiveDate, Weekday};

const ESIOS: &str = "https://api.esios.ree.es/archives/70/download_json";
/// The electricity tax.
const IEE: f64 = 0.051_126_963_2;

fn offers() -> Value {
    let zone = json!({
        "name": "zone", "type": "enum", "values": ["peninsula", "ceuta_melilla"], "optional": true,
        "value_labels": {
            "peninsula": {"fr": "Péninsule, Baléares et Canaries", "en": "Peninsula, Balearic and Canary Islands", "es": "Península, Baleares y Canarias"},
            "ceuta_melilla": {"fr": "Ceuta et Melilla", "en": "Ceuta and Melilla", "es": "Ceuta y Melilla"}
        },
        "label": {"fr": "Zone", "en": "Zone", "es": "Zona"}
    });
    json!([{
        "id": "pvpc",
        "name": {"fr": "PVPC 2.0TD", "en": "PVPC 2.0TD", "es": "PVPC 2.0TD"},
        "supplier": "Comercializadora de referencia",
        "countries": ["ES"],
        "dynamic": true,
        "params": [zone]
    }])
}

/// The last Sunday of a month.
fn last_sunday(year: i32, month: u32) -> NaiveDate {
    let mut d = NaiveDate::from_ymd_opt(year, month, 31).unwrap_or_default();
    while d.weekday() != Weekday::Sun {
        d = d.pred_opt().unwrap_or(d);
    }
    d
}

/// The offset of the time of the peninsula at a moment (UTC seconds): summer time from 01:00 UTC
/// on the last Sunday of March to 01:00 UTC on the last Sunday of October.
fn offset(ts: i64) -> i64 {
    let year = chrono::DateTime::from_timestamp(ts, 0).unwrap_or_default().year();
    let change = |month| last_sunday(year, month).and_hms_opt(1, 0, 0).unwrap_or_default().and_utc().timestamp();
    if ts >= change(3) && ts < change(10) {
        7200
    } else {
        3600
    }
}

/// The local midnight of a day in Spain (peninsula), in UTC seconds.
fn midnight(day: NaiveDate) -> i64 {
    let utc = day.and_hms_opt(0, 0, 0).unwrap_or_default().and_utc().timestamp();
    utc - offset(utc - 3600)
}

/// The period of the 2.0TD of a local hour.
fn period(day: NaiveDate, local_hour: u32) -> &'static str {
    if matches!(day.weekday(), Weekday::Sat | Weekday::Sun) {
        return "Valle";
    }
    match local_hour {
        0..=7 => "Valle",
        10..=13 | 18..=21 => "Punta",
        _ => "Llano",
    }
}

fn rfc3339(ts: i64) -> String {
    chrono::DateTime::from_timestamp(ts, 0).unwrap_or_default().format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

/// The prices of a day from the archive: per kWh, taxes included.
fn day_prices(day: NaiveDate, body: &Value, ceuta: bool) -> Vec<Value> {
    let (key, vat) = if ceuta { ("CYM", 0.01) } else { ("PCB", 0.21) };
    let start = midnight(day);
    let next = midnight(day + Days::new(1));
    let mut out = vec![];
    for (i, row) in body["PVPC"].as_array().into_iter().flatten().enumerate() {
        let Some(mwh) = row[key].as_str().and_then(|v| v.trim().replace(',', ".").parse::<f64>().ok()) else { continue };
        let at = start + i as i64 * 3600;
        if at >= next {
            break;
        }
        let hour = chrono::Timelike::hour(&chrono::DateTime::from_timestamp(at + offset(at), 0).unwrap_or_default().naive_utc());
        let price = mwh / 1000.0 * (1.0 + IEE) * (1.0 + vat);
        out.push(json!({"start": rfc3339(at), "end": rfc3339(at + 3600), "price": (price * 100_000.0).round() / 100_000.0, "name": period(day, hour)}));
    }
    out
}

fn day(params: &Value, key: &str) -> Result<NaiveDate> {
    params[key].as_str().and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok()).ok_or_else(|| Error::Invalid(format!("`{key}`: YYYY-MM-DD expected")))
}

/// The prices from `from` to `until`: a day not published yet is left out.
fn prices(params: &Value) -> Result<Value> {
    let (from, until) = (day(params, "from")?, day(params, "until")?);
    if until < from || until - from > Duration::days(31) {
        return Err(Error::Invalid("from 1 to 31 days".into()));
    }
    let ceuta = params["params"]["zone"] == "ceuta_melilla";
    let mut out = vec![];
    let mut last_error = None;
    let mut d = from;
    while d <= until {
        match host::get_json(&format!("{ESIOS}?locale=es&date={d}"), 20_000) {
            Ok((200, body)) => out.extend(day_prices(d, &body, ceuta)),
            Ok((status, _)) => last_error = Some(Error::Unreachable(format!("REE: {status}"))),
            Err(e) => last_error = Some(e),
        }
        d = d + Days::new(1);
    }
    match (out.is_empty(), last_error) {
        (true, Some(e)) => Err(e),
        _ => Ok(Value::Array(out)),
    }
}

pub struct Pvpc;

impl Service for Pvpc {
    fn query(contract: &str, query: &str, params: Value) -> Result<Value> {
        match (contract, query) {
            ("tariff.offers@1", "offers") => Ok(offers()),
            ("tariff.offers@1", "prices") => prices(&params),
            _ => Err(Error::Unsupported(format!("{contract} {query}"))),
        }
    }
}

module!(service: Pvpc);

#[cfg(test)]
mod tests {
    use super::*;
    use breezone_module_sdk::testing;

    fn archive(day: &str, hours: usize) -> Value {
        let rows: Vec<Value> = (0..hours).map(|h| json!({"Dia": day, "Hora": format!("{h:02}-{:02}", h + 1), "PCB": format!("{},50", 100 + h), "CYM": "50,00"})).collect();
        json!({"PVPC": rows})
    }

    #[test]
    fn the_hours_of_a_day_with_taxes() {
        testing::reset();
        testing::answer_json("GET", "date=2026-12-10", &archive("10/12/2026", 24));
        testing::answer("GET", "date=2026-12-11", 404, b"".to_vec());
        let v = Pvpc::query("tariff.offers@1", "prices", json!({"offer": "pvpc", "from": "2026-12-10", "until": "2026-12-11", "currency": "EUR"})).unwrap();
        let list = v.as_array().unwrap();
        assert_eq!(list.len(), 24, "the 11th is not published yet");
        // Midnight in Madrid in winter is 23:00 UTC the day before.
        assert_eq!(list[0]["start"], "2026-12-09T23:00:00Z");
        assert_eq!(list[0]["end"], "2026-12-10T00:00:00Z");
        assert_eq!(list[0]["price"], json!(0.12782), "100.50 €/MWh, electricity tax and VAT");
        assert_eq!(list[0]["name"], "Valle");
        assert_eq!(list[10]["name"], "Punta", "a Thursday at 10:00");
        assert_eq!(list[9]["name"], "Llano");
        let ceuta =
            Pvpc::query("tariff.offers@1", "prices", json!({"offer": "pvpc", "from": "2026-12-10", "until": "2026-12-10", "currency": "EUR", "params": {"zone": "ceuta_melilla"}}))
                .unwrap();
        assert_eq!(ceuta[0]["price"], json!(0.05308));
        assert!(testing::requests().iter().any(|r| r.contains("api.esios.ree.es/archives/70/download_json?locale=es&date=2026-12-10")), "{:?}", testing::requests());
    }

    #[test]
    fn a_week_end_is_off_peak_and_summer_starts_at_22_utc() {
        testing::reset();
        testing::answer_json("GET", "date=2026-07-04", &archive("04/07/2026", 24));
        let v = prices(&json!({"from": "2026-07-04", "until": "2026-07-04"})).unwrap();
        assert_eq!(v[0]["start"], "2026-07-03T22:00:00Z");
        assert!(v.as_array().unwrap().iter().all(|h| h["name"] == "Valle"), "a Saturday");
    }

    #[test]
    fn the_day_the_clocks_go_back_has_25_hours() {
        testing::reset();
        testing::answer_json("GET", "date=2026-10-25", &archive("25/10/2026", 25));
        let v = prices(&json!({"from": "2026-10-25", "until": "2026-10-25"})).unwrap();
        let list = v.as_array().unwrap();
        assert_eq!(list.len(), 25);
        assert_eq!((list[0]["start"].as_str(), list[24]["end"].as_str()), (Some("2026-10-24T22:00:00Z"), Some("2026-10-25T23:00:00Z")));
    }

    #[test]
    fn nothing_published_is_an_error() {
        testing::reset();
        testing::answer("GET", "download_json", 503, b"".to_vec());
        assert!(prices(&json!({"from": "2026-12-10", "until": "2026-12-10"})).is_err());
        assert!(prices(&json!({"from": "2026-12-10", "until": "2026-01-10"})).is_err());
    }
}
