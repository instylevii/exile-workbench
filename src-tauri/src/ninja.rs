//! Going prices and exchange rates from poe.ninja's documented public API
//! (https://poe.ninja/docs/api). Only asked during a price check, and at most once an hour for
//! each list. It is only sent the league and which list.

use crate::import::{address, web_client};
use crate::prices::{amount, currencies, usual, Amount, Shared, LEAST};
use crate::App;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};
use tauri::State;
use workbench_core::{encode, parse_item, Market};

const UNREACHABLE: &str = "Unable to reach poe.ninja. Try again in a few minutes.";
const API: &str = "poe.ninja/poe2/api/economy";
const KEEP: Duration = Duration::from_secs(60 * 60);
/// How soon to ask again when it didn't answer.
const RETRY: Duration = Duration::from_secs(5 * 60);

/// What each currency is worth in Divine Orbs, by its short name.
pub type Rates = HashMap<String, f64>;

struct Entry {
    /// The short name of a currency.
    id: Option<String>,
    name: String,
    /// The type of a unique.
    base: Option<String>,
    /// In Divine Orbs.
    worth: f64,
    /// How much its price changed in a week, as a percentage.
    change: Option<f64>,
    listed: Option<u32>,
    /// The currency it is traded for the most.
    traded: Option<String>,
}

/// A list, or `None` if it couldn't be read, and when to ask for it again.
type Kept = (Instant, Option<Arc<Vec<Entry>>>);
/// By league and name.
static KEPT: Shared<HashMap<(String, String), Kept>> = LazyLock::new(Mutex::default);

#[derive(Deserialize)]
struct Overview {
    core: Core,
    lines: Vec<Line>,
    /// Names for the lines, in currency lists.
    #[serde(default)]
    items: Vec<Named>,
}
#[derive(Deserialize)]
struct Core {
    /// The currency its values are in.
    primary: String,
    /// How much of the others one of those buys.
    #[serde(default)]
    rates: HashMap<String, f64>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Line {
    /// Text for currency, a number for uniques.
    id: serde_json::Value,
    name: Option<String>,
    base_type: Option<String>,
    primary_value: Option<f64>,
    listing_count: Option<u32>,
    max_volume_currency: Option<String>,
    // Written differently in the two kinds of list.
    #[serde(alias = "sparkLine")]
    sparkline: Option<Trend>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Trend {
    total_change: Option<f64>,
}
#[derive(Deserialize)]
struct Named {
    id: String,
    name: String,
}

fn read(text: &str) -> Option<Vec<Entry>> {
    let Overview { core, lines, items } = serde_json::from_str(text).ok()?;
    let divine = match core.primary.as_str() {
        "divine" => 1.0,
        _ => *core.rates.get("divine")?,
    };
    let names: HashMap<_, _> = items.into_iter().map(|i| (i.id, i.name)).collect();
    let entries = lines.into_iter().filter_map(|line| {
        let id = line.id.as_str().map(str::to_string);
        let known = id.as_ref().and_then(|id| names.get(id).cloned());
        Some(Entry {
            name: line.name.or(known)?,
            id,
            base: line.base_type,
            worth: line.primary_value.filter(|v| *v > 0.0)? * divine,
            change: line.sparkline.and_then(|s| s.total_change),
            listed: line.listing_count,
            traded: line.max_volume_currency,
        })
    });
    Some(entries.collect())
}

/// `league` must be safe to put in an address already.
async fn list(client: &reqwest::Client, league: &str, name: &str) -> Option<Arc<Vec<Entry>>> {
    let key = (league.to_string(), name.to_string());
    if let Some((until, kept)) = KEPT.lock().unwrap().get(&key) {
        if Instant::now() < *until {
            return kept.clone();
        }
    }
    let kind = if name.starts_with("Unique") {
        "stash/current/item"
    } else {
        "exchange/current"
    };
    let request = client
        .get(address(&format!(
            "{API}/{kind}/overview?league={league}&type={name}"
        )))
        .timeout(Duration::from_secs(5));
    let answer = async {
        let response = request.send().await.ok()?.error_for_status().ok()?;
        read(&response.text().await.ok()?).map(Arc::new)
    };
    let found = answer.await;
    let keep = if found.is_some() { KEEP } else { RETRY };
    let mut kept = KEPT.lock().unwrap();
    kept.retain(|(other, _), _| other == league);
    kept.insert(key, (Instant::now() + keep, found.clone()));
    found
}

/// Empty if poe.ninja doesn't answer. Prices still show without them.
pub async fn rates(client: &reqwest::Client, league: &str) -> Rates {
    let list = list(client, league, "Currency").await;
    let entries = list.iter().flat_map(|l| l.iter());
    entries
        .filter_map(|e| Some((e.id.clone()?, e.worth)))
        .collect()
}

/// The currency to show a price in: the one wanted, or else what it is traded for the most.
fn shown_in<'a>(entry: &'a Entry, wanted: Option<&'a str>, rates: &Rates) -> &'a str {
    if let Some(wanted) = wanted.filter(|w| rates.contains_key(*w)) {
        return wanted;
    }
    let traded = entry.traded.as_deref();
    let choices = traded.into_iter().chain([usual(entry.worth), "chaos"]);
    // Its price in itself is always 1.
    let choices = choices.filter(|c| entry.id.as_deref() != Some(*c));
    let known = choices.filter_map(|c| Some((c, entry.worth / rates.get(c)?)));
    let known: Vec<_> = known.collect();
    // 3 Exalted is easier to read than 0.3 Chaos.
    let readable = known.iter().find(|(_, amount)| *amount >= LEAST);
    let most = known.iter().max_by(|a, b| a.1.total_cmp(&b.1));
    readable.or(most).map_or("divine", |(currency, _)| currency)
}

#[derive(Serialize)]
pub struct Going {
    /// In each currency, the main one first.
    price: Vec<Amount>,
    /// For all of them, if there is more than one.
    stack: Option<Vec<Amount>>,
    change: Option<f64>,
    listed: Option<u32>,
}

/// The going price of currency or a unique, in `currency` if there is one.
/// `None` if poe.ninja doesn't have it.
#[tauri::command]
pub async fn going_price(
    state: State<'_, App>,
    text: String,
    currency: Option<String>,
) -> Result<Option<Going>, String> {
    let league = encode(&state.settings().league);
    let market = parse_item(&text).and_then(|item| Market::of(&item));
    let Some(market) = market.filter(|_| !league.is_empty()) else {
        return Ok(None);
    };
    let client = web_client().map_err(|e| e.to_string())?;
    let rates = rates(&client, &league).await;
    if rates.is_empty() {
        return Err(UNREACHABLE.into());
    }
    let mut reached = false;
    for name in &market.lists {
        let Some(list) = list(&client, &league, name).await else {
            continue;
        };
        reached = true;
        let found = list.iter().find(|e| market.is(&e.name, e.base.as_deref()));
        if let Some(found) = found {
            let count = f64::from(market.count);
            let shown = shown_in(found, currency.as_deref(), &rates);
            // Its price in itself is always 1.
            let itself = |c: &&str| found.id.as_deref() == Some(*c);
            let in_each = |worth| -> Vec<_> {
                let shown = currencies(shown, worth, &rates).filter(|c| !itself(c));
                shown.filter_map(|c| amount(worth, c, &rates)).collect()
            };
            return Ok(Some(Going {
                price: in_each(found.worth),
                stack: (market.count > 1).then(|| in_each(found.worth * count)),
                change: found.change,
                listed: found.listed,
            }));
        }
    }
    if reached {
        Ok(None)
    } else {
        Err(UNREACHABLE.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn shows_what_it_is_traded_for() {
        let rates = [
            ("divine", 1.0),
            ("exalted", 0.0033),
            ("chaos", 0.036),
            ("regal", 0.0023),
        ];
        let rates = rates.map(|(id, worth)| (id.to_string(), worth)).into();
        let shown = |id: &str, worth, traded: Option<&str>, wanted| {
            let entry = Entry {
                id: Some(id.into()),
                name: String::new(),
                base: None,
                worth,
                change: None,
                listed: None,
                traded: traded.map(Into::into),
            };
            shown_in(&entry, wanted, &rates).to_string()
        };
        assert_eq!(shown("vaal", 0.022, Some("chaos"), None), "chaos");
        assert_eq!(shown("vaal", 0.011, Some("chaos"), None), "exalted");
        assert_eq!(shown("divine", 1.0, Some("chaos"), None), "chaos");
        assert_eq!(
            shown("exalted", 0.0033, Some("divine"), None),
            "chaos",
            "never in itself"
        );
        assert_eq!(
            shown("aug", 0.0007, Some("chaos"), None),
            "exalted",
            "0.02 Chaos is hard to read"
        );
        assert_eq!(shown("bow", 0.15, None, None), "exalted");
        assert_eq!(shown("bow", 0.15, None, Some("regal")), "regal");
        assert_eq!(shown("bow", 0.15, None, Some("odd")), "exalted");
    }

    #[test]
    fn reads_both_kinds_of_list() {
        let currency = json!({ "core": { "primary": "chaos", "rates": { "divine": 0.05 } },
            "lines": [{ "id": "divine", "primaryValue": 20,
                "maxVolumeCurrency": "chaos", "sparkline": { "totalChange": -3.5 } },
                { "id": "odd", "primaryValue": null }],
            "items": [{ "id": "divine", "name": "Divine Orb" }, { "id": "odd", "name": "Odd Orb" }] });
        let currency = read(&currency.to_string()).unwrap();
        assert_eq!(currency.len(), 1);
        assert_eq!(
            (currency[0].name.as_str(), currency[0].worth),
            ("Divine Orb", 1.0)
        );
        assert_eq!(currency[0].change, Some(-3.5));
        assert_eq!(currency[0].traded.as_deref(), Some("chaos"));

        let uniques = json!({ "core": { "primary": "divine", "rates": {} }, "lines": [
            { "id": 730, "name": "Doomfletch", "baseType": "Composite Bow", "primaryValue": 0.15,
              "listingCount": 700, "sparkLine": { "totalChange": 12 } }] });
        let uniques = read(&uniques.to_string()).unwrap();
        assert_eq!(uniques[0].base.as_deref(), Some("Composite Bow"));
        assert_eq!(
            (uniques[0].change, uniques[0].listed),
            (Some(12.0), Some(700))
        );
    }
}
