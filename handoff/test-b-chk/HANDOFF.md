# Handoff: Test B checks
Results: feature-tests/CHK/{A-C,D-F,G-I,J-L,M-O,P-R,S-T}-B.md, pictures and scripts in feature-tests/CHK/B-shots/ (scripts/ has generators).
Build/run: cargo build -p novo-app -p novo-cli with CARGO_TARGET_DIR=/home/user/tgt; python layer: venv + `maturin develop` in crates/novo-py; GUI: `kopercad-cli qa run FILE.qa --size WxH --out DIR --app TGT/debug/kopercad` (absolute `open /path.novo` works). A scenario `wait 60` can hit the runner's 60 s per-command limit when frames take over 1 s (big projects).
Traps: python `p.close()` before reopening a file (lock); wire.number set via set_property did not change `number`; Ctrl+A with a lost text focus selects the whole drawing; Ctrl+K "Protection" + Enter places a macro.
Top findings: calc has no plausibility limits (S3), pairs table cap (S3), unknown safety severity/category rated (S3), numeric properties as text silently ignored (S3), Issues list not virtualised (S3), no check for absurd holes/cut-outs (S3).
