#!/usr/bin/env python3
"""Writes addons/mcc-kit/pack/data/parts/mcc.parts.toml (kit T5).

Two kinds of rows: two maker rows (one read by hand from a data sheet, one unverified and marked estimated) (see
docs/parts/mcc-sources.md) and planning articles: size steps of the lineup parts a configurator needs,
under the maker "Planning article". A planning article is a design choice, not a product: its values
are `typed` (a chosen size or class) or `estimated` (a rough figure), never `maker_datasheet`.
Values that only a maker type test can give (short-time withstand of a busbar, arc classification,
temperature rise of a unit) are left out on purpose.
Run: python3 addons/mcc-kit/tools/gen_mcc_parts.py
"""
import pathlib

OUT = pathlib.Path(__file__).resolve().parents[1] / "pack/data/parts/mcc.parts.toml"
PLAN = "Planning article"
NOTE_PLAN = ("Planning article: a size step chosen for the design, not a maker product. Replace it by a maker "
             "part before ordering.")


def q(s):
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"') + '"'


def val(v):
    if isinstance(v, str):
        return q(v)
    if isinstance(v, bool):
        return "true" if v else "false"
    return repr(float(v)) if isinstance(v, float) else str(v)


rows = []


def row(maker, order, type_no, desc, codes, kw, data, sources, note, dims=None):
    assert set(data) == set(sources), (order, set(data) ^ set(sources))
    L = ["[[part]]", f"manufacturer = {q(maker)}", f"order_number = {q(order)}"]
    if type_no:
        L.append(f"type_number = {q(type_no)}")
    L.append(f"description = {q(desc)}")
    L.append("letter_codes = [" + ", ".join(q(c) for c in codes) + "]")
    L.append("keywords = [" + ", ".join(q(c) for c in kw) + "]")
    if dims:
        L.append("dimensions = { width_mm = %s, height_mm = %s, depth_mm = %s }" % tuple(val(float(d)) for d in dims))
    L.append("data = { " + ", ".join(f"{k} = {val(v)}" for k, v in data.items()) + " }")
    L.append("sources = { " + ", ".join(f"{k} = {q(v)}" for k, v in sources.items()) + " }")
    L.append(f"provenance = {{ source = \"authored\", licence_note = {q(note)} }}")
    rows.append("\n".join(L))


def plan(order, desc, codes, kw, typed, estimated=None):
    data, src = {}, {}
    for k, v in typed.items():
        data[k], src[k] = v, "typed"
    for k, v in (estimated or {}).items():
        data[k], src[k] = v, "estimated"
    row(PLAN, order, "", desc, codes, kw, data, src, NOTE_PLAN)


# ---- maker rows (values from public data sheets, docs/parts/mcc-sources.md) ----
row("Siemens", "3RW5225-1AC05", "3RW5225", "Soft starter SIRIUS 3RW52, 63 A, 30 kW at 400 V, 200 to 600 V, 24 V AC/DC control, integrated bypass, screw terminals",
    ["T", "Q"], ["soft starter", "3rw52", "bypass"],
    {"rated_current_a": 63.0, "rated_power_kw": 30.0, "rated_voltage": "200 to 600 V", "power_loss_w": 31.0, "max_ambient_c": 60.0,
     "control_voltage": "24 V AC/DC", "integrated_bypass": True},
    {"rated_current_a": "maker_datasheet", "rated_power_kw": "maker_datasheet", "rated_voltage": "maker_datasheet",
     "power_loss_w": "maker_datasheet", "max_ambient_c": "maker_datasheet", "control_voltage": "maker_datasheet",
     "integrated_bypass": "maker_datasheet"},
    "Values read by hand from the Siemens data sheet of 3RW5225-1AC05 (RS copy, 11/18/2023), docs/parts/mcc-sources.md",
    dims=(185, 306, 203))
row("Siemens", "3VA1116-4GF46-0AA0", "3VA1116", "Moulded case circuit breaker SENTRON 3VA1, 160 A, 4 pole, Icu 36 kA at 415 V, thermal-magnetic TM240",
    ["Q", "F"], ["mccb", "moulded case", "3va1"],
    {"rated_current_a": 160.0, "poles": 4, "breaking_capacity_ka": 36.0, "breaking_capacity_at": "415 V AC",
     "overload_setting_min_a": 112.0, "overload_setting_max_a": 160.0, "short_circuit_setting_min_x_in": 5.0,
     "short_circuit_setting_max_x_in": 10.0, "release": "thermal-magnetic TM240"},
    {k: "estimated" for k in ["rated_current_a", "poles", "breaking_capacity_ka", "breaking_capacity_at",
     "overload_setting_min_a", "overload_setting_max_a", "short_circuit_setting_min_x_in",
     "short_circuit_setting_max_x_in", "release"]},
    "Values come from a web page summary of the Siemens catalogue page that could not be opened and checked; marked estimated, see docs/parts/mcc-sources.md")

# ---- withdrawable units: module size by motor power (planning) ----
units = [("1-4", "quarter module", 7.5, 16), ("1-2", "half module", 22.0, 50), ("1-1", "full module", 55.0, 110),
         ("2-1", "double module", 110.0, 210), ("3-1", "triple module", 200.0, 380)]
for code, name, kw, amp in units:
    plan(f"PLAN-MCC-WDU-{code}", f"Withdrawable motor feeder unit, {name}, up to {kw:g} kW at 400 V (planning size)",
         ["U", "Q"], ["withdrawable", "drawer", "mcc unit", "feeder unit"],
         {"unit_size": name, "max_motor_power_kw": kw, "rated_voltage": "400 V", "positions": "service, test, disconnected",
          "motor_current_a": float(amp)},
         {"power_loss_w": {"1-4": 45.0, "1-2": 90.0, "1-1": 170.0, "2-1": 300.0, "3-1": 480.0}[code]})
for code, name, kw, amp in units[:3]:
    plan(f"PLAN-MCC-FIX-{code}", f"Fixed-mounted motor feeder unit, {name}, up to {kw:g} kW at 400 V (planning size)",
         ["U", "Q"], ["fixed", "mcc unit", "feeder unit"],
         {"unit_size": name, "max_motor_power_kw": kw, "rated_voltage": "400 V", "motor_current_a": float(amp)},
         {"power_loss_w": {"1-4": 40.0, "1-2": 80.0, "1-1": 150.0}[code]})

# ---- lineup sections (planning) ----
for w in (400, 600, 800, 1000):
    plan(f"PLAN-MCC-SEC-{w}", f"Lineup section frame {w} mm wide, 2200 mm high, 600 mm deep (planning size)",
         ["U"], ["section", "bay", "frame", "lineup"],
         {"width_mm": float(w), "height_mm": 2200.0, "depth_mm": 600.0, "ip_rating": "IP31"})
plan("PLAN-MCC-SEC-1000-D800", "Lineup section frame 1000 mm wide, 2200 mm high, 800 mm deep, rear cable compartment (planning size)",
     ["U"], ["section", "bay", "frame", "rear cable"],
     {"width_mm": 1000.0, "height_mm": 2200.0, "depth_mm": 800.0, "ip_rating": "IP31"})

# ---- busbar systems (planning) ----
for a in (630, 800, 1000, 1250, 1600, 2000, 2500, 3200, 4000):
    plan(f"PLAN-MCC-BUS-{a}", f"Main busbar system {a} A, copper, 3 phase plus PE and N (planning size)",
         ["W"], ["busbar", "main busbar", "copper"],
         {"rated_current_a": float(a), "material": "copper", "rated_voltage": "690 V", "poles": 5},
         {"power_loss_w_per_m": round(0.0000006 * a * a * 3 + 8, 1)})
for a in (125, 250, 400):
    plan(f"PLAN-MCC-DBUS-{a}", f"Vertical distribution busbar {a} A, copper, per section (planning size)",
         ["W"], ["busbar", "vertical busbar", "distribution"],
         {"rated_current_a": float(a), "material": "copper", "rated_voltage": "690 V"})

# ---- incomers and bus couplers (planning) ----
for a in (630, 800, 1000, 1250, 1600, 2000, 2500, 3200, 4000):
    kind = "air circuit breaker" if a >= 800 else "moulded case circuit breaker"
    plan(f"PLAN-MCC-INC-{a}", f"Incomer or bus coupler {a} A, 3 pole, {kind} (planning size)",
         ["Q"], ["incomer", "bus coupler", "acb" if a >= 800 else "mccb"],
         {"rated_current_a": float(a), "poles": 3, "rated_voltage": "690 V", "device_type": kind},
         {"power_loss_w": round(a * a * 0.00012 + 60, 0)})

# ---- feeder moulded case breakers (planning) ----
for a in (63, 100, 160, 250, 400, 630, 800):
    plan(f"PLAN-MCC-FDR-{a}", f"Feeder moulded case circuit breaker {a} A, 3 pole (planning size)",
         ["Q", "F"], ["mccb", "feeder", "outgoing"],
         {"rated_current_a": float(a), "poles": 3, "rated_voltage": "690 V"},
         {"power_loss_w": round(a * a * 0.0006 + 15, 0)})

# ---- soft starters and drives (planning) ----
for kw, amp in ((15.0, 31), (30.0, 58), (55.0, 105), (110.0, 205), (250.0, 440)):
    plan(f"PLAN-MCC-SOFT-{int(kw)}", f"Soft starter {kw:g} kW at 400 V with bypass (planning size)",
         ["T", "Q"], ["soft starter", "bypass"],
         {"rated_power_kw": kw, "rated_voltage": "400 V", "integrated_bypass": True, "motor_current_a": float(amp)},
         {"power_loss_w": round(kw * 1.2, 0)})
    plan(f"PLAN-MCC-VFD-{int(kw)}", f"Frequency drive {kw:g} kW at 400 V, built-in line reactor (planning size)",
         ["T"], ["drive", "vfd", "frequency converter"],
         {"rated_power_kw": kw, "rated_voltage": "400 V", "motor_current_a": float(amp)},
         {"power_loss_w": round(kw * 28.0, 0)})

# ---- accessories (planning) ----
for form in ("2b", "3b", "4b"):
    plan(f"PLAN-MCC-FORM-{form}", f"Form of separation {form} kit for one section: partitions and shrouds (planning article)",
         ["U"], ["form of separation", "partition", "shroud", form],
         {"form_of_separation": form, "per": "section"})
for w in (50, 100, 150, 250):
    plan(f"PLAN-MCC-HEAT-{w}", f"Anti-condensation heater {w} W, 230 V AC with fan-free convection (planning size)",
         ["E"], ["heater", "anti-condensation", "space heater"],
         {"power_w": float(w), "rated_voltage": "230 V AC"}, {"power_loss_w": float(w)})
plan("PLAN-MCC-THERM-NC", "Thermostat for heater, adjustable 0 to 60 C, 1 NC (planning article)", ["B"], ["thermostat", "heater"],
     {"setting_min_c": 0.0, "setting_max_c": 60.0, "contacts": "1 NC"})
plan("PLAN-MCC-FAN-ROOF", "Roof fan with filter for one section, 230 V AC (planning article)", ["E"], ["fan", "roof fan", "ventilation"],
     {"rated_voltage": "230 V AC"}, {"airflow_m3_h": 250.0, "power_loss_w": 40.0})
plan("PLAN-MCC-METER", "Multifunction power meter, panel mounting 96 x 96 mm, CT secondary 5 A (planning article)", ["P"],
     ["meter", "power meter", "multifunction"],
     {"ct_secondary_a": 5.0, "cutout": "92 x 92 mm", "rated_voltage": "400 V"}, {"power_loss_w": 5.0})
for a in (100, 250, 400, 630, 800, 1000, 1250, 1600, 2000, 2500, 3200, 4000):
    plan(f"PLAN-MCC-CT-{a}", f"Current transformer {a}/5 A, class 1, ring type (planning size)", ["B"],
         ["current transformer", "ct", "metering"],
         {"primary_a": float(a), "secondary_a": 5.0, "accuracy_class": "1"}, {"burden_va": 5.0})

head = """# MCC and switchgear parts of the MCC kit (T5). Generated by addons/mcc-kit/tools/gen_mcc_parts.py.
# Two maker rows with values read from public data sheets, and planning articles under the maker
# "Planning article": size steps of lineup parts (units, sections, busbars, incomers, feeders, starters,
# accessories). A planning article is a design choice, not a product; its values are `typed` or `estimated`,
# never `maker_datasheet`. Values only a maker type test can give (short-time withstand, arc class,
# temperature rise) are left out. Sources: docs/parts/mcc-sources.md.
format = 1

"""
OUT.write_text(head + "\n\n".join(rows) + "\n")
print(len(rows), "rows ->", OUT)
