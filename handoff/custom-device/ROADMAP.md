# Custom device creator: roadmap

Scope: a person can make a device the symbol library lacks (EV charger, PV array, busbar, RFID reader,
one-off machine part) from a form: connection points, kind, drawing, electrical data (power loss,
voltage, current, power) and size. Saved in the project and in the person's library.
Source: qa-weird reports (`01-search-no-match`, EV hub, data centre, model railway, ...).

Done
- Engine `novo_parts::custom_device`: spec, checks in plain words, real library symbol (box or busbar bar,
  4 mm grid, pin names inside, tag anchor, behavior slot), device properties, catalog part, project and
  folder storage.
- Placement carries the typed data on the device (`Catalog::set_device_defaults`, one undo step).
- Creator window (`device.create`: Ctrl+K "custom device", button in an empty search).
- New part form has power loss, voltage, current.
- Tag letters by kind (A E G T B P W); `busbar.*` is letter W.

Next (not built)
- Round and other body shapes; import a drawn symbol (DXF/SVG) as the body.
- Edit pins of a placed device (a custom device changed later does not rewrite placed instances; they keep
  the project copy).
- Part assignment suggestions for custom devices; catalog part creation from the creator (the engine has
  `DeviceSpec::catalog_part`, no button yet).
- Pin-kind wiring rules (`novo-editor/src/pinkind.rs`) know nothing of custom pin names.
- PDF and 3D check with custom symbols (art comes from the editor catalog; not checked on other consumers
  that use `Library::shared`: inspector preview, terminals geometry).
