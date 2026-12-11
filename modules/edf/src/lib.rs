//! EDF's regulated tariff, the "Tarif Bleu" (`tariff.offers@1`), and the colour of the Tempo days
//! (`tariff.day_color@1`), without an account.
//!
//! The CRE publishes the history of the Tarif Bleu in its open data, one CSV per option (Base,
//! Heures pleines / Heures creuses, Tempo): from each date on, for each subscribed power, the
//! yearly subscription and the price per kWh, taxes excluded and included. Each date is a grid of
//! the offer, at the prices of the power of the contract, taxes included. The grids change twice
//! a year (February and August).
//!
//!   GET https://www.cre.fr/fileadmin/Documents/Open_data/Marches_de_detail/Option_{Base,HPHC,Tempo}.csv
//!
//! The colours come from the public relay api-couleur-tempo.fr (RTE's data): today and tomorrow
//! (announced in the morning), or the days of a season.
//!
//!   GET https://www.api-couleur-tempo.fr/api/jourTempo/{today,tomorrow}  → {dateJour, codeJour}
//!   GET https://www.api-couleur-tempo.fr/api/joursTempo?periode=2026-2027 → [{dateJour, codeJour}]

use breezone_module_sdk::{host, json, module, Error, Result, Service, Value};
use chrono::{Datelike, Days, Duration, NaiveDate, Weekday};

const CRE: &str = "https://www.cre.fr/fileadmin/Documents/Open_data/Marches_de_detail";
const RELAY: &str = "https://www.api-couleur-tempo.fr";

fn name(fr: &str, en: &str, es: &str) -> Value {
    json!({"fr": fr, "en": en, "es": es})
}

fn offers() -> Value {
    let offer = |id: &str, n: Value, offpeak: bool| json!({"id": id, "name": n, "supplier": "EDF", "countries": ["FR"], "dynamic": false, "power": true, "offpeak": offpeak});
    json!([
        offer("base", name("Base", "Base", "Base"), false),
        offer("hc", name("Heures creuses", "Off-peak hours", "Horas valle"), true),
        offer("tempo", name("Tempo", "Tempo", "Tempo"), false),
    ])
}

fn file(offer: &str) -> Option<&'static str> {
    match offer {
        "base" => Some("Option_Base.csv"),
        "hc" => Some("Option_HPHC.csv"),
        "tempo" => Some("Option_Tempo.csv"),
        _ => None,
    }
}

/// A line of a file: from a day on, the yearly subscription and the prices per kWh (TTC).
#[derive(Debug, Clone, PartialEq)]
struct Grid {
    from: NaiveDate,
    subscription_year: f64,
    /// Base: [price]; HPHC: [HC, HP]; Tempo: [HC, HP] blue, white, red.
    prices: Vec<f64>,
}

fn number(text: &str) -> Option<f64> {
    text.trim().replace(',', ".").parse().ok()
}

/// The lines of `power` kVA, by date, from the text of a file of the CRE.
fn grids(text: &str, power: f64) -> Result<Vec<Grid>> {
    let mut lines = text.lines();
    let head: Vec<String> = lines.next().ok_or_else(|| Error::Invalid("empty file".into()))?.trim_start_matches('\u{feff}').split(';').map(|h| h.trim().to_string()).collect();
    let col = |name: &str| head.iter().position(|h| h == name);
    let (Some(start), Some(kva), Some(fixed)) = (col("DATE_DEBUT"), col("P_SOUSCRITE"), col("PART_FIXE_TTC")) else {
        return Err(Error::Invalid(format!("unexpected columns: {}", head.join(";"))));
    };
    // Every price taxes included, in the order of the file.
    let prices: Vec<usize> = head.iter().enumerate().filter(|(_, h)| h.starts_with("PART_VARIABLE") && h.ends_with("_TTC")).map(|(i, _)| i).collect();
    if prices.is_empty() {
        return Err(Error::Invalid("no price in the file".into()));
    }
    let mut out = vec![];
    for line in lines {
        let cells: Vec<&str> = line.split(';').collect();
        if cells.get(kva).and_then(|c| number(c)) != Some(power) {
            continue;
        }
        let Some(from) = cells.get(start).and_then(|d| NaiveDate::parse_from_str(d.trim(), "%d/%m/%Y").ok()) else { continue };
        // A power the offer did not have then has no price.
        let (Some(subscription_year), Some(values)) =
            (cells.get(fixed).and_then(|c| number(c)), prices.iter().map(|i| cells.get(*i).and_then(|c| number(c))).collect::<Option<Vec<f64>>>())
        else {
            continue;
        };
        out.push(Grid { from, subscription_year, prices: values });
    }
    out.sort_by_key(|g| g.from);
    out.dedup_by_key(|g| g.from);
    Ok(out)
}

fn minutes(text: &str) -> Option<u32> {
    let (h, m) = text.split_once(':')?;
    Some(h.parse::<u32>().ok()? * 60 + m.parse::<u32>().ok()?)
}

fn clock(min: u32) -> String {
    format!("{:02}:{:02}", min / 60, min % 60)
}

/// The slots of a day with off-peak stretches ([from, to] "HH:MM"): "HC" in them, "HP" elsewhere
/// (by half hour); none given: 22:00 to 06:00.
fn hc_slots(offpeak: &[(String, String)], hc: f64, hp: f64) -> Vec<Value> {
    let default = [("22:00".to_string(), "06:00".to_string())];
    let stretches = if offpeak.is_empty() { &default[..] } else { offpeak };
    let off = |m: u32| {
        stretches.iter().any(|(from, to)| match (minutes(from), minutes(to)) {
            (Some(f), Some(t)) if f < t => m >= f && m < t,
            (Some(f), Some(t)) => m >= f || m < t,
            _ => false,
        })
    };
    let mut slots: Vec<Value> = vec![];
    let mut last = "";
    for step in 0..48 {
        let (name, price) = if off(step * 30) { ("HC", hc) } else { ("HP", hp) };
        if last != name {
            slots.push(json!({"start": clock(step * 30), "name": name, "price": price}));
            last = name;
        }
    }
    slots
}

fn profile(id: &str, name: &str, color: &str, slots: Vec<Value>) -> Value {
    json!({"id": id, "name": name, "color": color, "slots": slots})
}

fn calendar(profile: &str, day_start: &str, colors: Value) -> Value {
    json!({"day_start": day_start, "weekdays": vec![profile; 7], "colors": colors})
}

/// The grids of an offer for `power` kVA, one per date of the CRE, from the text of its file (the
/// buy-back price is the home's own: not given).
fn tariffs(offer: &str, text: &str, power: f64, offpeak: &[(String, String)]) -> Result<Value> {
    let round = |v: f64| (v * 100.0).round() / 100.0;
    let night = [("22:00".to_string(), "06:00".to_string())];
    let grid = |g: &Grid| -> Option<Value> {
        let p = &g.prices;
        let (profiles, calendar) = match offer {
            "base" => (
                vec![profile("normal", "Tous les jours", "#14b8a6", vec![json!({"start": "00:00", "name": "Base", "price": *p.first()?})])],
                calendar("normal", "00:00", json!({})),
            ),
            "hc" => (vec![profile("normal", "Tous les jours", "#14b8a6", hc_slots(offpeak, *p.first()?, *p.get(1)?))], calendar("normal", "00:00", json!({}))),
            "tempo" => (
                vec![
                    profile("blue", "Jour bleu", "#3b82f6", hc_slots(&night, *p.first()?, *p.get(1)?)),
                    profile("white", "Jour blanc", "#e5e7eb", hc_slots(&night, *p.get(2)?, *p.get(3)?)),
                    profile("red", "Jour rouge", "#ef4444", hc_slots(&night, *p.get(4)?, *p.get(5)?)),
                ],
                calendar("blue", "06:00", json!({"blue": "blue", "white": "white", "red": "red"})),
            ),
            _ => return None,
        };
        Some(json!({"from": g.from.to_string(), "tariff": {"subscription": round(g.subscription_year / 12.0), "profiles": profiles, "calendar": calendar}}))
    };
    Ok(Value::Array(grids(text, power)?.iter().filter_map(grid).collect()))
}

fn read(url: &str) -> Result<String> {
    let a = host::request("GET", url, &[("Accept", "*/*")], None, 20_000)?;
    if !(200..300).contains(&a.status) {
        return Err(Error::Unreachable(format!("{url}: {}", a.status)));
    }
    Ok(String::from_utf8_lossy(&a.body).into_owned())
}

fn grids_of(params: &Value) -> Result<Value> {
    let offer = params["offer"].as_str().unwrap_or_default();
    let name = file(offer).ok_or_else(|| Error::Invalid(format!("unknown offer {offer}")))?;
    let power = params["power_kva"].as_f64().ok_or_else(|| Error::Invalid("the subscribed power is needed".into()))?;
    let offpeak: Vec<(String, String)> =
        params["offpeak"].as_array().into_iter().flatten().filter_map(|o| Some((o["from"].as_str()?.to_string(), o["to"].as_str()?.to_string()))).collect();
    let list = tariffs(offer, &read(&format!("{CRE}/{name}"))?, power, &offpeak)?;
    if list.as_array().is_none_or(|l| l.is_empty()) {
        return Err(Error::Invalid(format!("the CRE has no prices for {power} kVA in this offer")));
    }
    Ok(list)
}

/// The last Sunday of a month.
fn last_sunday(year: i32, month: u32) -> NaiveDate {
    let mut d = NaiveDate::from_ymd_opt(year, month, 31).unwrap_or_default();
    while d.weekday() != Weekday::Sun {
        d = d.pred_opt().unwrap_or(d);
    }
    d
}

/// The day in France at `now` (seconds).
fn today_in_france(now: i64) -> NaiveDate {
    let utc = chrono::DateTime::from_timestamp(now, 0).unwrap_or_default().naive_utc();
    let winter = (utc + Duration::hours(1)).date();
    let summer = winter > last_sunday(winter.year(), 3) && winter <= last_sunday(winter.year(), 10);
    (utc + Duration::hours(if summer { 2 } else { 1 })).date()
}

fn color(code: i64) -> Option<&'static str> {
    match code {
        1 => Some("blue"),
        2 => Some("white"),
        3 => Some("red"),
        _ => None,
    }
}

/// The season of a day ("2026-2027": 1 September to 31 August).
fn season(day: NaiveDate) -> String {
    let year = if day.month() >= 9 { day.year() } else { day.year() - 1 };
    format!("{year}-{}", year + 1)
}

/// The colours from `from` to `until` (both included) the relay knows: today's and tomorrow's
/// alone when only they are asked, else the days of the seasons too.
fn colors(from: NaiveDate, until: NaiveDate, today: NaiveDate) -> Result<Value> {
    let parse = |text: &str| -> Vec<(String, &'static str)> {
        let v: Value = breezone_module_sdk::serde_json::from_str(text).unwrap_or(Value::Null);
        let list = if v.is_array() { v.as_array().cloned().unwrap_or_default() } else { vec![v] };
        list.iter().filter_map(|d| Some((d["dateJour"].as_str()?.to_string(), color(d["codeJour"].as_i64()?)?))).collect()
    };
    let mut days = vec![];
    if from < today {
        let mut seasons = vec![season(from), season(until)];
        seasons.dedup();
        for s in seasons {
            days.extend(parse(&read(&format!("{RELAY}/api/joursTempo?periode={s}"))?));
        }
    }
    for which in ["today", "tomorrow"] {
        days.extend(parse(&read(&format!("{RELAY}/api/jourTempo/{which}"))?));
    }
    let (from, until) = (from.to_string(), until.to_string());
    let mut out: Vec<(String, &str)> = days.into_iter().filter(|(d, _)| *d >= from && *d <= until).collect();
    out.sort();
    out.dedup_by(|a, b| a.0 == b.0);
    Ok(Value::Array(out.into_iter().map(|(day, color)| json!({"day": day, "color": color})).collect()))
}

fn day(params: &Value, key: &str) -> Result<NaiveDate> {
    params[key].as_str().and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok()).ok_or_else(|| Error::Invalid(format!("`{key}`: YYYY-MM-DD expected")))
}

pub struct Edf;

impl Service for Edf {
    fn query(contract: &str, query: &str, params: Value) -> Result<Value> {
        match (contract, query) {
            ("tariff.offers@1", "offers") => Ok(offers()),
            ("tariff.offers@1", "tariffs") => grids_of(&params),
            ("tariff.day_color@1", "colors") => {
                let today = today_in_france(host::now());
                colors(day(&params, "from")?, day(&params, "until")?.min(today + Days::new(1)), today)
            }
            _ => Err(Error::Unsupported(format!("{contract} {query}"))),
        }
    }
}

module!(service: Edf);

#[cfg(test)]
mod tests {
    use super::*;
    use breezone_module_sdk::testing;

    const TEMPO: &str = "\u{feff}DATE_DEBUT;DATE_FIN;P_SOUSCRITE;PART_FIXE_HT;PART_FIXE_TTC;PART_VARIABLE_HCBleu_HT;PART_VARIABLE_HCBleu_TTC;PART_VARIABLE_HPBleu_HT;PART_VARIABLE_HPBleu_TTC;PART_VARIABLE_HCBlanc_HT;PART_VARIABLE_HCBlanc_TTC;PART_VARIABLE_HPBlanc_HT;PART_VARIABLE_HPBlanc_TTC;PART_VARIABLE_HCRouge_HT;PART_VARIABLE_HCRouge_TTC;PART_VARIABLE_HPRouge_HT;PART_VARIABLE_HPRouge_TTC\r\n\
01/08/2016;31/07/2017;6;;;;;;;;;;;;;;\r\n\
01/02/2026;31/07/2026;9;174,36;233,44;0,0796;0,1325;0,1035;0,1612;0,0941;0,1499;0,1251;0,1871;0,1004;0,1575;0,5575;0,706\r\n\
01/08/2026;;9;177;237,3436191;0,0824;0,1356;0,1072;0,1654;0,0974;0,1536;0,1295;0,1921;0,1040;0,1615;0,5773;0,7295\r\n\
01/08/2026;;12;220;300;0,0824;0,1356;0,1072;0,1654;0,0974;0,1536;0,1295;0,1921;0,1040;0,1615;0,5773;0,7295\r\n";

    const HPHC: &str = "DATE_DEBUT;DATE_FIN;P_SOUSCRITE;PART_FIXE_HT;PART_FIXE_TTC;PART_VARIABLE_HC_HT;PART_VARIABLE_HC_TTC;PART_VARIABLE_HP_HT;PART_VARIABLE_HP_TTC\r\n\
01/08/2026;;9;300;411,84;0,1018;0,1589;0,1479;0,2142\r\n";

    #[test]
    fn the_tempo_grid_of_a_power_by_date() {
        let list = tariffs("tempo", TEMPO, 9.0, &[]).unwrap();
        let list = list.as_array().unwrap();
        assert_eq!(list.iter().map(|g| g["from"].as_str().unwrap()).collect::<Vec<_>>(), vec!["2026-02-01", "2026-08-01"]);
        let t = &list[1]["tariff"];
        assert_eq!(t["subscription"], json!(19.78), "237.34 a year");
        assert!(t.get("export_price").is_none(), "the home's own");
        assert_eq!(t["calendar"]["day_start"], "06:00");
        assert_eq!(t["calendar"]["colors"]["red"], "red");
        assert_eq!(
            t["profiles"][2]["slots"],
            json!([{"start": "00:00", "name": "HC", "price": 0.1615}, {"start": "06:00", "name": "HP", "price": 0.7295}, {"start": "22:00", "name": "HC", "price": 0.1615}])
        );
        assert_eq!(tariffs("tempo", TEMPO, 6.0, &[]).unwrap(), json!([]), "6 kVA had no price then");
    }

    #[test]
    fn off_peak_hours_cut_the_day() {
        let offpeak = [("12:30".to_string(), "14:30".to_string()), ("23:30".to_string(), "05:30".to_string())];
        let list = tariffs("hc", HPHC, 9.0, &offpeak).unwrap();
        let slots: Vec<(&str, &str)> =
            list[0]["tariff"]["profiles"][0]["slots"].as_array().unwrap().iter().map(|s| (s["start"].as_str().unwrap(), s["name"].as_str().unwrap())).collect();
        assert_eq!(slots, vec![("00:00", "HC"), ("05:30", "HP"), ("12:30", "HC"), ("14:30", "HP"), ("23:30", "HC")]);
    }

    #[test]
    fn the_grids_are_read_from_the_cre() {
        testing::reset();
        testing::answer("GET", "/Option_Tempo.csv", 200, TEMPO.as_bytes().to_vec());
        let list = Edf::query("tariff.offers@1", "tariffs", json!({"offer": "tempo", "power_kva": 9})).unwrap();
        assert_eq!(list.as_array().unwrap().len(), 2);
        assert!(testing::requests().iter().any(|r| r.contains("www.cre.fr/fileadmin/Documents/Open_data/Marches_de_detail/Option_Tempo.csv")), "{:?}", testing::requests());
        assert!(matches!(Edf::query("tariff.offers@1", "tariffs", json!({"offer": "tempo", "power_kva": 7})), Err(Error::Invalid(m)) if m.contains("7 kVA")));
        assert!(Edf::query("tariff.offers@1", "tariffs", json!({"offer": "zen"})).is_err());
        let offers = Edf::query("tariff.offers@1", "offers", json!({})).unwrap();
        assert_eq!(offers.as_array().unwrap().iter().map(|o| o["id"].as_str().unwrap()).collect::<Vec<_>>(), vec!["base", "hc", "tempo"]);
        assert_eq!(offers[1]["offpeak"], true);
    }

    #[test]
    fn the_colours_of_the_days() {
        testing::reset();
        testing::answer_json("GET", "/api/jourTempo/today", &json!({"dateJour": "2026-11-23", "codeJour": 2}));
        testing::answer_json("GET", "/api/jourTempo/tomorrow", &json!({"dateJour": "2026-11-24", "codeJour": 0}));
        testing::answer_json("GET", "/api/joursTempo", &json!([{"dateJour": "2026-09-01", "codeJour": 1}, {"dateJour": "2026-11-20", "codeJour": 3}]));
        let d = |s: &str| NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap();
        // Today and tomorrow alone: the season is not read; tomorrow is not announced yet.
        let v = colors(d("2026-11-23"), d("2026-11-24"), d("2026-11-23")).unwrap();
        assert_eq!(v, json!([{"day": "2026-11-23", "color": "white"}]));
        assert!(!testing::requests().iter().any(|r| r.contains("joursTempo")));
        let v = colors(d("2026-09-01"), d("2026-11-24"), d("2026-11-23")).unwrap();
        assert_eq!(v, json!([{"day": "2026-09-01", "color": "blue"}, {"day": "2026-11-20", "color": "red"}, {"day": "2026-11-23", "color": "white"}]));
        assert!(testing::requests().iter().any(|r| r.contains("joursTempo?periode=2026-2027")), "{:?}", testing::requests());
    }

    #[test]
    fn today_in_france_at_midnight() {
        let at = |s: &str| chrono::NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").unwrap().and_utc().timestamp();
        assert_eq!(today_in_france(at("2026-11-23 23:30")).to_string(), "2026-11-24");
        assert_eq!(today_in_france(at("2026-07-01 21:30")).to_string(), "2026-07-01");
    }
}
