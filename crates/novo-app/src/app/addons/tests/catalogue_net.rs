//! Downloads against a local server that redirects the way GitHub's release addresses do.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::time::Duration;

use super::*;

const PACKAGE: &[u8] = b"package bytes";

/// A server on a free port. `/release` answers 302 with 6 kB of headers, sent in two pieces
/// with a pause between them, and `Location: <to>`; `/file` is the package.
fn server(to: &'static str) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a local port");
    let base = format!("http://{}", listener.local_addr().expect("address"));
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut s) = stream else { return };
            std::thread::spawn(move || {
                let mut seen = Vec::new();
                let mut buf = [0u8; 1024];
                loop {
                    while !seen.windows(4).any(|w| w == b"\r\n\r\n") {
                        match s.read(&mut buf) {
                            Ok(0) | Err(_) => return,
                            Ok(n) => seen.extend_from_slice(&buf[..n]),
                        }
                    }
                    let request = String::from_utf8_lossy(&seen).into_owned();
                    seen.clear();
                    if request.starts_with("GET /release ") {
                        let head = format!(
                            "HTTP/1.1 302 Found\r\nTransfer-Encoding: chunked\r\nLocation: {to}\r\nContent-Security-Policy: {}\r\n\r\n0\r\n\r\n",
                            "a".repeat(6000)
                        );
                        let _ = s.write_all(&head.as_bytes()[..1500]);
                        let _ = s.flush();
                        std::thread::sleep(Duration::from_millis(200));
                        let _ = s.write_all(&head.as_bytes()[1500..]);
                    } else {
                        let _ = write!(
                            s,
                            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n",
                            PACKAGE.len()
                        );
                        let _ = s.write_all(PACKAGE);
                    }
                }
            });
        }
    });
    base
}

fn local() -> ureq::Agent {
    // no proxy: the machine's proxy settings must not catch the local server
    agent().proxy(None).build().into()
}

/// The test's stand-in for the GitHub hosts: the local server only.
fn local_hop(_: &Uri, next: &Uri) -> bool {
    next.host() == Some("127.0.0.1")
}

fn entry(sha: &str) -> Entry {
    let index = format!(
        r#"{{"format":1,"addons":[{{"id":"demo","name":"Demo","version":"1.0.0","size":{},"sha256":"{sha}","url":"https://github.com/Herepiggypiggypiggy/kopercad-addons/releases/download/demo-1.0.0/demo-1.0.0.kcaddon"}}]}}"#,
        PACKAGE.len()
    );
    Catalogue::parse(&index).expect("index").entries.remove(0)
}

#[test]
fn a_redirect_whose_headers_arrive_in_two_pieces_is_followed() {
    let base = server("/file");
    let got = fetch(&local(), &format!("{base}/release"), 100, &local_hop);
    assert_eq!(got.as_deref(), Ok(PACKAGE));
}

#[test]
fn a_redirect_to_another_host_is_refused_before_it_is_asked() {
    let base = server("http://elsewhere.invalid/file");
    let why = fetch(&local(), &format!("{base}/release"), 100, &local_hop).unwrap_err();
    assert!(why.contains("elsewhere.invalid"), "{why}");
    assert!(why.contains("not a GitHub download address"), "{why}");
}

#[test]
fn a_chain_of_redirects_stops_at_the_limit() {
    let base = server("/release");
    let why = fetch(&local(), &format!("{base}/release"), 100, &local_hop).unwrap_err();
    assert!(why.contains("more than 3 times"), "{why}");
}

#[test]
fn a_package_with_the_wrong_checksum_is_not_handed_on() {
    let base = server("/file");
    let url = format!("{base}/release");
    let good = novo_addons::trust::sha256_hex(PACKAGE);
    let fetched = || fetch(&local(), &url, 100, &local_hop);
    assert_eq!(checked(&entry(&good), fetched()).as_deref(), Ok(PACKAGE));
    let why = checked(&entry(&"0".repeat(64)), fetched()).unwrap_err();
    assert!(why.contains("checksum"), "{why}");
}

#[test]
fn only_https_on_a_github_host_or_the_first_host_is_a_hop() {
    let uri = |s: &str| s.parse::<Uri>().expect("uri");
    let first = uri("https://github.com/a/b/releases/download/x/x.kcaddon");
    for ok in [
        "https://release-assets.githubusercontent.com/x?sig=1",
        "https://objects.githubusercontent.com/x",
        "https://github.com/x",
    ] {
        assert!(github_hop(&first, &uri(ok)), "{ok}");
    }
    for bad in [
        "http://release-assets.githubusercontent.com/x",
        "https://example.org/x",
        "https://github.com.example.org/x",
        "https://github.com@example.org/x",
    ] {
        assert!(!github_hop(&first, &uri(bad)), "{bad}");
    }
}
