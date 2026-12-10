# Multi-section cabinets in examples

Scope: examples that are a lineup of several cabinet sections (+CAB1..N), up to a whole site in one cabinet.

Done (PR on branch claude/project-thread-2amyqq):
- `cabinet.toml` `[[section]]`: each section is its own enclosure, sized by `novo_layout::fit` from the parts whose tag location is the section, heat-checked, own cable entries, optional busbar (`busbar_a`).
- `[[block]] kind = "dol"` (direct-on-line feeder with run selector and coil) and `location` on blocks.
- Gates: G-cabinet and G-heat loop over every plated enclosure (worst status, section named).
- Example `site-plant` (7 sections, 36 motors, 1.1 to 15 kW), written by `tools/gen_site_example.py`.
- Cabinet bar Panel list names what each section holds.

Next (not in this PR):
- 3D lineup: all sections side by side in the 3D view and a front elevation (3D scene builds one enclosure today).
- Inter-section cables/wires: wires between plates are unrouted today (`novo_routing` lists them in `unrouted`).
- Sections of more than 8 feeders once the ducts thread fixes OverfullDuct.
- QA scenario for the site example (G-visual is missing).
