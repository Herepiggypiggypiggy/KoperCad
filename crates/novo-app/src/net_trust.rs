//! Which certificate authorities the app's own HTTPS calls trust.
//!
//! Both the list built into the program and the store of the computer (on Windows the certificate
//! store of the signed-in user, which includes what a company's administrator adds). A network that
//! inspects HTTPS signs with its own authority; that authority is only in the computer's store.
//! Reading the store needs no admin rights, and certificates are always verified.

use std::sync::{Arc, OnceLock};

use rustls_native_certs::CertificateResult;
use ureq::tls::{Certificate, RootCerts, TlsConfig};

/// The TLS settings for add-on downloads, the update check and Ask Claude.
pub(crate) fn tls() -> TlsConfig {
    static ROOTS: OnceLock<Arc<Vec<Certificate<'static>>>> = OnceLock::new();
    with_roots(
        ROOTS
            .get_or_init(|| Arc::new(roots(rustls_native_certs::load_native_certs())))
            .clone(),
    )
}

fn with_roots(roots: Arc<Vec<Certificate<'static>>>) -> TlsConfig {
    TlsConfig::builder()
        .root_certs(RootCerts::Specific(roots))
        .build()
}

/// The built-in authorities plus those of the computer. A store that cannot be read, or one bad
/// entry in it, leaves the built-in list and the entries that could be read.
fn roots(computer: CertificateResult) -> Vec<Certificate<'static>> {
    webpki_root_certs::TLS_SERVER_ROOT_CERTS
        .iter()
        .chain(&computer.certs)
        .map(|c| Certificate::from_der(c.as_ref()).to_owned())
        .collect()
}

#[cfg(test)]
#[path = "app/addons/tests/net_trust.rs"]
mod tests;
