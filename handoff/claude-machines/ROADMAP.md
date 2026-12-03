# Roadmap: Claude builds multi-page machines
Goal: Ask Claude builds whole machines (conveyor with three motors, PLC and safety) over many pages that hang together.
Done (branch claude/project-thread-cjvr94, novo-ai only):
- connect across pages: a named interruption point on each page (engineer/link.rs); cross references follow from the name.
- supply_pins: end all open supply entries of a circuit in one all-or-nothing step (engineer/supply.rs).
- Machine score (links, supply, titles, spread) in engineer/score.rs, shown for builds that add 2+ pages.
- MACHINES OF SEVERAL PAGES paragraph in the system prompt; 4 machine benchmark prompts (bench/machine-*.json); scripted create-two-page-feed scenario.
Next, in order:
1. After #2371 (build_circuit) merges: build_machine (pages with columns and connections plus cross-page links in one validated call).
2. Terminal strips for field devices and cable plan in the machine flow (novo-terminals, novo-cables); contacts placed with parent on the power page.
3. Self-correction loop: after each page view_page + run_checks, machine score in the final answer; real-model runs of the 4 machine prompts (needs a key).
4. QA scenario with replay (qa/replay) and evidence from the exact head on the mount.
Open: macros leave entries open on purpose (supply_pins is the answer); real-model benchmark numbers not measured yet.
