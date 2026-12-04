# Handoff: Claude lays out the cabinet
Code: crates/novo-ai/src/engineer/cabinet_build.rs (build_cabinet, plate ladder, auto parts, door devices, wire run text),
cabinet_picture.rs (plate PNG), host.rs `view_cabinet`, score.rs `cabinet_score`, bench prompts in crates/novo-ai/eval/bench/cabinet-*.json.
Where the user finds it: Help > Ask Claude, say "build the cabinet for this schematic"; the change set shows "Build the cabinet +CAB1 ...".
Design: Claude states intent only (enclosure, optional plate size, rebuild); rules/heat/duct/route engines do geometry. The planning code duplicates
novo-app cabinet_rules::plan/plate (headless copy); heat and wire lengths are planning models and the answer says so.
Auto parts only apply the Parts window's default choice (single Certain/Likely, size checked); the rest keep guessed sizes and the answer names them.
Unrouted wires that end on a field device or supply feed are reported as leaving the cabinet, not as failures.
