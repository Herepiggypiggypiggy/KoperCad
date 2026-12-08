# parts-data (readiness plan T11): roadmap
Scope: make "Certain" mean something for catalog parts, close library gaps, tag letters per IEC 81346, supplier imports.
Done: rating checks v2 (voltage rating, breaking capacity) in novo-parts rating.rs; catalog audit tests.
Next, in order: (1) real maker values replacing the "estimated" voltage and breaking-capacity entries in starter.json (needs datasheets); (2) rating checks for Motor, Lamp, Fan, PSU input and drive input (device voltage_v is ambiguous there, needs a clear device key); (3) tag letters per 81346 with the norms conductors lane (via coordinator); (4) supplier imports.
Open: no new crate; norm text is never copied into the repo.
