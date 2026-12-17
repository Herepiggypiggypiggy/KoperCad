# Roadmap: Claude builds multi-page machines
Goal: Ask Claude builds whole machines (conveyor with three motors, PLC and safety) over many pages that hang together.
Done (all merged, novo-ai only):
- #2377: connect across pages (named interruption points), supply_pins, build_machine, machine score, MACHINES prompt, 4 machine benchmark prompts, create-two-page-feed scenario, QA 2385/2385b.
- #2386: connect with terminal (field wiring through a strip), add_cables, build_machine location/cabinet/cables, FIELD WIRING prompt, create-field-wiring scenario, QA 2386/2386b.
- #2388: plc_io (PLC I/O pages and address table from a signal list via the novo-plc import engine), plc argument of build_machine, create-plc-io scenario, QA 2387/2387b.
Next, in order:
1. Real-model runs of the 4 machine prompts (needs the owner's key): `--bench --real`, read the machine score, tune prompt and tools from what fails.
2. Safety page pattern (e-stop chain, safety relay) as a build_machine recipe with the standards report caveats.
3. Terminal numbering for several strips and a cable schedule line in the final answer.
Open: macros leave entries open on purpose (supply_pins is the answer); real-model numbers not measured.
