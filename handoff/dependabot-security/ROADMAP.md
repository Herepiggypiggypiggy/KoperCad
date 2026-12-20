# Dependabot security fixes: roadmap

Scope: clear the Dependabot alerts of herepiggypiggypiggy/kopercad (6 open on 2026-12-07) and every `cargo audit` vulnerability.

Done: zip 8.6 removed (rust_xlsxwriter 0.105), calamine 0.40, rusqlite 0.43, ed25519-dalek 3, serde_json 1.0.157, url 2.5.9, tao 0.38 and wry 0.58 (glib 0.22.11).
Next: QA gate G4 on head and clean main, un-draft, hand to the even lead and Main A.
Open: re-check on Windows (wry 0.58 / tao 0.38 WebView2 supplier browser) after merge, run the app once.
Remaining cargo audit warnings (not vulnerabilities): ttf-parser unmaintained, proc-macro-error, rustix 1.1.5 unsound (pinned by a dependency), yanked clipboard-win, inout, pin-project-lite, wasmi.
