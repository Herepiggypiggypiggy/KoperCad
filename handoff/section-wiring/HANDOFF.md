# Section wiring handoff
State 2026-12-10: all three PRs merged (#2725, #2751, #2768). Nothing open.
Code: crates/novo-routing/src/lineup.rs (rows, transit, passage_fills, busbar_findings), model.rs (cross_structure, Routed::transits and whole_length),
novo-reports lengths.rs (Basis::AcrossSections), novo-checks physical.rs (wall fill, section_busbars, ProblemKind::SectionBusbar),
novo-app cabinet/routes.rs (row_section), view3d/wires.rs. Design: docs/design/section-wiring.md.
Site example: tools/gen_site_example.py writes the control link (page 14); regenerate with it and `kopercad-cli example update-golden site-plant`.
Traps: sections are a row only through lineup.* structure properties (build.rs sets them for any multi-section example, which changes the project hash
in the goldens); a stated cable length wins over the transit; evidence runs must run in-turn (background jobs die with the turn); cloud disk fills
(delete target/debug/incremental). Commit author must be KoperVonk.
