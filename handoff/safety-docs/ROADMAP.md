# Safety documentation pack: roadmap
Scope: the pack itself (PDF, handover file 12, CSV exchange). Risk assessment = novo_checks::risk (key risk.assessment), requirements = PR 2673, validation = PR 2671: this lane owns no data model, it reads theirs (coordinator decision 2026-12-09).
Done (PR 2672): Dutch PDF pack (document control, calculation summary, notes), handover `12 Safety documentation.pdf`, CSV exchange v1 (export, import, parts data), buttons in Check > Safety functions.
Next, in order, each after the owning PR merges (rebase on main, no stacking):
1. Risk register sections from novo_checks::risk.
2. Requirements section from 2673, validation plan/records from 2671, with Dutch entries and a staleness note.
3. Table K.1 values and subsystem catalogue in the calculation section (needs licensed 13849-1).
4. Per-function sheets with block detail inside the pack.
Open: SISTEMA .ssm/.slb are not openly specified; only ask IFA with the owner's permission.
