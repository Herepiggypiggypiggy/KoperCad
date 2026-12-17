# Safety lessons roadmap
Done: engine to ISO 13849-1:2016 Table 6 / K.1 (PR 2930), safety window anchors (2895), five lessons LEA-107 + TIN-207 (PR 2967, READY at 11a3c24b), e-stop machine example (PR 2996).
Held on norms we do not hold: guards/locking/series masking (ISO 14119), light curtain and stop time (13855), STO/SS1/SBC (61800-5-2), two-hand (13851), validation (13849-2 reading is helper-written, verify clauses).
Candidates with norms held: control-circuit faults (60204-1 9.4.3.1, hidden-fault rules W38), hold-to-run (9.2.3.5/9.2.3.7), monitored two-channel e-stop (13850 4.4.4, 60204-1 9.4.2), hoist (60204-32).
Retire old safety-circuit and safety-functions lessons with `lesson retire` when replaced.
