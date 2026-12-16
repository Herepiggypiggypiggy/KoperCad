# ALU-302 and ALU-306 lessons: roadmap

Scope: Aluminium courses ALU-302 (Machine safety III: devices and circuits) and ALU-306 (PLC safety and structure),
per `docs/learning/CURRICULUM.md`. Ids `alu-302-*` and `alu-306-*`, track `machines` (302) and `terminals` (306).
QA numbers: 4324-4326 (302; 4320-4323 went to alu-305), 4360-4369 (306). Rulebook: `docs/learning/PIPELINE.md` (W1-W36, on PR 2688's branch).

## Done
- alu-302-guard-door (drawn on @blank), alu-302-light-curtain, alu-302-relay-or-plc: ready.
- alu-306-io-naming, program-structure, failsafe-io (on @example:plc-cabinet), cogs-model: ready.
- Standards rule (Tadjiro): nothing that should come from a norm unless we hold the norm. Hence guard-locking
  (ISO 14119), two-hand (ISO 13851), enabling-mode, muting (IEC 62046) are drafts; the light curtain lesson
  has no distance figures (ISO 13855).

## Next (in order)
1. alu-302-guard-locking to ready when an ISO 14119 reader summary exists.
2. alu-302-two-hand, enabling-mode, muting: need library batches A and E (two-hand station, three-position
   switch, mode selector, muting sensors) and their norms.
3. alu-306-safety-plc: needs a safety card kind and a safe-channel mark in the I/O list (novo-plc has none).
4. Cogs: a lesson step that assigns a cog needs lesson anchors on the Cogs window buttons (assign is manual now).

## Gaps for the coordinator (missing app features)
- Library: guard locking switch, two-hand station, enabling switch, mode selector, muting sensors and lamp,
  safety PLC and safe I/O card.
- Safety window and Cogs window have no `{ui:...}` anchors yet (the safety lessons thread adds the Safety ones).
