//! Talking to the add-on catalogue. Only runs when the person presses Refresh or Install in the
//! Add-ons window; blocking calls, so they run on a thread. The checks live in
//! `novo_addons::catalogue`.

use std::time::Duration;

use novo_addons::catalogue::{Catalogue, Entry, INDEX_URL, MAX_INDEX_BYTES};

/// For tests and offline work: an https address or a file path replaces the catalogue address.
pub(super) const INDEX_ENV: &str = "KOPERCAD_ADDON_INDEX";

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(30)))
        .build()
        .into()
}

fn get_bytes(url: &str, limit: u64) -> Result<Vec<u8>, String> {
    let mut resp = agent()
        .get(url)
        .header("User-Agent", concat!("KoperCAD/", env!("CARGO_PKG_VERSION")))
        .call()
        .map_err(|e| {
            format!("No answer from the catalogue ({e}). The program works offline; add-ons can still be installed from a file")
        })?;
    if !resp.status().is_success() {
        return Err(format!(
            "The catalogue answered with status {}",
            resp.status().as_u16()
        ));
    }
    resp.body_mut()
        .with_config()
        .limit(limit)
        .read_to_vec()
        .map_err(|e| format!("The answer could not be read: {e}"))
}

/// Blocking: reads and checks the index.
pub(super) fn fetch_index() -> Result<Catalogue, String> {
    let text = match std::env::var(INDEX_ENV).ok().as_deref() {
        Some(src) if src.starts_with("http://") => {
            return Err(format!("{INDEX_ENV}: plain http is not used"));
        }
        Some(src) if !src.starts_with("https://") => {
            std::fs::read_to_string(src).map_err(|e| format!("{src}: {e}"))?
        }
        Some(url) => text_of(get_bytes(url, MAX_INDEX_BYTES as u64)?)?,
        None => text_of(get_bytes(INDEX_URL, MAX_INDEX_BYTES as u64)?)?,
    };
    Catalogue::parse(&text)
}

fn text_of(bytes: Vec<u8>) -> Result<String, String> {
    String::from_utf8(bytes).map_err(|_| "The catalogue is not text".to_owned())
}

/// Blocking: downloads a package, checks it against its row and returns the bytes.
pub(super) fn download(entry: &Entry) -> Result<Vec<u8>, String> {
    if !entry.url_allowed() {
        return Err("That download address is not allowed".into());
    }
    let bytes = get_bytes(&entry.url, entry.size + 1)?;
    entry.check_download(&bytes)?;
    Ok(bytes)
}
