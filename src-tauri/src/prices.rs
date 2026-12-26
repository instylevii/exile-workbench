//! Looks up prices on the trade site. Only for a search the player clicked, and never faster
//! than the site allows.

use crate::history::{log_price, now, Checked};
use crate::import::{address, web_client};
use crate::ninja::{self, Rates};
use crate::{windows, App};
use reqwest::header::HeaderMap;
use reqwest::{RequestBuilder, StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::ipc::Channel;
use tauri::{AppHandle, State};
use workbench_core::{encode, estimate, listed_item, Choice, Listed, Search};

const API: &str = "www.pathofexile.com/api/trade2";
/// The most the site gives details of at once. Asking once for each search keeps to its limits.
const LISTINGS: usize = 10;
/// The same search again soon shows the same prices.
const KEEP: Duration = Duration::from_secs(15 * 60);
/// A longer wait is reported instead.
const LONGEST_WAIT: Duration = Duration::from_secs(10);
/// The least time between two requests. The site can block a few sent at once for 10 minutes,
/// without saying so in its limits.
const GAP: Duration = Duration::from_secs(1);
/// The longest the site blocks anyone, so a wrong clock can't block for longer.
const LONGEST_BLOCK: Duration = Duration::from_secs(60 * 60);
const MAX_KEPT: usize = 30;
/// The site may count a request a little later than we do.
const MARGIN: Duration = Duration::from_secs(1);

/// At most `max` requests in any `period`.
struct Rule {
    max: usize,
    period: Duration,
    sent: VecDeque<Instant>,
}

impl Rule {
    fn new(max: usize, seconds: u64) -> Self {
        Self {
            max,
            period: Duration::from_secs(seconds) + MARGIN,
            sent: VecDeque::new(),
        }
    }

    fn forget_old(&mut self, now: Instant) {
        while self
            .sent
            .front()
            .is_some_and(|sent| now.duration_since(*sent) >= self.period)
        {
            self.sent.pop_front();
        }
    }

    fn wait(&mut self, now: Instant) -> Duration {
        self.forget_old(now);
        match self.sent.len().checked_sub(self.max) {
            // The time until enough of them are old enough to not count.
            Some(over) => self
                .sent
                .get(over)
                .map_or(self.period, |sent| self.period - now.duration_since(*sent)),
            None => Duration::ZERO,
        }
    }
}

/// Keeps to the limits for one kind of request. The site sends them with every answer.
struct Limiter {
    rules: Vec<Rule>,
    blocked_until: Option<Instant>,
}

impl Limiter {
    /// Starts with the limits the site had when this was written.
    fn new(rules: &[(usize, u64)]) -> Self {
        Self {
            rules: rules.iter().map(|(max, s)| Rule::new(*max, *s)).collect(),
            blocked_until: None,
        }
    }

    fn wait(&mut self, now: Instant) -> Duration {
        let blocked = self
            .blocked_until
            .map_or(Duration::ZERO, |until| until.saturating_duration_since(now));
        let rules = self.rules.iter_mut().map(|rule| rule.wait(now));
        rules.fold(blocked, Duration::max)
    }

    fn sent(&mut self, now: Instant) {
        for rule in &mut self.rules {
            rule.sent.push_back(now);
        }
    }

    fn block(&mut self, seconds: u64, now: Instant) {
        let until = now + Duration::from_secs(seconds) + MARGIN;
        self.blocked_until = self.blocked_until.max(Some(until));
    }

    /// `limits` is like "5:10:60,30:300:1800": how many requests, in how many seconds.
    /// `state` is how many the site has counted, in the same order, then how long it blocks us.
    fn learn(&mut self, limits: &str, state: &str, now: Instant) {
        let numbers = |text: &str| -> Vec<Vec<u64>> {
            text.split(',')
                .map(|part| {
                    part.split(':')
                        .filter_map(|n| n.trim().parse().ok())
                        .collect()
                })
                .collect()
        };
        let mut rules = vec![];
        for (limit, state) in numbers(limits).iter().zip(numbers(state)) {
            let (&[max, seconds, ..], &[count, _, blocked]) = (&limit[..], &state[..]) else {
                continue;
            };
            let mut rule = Rule::new(max as usize, seconds);
            let known = self.rules.iter().position(|r| r.period == rule.period);
            if let Some(known) = known {
                rule.sent = self.rules.swap_remove(known).sent;
            }
            rule.forget_old(now);
            // Counts requests by other programs, or by this one before it was restarted.
            while rule.sent.len() < count.min(max) as usize {
                rule.sent.push_back(now);
            }
            if blocked > 0 {
                self.block(blocked, now);
            }
            rules.push(rule);
        }
        if !rules.is_empty() {
            self.rules = rules;
        }
    }

    fn learn_from(&mut self, headers: &HeaderMap, now: Instant) {
        let get = |name: &str| headers.get(name).and_then(|v| v.to_str().ok());
        let names = get("x-rate-limit-rules").unwrap_or_default().split(',');
        let (limits, states): (Vec<_>, Vec<_>) = names
            .filter_map(|name| {
                let name = format!("x-rate-limit-{}", name.trim().to_lowercase());
                Some((get(&name)?, get(&format!("{name}-state"))?))
            })
            .unzip();
        self.learn(&limits.join(","), &states.join(","), now);
        if let Some(seconds) = get("retry-after").and_then(|s| s.parse().ok()) {
            self.block(seconds, now);
        }
    }
}

pub type Shared<T> = LazyLock<Mutex<T>>;
static SEARCHES: Shared<Limiter> =
    LazyLock::new(|| Mutex::new(Limiter::new(&[(5, 10), (15, 60), (30, 300), (600, 21600)])));
static FETCHES: Shared<Limiter> =
    LazyLock::new(|| Mutex::new(Limiter::new(&[(12, 4), (16, 12), (50, 300), (1000, 21600)])));
/// When the latest request goes out.
static LATEST: Shared<Option<Instant>> = LazyLock::new(Mutex::default);
/// Recent answers by their league and search, oldest first. Also has when, in milliseconds since 1970.
static KEPT: Shared<VecDeque<(String, Instant, u64, Prices)>> = LazyLock::new(Mutex::default);
static LEAGUES: Shared<Vec<String>> = LazyLock::new(Mutex::default);

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Listing {
    amount: f64,
    /// The site's short name, such as "exalted".
    currency: String,
    item_level: u32,
    /// When it was listed, such as "2026-12-21T09:37:01Z".
    listed: String,
    /// How many times the same seller lists one at this price.
    count: usize,
    #[serde(skip)]
    seller: String,
    /// The player's own.
    mine: bool,
    /// So cheap that the estimate leaves it out.
    too_cheap: bool,
    item: Listed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Amount {
    pub amount: f64,
    currency: String,
}

#[derive(Clone, Serialize)]
pub struct Estimated {
    /// The lowest and highest, in each currency. The first is the one most listings ask for.
    pub prices: Vec<(Amount, Amount)>,
    /// There are few listings, or their prices are far apart.
    pub rough: bool,
    /// How many listings were too cheap to count.
    ignored: usize,
}

#[derive(Clone, Serialize)]
pub struct Prices {
    /// How many items match.
    total: u64,
    /// The cheapest ones.
    listings: Vec<Listing>,
    estimate: Option<Estimated>,
}

#[derive(Deserialize)]
struct Found {
    id: String,
    result: Vec<String>,
    #[serde(default)]
    total: u64,
}

#[derive(Deserialize)]
struct Details {
    /// An item that was just sold is null.
    result: Vec<Option<Detail>>,
}
#[derive(Deserialize)]
struct Detail {
    listing: ListingDetail,
    item: Value,
}
#[derive(Deserialize)]
struct ListingDetail {
    indexed: String,
    price: Option<Price>,
    account: Account,
}
#[derive(Deserialize)]
struct Price {
    amount: f64,
    currency: String,
}
#[derive(Deserialize)]
struct Account {
    name: String,
}
#[derive(Deserialize)]
struct Failure {
    error: FailureReason,
}
#[derive(Deserialize)]
struct FailureReason {
    message: String,
}

fn problem(e: impl std::fmt::Display) -> String {
    format!("Unable to reach the trade site: {e}")
}

fn too_many(wait: Duration) -> String {
    let seconds = wait.as_secs() + 1;
    let time = match seconds {
        1 => "1 second".into(),
        2..=90 => format!("{seconds} seconds"),
        _ => format!("{} minutes", seconds.div_ceil(60)),
    };
    format!("Search limit reached. Try again in {time}.")
}

async fn sleep(time: Duration) {
    if !time.is_zero() {
        let _ = tauri::async_runtime::spawn_blocking(move || std::thread::sleep(time)).await;
    }
}

/// Takes the next time a request can go out, and gives how long that is from now.
fn next_turn(latest: &mut Option<Instant>, now: Instant) -> Duration {
    let turn = latest.map_or(now, |latest| now.max(latest + GAP));
    *latest = Some(turn);
    turn - now
}

/// Has when the site stops blocking the app, so that restarting doesn't forget it.
fn block_file(state: &App) -> PathBuf {
    state.settings_file.with_file_name("trade-block.txt")
}

fn save_block(file: &Path, wait: Duration, now: SystemTime) {
    let until = (now + wait).duration_since(UNIX_EPOCH).unwrap_or_default();
    // Without it, the site says so again.
    let _ = fs::write(file, until.as_secs().to_string());
}

fn saved_block(file: &Path, now: SystemTime) -> Duration {
    let until = fs::read_to_string(file).ok();
    let until = until.and_then(|text| text.trim().parse().ok());
    let until = Duration::from_secs(until.unwrap_or_default());
    let now = now.duration_since(UNIX_EPOCH).unwrap_or_default();
    until.saturating_sub(now).min(LONGEST_BLOCK)
}

/// Sends a request, or says how long to wait if it would be one too many.
async fn ask(
    request: RequestBuilder,
    limiter: &Mutex<Limiter>,
    block: &Path,
) -> Result<String, String> {
    let turn = next_turn(&mut LATEST.lock().unwrap(), Instant::now());
    sleep(turn).await;
    {
        let (mut limiter, now) = (limiter.lock().unwrap(), Instant::now());
        let wait = limiter.wait(now);
        if !wait.is_zero() {
            return Err(too_many(wait));
        }
        limiter.sent(now);
    }
    let request = request.header("Accept", "application/json");
    let response = request.send().await.map_err(problem)?;
    let status = response.status();
    let wait = {
        let (mut limiter, now) = (limiter.lock().unwrap(), Instant::now());
        limiter.learn_from(response.headers(), now);
        if status == StatusCode::TOO_MANY_REQUESTS && limiter.wait(now).is_zero() {
            limiter.block(60, now); // it didn't say how long
        }
        limiter.wait(now)
    };
    if status == StatusCode::TOO_MANY_REQUESTS {
        save_block(block, wait, SystemTime::now());
        return Err(too_many(wait));
    }
    let text = response.text().await.map_err(problem)?;
    if status.is_success() {
        return Ok(text);
    }
    Err(match serde_json::from_str::<Failure>(&text) {
        Ok(failure) => format!(
            "The trade site refused that search: {}",
            failure.error.message
        ),
        Err(_) => format!("Trade site unavailable ({status})."),
    })
}

fn read<T: serde::de::DeserializeOwned>(text: &str) -> Result<T, String> {
    serde_json::from_str(text).map_err(|e| format!("The trade site's answer has changed: {e}"))
}

/// Puts listings by the same seller at the same price together, so one can't fill the list.
fn group(found: Vec<Detail>) -> Vec<Listing> {
    let mut grouped: Vec<Listing> = vec![];
    for Detail { listing, item } in found {
        let Some(Price { amount, currency }) = listing.price else {
            continue;
        };
        let same = grouped.iter_mut().find(|l| {
            l.seller == listing.account.name && l.amount == amount && l.currency == currency
        });
        if let Some(same) = same {
            same.count += 1;
            continue;
        }
        grouped.push(Listing {
            amount,
            currency,
            item_level: item["ilvl"].as_u64().unwrap_or_default() as u32,
            listed: listing.indexed,
            count: 1,
            seller: listing.account.name,
            mine: false,
            too_cheap: false,
            item: listed_item(&item),
        });
    }
    grouped
}

/// Names look like "Name#1234". The number can be left out of the one in Settings.
fn is_mine(account: &str, seller: &str) -> bool {
    let (account, seller) = (account.trim().to_lowercase(), seller.to_lowercase());
    let name = seller.split('#').next().unwrap_or_default();
    !account.is_empty() && (account == seller || account == name)
}

/// Divine Orbs if it's worth one, or else Exalted Orbs.
pub fn usual(worth: f64) -> &'static str {
    if worth < 1.0 {
        "exalted"
    } else {
        "divine"
    }
}

/// The least of a currency that is worth showing: it rounds to one. Nobody pays 0.02 Divine.
pub const LEAST: f64 = 0.5;

/// The currencies to show a price in: the main one, then the standard ones it is enough of.
pub fn currencies<'a>(
    main: &'a str,
    worth: f64,
    rates: &'a Rates,
) -> impl Iterator<Item = &'a str> {
    let standard = ["exalted", "chaos", "divine"].into_iter();
    let enough = move |c: &&str| rates.get(*c).is_some_and(|rate| worth / rate >= LEAST);
    std::iter::once(main).chain(standard.filter(move |c| *c != main).filter(enough))
}

/// `None` if it isn't known what the currency is worth.
pub fn amount(worth: f64, currency: &str, rates: &Rates) -> Option<Amount> {
    let amount = worth / rates.get(currency)?;
    // 1.5 matters and 153.5 doesn't. Small ones keep two digits, such as 0.034.
    let places = if amount >= 10.0 {
        1.0
    } else if amount >= 1.0 {
        10.0
    } else {
        10f64.powf(1.0 - amount.log10().floor())
    };
    Some(Amount {
        amount: (amount * places).round() / places,
        currency: currency.into(),
    })
}

/// Marks the player's own listings and those that are too cheap, and estimates the price
/// from the rest.
fn judge(listings: &mut [Listing], account: &str, rates: &Rates) -> Option<Estimated> {
    let worth = |l: &Listing| rates.get(&l.currency).map(|rate| rate * l.amount);
    // Each seller counts once, so listing a lot of bait doesn't help.
    let mut sellers: HashMap<&str, f64> = HashMap::new();
    for listing in listings.iter() {
        let Some(worth) = worth(listing).filter(|_| !is_mine(account, &listing.seller)) else {
            continue;
        };
        let cheapest = sellers.entry(&listing.seller).or_insert(worth);
        *cheapest = cheapest.min(worth);
    }
    let found = estimate(sellers.into_values().collect());
    let mut ignored = 0;
    for listing in listings.iter_mut() {
        listing.mine = is_mine(account, &listing.seller);
        let cheap = found.is_some_and(|f| worth(listing).is_some_and(|w| w < f.from));
        listing.too_cheap = cheap && !listing.mine;
        if listing.too_cheap {
            ignored += listing.count;
        }
    }
    let found = found?;
    // In what most of them ask for, so it reads like the listings do.
    let mut asked: HashMap<&str, usize> = HashMap::new();
    let counted = listings.iter().filter(|l| !l.mine && !l.too_cheap);
    for listing in counted.filter(|l| worth(l).is_some()) {
        *asked.entry(&listing.currency).or_default() += listing.count;
    }
    let all: usize = asked.values().sum();
    let most = asked.into_iter().find(|(_, count)| count * 2 > all);
    let currency = most.map_or(usual(found.low), |(currency, _)| currency);
    let price = |c| Some((amount(found.low, c, rates)?, amount(found.high, c, rates)?));
    let prices: Vec<_> = currencies(currency, found.low, rates)
        .filter_map(price)
        .collect();
    if prices.is_empty() {
        return None;
    }
    Some(Estimated {
        prices,
        rough: found.rough,
        ignored,
    })
}

fn chosen(state: &App, text: &str, choice: Option<Choice>) -> Result<(Search, String), String> {
    let settings = state.settings();
    let league = settings.league;
    if league.is_empty() {
        return Err("Select a league to check prices.".into());
    }
    let mut search = Search::of(text).ok_or("That item can't be searched for.")?;
    match &choice {
        Some(choice) => search.choose(choice),
        None => {
            search.accept(&settings.lowest_roll);
            search.listings = settings.listings;
        }
    }
    Ok((search, league))
}

/// Waits until a search and its listings are allowed, unless that takes long.
async fn wait_for_turn(waiting: &Channel<()>, block: &Path) -> Result<(), String> {
    loop {
        let now = Instant::now();
        let search = SEARCHES.lock().unwrap().wait(now);
        // A search is no use without its prices.
        let wait = search.max(FETCHES.lock().unwrap().wait(now));
        let wait = wait.max(saved_block(block, SystemTime::now()));
        if wait.is_zero() {
            return Ok(());
        }
        if wait > LONGEST_WAIT {
            return Err(too_many(wait));
        }
        let _ = waiting.send(());
        sleep(wait).await;
    }
}

/// `waiting` is told when the search has to wait for its turn.
#[tauri::command]
pub async fn check_price(
    app: AppHandle,
    state: State<'_, App>,
    text: String,
    choice: Option<Choice>,
    waiting: Channel<()>,
) -> Result<Prices, String> {
    let (search, league) = chosen(&state, &text, choice)?;
    let account = state.settings().account;
    let block = block_file(&state);
    let query = search.query();
    let key = format!("{league} {query}");
    let client = web_client().map_err(problem)?;
    let known = {
        let mut kept = KEPT.lock().unwrap();
        kept.retain(|(_, when, _, _)| when.elapsed() < KEEP);
        let same = kept.iter().find(|(k, _, _, _)| *k == key);
        same.map(|(_, _, at, prices)| (*at, prices.clone()))
    };
    let log = |at,
               Prices {
                   total, estimate, ..
               }: &Prices| {
        let checked = Checked::site(at, &league, &search, *total, estimate.as_ref());
        log_price(&app, &text, checked);
    };
    if let Some((at, mut prices)) = known {
        // The account name may have changed since.
        let rates = ninja::rates(&league).await;
        prices.estimate = judge(&mut prices.listings, &account, &rates);
        log(at, &prices);
        return Ok(prices);
    }
    wait_for_turn(&waiting, &block).await?;

    let body = json!({ "query": query, "sort": { "price": "asc" } }).to_string();
    let request = client
        .post(address(&format!("{API}/search/poe2/{}", encode(&league))))
        .header("Content-Type", "application/json")
        .body(body);
    let found: Found = read(&ask(request, &SEARCHES, &block).await?)?;
    let mut listings = vec![];
    if !found.result.is_empty() {
        let ids = found.result[..found.result.len().min(LISTINGS)].join(",");
        let fetch = format!("{API}/fetch/{ids}?query={}&realm=poe2", found.id);
        let details: Details = read(&ask(client.get(address(&fetch)), &FETCHES, &block).await?)?;
        listings = group(details.result.into_iter().flatten().collect());
    }
    let rates = if listings.is_empty() {
        Rates::new()
    } else {
        ninja::rates(&league).await
    };
    let estimate = judge(&mut listings, &account, &rates);
    let prices = Prices {
        total: found.total,
        listings,
        estimate,
    };
    let at = now();
    log(at, &prices);
    let mut kept = KEPT.lock().unwrap();
    kept.push_back((key, Instant::now(), at, prices.clone()));
    if kept.len() > MAX_KEPT {
        kept.pop_front();
    }
    Ok(prices)
}

/// Opens the same search on the trade site, in the player's browser.
#[tauri::command]
pub fn open_trade_site(
    state: State<App>,
    text: String,
    choice: Option<Choice>,
) -> Result<(), String> {
    let (search, league) = chosen(&state, &text, choice)?;
    if windows::open_in_browser(&search.address(&league)) {
        Ok(())
    } else {
        Err("Unable to open your browser.".into())
    }
}

/// The leagues the trade site has now. Asks it once, until the app is restarted.
#[tauri::command]
pub async fn get_leagues() -> Result<Vec<String>, String> {
    #[derive(Deserialize)]
    struct Leagues {
        result: Vec<League>,
    }
    #[derive(Deserialize)]
    struct League {
        id: String,
        realm: String,
    }
    let known = LEAGUES.lock().unwrap().clone();
    if !known.is_empty() {
        return Ok(known);
    }
    let request = web_client()
        .map_err(problem)?
        .get(address(&format!("{API}/data/leagues")));
    let response = request.send().await.map_err(problem)?;
    let response = response.error_for_status().map_err(problem)?;
    let leagues: Leagues = read(&response.text().await.map_err(problem)?)?;
    let ours = leagues.result.into_iter().filter(|l| l.realm == "poe2");
    let names: Vec<String> = ours.map(|l| l.id).collect();
    *LEAGUES.lock().unwrap() = names.clone();
    Ok(names)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECOND: Duration = Duration::from_secs(1);

    #[test]
    fn waits_before_going_over_a_limit() {
        let mut limiter = Limiter::new(&[(2, 10), (3, 60)]);
        let start = Instant::now();
        limiter.sent(start);
        limiter.sent(start + 4 * SECOND);
        // Until the first is 10 seconds old, and one more for the margin.
        assert_eq!(limiter.wait(start + 5 * SECOND), 6 * SECOND);
        assert_eq!(limiter.wait(start + 11 * SECOND), Duration::ZERO);
        limiter.sent(start + 11 * SECOND);
        assert_eq!(limiter.wait(start + 30 * SECOND), 31 * SECOND);
    }

    #[test]
    fn learns_limits_and_other_requests() {
        let mut limiter = Limiter::new(&[(5, 10)]);
        let now = Instant::now();
        limiter.sent(now);
        limiter.learn("5:10:60,8:60:300", "1:10:0,7:60:0", now);
        assert_eq!(limiter.wait(now), Duration::ZERO);
        limiter.sent(now);
        assert_eq!(limiter.wait(now), 61 * SECOND);
        limiter.learn("5:10:60", "6:10:45", now);
        assert_eq!(limiter.wait(now), 46 * SECOND);
    }

    #[test]
    fn requests_are_spaced_out() {
        let (mut latest, now) = (None, Instant::now());
        assert_eq!(next_turn(&mut latest, now), Duration::ZERO);
        assert_eq!(next_turn(&mut latest, now), SECOND);
        assert_eq!(next_turn(&mut latest, now), 2 * SECOND);
        assert_eq!(next_turn(&mut latest, now + 5 * SECOND), Duration::ZERO);
    }

    #[test]
    fn a_block_is_remembered() {
        let name = format!("exile-workbench-block-{}.txt", std::process::id());
        let file = std::env::temp_dir().join(name);
        let now = UNIX_EPOCH + Duration::from_secs(1_800_000_000);
        assert_eq!(saved_block(&file, now), Duration::ZERO);
        save_block(&file, 516 * SECOND, now);
        assert_eq!(saved_block(&file, now + 16 * SECOND), 500 * SECOND);
        assert_eq!(saved_block(&file, now + 600 * SECOND), Duration::ZERO);
        save_block(&file, 100 * LONGEST_BLOCK, now);
        assert_eq!(saved_block(&file, now), LONGEST_BLOCK);
        fs::write(&file, "odd").unwrap();
        assert_eq!(saved_block(&file, now), Duration::ZERO);
        fs::remove_file(&file).unwrap();
    }

    #[test]
    fn groups_a_sellers_listings() {
        let one = |seller: &str, amount: f64| {
            json!({ "id": "x", "item": { "ilvl": 80 }, "listing": {
                "indexed": "2026-12-21T09:37:01Z", "account": { "name": seller },
                "price": { "type": "~price", "amount": amount, "currency": "exalted" } } })
        };
        let answer =
            json!({ "result": [one("a", 1.0), null, one("a", 1.0), one("b", 1.0), one("a", 2.0)] });
        let details: Details = read(&answer.to_string()).unwrap();
        let listings = group(details.result.into_iter().flatten().collect());
        let counts: Vec<_> = listings.iter().map(|l| (l.amount, l.count)).collect();
        assert_eq!(counts, [(1.0, 2), (1.0, 1), (2.0, 1)]);
    }

    fn listing(seller: &str, amount: f64, currency: &str) -> Listing {
        Listing {
            amount,
            currency: currency.into(),
            item_level: 80,
            listed: String::new(),
            count: 1,
            seller: seller.into(),
            mine: false,
            too_cheap: false,
            item: Listed::default(),
        }
    }

    #[test]
    fn estimates_across_currencies() {
        let rates = [("divine", 1.0), ("exalted", 0.01)];
        let rates = rates.map(|(id, worth)| (id.to_string(), worth)).into();
        let mut listings = vec![
            listing("bait#1", 1.0, "exalted"),
            listing("bait#1", 2.0, "exalted"),
            listing("Me#1234", 3.0, "exalted"),
            listing("a", 80.0, "exalted"),
            listing("b", 1.0, "divine"),
            listing("c", 1.0, "divine"),
            listing("d", 120.0, "exalted"),
            listing("e", 2.0, "divine"),
            listing("f", 5.0, "odd"),
        ];
        let found = judge(&mut listings, " me ", &rates).unwrap();
        assert_eq!(
            (
                found.prices[0].0.amount,
                found.prices[0].0.currency.as_str()
            ),
            (1.0, "divine")
        );
        assert_eq!((found.ignored, found.rough), (2, false));
        let mine: Vec<_> = listings.iter().filter(|l| l.mine).collect();
        assert_eq!(mine.len(), 1);
        assert!(!mine[0].too_cheap);
        assert!(judge(&mut listings, "", &Rates::new()).is_none());
    }

    #[test]
    fn estimates_in_the_currency_most_ask_for() {
        let rates = [
            ("divine", 1.0),
            ("exalted", 0.01),
            ("chaos", 0.1),
            ("regal", 0.005),
        ];
        let rates = rates.map(|(id, worth)| (id.to_string(), worth)).into();
        let currency = |asked: &[(f64, &str)]| {
            let sellers = asked.iter().enumerate();
            let mut listings: Vec<_> = sellers
                .map(|(i, (amount, currency))| listing(&i.to_string(), *amount, currency))
                .collect();
            let found = judge(&mut listings, "", &rates).unwrap();
            let (low, high) = &found.prices[0];
            assert_eq!(low.currency, high.currency);
            (low.amount, low.currency.clone())
        };
        let chaos = [
            (3.0, "chaos"),
            (3.0, "chaos"),
            (30.0, "exalted"),
            (3.0, "chaos"),
            (60.0, "regal"),
        ];
        assert_eq!(currency(&chaos), (3.0, "chaos".into()));
        let regal = [(60.0, "regal"); 5];
        assert_eq!(currency(&regal), (60.0, "regal".into()));
        // No currency has more than half.
        let mixed = [
            (3.0, "chaos"),
            (3.0, "chaos"),
            (30.0, "exalted"),
            (30.0, "exalted"),
            (60.0, "regal"),
        ];
        assert_eq!(currency(&mixed), (30.0, "exalted".into()));
    }

    #[test]
    fn leaves_out_tiny_amounts_of_other_currencies() {
        let rates = [("divine", 1.0), ("exalted", 0.01), ("chaos", 0.1)];
        let rates = rates.map(|(id, worth)| (id.to_string(), worth)).into();
        let shown = |main, worth| currencies(main, worth, &rates).collect::<Vec<_>>();
        assert_eq!(shown("exalted", 0.01), ["exalted"]);
        assert_eq!(shown("exalted", 0.06), ["exalted", "chaos"], "0.6 Chaos");
        assert_eq!(shown("chaos", 0.6), ["chaos", "exalted", "divine"]);
        assert_eq!(
            shown("divine", 0.02),
            ["divine", "exalted"],
            "always the main one"
        );
    }

    #[test]
    fn knows_the_players_name() {
        assert!(is_mine("Name#1234", "name#1234"));
        assert!(is_mine("name", "Name#1234"));
        assert!(!is_mine("name#1", "Name#1234"));
        assert!(!is_mine("", "Name#1234"));
    }

    #[test]
    fn rounds_amounts() {
        let rates = [("divine", 1.0), ("exalted", 0.01)];
        let rates = rates.map(|(id, worth)| (id.to_string(), worth)).into();
        let shown = |worth, currency| amount(worth, currency, &rates).map(|a| a.amount);
        assert_eq!(shown(153.52, "divine"), Some(154.0));
        assert_eq!(shown(1.52, "divine"), Some(1.5));
        assert_eq!(shown(0.2, "exalted"), Some(20.0));
        assert_eq!(shown(0.000344, "exalted"), Some(0.034));
        assert_eq!(shown(1.0, "odd"), None);
    }
}
