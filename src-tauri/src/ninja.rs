//! Going prices and exchange rates from poe.ninja's documented public API
//! (https://poe.ninja/docs/api). Only asked during a price check, and at most once an hour for
//! each list. It is only sent the league and which list.

use crate::import::web_client;
use crate::prices::{amount, Amount, Shared};
use crate::App;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};
use tauri::State;
use workbench_core::{encode, parse_item, Market};

const API: &str = "https://poe.ninja/poe2/api/economy";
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
        .get(format!("{API}/{kind}/overview?league={league}&type={name}"))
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

#[derive(Serialize)]
pub struct Going {
    price: Amount,
    /// For all of them, if there is more than one.
    stack: Option<Amount>,
    change: Option<f64>,
    listed: Option<u32>,
}

/// The going price of currency or a unique. `None` if poe.ninja doesn't have it.
#[tauri::command]
pub async fn going_price(state: State<'_, App>, text: String) -> Result<Option<Going>, String> {
    let league = encode(&state.settings().league);
    let market = parse_item(&text).and_then(|item| Market::of(&item));
    let Some(market) = market.filter(|_| !league.is_empty()) else {
        return Ok(None);
    };
    let client = web_client().map_err(|e| e.to_string())?;
    let rates = rates(&client, &league).await;
    let mut reached = false;
    for name in &market.lists {
        let Some(list) = list(&client, &league, name).await else {
            continue;
        };
        reached = true;
        let found = list.iter().find(|e| market.is(&e.name, e.base.as_deref()));
        if let Some(found) = found {
            let count = f64::from(market.count);
            return Ok(Some(Going {
                price: amount(found.worth, &rates),
                stack: (market.count > 1).then(|| amount(found.worth * count, &rates)),
                change: found.change,
                listed: found.listed,
            }));
        }
    }
    if reached {
        Ok(None)
    } else {
        Err("Couldn't reach poe.ninja. Try again in a few minutes.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_both_kinds_of_list() {
        let currency = json!({ "core": { "primary": "chaos", "rates": { "divine": 0.05 } },
            "lines": [{ "id": "divine", "primaryValue": 20, "sparkline": { "totalChange": -3.5 } },
                { "id": "odd", "primaryValue": null }],
            "items": [{ "id": "divine", "name": "Divine Orb" }, { "id": "odd", "name": "Odd Orb" }] });
        let currency = read(&currency.to_string()).unwrap();
        assert_eq!(currency.len(), 1);
        assert_eq!(
            (currency[0].name.as_str(), currency[0].worth),
            ("Divine Orb", 1.0)
        );
        assert_eq!(currency[0].change, Some(-3.5));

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
