# D2 handoff (process and pumping modules)

Branch `claude/project-thread-q9xas0` from main 25c752d. One PR; the PR number and head are in PROGRESS.md.

State: five descriptors, kit skeleton, build script, tests green (`cargo test -p novo-site`), the packed kit passes `kopercad-cli addons inspect`.

Resume
```
CARGO_TARGET_DIR=/tmp/tgt cargo test -p novo-site --test kit_process_pumping
SITE_KIT_CLI=/tmp/tgt/debug/kopercad-cli scripts/build-site-kit-addon.sh process-pumping
```

Traps and decisions
- Every rating is an estimate with a source line saying it is not from a data sheet; a test fails if a rated port claims `exact` or an estimate has no source note. Only yes/no signals and interlocks are `exact`.
- Capability ids must be 2 to 64 characters; `[module] version` is optional and defaults to 1.0.0, descriptors here carry `version` equal to `kit_version` (a test holds that).
- The matcher compares fluid media case-insensitively: the pump station delivers `seed-oil`, the booster `water`; a variant does not change the port medium, the site instance does (S7).
- Mirror self-test: a fluid `in` port with `max_temp_c` is needed for the mirror temperature check; air ports at 0 bar are fine.
- Dev-dependency of novo-site on novo-addons (header reader); novo-addons has no internal dependencies, no cycle.
- A data-only kit adds no UI of its own: users see it under File > Add-ons once published; the Factory builder (S7) lists its modules.
- Owner: coordinator thread; reviewers by PR number (even: Main A or second even, odd: Main B or second odd).
