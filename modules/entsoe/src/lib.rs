//! ENTSO-E's transparency platform (`tariff.offers@1`): the prices of the day-ahead markets
//! across Europe, for the contracts whose price follows them (Italy's PUN-indexed offers, Spain's
//! and Belgium's dynamic ones…). The supplier's formula turns them into the price of the bill:
//! (spot × factor + markup) × (1 + VAT). The account is the token of the platform.
//!
//!   GET https://web-api.tp.entsoe.eu/api?securityToken&documentType=A44&in_Domain={EIC}&out_Domain={EIC}
//!       &periodStart=202612092300&periodEnd=202612112300  (UTC, yyyyMMddHHmm)
//!       → <Publication_MarketDocument><TimeSeries><Period><timeInterval><start>2026-12-09T23:00Z</start>…
//!         <resolution>PT15M</resolution><Point><position>1</position><price.amount>95.2</price.amount></Point>…
//!
//! Prices per MWh in euros. A position left out keeps the price of the one before (the curves of
//! type A03); several series of one moment keep the first.

use breezone_module_sdk::{host, json, module, Error, Map, Result, Service, Value};
use chrono::{DateTime, Days, Duration, NaiveDate, NaiveDateTime};

const API: &str = "https://web-api.tp.entsoe.eu/api";

/// The bidding zones: (code, EIC, name, country).
const AREAS: [(&str, &str, &str, &str); 17] = [
    ("BE", "10YBE----------2", "Belgique · Belgium · Bélgica", "BE"),
    ("NL", "10YNL----------L", "Pays-Bas · Netherlands · Países Bajos", "NL"),
    ("DE-LU", "10Y1001A1001A82H", "Allemagne, Luxembourg · Germany, Luxembourg · Alemania, Luxemburgo", "DE"),
    ("FR", "10YFR-RTE------C", "France · France · Francia", "FR"),
    ("AT", "10YAT-APG------L", "Autriche · Austria · Austria", "AT"),
    ("ES", "10YES-REE------0", "Espagne · Spain · España", "ES"),
    ("PT", "10YPT-REN------W", "Portugal · Portugal · Portugal", "PT"),
    ("PL", "10YPL-AREA-----S", "Pologne · Poland · Polonia", "PL"),
    ("IT-NORD", "10Y1001A1001A73I", "Italie Nord · Italy North · Italia Norte", "IT"),
    ("IT-CNOR", "10Y1001A1001A70O", "Italie Centre-Nord · Italy Centre-North · Italia Centro-Norte", "IT"),
    ("IT-CSUD", "10Y1001A1001A71M", "Italie Centre-Sud · Italy Centre-South · Italia Centro-Sur", "IT"),
    ("IT-SUD", "10Y1001A1001A788", "Italie Sud · Italy South · Italia Sur", "IT"),
    ("IT-CALA", "10Y1001C--00096J", "Italie Calabre · Italy Calabria · Italia Calabria", "IT"),
    ("IT-SICI", "10Y1001A1001A75E", "Italie Sicile · Italy Sicily · Italia Sicilia", "IT"),
    ("IT-SARD", "10Y1001A1001A74G", "Italie Sardaigne · Italy Sardinia · Italia Cerdeña", "IT"),
    ("DK1", "10YDK-1--------W", "DK1", "DK"),
    ("DK2", "10YDK-2--------M", "DK2", "DK"),
];

fn label(fr: &str, en: &str, es: &str) -> Value {
    json!({"fr": fr, "en": en, "es": es})
}

fn offers() -> Value {
    let labels: Map<String, Value> = AREAS.iter().map(|(code, _, name, _)| (code.to_string(), json!({"fr": name, "en": name, "es": name}))).collect();
    let mut countries: Vec<&str> = AREAS.iter().map(|(.., c)| *c).collect();
    countries.sort();
    countries.dedup();
    json!([{
        "id": "day_ahead",
        "name": label("Prix du marché de la veille", "Day-ahead market price", "Precio del mercado diario"),
        "supplier": "ENTSO-E",
        "countries": countries,
        "dynamic": true,
        "params": [
            {"name": "area", "type": "enum", "values": AREAS.iter().map(|(c, ..)| *c).collect::<Vec<_>>(), "value_labels": labels,
             "label": label("Zone de marché", "Bidding zone", "Zona de oferta")},
            {"name": "factor", "type": "number", "optional": true, "min": 0, "max": 10,
             "label": label("Coefficient appliqué au prix du marché (1 sans)", "Factor applied to the market price (1 without)", "Coeficiente aplicado al precio de mercado (1 sin)")},
            {"name": "markup", "type": "number", "optional": true, "min": -1, "max": 1,
             "label": label("Marge du fournisseur et frais par kWh, hors TVA", "Supplier's markup and fees per kWh, VAT excluded", "Margen del proveedor y cargos por kWh, sin IVA")},
            {"name": "vat", "type": "number", "unit": "%", "optional": true, "min": 0, "max": 50, "label": label("TVA", "VAT", "IVA")}
        ]
    }])
}

/// The price of the bill per kWh from a market price per MWh.
fn billed(mwh: f64, settings: &Value) -> f64 {
    let factor = settings["factor"].as_f64().unwrap_or(1.0);
    let markup = settings["markup"].as_f64().unwrap_or(0.0);
    let vat = settings["vat"].as_f64().unwrap_or(0.0);
    let price = (mwh / 1000.0 * factor + markup) * (1.0 + vat / 100.0);
    (price * 100_000.0).round() / 100_000.0
}

/// The inner texts of the elements `name` in `xml` (no attributes on them, as ENTSO-E writes).
fn elements<'a>(xml: &'a str, name: &str) -> Vec<&'a str> {
    let (open, close) = (format!("<{name}>"), format!("</{name}>"));
    let mut out = vec![];
    let mut rest = xml;
    while let Some(i) = rest.find(&open) {
        let after = &rest[i + open.len()..];
        let Some(j) = after.find(&close) else { break };
        out.push(&after[..j]);
        rest = &after[j + close.len()..];
    }
    out
}

fn first<'a>(xml: &'a str, name: &str) -> Option<&'a str> {
    elements(xml, name).into_iter().next().map(str::trim)
}

fn utc(text: &str) -> Option<i64> {
    NaiveDateTime::parse_from_str(text, "%Y-%m-%dT%H:%MZ").ok().map(|t| t.and_utc().timestamp())
}

fn rfc3339(ts: i64) -> String {
    DateTime::from_timestamp(ts, 0).unwrap_or_default().format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

/// The prices of a document: (start, end, per MWh), by moment.
fn parse(xml: &str) -> Vec<(i64, i64, f64)> {
    let mut out: Vec<(i64, i64, f64)> = vec![];
    for period in elements(xml, "Period") {
        let (Some(start), Some(end)) = (first(period, "start").and_then(utc), first(period, "end").and_then(utc)) else { continue };
        let step = match first(period, "resolution") {
            Some("PT15M") => 900,
            Some("PT30M") => 1800,
            Some("PT60M" | "PT1H") => 3600,
            _ => continue,
        };
        let mut points: Vec<(i64, f64)> =
            elements(period, "Point").into_iter().filter_map(|p| Some((first(p, "position")?.parse().ok()?, first(p, "price.amount")?.parse().ok()?))).collect();
        points.sort_by_key(|(pos, _)| *pos);
        let count = (end - start) / step;
        let mut price = None;
        let mut next = points.iter().peekable();
        for pos in 1..=count {
            while let Some((p, v)) = next.peek() {
                if *p > pos {
                    break;
                }
                price = Some(*v);
                next.next();
            }
            let Some(v) = price else { continue };
            let at = start + (pos - 1) * step;
            if !out.iter().any(|(s, ..)| *s == at) {
                out.push((at, at + step, v));
            }
        }
    }
    out.sort_by_key(|(s, ..)| *s);
    out
}

fn token() -> Result<String> {
    let account = host::account("entsoe")?;
    account["token"].as_str().filter(|t| !t.is_empty()).map(str::to_string).ok_or_else(|| Error::Invalid("the security token of ENTSO-E is needed".into()))
}

/// The document of a zone from `from` to `until` (UTC seconds); `None`: no prices for then.
fn document(eic: &str, from: i64, until: i64) -> Result<Option<String>> {
    let f = |ts: i64| DateTime::from_timestamp(ts, 0).unwrap_or_default().format("%Y%m%d%H%M").to_string();
    let url = format!("{API}?securityToken={}&documentType=A44&in_Domain={eic}&out_Domain={eic}&periodStart={}&periodEnd={}", token()?, f(from), f(until));
    let a = host::request("GET", &url, &[("Accept", "application/xml")], None, 30_000)?;
    let text = String::from_utf8_lossy(&a.body).into_owned();
    match a.status {
        200 if text.contains("Publication_MarketDocument") => Ok(Some(text)),
        // An acknowledgement: nothing for that period (not published yet).
        200 | 400 if text.contains("Acknowledgement_MarketDocument") && text.contains("No matching data") => Ok(None),
        401 => Err(Error::Invalid("ENTSO-E refuses the token".into())),
        s => Err(Error::Unreachable(format!("ENTSO-E: {s} {}", first(&text, "text").unwrap_or_default()))),
    }
}

fn day(params: &Value, key: &str) -> Result<NaiveDate> {
    params[key].as_str().and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok()).ok_or_else(|| Error::Invalid(format!("`{key}`: YYYY-MM-DD expected")))
}

fn prices(params: &Value) -> Result<Value> {
    let settings = &params["params"];
    let area = settings["area"].as_str().unwrap_or_default();
    let eic = AREAS.iter().find(|(c, ..)| *c == area).map(|(_, e, ..)| *e).ok_or_else(|| Error::Invalid("the bidding zone is needed".into()))?;
    if params["currency"].as_str().is_some_and(|c| c != "EUR") {
        return Err(Error::Invalid("ENTSO-E gives its prices in euros".into()));
    }
    let (from, until) = (day(params, "from")?, day(params, "until")?);
    if until < from || (until - from).num_days() > 31 {
        return Err(Error::Invalid("from 1 to 31 days".into()));
    }
    // From 22:00 UTC the day before (midnight in the east of the zones) to the end of the last day.
    let start = (from.and_hms_opt(0, 0, 0).unwrap_or_default() - Duration::hours(2)).and_utc().timestamp();
    let end = (until + Days::new(1)).and_hms_opt(0, 0, 0).unwrap_or_default().and_utc().timestamp();
    let Some(xml) = document(eic, start, end)? else { return Ok(json!([])) };
    Ok(Value::Array(parse(&xml).into_iter().map(|(s, e, mwh)| json!({"start": rfc3339(s), "end": rfc3339(e), "price": billed(mwh, settings)})).collect()))
}

pub struct Entsoe;

impl Service for Entsoe {
    /// The token must give the prices of yesterday in Belgium.
    fn check() -> Result<()> {
        let now = host::now();
        document("10YBE----------2", now - 2 * 86_400, now - 86_400).map(|_| ())
    }

    fn query(contract: &str, query: &str, params: Value) -> Result<Value> {
        match (contract, query) {
            ("tariff.offers@1", "offers") => Ok(offers()),
            ("tariff.offers@1", "prices") => prices(&params),
            _ => Err(Error::Unsupported(format!("{contract} {query}"))),
        }
    }
}

module!(service: Entsoe);

#[cfg(test)]
mod tests {
    use super::*;
    use breezone_module_sdk::testing;

    const DOC: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<Publication_MarketDocument xmlns="urn:iec62325.351:tc57wg16:451-3:publicationdocument:7:3">
  <TimeSeries>
    <Period>
      <timeInterval><start>2026-12-09T23:00Z</start><end>2026-12-10T00:00Z</end></timeInterval>
      <resolution>PT15M</resolution>
      <Point><position>1</position><price.amount>95.20</price.amount></Point>
      <Point><position>3</position><price.amount>-5</price.amount></Point>
    </Period>
  </TimeSeries>
  <TimeSeries>
    <Period>
      <timeInterval><start>2026-12-09T23:00Z</start><end>2026-12-10T01:00Z</end></timeInterval>
      <resolution>PT60M</resolution>
      <Point><position>1</position><price.amount>500</price.amount></Point>
      <Point><position>2</position><price.amount>80</price.amount></Point>
    </Period>
  </TimeSeries>
</Publication_MarketDocument>"#;

    #[test]
    fn a_document_of_prices() {
        let got: Vec<(String, f64)> = parse(DOC).into_iter().map(|(s, _, p)| (rfc3339(s), p)).collect();
        assert_eq!(
            got,
            vec![
                ("2026-12-09T23:00:00Z".into(), 95.2),
                ("2026-12-09T23:15:00Z".into(), 95.2),
                ("2026-12-09T23:30:00Z".into(), -5.0),
                ("2026-12-09T23:45:00Z".into(), -5.0),
                ("2026-12-10T00:00:00Z".into(), 80.0)
            ],
            "a missing position keeps the price before; the first series of a moment is kept"
        );
    }

    #[test]
    fn the_prices_of_a_zone_with_the_formula() {
        testing::reset();
        testing::account("entsoe", &json!({"token": "jeton"}));
        testing::answer("GET", "web-api.tp.entsoe.eu/api", 200, DOC.as_bytes().to_vec());
        let asked = json!({"offer": "day_ahead", "from": "2026-12-10", "until": "2026-12-10", "currency": "EUR", "params": {"area": "IT-NORD", "markup": 0.01, "vat": 10}});
        let v = Entsoe::query("tariff.offers@1", "prices", asked).unwrap();
        assert_eq!(v[0], json!({"start": "2026-12-09T23:00:00Z", "end": "2026-12-09T23:15:00Z", "price": 0.11572}));
        assert!(
            testing::requests()
                .iter()
                .any(|r| r.contains("securityToken=jeton&documentType=A44&in_Domain=10Y1001A1001A73I&out_Domain=10Y1001A1001A73I&periodStart=202612092200&periodEnd=202612110000")),
            "{:?}",
            testing::requests()
        );
    }

    #[test]
    fn nothing_yet_or_a_wrong_token() {
        testing::reset();
        testing::account("entsoe", &json!({"token": "jeton"}));
        testing::answer("GET", "web-api", 200, b"<Acknowledgement_MarketDocument><Reason><text>No matching data found</text></Reason></Acknowledgement_MarketDocument>".to_vec());
        assert_eq!(prices(&json!({"from": "2026-12-10", "until": "2026-12-10", "params": {"area": "BE"}})).unwrap(), json!([]));
        testing::answer("GET", "web-api", 401, b"Unauthorized".to_vec());
        assert!(matches!(Entsoe::check(), Err(Error::Invalid(_))));
        assert!(prices(&json!({"from": "2026-12-10", "until": "2026-12-10", "currency": "PLN", "params": {"area": "PL"}})).is_err());
    }
}
