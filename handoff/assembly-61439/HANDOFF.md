# Handoff: assembly IEC 61439

Branch `claude/project-thread-7k8c49` (repo kopercad). Code: `crates/novo-checks/src/assembly/`, `crates/novo-reports/src/assembly_doc.rs`, `crates/novo-app/src/app/assembly_doc/`. Tests: `crates/novo-checks/tests/assembly.rs`, unit tests in each module, `app/assembly_doc/tests.rs`, QA scenario `qa/scenarios/61439-assembly-window.qa`.

Where the user finds it: File > Project settings > Assembly (IEC 61439), or Ctrl+K "Assembly". (The Check menu is capped at 11 rows by `menu_rows_stay_inside_the_budget`; do not add a row there without raising the ceiling.)

Data: project info properties `assembly.<field>` (ratings), `assembly.design.<item>` and `assembly.routine.<unit>.<item>` (records, `route|by|date|reference|result|value|note`). Device properties read: `ics_ka`, `icm_ka`, `icw_ka`, `utilisation_category`, `ik_ka` (point current), `power_loss_w`; supply current is `supply.short_circuit_ka` (Protection window).

Rules kept: never says an assembly complies; calculated lines say "(estimate)"; a recorded pass does not outvote a failing calculation; numeric tables are own copies to verify against the licensed edition (private norm summaries in /mnt/project-files/handoff/norms/, no norm text in the repo).

Traps: new command needs the snapshot (`UPDATE_SNAPSHOT=1 cargo test -p novo-workflow --test command_table_snapshot`); QA scenario numbers must be unique; evidence goes on the mount only (`qa/pr<N>-<sha8>/`).
