# Crane matrix, junction column and generator potentials

Goal: the nightly gate, CI and the crane option matrix stay green without raising a ceiling.

- Done: nightly G5 compares with the previous scheduled run (3183); crane matrix addition kinds and ratchets (3184);
  rotated side-column junction box (3188, follow-up 3191).
- This PR: generator potentials (wire `potential`, symbol-map `pass`, `pass_suffixes`, `pass_feed`, `sources`).
- Next: the unfed nets that are left (radio outputs and stop relays, PLC output stage, load display, paired hoisting
  interlock contacts, motor PE of a second crane motion, terminal chains of the main contactor page).
