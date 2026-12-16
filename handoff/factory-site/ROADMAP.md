# Factory builder site core (novo-site): roadmap

Plan: `handoff/kits/factory-builder-plan.md` on the project mount (section 11). Schema reference: `docs/design/site-modules.md`.

- Done: crate `novo-site` (PR 2975). S1 module_interface schema 1, TOML loader and validator, pair and group matcher, mirror and self_test, 63 known-case tests (this branch).
- Next (other threads): S2 host kinds read descriptors from add-ons (`ModuleDescriptor::from_toml`, `load_dir`), S3 site data model (`src/model/`), S4 stand-ins (`src/standin/`), M1 simulation trait.
- Later for this lane: new port kinds or fields only through a schema bump with a migration; D1-D7 kit threads add descriptors and run `matcher::self_test` in their CI.
- Open: chemical-plant specifics (ATEX zones, dosing) are not in the schema yet; add a `hazard-zone` field to ports when the flagship example needs it.
