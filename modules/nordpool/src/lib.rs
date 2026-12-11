//! Nord Pool's day-ahead market (`tariff.offers@1`), without an account: the price of each
//! quarter hour of the next day (published around 13:00 CET), for the contracts whose price
//! follows it (Belgium's, the Netherlands', the Nordic countries'…). The supplier's formula turns
//! it into the price of the bill: (spot × factor + markup) × (1 + VAT).
//!
//!   GET https://dataportal-api.nordpoolgroup.com/api/DayAheadPrices?date=2026-12-10&market=DayAhead&deliveryArea=BE&currency=EUR
//!       → {multiAreaEntries: [{deliveryStart: "2026-12-09T23:00:00Z", deliveryEnd, entryPerArea: {"BE": 195.26}}]}
//!
//! Prices per MWh, times in UTC; the date is the delivery day of Central Europe (a day not
//! published yet answers 204).

use breezone_module_sdk::{host, json, module, Error, Map, Result, Service, Value};
use chrono::{Days, NaiveDate};

const API: &str = "https://dataportal-api.nordpoolgroup.com/api/DayAheadPrices";

/// The delivery areas: (code, name, country).
const AREAS: [(&str, &str, &str); 21] = [
    ("BE", "Belgique · Belgium · Bélgica", "BE"),
    ("NL", "Pays-Bas · Netherlands · Países Bajos", "NL"),
    ("DE-LU", "Allemagne, Luxembourg · Germany, Luxembourg · Alemania, Luxemburgo", "DE"),
    ("AT", "Autriche · Austria · Austria", "AT"),
    ("FR", "France · France · Francia", "FR"),
    ("PL", "Pologne · Poland · Polonia", "PL"),
    ("DK1", "DK1", "DK"),
    ("DK2", "DK2", "DK"),
    ("SE1", "SE1", "SE"),
    ("SE2", "SE2", "SE"),
    ("SE3", "SE3", "SE"),
    ("SE4", "SE4", "SE"),
    ("NO1", "NO1", "NO"),
    ("NO2", "NO2", "NO"),
    ("NO3", "NO3", "NO"),
    ("NO4", "NO4", "NO"),
    ("NO5", "NO5", "NO"),
    ("FI", "Finlande · Finland · Finlandia", "FI"),
    ("EE", "Estonie · Estonia · Estonia", "EE"),
    ("LV", "Lettonie · Latvia · Letonia", "LV"),
    ("LT", "Lituanie · Lithuania · Lituania", "LT"),
];

const CURRENCIES: [&str; 5] = ["EUR", "SEK", "NOK", "DKK", "PLN"];

fn label(fr: &str, en: &str, es: &str) -> Value {
    json!({"fr": fr, "en": en, "es": es})
}

/// The settings of a price that follows a market: its area and the supplier's formula.
fn formula_params(areas: Value) -> Value {
    json!([
        areas,
        {"name": "factor", "type": "number", "optional": true, "min": 0, "max": 10,
         "label": label("Coefficient appliqué au prix du marché (1 sans)", "Factor applied to the market price (1 without)", "Coeficiente aplicado al precio de mercado (1 sin)")},
        {"name": "markup", "type": "number", "optional": true, "min": -1, "max": 1,
         "label": label("Marge du fournisseur et frais par kWh, hors TVA", "Supplier's markup and fees per kWh, VAT excluded", "Margen del proveedor y cargos por kWh, sin IVA")},
        {"name": "vat", "type": "number", "unit": "%", "optional": true, "min": 0, "max": 50,
         "label": label("TVA", "VAT", "IVA")}
    ])
}

fn offers() -> Value {
    let labels: Map<String, Value> = AREAS.iter().map(|(code, name, _)| (code.to_string(), json!({"fr": name, "en": name, "es": name}))).collect();
    let area = json!({"name": "area", "type": "enum", "values": AREAS.iter().map(|(c, ..)| *c).collect::<Vec<_>>(), "value_labels": labels,
        "label": label("Zone de livraison", "Delivery area", "Zona de entrega")});
    let mut countries: Vec<&str> = AREAS.iter().map(|(.., c)| *c).collect();
    countries.sort();
    countries.dedup();
    json!([{
        "id": "day_ahead",
        "name": label("Prix du marché, au quart d'heure", "Market price, by the quarter hour", "Precio de mercado, por cuartos de hora"),
        "supplier": "Nord Pool",
        "countries": countries,
        "dynamic": true,
        "params": formula_params(area)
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

fn day(params: &Value, key: &str) -> Result<NaiveDate> {
    params[key].as_str().and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok()).ok_or_else(|| Error::Invalid(format!("`{key}`: YYYY-MM-DD expected")))
}

/// The prices from `from` to `until` (the delivery day before too: the local day of a country
/// east of Central Europe starts in it).
fn prices(params: &Value) -> Result<Value> {
    let settings = &params["params"];
    let area = settings["area"].as_str().filter(|a| AREAS.iter().any(|(c, ..)| c == a)).ok_or_else(|| Error::Invalid("the delivery area is needed".into()))?;
    let currency = params["currency"].as_str().unwrap_or("EUR");
    if !CURRENCIES.contains(&currency) {
        return Err(Error::Invalid(format!("Nord Pool gives no prices in {currency}")));
    }
    let (from, until) = (day(params, "from")?, day(params, "until")?);
    if until < from || (until - from).num_days() > 31 {
        return Err(Error::Invalid("from 1 to 31 days".into()));
    }
    let mut out = vec![];
    let mut last_error = None;
    let mut d = from - Days::new(1);
    while d <= until {
        let url = format!("{API}?date={d}&market=DayAhead&deliveryArea={area}&currency={currency}");
        match host::request("GET", &url, &[("Accept", "application/json")], None, 20_000) {
            Ok(a) if a.status == 200 => {
                for e in a.json()?["multiAreaEntries"].as_array().into_iter().flatten() {
                    let (Some(start), Some(end), Some(mwh)) = (e["deliveryStart"].as_str(), e["deliveryEnd"].as_str(), e["entryPerArea"][area].as_f64()) else { continue };
                    out.push(json!({"start": start, "end": end, "price": billed(mwh, settings)}));
                }
            }
            // Not published yet.
            Ok(a) if a.status == 204 => {}
            Ok(a) => last_error = Some(Error::Unreachable(format!("Nord Pool: {}", a.status))),
            Err(e) => last_error = Some(e),
        }
        d = d + Days::new(1);
    }
    match (out.is_empty(), last_error) {
        (true, Some(e)) => Err(e),
        _ => Ok(Value::Array(out)),
    }
}

pub struct NordPool;

impl Service for NordPool {
    fn query(contract: &str, query: &str, params: Value) -> Result<Value> {
        match (contract, query) {
            ("tariff.offers@1", "offers") => Ok(offers()),
            ("tariff.offers@1", "prices") => prices(&params),
            _ => Err(Error::Unsupported(format!("{contract} {query}"))),
        }
    }
}

module!(service: NordPool);

#[cfg(test)]
mod tests {
    use super::*;
    use breezone_module_sdk::testing;

    #[test]
    fn the_quarter_hours_with_the_formula() {
        testing::reset();
        testing::answer_json(
            "GET",
            "date=2026-12-10",
            &json!({"deliveryDateCET": "2026-12-10", "currency": "EUR", "multiAreaEntries": [
                {"deliveryStart": "2026-12-09T23:00:00Z", "deliveryEnd": "2026-12-09T23:15:00Z", "entryPerArea": {"BE": 195.26}},
                {"deliveryStart": "2026-12-09T23:15:00Z", "deliveryEnd": "2026-12-09T23:30:00Z", "entryPerArea": {"BE": -12.0}}
            ]}),
        );
        testing::answer("GET", "date=2026-12-09", 204, b"".to_vec());
        testing::answer("GET", "date=2026-12-11", 204, b"".to_vec());
        let asked =
            json!({"offer": "day_ahead", "from": "2026-12-10", "until": "2026-12-11", "currency": "EUR", "params": {"area": "BE", "factor": 1.0, "markup": 0.02, "vat": 6}});
        let v = NordPool::query("tariff.offers@1", "prices", asked).unwrap();
        // (0.19526 + 0.02) × 1.06; (-0.012 + 0.02) × 1.06.
        assert_eq!(
            v,
            json!([
                {"start": "2026-12-09T23:00:00Z", "end": "2026-12-09T23:15:00Z", "price": 0.22818},
                {"start": "2026-12-09T23:15:00Z", "end": "2026-12-09T23:30:00Z", "price": 0.00848}
            ])
        );
        assert!(testing::requests().iter().any(|r| r.contains("DayAheadPrices?date=2026-12-10&market=DayAhead&deliveryArea=BE&currency=EUR")), "{:?}", testing::requests());
    }

    #[test]
    fn what_is_refused() {
        testing::reset();
        let ask = |p: Value| prices(&json!({"from": "2026-12-10", "until": "2026-12-10", "currency": "EUR", "params": p}));
        assert!(ask(json!({})).is_err(), "no area");
        assert!(prices(&json!({"from": "2026-12-10", "until": "2026-12-10", "currency": "CHF", "params": {"area": "BE"}})).is_err());
        testing::answer("GET", "DayAheadPrices", 500, b"".to_vec());
        assert!(ask(json!({"area": "BE"})).is_err());
        assert_eq!(billed(100.0, &json!({})), 0.1, "the market price alone");
        let offers = offers();
        assert!(offers[0]["countries"].as_array().unwrap().contains(&json!("BE")));
    }
}
