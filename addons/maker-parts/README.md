# Maker parts add-on

Cables, cable glands, circuit breakers, residual current breakers, climate control, sensors, signal towers,
power supplies and terminals (also for large supply cables), with values from the makers' public data. Optional and never bundled: build it with
`scripts/build-maker-parts-addon.sh`, then install the `.kcaddon` file (File > Add-ons). The parts
then show in the parts catalogue and in a device's part list.

One file per maker and family under `pack/data/parts/`, named `<family>-<maker>.parts.toml`.

## Rules for a row

- Every value in `data` has a `sources` entry. `maker_datasheet` only for a value read from the
  maker's own publication; anything else is `estimated`.
- `provenance.licence_note` starts its links with `https://` and says what was read where.
- A row no second reader has checked has `not_confirmed = true`.
- `dimensions_source` says where the size came from.
- Screw terminal data goes in `[[part.terminals]]` (`wire_mm2`, `torque_nm`, `strip_mm`), with
  `sources.connection_data`.
- Facts only: no tables or text copied from a data sheet.
