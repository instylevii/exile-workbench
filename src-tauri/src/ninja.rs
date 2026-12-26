//! Going prices and exchange rates from poe.ninja. GitHub collects them for everyone every hour, with
//! `scripts/prices.mjs`: poe.ninja asks apps not to call it from each player's PC.

use crate::import::{address, web_client};
use crate::prices::{amount, currencies, usual, Amount, LEAST};
use crate::App;
use reqwest::{Client, StatusCode};
use serde::Serialize;
use std::collections::HashMap;
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};
use tauri::async_runtime::Mutex;
use tauri::State;
use workbench_core::{encode, parse_item, Item, Market};

const PRICES: &str = "raw.githubusercontent.com/instylevii/exile-workbench/prices";
pub const FILES: [&str; 2] = ["currency.tsv", "uniques.tsv"];
const KEEP: Duration = Duration::from_secs(15 * 60);
/// How soon to ask again when they couldn't be downloaded.
const RETRY: Duration = Duration::from_secs(5 * 60);
/// The real files are under 0.5 MB.
const LARGEST: usize = 4 * 1024 * 1024;

/// What each currency is worth in Divine Orbs, by its short name.
pub type Rates = HashMap<String, f64>;

struct Entry {
    /// The short name of a currency.
    id: Option<String>,
    name: String,
    /// The type of a unique.
    base: Option<String>,
    corrupted: bool,
    /// In Divine Orbs.
    worth: f64,
    /// How much its price changed in a week, as a percentage.
    change: Option<f64>,
    listed: Option<u32>,
    /// The currency it is traded for the most.
    traded: Option<String>,
}

/// One league's prices.
pub struct Prices {
    /// The files as they were downloaded, for the data folder.
    pub texts: [String; 2],
    /// When they were collected, such as "2026-12-25T15:58Z".
    updated: String,
    currency: Vec<Entry>,
    uniques: Vec<Entry>,
}

/// Why there are no prices.
#[derive(Clone, Copy, PartialEq)]
pub enum Missing {
    /// They aren't collected for this league.
    League,
    /// They couldn't be downloaded.
    Now,
}

type Found = Result<Arc<Prices>, Missing>;
/// The league, when to download its prices again, and what was found.
static KEPT: LazyLock<Mutex<Option<(String, Instant, Found)>>> = LazyLock::new(Mutex::default);

/// Reads one file: a line about it, the names of its columns, then the rows.
fn read(text: &str) -> Vec<Entry> {
    let mut lines = text.lines().skip(1);
    let columns: Vec<_> = lines.next().unwrap_or_default().split('\t').collect();
    let entries = lines.filter_map(|line| {
        let cells: Vec<_> = line.split('\t').collect();
        let cell = |name: &str| {
            let place = columns.iter().position(|column| *column == name)?;
            cells.get(place).copied().filter(|cell| !cell.is_empty())
        };
        Some(Entry {
            id: cell("id").map(Into::into),
            name: cell("name")?.into(),
            // Some have a variant after it, in brackets.
            base: cell("base").and_then(|b| Some(b.split(" (").next()?.into())),
            corrupted: cell("corrupted").is_some(),
            worth: cell("divine")?.parse().ok()?,
            change: cell("change in 7 days (%)").and_then(|c| c.parse().ok()),
            listed: cell("listed").and_then(|c| c.parse().ok()),
            traded: cell("traded for").map(Into::into),
        })
    });
    entries.collect()
}

/// "# League: X. Updated: 2026-12-25 15:58 UTC. …" gives "2026-12-25T15:58Z".
fn updated(text: &str) -> Option<String> {
    let (time, _) = text
        .lines()
        .next()?
        .split_once("Updated: ")?
        .1
        .split_once(" UTC")?;
    Some(format!("{}Z", time.replace(' ', "T")))
}

async fn file(client: &Client, league: &str, name: &str) -> Result<String, Missing> {
    let page = address(&format!("{PRICES}/{}/{name}", encode(league)));
    let request = client.get(page).timeout(Duration::from_secs(10));
    let response = request.send().await.map_err(|_| Missing::Now)?;
    if response.status() == StatusCode::NOT_FOUND {
        return Err(Missing::League);
    }
    let mut response = response.error_for_status().map_err(|_| Missing::Now)?;
    let mut text = vec![];
    while let Some(part) = response.chunk().await.map_err(|_| Missing::Now)? {
        text.extend_from_slice(&part);
        if text.len() > LARGEST {
            return Err(Missing::Now);
        }
    }
    let text = String::from_utf8(text).map_err(|_| Missing::Now)?;
    if text.starts_with(&format!("# League: {league}. ")) {
        Ok(text)
    } else {
        Err(Missing::Now)
    }
}

async fn download(league: &str) -> Found {
    let client = web_client().map_err(|_| Missing::Now)?;
    let [currency, uniques] = FILES;
    let texts = [
        file(&client, league, currency).await?,
        file(&client, league, uniques).await?,
    ];
    Ok(Arc::new(Prices {
        updated: updated(&texts[0]).ok_or(Missing::Now)?,
        currency: read(&texts[0]),
        uniques: read(&texts[1]),
        texts,
    }))
}

/// A league's prices, downloaded at most every 15 minutes.
pub async fn prices(league: &str) -> Found {
    // Held while downloading, so that only one does.
    let mut kept = KEPT.lock().await;
    let old = kept.take().filter(|(other, ..)| other == league);
    if let Some((_, until, found)) = &old {
        if Instant::now() < *until {
            let found = found.clone();
            *kept = old;
            return found;
        }
    }
    let mut found = download(league).await;
    let wait = if found.as_ref().is_err_and(|e| *e == Missing::Now) {
        // Older prices are better than none.
        if let Some((_, _, Ok(old))) = old {
            found = Ok(old);
        }
        RETRY
    } else {
        KEEP
    };
    *kept = Some((league.into(), Instant::now() + wait, found.clone()));
    found
}

/// When the league's prices were collected. `refresh` downloads them again first, for a click on
/// Refresh: the newest ones GitHub has, which can be the same.
#[tauri::command]
pub async fn price_time(state: State<'_, App>, refresh: bool) -> Result<String, String> {
    let league = state.settings().league;
    if refresh {
        let found = Ok(download(&league).await.map_err(problem)?);
        *KEPT.lock().await = Some((league.clone(), Instant::now() + KEEP, found));
    }
    let prices = prices(&league).await.map_err(problem)?;
    Ok(prices.updated.clone())
}

fn problem(missing: Missing) -> &'static str {
    match missing {
        Missing::League => "There are no poe.ninja prices for this league.",
        Missing::Now => "Unable to get poe.ninja prices. Try again in a few minutes.",
    }
}

/// Empty if there are none. Prices still show without them.
pub async fn rates(league: &str) -> Rates {
    prices(league).await.map_or(Rates::new(), |p| p.rates())
}

impl Prices {
    fn rates(&self) -> Rates {
        let entries = self.currency.iter();
        entries
            .filter_map(|e| Some((e.id.clone()?, e.worth)))
            .collect()
    }

    /// The cheapest version of a unique, if it can't be told apart.
    fn find(&self, item: &Item, market: &Market) -> Option<&Entry> {
        if !market.unique {
            return self.currency.iter().find(|e| market.is(&e.name, None));
        }
        let corrupted = item.extras.marks.iter().any(|m| m.contains("Corrupted"));
        let same = self.uniques.iter();
        same.filter(|e| market.is(&e.name, e.base.as_deref()))
            .min_by(|a, b| {
                let other = |e: &Entry| e.corrupted != corrupted;
                (other(a).cmp(&other(b))).then(a.worth.total_cmp(&b.worth))
            })
    }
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
    let league = state.settings().league;
    let item = parse_item(&text).filter(|_| !league.is_empty());
    let Some((market, item)) = item.and_then(|item| Some((Market::of(&item)?, item))) else {
        return Ok(None);
    };
    let prices = prices(&league).await.map_err(problem)?;
    let Some(found) = prices.find(&item, &market) else {
        return Ok(None);
    };
    let rates = prices.rates();
    let shown = shown_in(found, currency.as_deref(), &rates);
    // Its price in itself is always 1.
    let itself = |c: &&str| found.id.as_deref() == Some(*c);
    let in_each = |worth| -> Vec<_> {
        let shown = currencies(shown, worth, &rates).filter(|c| !itself(c));
        shown.filter_map(|c| amount(worth, c, &rates)).collect()
    };
    Ok(Some(Going {
        price: in_each(found.worth),
        stack: (market.count > 1).then(|| in_each(found.worth * f64::from(market.count))),
        change: found.change,
        listed: found.listed,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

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
                corrupted: false,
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
    fn knows_when_prices_were_collected() {
        let first = "# League: Test. Updated: 2026-12-25 15:58 UTC. 1 Divine = 3 Exalted.\nname";
        assert_eq!(updated(first).as_deref(), Some("2026-12-25T15:58Z"));
        assert_eq!(updated("# League: Test."), None);
    }

    #[test]
    fn prices_uniques_and_currency() {
        let currency = "# League: Test.\nname\tcategory\tdivine\texalted\tchange in 7 days (%)\tid\ttraded for\nChaos Orb\tCurrency\t0.1\t20\t-3\tchaos\texalted\nExalted Orb\tCurrency\t0.005\t1\t0\texalted\tdivine\nDivine Orb\tCurrency\t1\t200\t0\tdivine\tchaos\n";
        let uniques = "# League: Test.\nname\tbase\tcorrupted\tdivine\tlisted\nTest Song\tWarden Bow (One)\t\t3\t7\nTest Song\tWarden Bow (Two)\t\t2\t8\nTest Song\tWarden Bow\tyes\t0.01\t9\n";
        let prices = Prices {
            currency: read(currency),
            uniques: read(uniques),
            texts: Default::default(),
            updated: String::new(),
        };
        let chaos = &prices.currency[0];
        assert_eq!(
            (chaos.change, chaos.traded.as_deref()),
            (Some(-3.0), Some("exalted"))
        );
        assert_eq!(prices.uniques[0].listed, Some(7));
        let worth = |text: &str| {
            let item = parse_item(text).unwrap();
            let found = prices.find(&item, &Market::of(&item).unwrap());
            found.map(|entry| entry.worth)
        };
        assert_eq!(
            worth("Item Class: \nRarity: Currency\nChaos Orb"),
            Some(0.1)
        );
        let bow =
            "Item Class: Bows\nRarity: Unique\nTest Song\nWarden Bow\n--------\nItem Level: 80";
        assert_eq!(worth(bow), Some(2.0), "the cheapest");
        let corrupted = format!("{bow}\n--------\nCorrupted");
        assert_eq!(worth(&corrupted), Some(0.01));
        assert_eq!(worth(&bow.replace("Song", "Verse")), None);
    }
}
