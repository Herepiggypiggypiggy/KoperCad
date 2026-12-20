# MCC kit T3 handoff
State 2026-12-16: package skeleton only (0 contributions), gate passes, fixture committed. Branch claude/project-thread-5a36xl.
Resume: `cargo build -p novo-cli && scripts/gates/mcc-kit.sh`. When pack/ changes, rebuild the fixture: `MCC_KIT_DIST=/tmp/d scripts/build-mcc-kit-addon.sh && cp /tmp/d/mcc-kit-*.kcaddon qa/fixtures/addons/`.
Trap: the hall move touches golden commands.tsv hash, assets/lessons/registry.json, centres.rs count and information-architecture.md; do not do it before T1.
Pattern copied from the crane kit (scripts/build-crane-kit-addon.sh).
