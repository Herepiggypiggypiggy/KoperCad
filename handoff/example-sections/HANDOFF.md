# Handoff: multi-section examples

Branch `claude/project-thread-2amyqq`, repo kopercad. Files: `crates/novo-examples/src/build.rs` (sections, busbar), `spec.rs` (`SectionSpec`, `Block::Dol`), `gates/measure.rs` (loop), `examples/site-plant/`, `tools/gen_site_example.py`, tests `crates/novo-examples/tests/sections.rs`.

Resume: `python3 tools/gen_site_example.py`, `kopercad-cli example build examples/site-plant --output x.kopercad`, `kopercad-cli example verify site-plant --report`, `kopercad-cli example update-golden site-plant` after any change to the spec or the planner.

Traps:
- A part belongs to a section by the location of its tag (`=SITE+CAB3-Q21`). Parts with no location go to the only enclosure; with several sections give every tag a location.
- Sections are planned one after another (`routes_clean_for`), each from a generous plate that is then replaced by the fit result.
- Cross-plate wires are not routed: sections share potentials, not wires.
- G-cabinet is `partial` for the site example (one section is heat-sized above the smallest enclosure); do not loosen the rule.
- `novo_layout::entry_project::owner` was made `pub` for the entries of a section.
