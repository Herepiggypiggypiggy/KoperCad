# TIN-214 Energy efficiency I: roadmap

Scope: the energy estimate engine (`novo_checks::energy`), the Check > Calculations > Energy tab, four Inspector rows, and five lessons on the pump-station example (path `tin-214`). QA block 29750-29799 (walks 29750-29754).

Done
- Engine: motors with stated or typical efficiency and power factor, `hours@percent` load profile, standby over the stopped hours, kVA/kvar and capacitor kvar for a target power factor, throttle against drive for a pump (cube law with static head, fixed pump curve). Unit tests and hand-worked cases; no standard table is used.
- Inspector rows (motors `efficiency_pct`, `power_factor`, `load_profile`; any device `standby_w`), project keys `energy.price_per_kwh` and `energy.idle_hours`, tab anchor `calc.tab.energy`, a model label "Energy" in About the numbers.
- Lessons tin-214-where-the-kwh-go, -motor-choice, -standby, -power-factor, -drive-or-throttle with finished versions, claims tests, Dutch twins.

Next (not in this PR)
- Motor efficiency classes and class limits (needs IEC 60034-30-1, not held).
- Metering plan and live meter (ALU-321 spec items B7, B8); price/idle hours as a lesson check needs a `project_field` check and solve op (ALU-318 spec A4).
- ALU-321 lessons still say the program holds no hours or efficiency: their owner should retarget steps to this engine (spec B1 to B5 are built here).
- Part-load efficiency of drives, harmonics and detuned banks (ALU lanes).
