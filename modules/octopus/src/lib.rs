//! Octopus Energy in the United Kingdom (`tariff.offers@1`), without an account: the products it
//! sells and the prices of each region, from its public API.
//!
//!   GET https://api.octopus.energy/v1/products/?brand=OCTOPUS_ENERGY&is_business=false
//!       → {results: [{code: "AGILE-24-10-01", direction: "IMPORT", is_variable, available_to…}]}
//!   GET …/v1/products/{product}/electricity-tariffs/E-1R-{product}-{region}/standard-unit-rates/
//!       ?period_from&period_to → {results: [{value_inc_vat (pence), valid_from, valid_to (UTC)…}], next}
//!   GET …/standing-charges/ → {results: [{value_inc_vat (pence a day), valid_from, valid_to}]}
//!
//! Agile changes every half hour (published the day before, around 16:00); Go and Cosy give one
//! rate per window of the day; Flexible one rate for weeks (`valid_to` null: until further
//! notice). The code of a product changes with each version: the newest variable one of each
//! offer is taken.

use breezone_module_sdk::{host, json, module, Error, Result, Service, Value};
use chrono::{Days, NaiveDate};

const API: &str = "https://api.octopus.energy/v1";

/// The offers: (id, prefix of the product code, names).
const OFFERS: [(&str, &str, &str); 4] =
    [("agile", "AGILE-", "Agile Octopus"), ("go", "GO-VAR-", "Octopus Go"), ("cosy", "COSY-", "Cosy Octopus"), ("flexible", "VAR-", "Flexible Octopus")];

/// The regions of the distribution networks (the letter of the tariff codes).
const REGIONS: [(&str, &str); 14] = [
    ("A", "Eastern England"),
    ("B", "East Midlands"),
    ("C", "London"),
    ("D", "Merseyside and North Wales"),
    ("E", "West Midlands"),
    ("F", "North East England"),
    ("G", "North West England"),
    ("H", "Southern England"),
    ("J", "South East England"),
    ("K", "South Wales"),
    ("L", "South West England"),
    ("M", "Yorkshire"),
    ("N", "South Scotland"),
    ("P", "North Scotland"),
];

fn offers() -> Value {
    let labels: breezone_module_sdk::Map<String, Value> =
        REGIONS.iter().map(|(l, n)| (l.to_string(), json!({"fr": format!("{l} · {n}"), "en": format!("{l} · {n}"), "es": format!("{l} · {n}")}))).collect();
    let region = json!({
        "name": "region", "type": "enum", "values": REGIONS.iter().map(|(l, _)| *l).collect::<Vec<_>>(), "value_labels": labels,
        "label": {"fr": "Région (lettre du tarif sur la facture)", "en": "Region (letter of the tariff on the bill)", "es": "Región (letra de la tarifa en la factura)"}
    });
    Value::Array(OFFERS.iter().map(|(id, _, name)| json!({"id": id, "name": {"fr": name, "en": name, "es": name}, "supplier": "Octopus Energy", "countries": ["GB"], "dynamic": true, "params": [region]})).collect())
}

fn get(url: &str) -> Result<Value> {
    let (status, body) = host::get_json(url, 20_000)?;
    if !(200..300).contains(&status) {
        return Err(Error::Unreachable(format!("Octopus: {status} for {url}")));
    }
    Ok(body)
}

/// The code of the newest variable product of an offer, for import.
fn product(offer: &str) -> Result<String> {
    let prefix = OFFERS.iter().find(|(id, ..)| *id == offer).map(|(_, p, _)| *p).ok_or_else(|| Error::Invalid(format!("unknown offer {offer}")))?;
    let list = get(&format!("{API}/products/?brand=OCTOPUS_ENERGY&is_business=false"))?;
    let mut found: Vec<(&str, &str)> = list["results"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|p| p["direction"] == "IMPORT" && p["is_variable"] == true && p["available_to"].is_null())
        .filter_map(|p| Some((p["code"].as_str()?, p["available_from"].as_str().unwrap_or(""))))
        .filter(|(code, _)| code.starts_with(prefix) && !code.contains("OUTGOING") && !code.contains("FIX"))
        .collect();
    found.sort_by_key(|(_, from)| *from);
    found.last().map(|(code, _)| code.to_string()).ok_or_else(|| Error::Unreachable(format!("Octopus sells no {offer} product now")))
}

fn region(params: &Value) -> Result<String> {
    let r = params["params"]["region"].as_str().unwrap_or_default();
    REGIONS.iter().any(|(l, _)| *l == r).then(|| r.to_string()).ok_or_else(|| Error::Invalid("the region of the tariff is needed (A to P)".into()))
}

fn day(params: &Value, key: &str) -> Result<NaiveDate> {
    params[key].as_str().and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok()).ok_or_else(|| Error::Invalid(format!("`{key}`: YYYY-MM-DD expected")))
}

fn pounds(params: &Value) -> Result<()> {
    match params["currency"].as_str() {
        Some("GBP") | None => Ok(()),
        Some(c) => Err(Error::Invalid(format!("Octopus prices are in pounds, not {c}"))),
    }
}

/// The rates of a list (every page), those of direct debit when both are given.
fn rates(mut url: String) -> Result<Vec<Value>> {
    let mut out = vec![];
    for _ in 0..10 {
        let page = get(&url)?;
        out.extend(page["results"].as_array().cloned().unwrap_or_default());
        match page["next"].as_str() {
            Some(next) => url = next.to_string(),
            None => break,
        }
    }
    if out.iter().any(|r| r["payment_method"] == "DIRECT_DEBIT") {
        out.retain(|r| r["payment_method"].is_null() || r["payment_method"] == "DIRECT_DEBIT");
    }
    Ok(out)
}

fn tariff_url(product: &str, region: &str, what: &str) -> String {
    format!("{API}/products/{product}/electricity-tariffs/E-1R-{product}-{region}/{what}/")
}

/// The prices from `from` to `until` (local days: from 23:00 UTC the day before in summer).
fn prices(params: &Value) -> Result<Value> {
    pounds(params)?;
    let (from, until) = (day(params, "from")?, day(params, "until")?);
    let (start, end) = (format!("{}T23:00:00Z", from - Days::new(1)), format!("{}T00:00:00Z", until + Days::new(1)));
    let url = format!(
        "{}?period_from={start}&period_to={end}&page_size=1500",
        tariff_url(&product(params["offer"].as_str().unwrap_or_default())?, &region(params)?, "standard-unit-rates")
    );
    let mut out: Vec<Value> = rates(url)?
        .into_iter()
        .filter_map(|r| {
            let from = r["valid_from"].as_str()?.to_string();
            let to = r["valid_to"].as_str().map(str::to_string).unwrap_or_else(|| end.clone());
            let pence = r["value_inc_vat"].as_f64()?;
            Some(json!({"start": from, "end": to, "price": (pence * 1000.0).round() / 100_000.0}))
        })
        .collect();
    out.sort_by(|a, b| a["start"].as_str().cmp(&b["start"].as_str()));
    Ok(Value::Array(out))
}

/// The standing charge now, per month.
fn subscription(params: &Value) -> Result<Value> {
    pounds(params)?;
    let url = tariff_url(&product(params["offer"].as_str().unwrap_or_default())?, &region(params)?, "standing-charges");
    let now = chrono::DateTime::from_timestamp(host::now(), 0).unwrap_or_default().format("%Y-%m-%dT%H:%M:%SZ").to_string();
    let list = rates(url)?;
    let current = list
        .iter()
        .find(|r| r["valid_from"].as_str().is_some_and(|f| f <= now.as_str()) && r["valid_to"].as_str().is_none_or(|t| t > now.as_str()))
        .and_then(|r| r["value_inc_vat"].as_f64())
        .ok_or_else(|| Error::Unreachable("Octopus gives no standing charge now".into()))?;
    Ok(json!({"per_month": (current / 100.0 * 365.25 / 12.0 * 100.0).round() / 100.0}))
}

pub struct Octopus;

impl Service for Octopus {
    fn query(contract: &str, query: &str, params: Value) -> Result<Value> {
        match (contract, query) {
            ("tariff.offers@1", "offers") => Ok(offers()),
            ("tariff.offers@1", "prices") => prices(&params),
            ("tariff.offers@1", "subscription") => subscription(&params),
            _ => Err(Error::Unsupported(format!("{contract} {query}"))),
        }
    }
}

module!(service: Octopus);

#[cfg(test)]
mod tests {
    use super::*;
    use breezone_module_sdk::testing;

    fn products() -> Value {
        json!({"count": 5, "next": null, "results": [
            {"code": "AGILE-22-08-31", "direction": "IMPORT", "is_variable": true, "available_from": "2022-08-31T00:00:00+01:00", "available_to": "2024-10-01T00:00:00+01:00"},
            {"code": "AGILE-24-10-01", "direction": "IMPORT", "is_variable": true, "available_from": "2024-10-01T00:00:00+01:00", "available_to": null},
            {"code": "AGILE-OUTGOING-19-05-13", "direction": "EXPORT", "is_variable": true, "available_from": "2019-05-13T00:00:00+01:00", "available_to": null},
            {"code": "GO-VAR-22-10-14", "direction": "IMPORT", "is_variable": true, "available_from": "2022-10-14T00:00:00+01:00", "available_to": null},
            {"code": "GO-FIX-12M-26-10-30", "direction": "IMPORT", "is_variable": false, "available_from": "2026-10-30T00:00:00Z", "available_to": "2026-12-12T00:00:00Z"}
        ]})
    }

    #[test]
    fn the_half_hours_of_agile() {
        testing::reset();
        testing::answer_json("GET", "/products/?brand", &products());
        testing::answer_json(
            "GET",
            "/standard-unit-rates/",
            &json!({"count": 2, "next": null, "results": [
                {"value_exc_vat": 22.58, "value_inc_vat": 23.709, "valid_from": "2026-12-10T00:30:00Z", "valid_to": "2026-12-10T01:00:00Z", "payment_method": null},
                {"value_exc_vat": 24.95, "value_inc_vat": 26.1975, "valid_from": "2026-12-10T00:00:00Z", "valid_to": "2026-12-10T00:30:00Z", "payment_method": null}
            ]}),
        );
        let v = Octopus::query("tariff.offers@1", "prices", json!({"offer": "agile", "from": "2026-12-10", "until": "2026-12-11", "currency": "GBP", "params": {"region": "C"}}))
            .unwrap();
        assert_eq!(
            v,
            json!([
                {"start": "2026-12-10T00:00:00Z", "end": "2026-12-10T00:30:00Z", "price": 0.26198},
                {"start": "2026-12-10T00:30:00Z", "end": "2026-12-10T01:00:00Z", "price": 0.23709}
            ])
        );
        assert!(
            testing::requests().iter().any(|r| r.contains(
                "/products/AGILE-24-10-01/electricity-tariffs/E-1R-AGILE-24-10-01-C/standard-unit-rates/?period_from=2026-12-09T23:00:00Z&period_to=2026-12-12T00:00:00Z"
            )),
            "{:?}",
            testing::requests()
        );
        assert!(Octopus::query("tariff.offers@1", "prices", json!({"offer": "agile", "from": "2026-12-10", "until": "2026-12-10", "currency": "EUR", "params": {"region": "C"}}))
            .is_err());
        assert!(Octopus::query("tariff.offers@1", "prices", json!({"offer": "agile", "from": "2026-12-10", "until": "2026-12-10", "currency": "GBP", "params": {"region": "I"}}))
            .is_err());
    }

    #[test]
    fn a_rate_until_further_notice_and_direct_debit() {
        testing::reset();
        testing::answer_json("GET", "/products/?brand", &products());
        testing::answer_json(
            "GET",
            "/standard-unit-rates/",
            &json!({"next": null, "results": [
                {"value_inc_vat": 9.4, "valid_from": "2026-12-10T00:30:00Z", "valid_to": "2026-12-10T05:30:00Z", "payment_method": "DIRECT_DEBIT"},
                {"value_inc_vat": 10.0, "valid_from": "2026-12-10T00:30:00Z", "valid_to": "2026-12-10T05:30:00Z", "payment_method": "NON_DIRECT_DEBIT"},
                {"value_inc_vat": 34.5297, "valid_from": "2026-12-10T05:30:00Z", "valid_to": null, "payment_method": "DIRECT_DEBIT"}
            ]}),
        );
        let v = prices(&json!({"offer": "go", "from": "2026-12-10", "until": "2026-12-10", "params": {"region": "A"}})).unwrap();
        assert_eq!(v.as_array().unwrap().len(), 2);
        assert_eq!(v[0]["price"], json!(0.094));
        assert_eq!(v[1]["end"], "2026-12-11T00:00:00Z", "until the end of what was asked");
        assert!(testing::requests().iter().any(|r| r.contains("E-1R-GO-VAR-22-10-14-A")));
    }

    #[test]
    fn the_standing_charge_per_month() {
        testing::reset();
        testing::answer_json("GET", "/products/?brand", &products());
        testing::answer_json(
            "GET",
            "/standing-charges/",
            &json!({"next": null, "results": [{"value_inc_vat": 37.6525, "valid_from": "2024-09-30T23:00:00Z", "valid_to": null, "payment_method": null}]}),
        );
        let v = subscription(&json!({"offer": "agile", "currency": "GBP", "params": {"region": "C"}})).unwrap();
        assert_eq!(v, json!({"per_month": 11.46}));
    }
}
