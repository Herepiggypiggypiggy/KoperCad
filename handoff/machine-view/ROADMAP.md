# Machine view (crane plan K20)
Goal: the 3D hoist view becomes a general machine view in core; kits supply scenes through the `simulation` add-on kind.
- Slice 1 (this PR): `novo-view3d::machine` (scene data: boxes in a parent tree, slide/turn joints, signals), two shipped scenes, window picker, rename to Machine view.
- Next: load scenes from installed add-ons (`simulation` kind, `.simulation.toml`), signals from hoist/winch/Cogs outputs and not only travel axes, cylinders and meshes, rope parts, scene saved in the project, crane as a declared scene.
