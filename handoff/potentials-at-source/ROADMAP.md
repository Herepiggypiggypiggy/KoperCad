# Roadmap: potentials at the source

Goal (the owner, 2026-12-04): every wire knows its potential from the model, not from pin names, so cabinet and schematic wires can be coloured L1, L2, L3, N, PE, DC+ and 0 V (black), and the wire list and Ask Claude read the same facts.

1. Sources declare their outputs where they are placed (drive, supply, transformer, PLC output channel). Done.
2. Soft starters hand phases through (`carries`). Done.
3. What a wire carries (`novo_checks::potential_look`: names, phase, voltage, declared or carried). Done. Colours stay in `novo_routing::look` (PR 2423): it should call `potential_look::phase_of` so drive outputs `U V W` and `T1-2V` count as potential-based, not pin guesses.
4. Open: a visible "Declare sources" command for old projects (`novo_wiring::sources::declare_all` exists, no menu row yet); wire width by current from the potential's voltage and the rated current (sibling thread, wire sizing); supply terminals (sibling thread) set `Terminal::feed`.
5. Open: insulation colours in `novo-reports::wire_defaults` still follow the wire-colour standard (DC minus blue); the display look is separate on purpose.

## Follow-ups (not in PR 2426)
- Menu row and palette command for `sources::declare_all` on old projects (own PR from main).
- A power supply with no stated output voltage is named `+24V` with no voltage claimed. Label it (estimate) in the UI where the name is shown, or ask for the part's voltage; own PR.
- Wire width by current from the potential and the rated current (wire-sizing thread).
