use regex::Regex;
use std::sync::LazyLock;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Resistance {
    /// Left blank in the character sheet.
    #[default]
    Unknown,
    /// Written as "Capped", so we don't know how far over the cap it is.
    Capped,
    Total(f64),
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Resistances {
    pub fire: Resistance,
    pub cold: Resistance,
    pub lightning: Resistance,
    pub chaos: Resistance,
}

static ROW: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\|\s*(Fire|Cold|Lightning|Chaos) res\s*\|([^|]*)\|").unwrap());
static NUMBER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"-?\d+").unwrap());

impl Resistances {
    /// Reads the "Fire res" / "Cold res" / ... rows of `notes/character.md`.
    pub fn from_markdown(text: &str) -> Self {
        let mut result = Self::default();
        for line in text.lines() {
            let line = line.replace('*', "");
            let Some(c) = ROW.captures(&line) else {
                continue;
            };
            // "75% (90%)" means 90% before the cap, so the last number wins.
            let value = match NUMBER.find_iter(&c[2]).last() {
                Some(n) => Resistance::Total(n.as_str().parse().unwrap_or(0.0)),
                None if c[2].to_lowercase().contains("capped") => Resistance::Capped,
                None => Resistance::Unknown,
            };
            match &c[1] {
                "Fire" => result.fire = value,
                "Cold" => result.cold = value,
                "Lightning" => result.lightning = value,
                _ => result.chaos = value,
            }
        }
        result
    }

    /// Adds to a known total, for example after swapping an item.
    pub(crate) fn change(&mut self, kind: &str, by: f64) {
        let value = match kind {
            "Fire" => &mut self.fire,
            "Cold" => &mut self.cold,
            "Lightning" => &mut self.lightning,
            _ => &mut self.chaos,
        };
        if let Resistance::Total(total) = value {
            *total += by;
        }
    }

    pub(crate) fn get(&self, kind: &str) -> Resistance {
        match kind {
            "Fire" => self.fire,
            "Cold" => self.cold,
            "Lightning" => self.lightning,
            _ => self.chaos,
        }
    }
}
