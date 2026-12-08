# New crane project (template)

A starting point for an overhead crane instead of a blank project: a crane-shaped structure tree
(girder, hoist units, operator station, cabinets, limit switches, collision protection, load cell,
motors), drawing pages filed under it and a generated front-matter page that fills itself from the
project. Each page carries a circuit from the standard circuit library, chosen by the options of the
New crane project window: the number of hoist units (1 to 4) and the drive of the hoists and of the
travel motions (pole-changing motor on contactors, or frequency drive, each with a brake).

Find it in the app under Start centre, New crane project, or File > Templates and examples >
Overhead crane. The template is built by code (`crates/novo-examples/src/gallery/template/crane.rs`),
not from a spec folder, because its pages depend on the options.

By design the template holds no parts and no ratings: the parts the project picks decide them, so the
parts gate is not applicable. The open points that Issues lists are where the project connects the
supply, the operator station and the field devices. The crane example (`examples/crane-cabinet/`) is
the finished version of the same machine.
