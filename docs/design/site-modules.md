# Site modules: the `module_interface` schema (S1)

Part of the Factory builder plan (`handoff/kits/factory-builder-plan.md`, section 2). The schema, loader, validator and matcher live in the pure crate `novo-site` (`crates/novo-site`). Kits ship one `*.module.toml` per machine type; they never call each other, they meet through this data.

## File shape (schema 1)

```toml
schema = 1
[module]            # id, name, kit, kit_version, domain, generator, variants, wizard_defaults
[physical]          # footprint_mm, height_mm, rotation_steps_deg, service_clearance_mm, attach points
[[port]]            # id, name, direction (in|out|both), kind = "...", the kind's fields, behaviour, failure_modes, basis, source
[sim]               # solver, stand_in, step_ms, startup_order, params
[docs]              # tag_prefix, numbering, pages
```

`schema` is read first, so a future schema is reported as such and not as a parse error. Ids are lowercase letters, digits, `.`, `-`, `_`. Millimetres and SI units throughout.

## Port kinds

`power`, `signal`, `interlock`, `safety`, `bus`, `fluid`, `air`, `product`, `lift-zone`, `heat`. Direction `out` provides, `in` consumes; bus ports use `both`. Where a number exists on both sides its meaning follows the direction (for example fluid `pressure_bar`: out delivers, in needs at least; product `size_mm`: out is one item, in is the largest accepted). Every port says `basis = "exact"` or `"estimate"` (default estimate) and where the number comes from; an estimate without a source is a warning.

Signal roles are a fixed vocabulary (`run_cmd`, `run_fb`, `fault`, `ready`, `remote_select`, `level_hi`, `level_lo`, `level_pv`, `flow_pv`, `speed_sp`, `zone_full`, `product_present`, `generic`). Interlock roles: `permit_run`, `trip_request`, `demand_stop`, `blocked_downstream`, `starved_upstream`, `crane_in_zone`.

## The matcher

`matcher::connect(a, b) -> Proposal` (order of arguments does not matter). The verdict is `Direct`, `Converter` (with the parts that must sit between) or `Mismatch` (with coded reasons). Nothing is forced. Findings are errors or warnings with a stable `Code`.

| Kind | Mismatch (error) | Converter | Warning |
| --- | --- | --- | --- |
| power | DC into AC; phases; frequency (2 %); source current too small; feeder kinds disjoint | AC voltage beyond 10 %: transformer; AC into DC: supply; DC level beyond 10 %: DC/DC | above 80 % of the source rating; start current above the source overload; earthing system differs |
| signal | digital against analog; role (generic input takes any) | contact rated below the circuit, logic differs, AC against DC, input expects a dry contact: interposing relay; DC level beyond 10 %: level converter; analog ranges differ: isolator | output slower than the input needs |
| interlock | roles differ | | |
| safety | function, category below need, channels, safe state, automatic reset into a manual-reset need | | zones differ |
| bus | protocol; role pair (master to slave or node; node chains only on Profinet, EtherCAT, EtherNet/IP, Modbus TCP); master cycle longer than the slave accepts | | |
| fluid, air | medium (case-insensitive); pressure below need or above rating; temperature above limit | nominal diameter differs: reducer | flow below demand |
| product | item kind (`any` accepts all); size; mass | rate above capacity: buffer; transfer height off by more than 25 mm: height adapter | |
| lift zone | load above capacity | | |
| heat | | | heat above what the sink removes |

Current conversion for capacity checks uses apparent power and fixed efficiencies (transformer 0.98, supply and DC/DC 0.90): a planning check, labelled so.

`matcher::connect_group(a, b)` adds the rules that only show with all members: summed running load with simultaneity and the worst start against the source overload; one master per bus with node count and address overlap; signal fan-out only for selector-like roles and fan-in with OR (faults, levels, product present) or AND (ready); interlock fan-in AND for `permit_run`, OR otherwise; safety chains in series (AND); fluid flows added; product split and merge only when the ports declare it; heat added. Many-to-many is refused.

`matcher::mirror(port)` builds the ideal partner of a port and `matcher::self_test(descriptor)` checks the descriptor and every port against its mirror. Every kit runs `self_test` on its descriptors in CI.

## Not in S1

Loading descriptors from an installed add-on (S2, host kinds), the site data model (S3), stand-ins (S4), and the simulation trait (M1).
