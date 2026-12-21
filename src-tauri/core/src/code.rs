//! Build codes and pobb.in links, the two ways people share Path of Building builds.

use base64::engine::general_purpose::{GeneralPurpose, GeneralPurposeConfig};
use base64::engine::DecodePaddingMode;
use base64::{alphabet, Engine};
use regex::Regex;
use std::sync::LazyLock;

/// Far bigger than any real build. Stops a tiny code from unpacking into gigabytes.
const MAX_XML: usize = 20 * 1024 * 1024;

static LINK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:https?://)?(?:www\.)?pobb\.in/((?:u/[\w-]+/)?[\w-]+)(?:/raw)?/?(?:[?#].*)?$")
        .unwrap()
});
static BASE64: LazyLock<GeneralPurpose> = LazyLock::new(|| {
    let config =
        GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent);
    GeneralPurpose::new(&alphabet::URL_SAFE, config)
});

/// The address of the build code behind a pobb.in link, or `None` if it isn't one.
pub fn pobbin_address(text: &str) -> Option<String> {
    let id = LINK.captures(text.trim())?;
    Some(format!("https://pobb.in/{}/raw", &id[1]))
}

/// Unpacks a build code into the build's XML.
pub fn decode_code(code: &str) -> Result<String, String> {
    let problem = "That isn't a complete build code. Copy it again from Path of Building 2.";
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
