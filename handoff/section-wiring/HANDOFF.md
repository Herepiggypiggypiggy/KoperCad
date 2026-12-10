# Section wiring handoff
Branch claude/project-thread-ymkmmg from main 71532a43e (after #2664). Code: crates/novo-routing/src/lineup.rs,
model.rs (cross_structure, Routed::transits/whole_length), novo-reports lengths.rs (Basis::AcrossSections),
novo-checks physical.rs (wall fill), novo-app cabinet/routes.rs (row_section), view3d/wires.rs.
Tests: novo-reports/tests/section_wiring.rs, novo-app example/tests/new.rs (site row).
Traps: the Site example's wires between sections do not exist (potentials), so it shows no transit;
a stated cable length wins over the transit; tests need the cable run cleared (no_run).
