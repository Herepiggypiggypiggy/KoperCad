//! A local HTTPS server signed by an authority made for the test: trusted when the computer's
//! store has that authority, refused when it does not.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::Arc;

use rcgen::{BasicConstraints, CertificateParams, IsCa, Issuer, KeyPair};
use rustls::pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer};

use super::*;

/// The authority's certificate and the address of a server it signed for.
fn server() -> (rustls_native_certs::CertificateResult, String) {
    let ca_key = KeyPair::generate().unwrap();
    let mut ca = CertificateParams::new(Vec::new()).unwrap();
    ca.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    let ca_cert = ca.self_signed(&ca_key).unwrap();
    let issuer = Issuer::new(ca, ca_key);
    let key = KeyPair::generate().unwrap();
    let cert = CertificateParams::new(vec!["localhost".to_owned()])
        .unwrap()
        .signed_by(&key, &issuer)
        .unwrap();
    let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.serialize_der()));
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = rustls::ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![cert.der().clone()], key)
        .unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!(
        "https://localhost:{}/",
        listener.local_addr().unwrap().port()
    );
    std::thread::spawn(move || {
        let config = Arc::new(config);
        for stream in listener.incoming().flatten() {
            let tls = rustls::ServerConnection::new(config.clone()).unwrap();
            let mut s = rustls::StreamOwned::new(tls, stream);
            let mut seen = [0u8; 4096];
            if s.read(&mut seen).is_ok() {
                let _ = s.write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok",
                );
                s.conn.send_close_notify();
                let _ = s.flush();
            }
        }
    });
    let mut store = rustls_native_certs::CertificateResult::default();
    store.certs.push(ca_cert.der().clone());
    (store, url)
}

fn get(tls: TlsConfig, url: &str) -> Result<String, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .tls_config(tls)
        .proxy(None)
        .build()
        .into();
    let mut answer = agent.get(url).call().map_err(|e| e.to_string())?;
    answer
        .body_mut()
        .read_to_string()
        .map_err(|e| e.to_string())
}

#[test]
fn an_authority_in_the_computers_store_is_trusted() {
    let (store, url) = server();
    assert_eq!(get(with_roots(Arc::new(roots(store))), &url).unwrap(), "ok");
}

#[test]
fn an_authority_that_is_in_neither_list_is_refused() {
    let (_, url) = server();
    let empty = rustls_native_certs::CertificateResult::default();
    let error = get(with_roots(Arc::new(roots(empty))), &url).unwrap_err();
    assert!(error.contains("certificate"), "{error}");
}

#[test]
fn the_built_in_list_stays_when_the_store_is_empty() {
    let empty = rustls_native_certs::CertificateResult::default();
    assert!(roots(empty).len() > 50);
}

/// Ask Claude's own transport, with the app's settings: verification stays on.
#[test]
fn ask_claude_refuses_an_untrusted_certificate() {
    use novo_ai::api::{HttpRequest, Method, Transport, UreqTransport};
    let (store, url) = server();
    let request = HttpRequest {
        method: Method::Get,
        url,
        headers: Vec::new(),
        body: String::new(),
    };
    let empty = rustls_native_certs::CertificateResult::default();
    let mut transport = UreqTransport::with_tls(with_roots(Arc::new(roots(empty))));
    let error = transport.send(&request).unwrap_err();
    assert!(error.contains("certificate"), "{error}");
    let mut transport = UreqTransport::with_tls(with_roots(Arc::new(roots(store))));
    assert_eq!(transport.send(&request).unwrap().body, "ok");
}
