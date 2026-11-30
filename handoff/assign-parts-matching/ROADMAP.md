# Assign parts matching

Scope: "Assign parts to all devices" never offers a part of the wrong kind or size, and "Certain" means kind and size agree.

Done: kinds for sensors/limit switches, meters, transformers, sources, heaters and discrete components; size check (`novo-parts/src/rating.rs`); unchecked size never auto-applied; "Part too small" check; dialog wording.

Next: macros that carry parts (the circuit macros ship none, so identical channels stay part-less); "tick all identical rows" in the dialog; sensor and meter parts in the starter catalog.
