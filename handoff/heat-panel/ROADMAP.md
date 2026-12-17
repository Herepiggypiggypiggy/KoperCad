# Heat panel (readiness T8): roadmap

Goal: heat and airflow are one feature in one panel on the simulation contract (plan section 5.2:
Setup, Run, Result, Display), shared by Cabinet and 3D, with ordinary project undo.

1. PR 1 (this one): 3D Heat panel absorbs the Vents and fans window; the panel's private undo is gone
   (Edit > Undo is the only undo); `novo_theme::kit::sim_section` is the contract header.
2. PR 2: the same panel in Cabinet; the Cabinet Heat strip row and the rail "Vents and fans" jump to 3D go.
3. PR 3: legend states honest and quiet (one state at a time), legend in the canvas bottom-right slot.
4. PR 4: move the remaining heat windows (Cooling advice, what-if, cooler layout) onto the UI kit.
