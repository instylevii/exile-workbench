//! Estimates what an item sells for from what similar ones are listed at.

/// Much cheaper than the typical listing: usually bait to make others list too low, or a mistake.
const TOO_CHEAP: f64 = 0.4;
/// Fewer sellers than this, or prices further apart, make a rough estimate.
const ENOUGH: usize = 5;
const SPREAD: f64 = 3.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Estimate {
    pub low: f64,
    pub high: f64,
    pub rough: bool,
    /// Listings under this were left out.
    pub from: f64,
}

/// The value a share of the way through a sorted list.
fn at(sorted: &[f64], share: f64) -> f64 {
    let place = (sorted.len() - 1) as f64 * share;
    let (before, after) = (
        sorted[place.floor() as usize],
        sorted[place.ceil() as usize],
    );
    before + (after - before) * place.fract()
}

/// `prices` has the cheapest price of each seller, all in the same currency. They are the
/// cheapest on the site, so the estimate is from their lower middle.
pub fn estimate(mut prices: Vec<f64>) -> Option<Estimate> {
    prices.retain(|p| p.is_finite() && *p > 0.0);
    if prices.is_empty() {
        return None;
    }
    prices.sort_by(f64::total_cmp);
    let limit = at(&prices, 0.5) * TOO_CHEAP;
    let cheap = prices.iter().filter(|p| **p < limit).count();
    // When it is more than a third of them, that is just what it costs.
    let kept = &prices[cheap.min(prices.len() / 3)..];
    let (low, high) = (at(kept, 0.25), at(kept, 0.5));
    Some(Estimate {
        low,
        high,
        rough: kept.len() < ENOUGH || high > low * SPREAD,
        from: kept[0],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaves_out_bait() {
        let found = estimate(vec![1.0, 1.0, 50.0, 60.0, 60.0, 70.0, 80.0, 90.0]).unwrap();
        assert_eq!(found.from, 50.0);
        assert!(!found.rough);
        assert!(found.low >= 55.0 && found.high <= 70.0, "{found:?}");
    }

    #[test]
    fn a_common_low_price_is_the_price() {
        let found = estimate(vec![1.0, 1.0, 1.0, 1.0, 50.0, 60.0]).unwrap();
        assert_eq!((found.low, found.from), (1.0, 1.0));
    }

    #[test]
    fn few_or_spread_out_listings_are_rough() {
        assert_eq!(estimate(vec![]), None);
        assert!(estimate(vec![5.0]).unwrap().rough);
        assert!(
            estimate(vec![3.0, 3.0, 25.0, 300.0, 1500.0, 6000.0])
                .unwrap()
                .rough
        );
    }
}
