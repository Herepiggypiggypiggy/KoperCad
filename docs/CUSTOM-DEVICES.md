# Custom devices

A device the library lacks is made in the creator: Ctrl+K "custom device",
or the button an empty symbol search shows ("Make "busbar" as a custom device").

The form has the name, the kind (equipment, load, source, converter, sensor, indicator, busbar), how it is
drawn (box with text, or a bar), the connection points (name, side, kind, spare) and the data: power loss,
rated power, voltage, current, width, height, depth. A figure left empty stays unknown; the heat estimate
lists the device as having no loss data and the cabinet layout guesses its size.

What it makes:

- a library symbol `custom/<name>` with the pin names written inside, a tag anchor and a behavior slot
  (a busbar joins all its pins into one net; a converter has an input and an output port),
- on every placed device the typed figures as properties (`power_loss_w` with source `typed` or
  `estimated`, `rated_voltage_v`, `rated_current_a`, `rated_power_kw`, `width_mm`, `height_mm`,
  `depth_mm`), read by the heat estimate, the cabinet layout and the calculations,
- the tag letter of the kind (equipment A, load E, source G, converter T, sensor B, indicator P, busbar W).

Saved in **This project** it is a property of the project file and opens anywhere; saved in **My library**
it is in your symbol folder (`custom/<name>.toml` and `.kcdevice`) and usable in every project. Placing a
library device copies it into the project first. The New part form (Parts window) takes power loss,
voltage and current as well, for a catalog part.

Not a validated safety design: the figures are the ones you type. Engine: `novo_parts::custom_device`.
