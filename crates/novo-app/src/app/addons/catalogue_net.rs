//! Talking to the add-on catalogue. Only runs when the person presses Refresh or Install in the
//! Add-ons window; blocking calls, so they run on a thread. The checks live in
//! `novo_addons::catalogue`.

use std::time::Duration;

use ureq::http::Uri;

use novo_addons::catalogue::{Catalogue, Entry, INDEX_URL, MAX_INDEX_BYTES};

/// For tests and offline work: an https address or a file path replaces the catalogue address.
pub(super) const INDEX_ENV: &str = "KOPERCAD_ADDON_INDEX";

/// Where GitHub sends a release download on. A redirect anywhere else is refused.
const GITHUB_HOSTS: [&str; 4] = [
    "github.com",
    "objects.githubusercontent.com",
    "raw.githubusercontent.com",
    "release-assets.githubusercontent.com",
];
/// GitHub uses one redirect; a few more are allowed for, never a chain.
const MAX_HOPS: usize = 3;

/// Redirects are followed here, not by ureq: ureq 3.4 reads a redirect whose headers arrive in
/// two pieces (GitHub's are some 6 kB) as a broken body and fails the whole download.
fn agent() -> ureq::config::ConfigBuilder<ureq::typestate::AgentScope> {
    ureq::Agent::config_builder()
        .tls_config(crate::net_trust::tls())
        .http_status_as_error(false)
        .max_redirects(0)
        .max_redirects_will_error(false)
        .timeout_global(Some(Duration::from_secs(30)))
}

/// An https address on one of GitHub's download hosts, or on the host first asked (a mirror).
fn github_hop(first: &Uri, next: &Uri) -> bool {
    next.scheme_str() == Some("https")
        && next
            .host()
            .is_some_and(|h| GITHUB_HOSTS.contains(&h) || Some(h) == first.host())
}

/// The full address a `Location` header names, seen from `from`.
fn resolve(from: &Uri, location: &str) -> Option<Uri> {
    if location.starts_with('/') && !location.starts_with("//") {
        let scheme = from.scheme_str()?;
        let authority = from.authority()?;
        format!("{scheme}://{authority}{location}").parse().ok()
    } else {
        location.parse().ok()
    }
}

fn get_bytes(url: &str, limit: u64) -> Result<Vec<u8>, String> {
    fetch(&agent().build().into(), url, limit, &github_hop)
}

fn fetch(
    agent: &ureq::Agent,
    url: &str,
    limit: u64,
    hop_allowed: &dyn Fn(&Uri, &Uri) -> bool,
) -> Result<Vec<u8>, String> {
    let first: Uri = url
        .parse()
        .map_err(|_| "That download address cannot be read".to_owned())?;
    let mut at = first.clone();
    for _ in 0..=MAX_HOPS {
        let mut resp = agent
            .get(at.clone())
            .header("User-Agent", concat!("KoperCAD/", env!("CARGO_PKG_VERSION")))
            .call()
            .map_err(|e| {
                format!("No answer from the catalogue ({e}). The program works offline; add-ons can still be installed from a file")
            })?;
        let status = resp.status();
        if status.is_redirection() {
            let next = resp
                .headers()
                .get("location")
                .and_then(|v| v.to_str().ok())
                .and_then(|l| resolve(&at, l))
                .ok_or("The download was sent on without an address")?;
            if !hop_allowed(&first, &next) {
                return Err(format!(
                    "The download was sent on to {}, which is not a GitHub download address; nothing was installed",
                    next.host().unwrap_or("an unreadable address")
                ));
            }
            at = next;
            continue;
        }
        if !status.is_success() {
            return Err(format!(
                "The catalogue answered with status {}",
                status.as_u16()
            ));
        }
        return resp
            .body_mut()
            .with_config()
            .limit(limit)
            .read_to_vec()
            .map_err(|e| format!("The answer could not be read: {e}"));
    }
    Err(format!(
        "The download was sent on more than {MAX_HOPS} times; nothing was installed"
    ))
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
    checked(entry, get_bytes(&entry.url, entry.size + 1))
}

/// Only bytes with the catalogue's size and SHA-256 go on to the install prompt.
fn checked(entry: &Entry, bytes: Result<Vec<u8>, String>) -> Result<Vec<u8>, String> {
    let bytes = bytes?;
    entry.check_download(&bytes)?;
    Ok(bytes)
}

#[cfg(test)]
#[path = "tests/catalogue_net.rs"]
mod tests;
