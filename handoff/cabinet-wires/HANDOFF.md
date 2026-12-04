# Cabinet wires: handoff
Code: `crates/novo-routing/src/look.rs` (Look::of, lane_shifts, shifted), `novo-app/src/app/cabinet_routes.rs` (route_lines, draw, hover), `novo-scene3d/src/build/model.rs` (wire_colour_in, wires_with).
Find it: Cabinet > Route all (Ctrl+K "Route all wires"); hover a wire for number, potential and size; 3D shows the same colours.
Colours: L1 brown, L2 orange, L3 grey, N light blue, PE green, DC+ red, 0 V black, other blue. Phase from potential, else wire number, else pin names (marked "from pins").
EMC reads `points` (unshifted); only drawing uses `lane_points`.
Claude's picture (novo-ai cabinet_picture.rs on cab-colors) should switch to novo_routing::look.
