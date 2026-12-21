//! Import codes and links to them, the ways people share Path of Building builds.

use base64::engine::general_purpose::{GeneralPurpose, GeneralPurposeConfig};
use base64::engine::DecodePaddingMode;
use base64::{alphabet, Engine};
use regex::Regex;
use std::sync::LazyLock;

/// Far bigger than any real build. Stops a tiny code from unpacking into gigabytes.
const MAX_XML: usize = 20 * 1024 * 1024;

static POBBIN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:https?://)?(?:www\.)?pobb\.in/((?:u/[\w-]+/)?[\w-]+)(?:/raw)?/?(?:[?#].*)?$")
        .unwrap()
});
static POE_NINJA: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:https?://)?(?:poe\.ninja/poe2|poe2\.ninja)/pob/([\w-]+)/?(?:[?#].*)?$")
        .unwrap()
});
static BASE64: LazyLock<GeneralPurpose> = LazyLock::new(|| {
    let config =
        GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent);
    GeneralPurpose::new(&alphabet::URL_SAFE, config)
});

/// The site and the address of the import code behind a build link, or `None` if it isn't one.
pub fn link_address(text: &str) -> Option<(&'static str, String)> {
    let text = text.trim();
    if let Some(id) = POBBIN.captures(text) {
        return Some(("pobb.in", format!("https://pobb.in/{}/raw", &id[1])));
    }
    let id = POE_NINJA.captures(text)?;
    let address = format!("https://poe.ninja/poe2/pob/raw/{}", &id[1]);
    Some(("poe.ninja", address))
}

/// Unpacks an import code into the build's XML.
pub fn decode_code(code: &str) -> Result<String, String> {
    let problem = "That isn't a complete import code. Copy it again.";
    let code: String = code
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| match c {
            '+' => '-',
            '/' => '_',
            c => c,
        })
        .collect();
    let packed = BASE64.decode(code).map_err(|_| problem)?;
    let xml = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(&packed, MAX_XML)
        .map_err(|_| problem)?;
    String::from_utf8(xml).map_err(|_| problem.into())
}
