"""WS-28 done-criterion, headless: a script places a DOL motor circuit, renames
its tags, saves, reopens and checks the netlist.

Run after installing the wheel (see crates/novo-py/README.md):

    python -m pytest crates/novo-py/python/tests
"""

import pytest

import kopercad as ne


def build_dol(p):
    """Main circuit L1/L2/L3 -> -Q1 -> -K1 -> -F2 -> -M1 (PE straight to the
    motor); control circuit L -> -F3 -> -S1 -> -F2 95/96 -> -K1 A1/A2 -> N."""
    main = p.add_page("1", "Main circuit")
    ctrl = p.add_page("2", "Control circuit")

    pots = {
        name: p.add_potential(name, kind, voltage)
        for name, kind, voltage in [
            ("L1", "line", 400.0),
            ("L2", "line", 400.0),
            ("L3", "line", 400.0),
            ("PE", "protective_earth", None),
            ("L", "line", 230.0),
            ("N", "neutral", None),
        ]
    }

    q1 = p.add_device("-Q1", "Motor feeder breaker")
    k1 = p.add_device("-K1", "Motor contactor")
    f2 = p.add_device("-F2", "Overload relay")
    m1 = p.add_device("-M1", "Pump motor 2.2 kW")
    f3 = p.add_device("-F3", "Control circuit breaker")
    s1 = p.add_device("-S1", "Start")

    # Main circuit, one column per phase, 8 mm apart.
    feeds = {
        name: p.place(main, "feed", x, 0, potential=pots[name])
        for name, x in [("L1", 40), ("L2", 48), ("L3", 56), ("PE", 72)]
    }
    q1_s = p.place(main, "mcb3", 40, 20, device=q1, main=True)
    k1_main = p.place(main, "km3", 40, 60, device=k1)
    f2_main = p.place(main, "ol", 40, 100, device=f2, main=True)
    m1_s = p.place(main, "m3", 40, 140, device=m1, main=True)

    for feed, pin in [("L1", "1"), ("L2", "3"), ("L3", "5")]:
        p.connect((feeds[feed], "1"), (q1_s, pin))
    for a, b in [(q1_s, k1_main), (k1_main, f2_main)]:
        for out_pin, in_pin in [("2", "1"), ("4", "3"), ("6", "5")]:
            p.connect((a, out_pin), (b, in_pin))
    for out_pin, motor_pin in [("2", "U1"), ("4", "V1"), ("6", "W1")]:
        p.connect((f2_main, out_pin), (m1_s, motor_pin))
    p.connect((feeds["PE"], "1"), (m1_s, "PE"))

    # Control circuit.
    l_feed = p.place(ctrl, "feed", 20, 0, potential=pots["L"])
    n_feed = p.place(ctrl, "feed", 20, 160, potential=pots["N"])
    f3_s = p.place(ctrl, "mcb", 20, 20, device=f3, main=True)
    s1_s = p.place(ctrl, "no", 20, 50, device=s1, main=True)
    f2_aux = p.place(ctrl, "iec/contacts/thermal_nc", 20, 80, device=f2)
    k1_coil = p.place(ctrl, "coil", 20, 120, device=k1, main=True)
    p.connect((l_feed, "1"), (f3_s, "1"))
    p.connect((f3_s, "2"), (s1_s, "13"))
    p.connect((s1_s, "14"), (f2_aux, "95"))
    p.connect((f2_aux, "96"), (k1_coil, "A1"))
    p.connect((k1_coil, "A2"), (n_feed, "1"))

    return {"Q1": q1, "K1": k1, "F2": f2, "M1": m1, "F3": f3, "S1": s1}


def net_of(nets, pin):
    found = [n for n in nets if pin in n["pins"]]
    assert len(found) == 1, f"{pin} is in {len(found)} nets"
    return found[0]


def test_dol_motor_circuit_round_trip(tmp_path):
    path = tmp_path / "dol.novo"
    p = ne.Project.create(path, name="DOL starter")
    devices = build_dol(p)

    # Rename every tag into =A1+CAB, one undo step each.
    for short, device in devices.items():
        p.set_tag(device, f"=A1+CAB-{short}")
    assert p.undo_label == "Rename device"
    assert p.undo() and p.device("=A1+CAB-S1") is None
    assert p.device("-S1") == devices["S1"]
    assert p.redo() and p.device("=A1+CAB-S1") == devices["S1"]

    assert p.dirty
    p.save()
    assert not p.dirty
    before = p.nets()

    # The file is locked while open: a second opener is refused.
    with pytest.raises(ne.KoperError, match="already open"):
        ne.Project.open(path)
    p.close()

    with ne.Project.open(path) as q:
        assert q.info()["name"] == "DOL starter"
        assert [pg["title"] for pg in q.pages()] == ["Main circuit", "Control circuit"]
        assert sorted(d["tag"] for d in q.devices()) == sorted(
            f"=A1+CAB-{t}" for t in devices
        )
        nets = q.nets()
        assert nets == before

        # Each phase passes the breaker and contactor and reaches the motor.
        for phase, q_out, motor_pin in [
            ("L1", "2", "U1"),
            ("L2", "4", "V1"),
            ("L3", "6", "W1"),
        ]:
            assert net_of(nets, f"=A1+CAB-Q1:{q_out}")["potentials"] == [phase]
            motor = net_of(nets, f"=A1+CAB-M1:{motor_pin}")
            # The overload heater conducts: its in and out are one net.
            assert f"=A1+CAB-F2:{q_out}" in motor["pins"]
            assert motor["potentials"] == [phase]
        assert net_of(nets, "=A1+CAB-M1:PE")["potentials"] == ["PE"]

        # Control circuit: the coil sits between the overload contact and N.
        assert net_of(nets, "=A1+CAB-K1:A1")["pins"] == ["=A1+CAB-F2:96", "=A1+CAB-K1:A1"]
        assert net_of(nets, "=A1+CAB-K1:A2")["potentials"] == ["N"]
        assert net_of(nets, "=A1+CAB-F3:1")["potentials"] == ["L"]

        assert len(q.wires()) == 3 + 6 + 3 + 1 + 5
        assert not q.can_undo  # history starts fresh on open


def test_commands_as_json_and_undo():
    p = ne.Project("Scratch")
    created = p.execute({"command": "add_page", "name": "7", "title": "Lighting"})
    assert created[0]["kind"] == "page"
    k = p.execute('{"command": "add_device", "tag": "-K5"}')[0]["id"]
    assert p.device("-K5") == k
    assert p.undo() and p.device("-K5") is None
    with pytest.raises(ne.KoperError):
        p.execute({"command": "no_such_command"})
    with pytest.raises(ne.KoperError, match="no symbol"):
        p.place(created[0]["id"], "not-a-symbol", 0, 0)
    with pytest.raises(ne.KoperError, match="has no file"):
        p.save()


def test_assign_potentials_by_name():
    p = ne.Project()
    page = p.add_page("1")
    a = p.place(page, "fuse", 0, 0)
    b = p.place(page, "fuse", 0, 40)
    w = p.connect((a, "2"), (b, "1"))
    p.assign_potentials([w], ["L1"])
    assert [x["name"] for x in p.potentials()] == ["L1"]
    assert p.wires()[0]["potentials"] == ["L1"]


def test_create_refuses_a_file_with_crash_recovery(tmp_path):
    path = tmp_path / "crashed.novo"
    recovery = tmp_path / "crashed.novo.autosave"
    recovery.write_bytes(b"work the app has not offered back yet")
    with pytest.raises(ne.KoperError, match="did not close cleanly"):
        ne.Project.create(path, overwrite=True)
    p = ne.Project("Fresh")
    with pytest.raises(ne.KoperError, match="did not close cleanly"):
        p.save_as(path, overwrite=True)
    assert recovery.read_bytes() == b"work the app has not offered back yet"
    assert not path.exists()


def test_existing_project_needs_overwrite(tmp_path):
    path = tmp_path / "plant.novo"
    ne.Project.create(path, name="Real plant").close()
    with pytest.raises(ne.KoperError, match="already exists"):
        ne.Project.create(path, name="Typo")
    with pytest.raises(ne.KoperError, match="already exists"):
        ne.Project("Other").save_as(path)
    with ne.Project.open(path) as p:
        assert p.info()["name"] == "Real plant"
    ne.Project.create(path, name="Replacement", overwrite=True).close()
    with ne.Project.open(path) as p:
        assert p.info()["name"] == "Replacement"


def test_dol_bom_to_excel(tmp_path):
    """The WS-28 done-criterion: place a motor circuit, rename its tags and
    export the bill of materials to Excel."""
    import zipfile

    p = ne.Project.create(tmp_path / "dol.novo", name="DOL starter")
    devices = build_dol(p)
    parts = {
        "Q1": p.add_part("Siemens", "3RV2011-1EA10", "3RV2011", "Motor breaker 2.8-4 A"),
        "K1": p.add_part("Siemens", "3RT2015-1BB41", "3RT2015", "Contactor 3 kW 24 V DC"),
        "F2": p.add_part("Siemens", "3RU2116-1EB0", "3RU2116", "Overload relay 2.8-4 A"),
        "M1": p.add_part("ABB", "3GAA092001-ADE", "M2AA 90 S", "Motor 2.2 kW 400 V"),
    }
    for short, part in parts.items():
        p.assign_part(devices[short], part)
    for short, device in devices.items():
        p.set_tag(device, f"=A1+CAB-{short}")
    p.save()

    bom = p.report("bom")
    rows = bom["sections"][0]["rows"]
    assert [r[3] for r in rows] == [
        "3GAA092001-ADE",
        "3RT2015-1BB41",
        "3RU2116-1EB0",
        "3RV2011-1EA10",
    ]
    assert all(r[1] == "1" for r in rows)
    # -F3 and -S1 still wait for a part.
    without = bom["sections"][1]
    assert [r[0] for r in without["rows"]] == ["=A1+CAB-F3", "=A1+CAB-S1"]

    xlsx = tmp_path / "bom.xlsx"
    p.export_bom(xlsx)
    with zipfile.ZipFile(xlsx) as book:
        names = book.namelist()
        assert "xl/workbook.xml" in names
        assert "Bill of materials" in book.read("xl/workbook.xml").decode()
        strings = book.read("xl/sharedStrings.xml").decode()
    for order_number in ("3RT2015-1BB41", "3GAA092001-ADE"):
        assert order_number in strings
    assert "=A1+CAB-K1" in strings

    p.export_reports(tmp_path / "all.xlsx")
    with pytest.raises(ne.KoperError, match="project file"):
        p.export_bom(tmp_path / "dol.novo")
    p.close()


def test_problems_lists_the_open_design_checks():
    """`problems()` is what `kopercad-cli check --json` prints."""
    p = ne.Project("Checks")
    assert [q for q in p.problems() if q["severity"] == "error"] == []
    p.add_device("-K1", "Contactor")
    p.add_device("-K1", "Second contactor")
    duplicates = [q for q in p.problems() if q["kind"] == "duplicate_tag"]
    assert len(duplicates) == 1
    problem = duplicates[0]
    assert problem["severity"] == "error"
    assert set(problem) == {"severity", "kind", "label", "message", "page", "at"}
    assert problem["label"] and problem["message"]


def test_nonsense_values_raise_koper_error():
    p = ne.Project("Validation")
    page = p.add_page("1")
    p.add_device("-K1")
    p.add_potential("L1", "line", 400.0)
    for call, match in [
        (lambda: p.add_page("1"), "already a page"),
        (lambda: p.add_page(""), "needs a name"),
        (lambda: p.add_device("-K1"), "already a device"),
        (lambda: p.add_potential("L1", "line"), "already a potential"),
        (lambda: p.add_potential("X", "line", -400.0), "voltage"),
        (lambda: p.place(page, "fuse", 1e300, 0), "within"),
        (lambda: p.place(page, "fuse", 0, 0, rotation=45), "rotation"),
    ]:
        with pytest.raises(ne.KoperError, match=match):
            call()
    # -90 is 270, not an OverflowError.
    p.place(page, "fuse", 0, 0, rotation=-90)
