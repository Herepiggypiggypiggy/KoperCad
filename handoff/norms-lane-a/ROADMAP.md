# Norms lane A: standards baseline

Scope: re-base the IEC 60204-1 rule set on the 2018 edition, verify every clause pointer, add the missing supply and control-circuit protections, set the national (NEN) basis.

Done
- Edition label corrected to IEC 60204-1:2018 (EN IEC 60204-1:2018).
- Rule-reference layer `crates/novo-checks/src/standards/reference.rs`: edition record, a checked/corrected status and note per IEC rule, national basis (NEN 1010, NEN 3140).
- Pointers corrected: control-protection 7.2.4, short-circuit 7.2.3, motor-overload 7.3.1 (0.5 kW exemption), estop-present 9.2.3.4.2, estop-colour 10.2.1, stop-category 9.2.3.4.2, indicator-colour 10.3.2.
- Control voltage now 230 V ac at 50 Hz, 277 V at 60 Hz, 220 V dc, as a warning.
- New rules: phase-sequence (7.8), earth-fault-protection (7.7), control-insulation-fault (9.4.3.1).

Next
- Lane B (conductors, terminals) and D (safety) build on the reference layer: add their rules to `IEC_CLAUSES` with a status.
- Read IEC 60204-32:2008 for crane clauses; add hoist rules with pointers.
- 5.1 supply terminal marking (PE, IEC 60445 not at hand), 5.5 and 5.6 isolation devices and lock-off, 6.3 fault protection, 8.2.2 floor sizes (2.5/4 mm2) as a rule.
- NFPA 79 and UL 508A pointers are still unchecked.

Open
- NEN 1010 and NEN 3140 copies are old (2007+C1:2008, 2011); confirm current editions before quoting.
