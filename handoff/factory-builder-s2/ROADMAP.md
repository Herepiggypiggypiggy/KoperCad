# Factory builder S2 (add-on host kinds): roadmap

Scope: plan section 11, S2. Host only: manifest `[dependencies]`, kinds machine-module / plc-library / site-template, capability registry, catalogue install plan.

Done (this PR): manifest dependencies, scan enforcement, three kinds, `Capabilities`, `Catalogue::install_plan`, docs in docs/design/addons.md, tests tests/site_kinds.rs.
Next: app side, owned by the catalogue/add-ons UI thread: show companions in the Add-ons window Available list and details, an "Install selected" button that runs `install_plan` (one download per step), a "needs ..." line from `deps::check`. Then S1 (`module_interface` schema in novo-site, reads the descriptor files via `AddonSet::content("machine-module")`, replaces the minimal header in capabilities.rs where needed).
Not done: kopercad-addons repo index.json must carry `requires`/`recommends` for the factory-builder row (catalogue thread).
