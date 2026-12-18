# D3 handoff (conveyor and packaging modules)

Branch `claude/d3-conveyor-modules-q9xas0` from main 25c752d, independent of D2 (shared files are identical in both PRs: `scripts/build-site-kit-addon.sh`, `crates/novo-site/tests/kit_common/mod.rs`, the dev-dependency line, so either merges first).

State: six descriptors, kit skeleton, tests green (`cargo test -p novo-site`), packed kit passes `kopercad-cli addons inspect`.

Resume
```
CARGO_TARGET_DIR=/tmp/tgt cargo test -p novo-site --test kit_conveyor
SITE_KIT_CLI=/tmp/tgt/debug/kopercad-cli scripts/build-site-kit-addon.sh conveyor-kit
```

Traps and decisions
- Same estimate rule as D2: no rating is `exact`; sources say "not read from a maker data sheet".
- The matcher compares item kind exactly unless the input says `any`; a belt discharge declares `bottle-1l`, the site sets the item per instance.
- Mass limit on `filler-oil.bottles_in` is the star wheel pocket (1.2 kg), an empty bottle is 0.2 kg; a belt carrying filled bottles (1.0 kg) must still connect.
- Heights: belts and the filler/labeller transfer at 900 mm, case packer out and palletiser in at 800 mm, so a case into a belt asks for a height adapter (tested).
- The filler inlet is tested against a rebuilt DN 50 outlet so this kit's tests need no other kit.
- Product rate unit is items per minute; the pallet is 0.25 per minute.
