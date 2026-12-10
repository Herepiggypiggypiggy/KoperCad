"""Feeder templates for the generated examples. Each template draws one motor feeder on a power page
and its control column on a control page, copying the idioms of examples/motor-control-centre."""
from specgen import Spec

# Motor kinds: protection breaker, contactor, motor, cable (catalogue key or generic article).
CAT = {
    "mpcb_5": ("Siemens", "3RV2011-1FA10"),
    "mpcb_10": ("Siemens", "3RV2011-1JA10"),
    "k_4kw": ("Siemens", "3RT2016-1BB41"),
    "k_55kw": ("Siemens", "3RT2017-1BB41"),
    "m_22": ("Siemens", "1LE1003-0EB42-2AA4"),
    "m_4": ("Generic", "GEN-MOT-4K0"),
    "m_75": ("Generic", "GEN-MOT-7K5"),
    "stop": ("Siemens", "3SU1100-0AB20-1CA0"),
    "start": ("Siemens", "3SU1100-0AB40-1BA0"),
    "lamp": ("Generic", "GEN-LAMP-22-G"),
    "cable_4g15": ("Lapp", "1119304"),
    "vfd_22": ("Generic", "GEN-VFD-2K2"),
    "vfd_75": ("Generic", "GEN-VFD-7K5"),
}


def planning_articles(s: Spec):
    s.article("ESTOP-22MM-2NC", "Emergency stop mushroom 22 mm, twist release, 2 NC", (40, 60, 60), 0.0,
              {"max_ambient_c": 60.0})
    s.article("MPCB-20-25A", "Motor protection circuit breaker, 20 to 25 A", (55, 97, 97), 12.0,
              {"max_ambient_c": 60.0, "poles": 3.0, "rated_current_a": 25.0})
    s.article("CONT-3P-25A-24VDC", "Contactor 3 pole, AC-3 25 A / 11 kW at 400 V, coil 24 V DC", (45, 85, 93), 5.5,
              {"max_ambient_c": 60.0, "ac3_current_a": 25.0, "poles": 3.0, "rated_power_kw": 11.0})
    s.article("TIMER-ON-24VDC", "Time relay, on-delay 0.5 to 30 s, 24 V DC, 1 changeover", (22.5, 78, 100), 1.0,
              {"max_ambient_c": 60.0})
    s.article("MOTOR-11KW-4P-IE3", "Three phase induction motor 11 kW, 4 pole, IE3, 400/690 V, 6 terminals",
              (260, 220, 400), 0.0, {"rated_current_a": 21.5, "rated_power_kw": 11.0})
    s.article("CABLE-7G6", "Motor cable 7G6 mm² (6 cores and PE for star-delta)", (0, 0, 0), 0.0)
    s.article("CABLE-4G1.5-SCREENED", "Motor cable 4G1.5 mm², screened, for frequency drives", (0, 0, 0), 0.0)
    s.article("CABLE-4G6-SCREENED", "Motor cable 4G6 mm² plus screen, for frequency drives", (0, 0, 0), 0.0)


def _pe_and_power(s, page, x0, n, strip, kind, mm2_in, mm2_motor, size_key):
    """Breaker, contactor, (drive), terminals, motor of one feeder; returns nothing, wires drawn."""
    L = [s.feed(page, p, (x0 + 8 * i, 24.0)) for i, p in enumerate(("L1", "L2", "L3"))]
    q = s.sym(page, "iec/protection/motor_protection_breaker", (x0, 48.0), s.tag(f"Q{n}"))
    k = s.sym(page, "iec/contactors/main_3p", (x0, 84.0), s.tag(f"K{n}"))
    for i, pin in enumerate(("1", "3", "5")):
        s.wire(page, f"{L[i]}:1", f"{q}:{pin}", mm2_in)
    for i in range(3):
        s.wire(page, f"{q}:{2 * i + 2}", f"{k}:{2 * i + 1}", mm2_in)
    cable = f"{s.plant}-W{n}"
    if kind == "dol":
        fpe = s.feed(page, "PE", (x0 + 24, 24.0), pe=True)
        ty = 124.0
        t = [s.term(page, strip, f"{n}{c}", (x0 + 8 * i, ty)) for i, c in enumerate("UVW")]
        t.append(s.term(page, strip, f"{n}PE", (x0 + 24, ty), "terminal_pe"))
        m = s.sym(page, "iec/motors/motor_3ph", (x0, 160.0), f"{s.plant}+FLD-M{n}")
        for i in range(3):
            s.wire(page, f"{k}:{2 * i + 2}", f"{t[i]}:1", mm2_in)
        s.wire(page, f"{fpe}:1", f"{t[3]}:1", mm2_in)
        for i, pin in enumerate(("U1", "V1", "W1", "PE")):
            s.wire(page, f"{t[i]}:2", f"{m}:{pin}", mm2_motor, cable=cable)
        cores = ["BK", "BN", "GY", "GNYE"]
        shields = []
    else:  # drive between contactor and terminals
        u = s.sym(page, "iec/drives/frequency_converter", (x0, 120.0), s.tag(f"U{n}"))
        for i in range(3):
            s.wire(page, f"{k}:{2 * i + 2}", f"{u}:L{i + 1}", mm2_in)
        fp2 = s.feed(page, "PE", (x0 + 24, 100.0), pe=True)
        s.wire(page, f"{fp2}:1", f"{u}:PE", mm2_in)
        ty = 168.0
        t = [s.term(page, strip, f"{n}{c}", (x0 + 8 * i, ty)) for i, c in enumerate("UVW")]
        t.append(s.term(page, strip, f"{n}PE", (x0 + 24, ty), "terminal_pe"))
        tsh = s.term(page, strip, f"{n}SH", (x0 + 32, ty), "terminal_pe")
        fsh = s.feed(page, "PE", (x0 + 32, 148.0), pe=True)
        m = s.sym(page, "iec/motors/motor_3ph", (x0, 224.0), f"{s.plant}+FLD-M{n}")
        for i, pin in enumerate(("U", "V", "W")):
            s.wire(page, f"{u}:{pin}", f"{t[i]}:1", mm2_motor)
        s.wire(page, f"{u}:PE2", f"{t[3]}:1", mm2_motor)
        for i, pin in enumerate(("U1", "V1", "W1", "PE")):
            s.wire(page, f"{t[i]}:2", f"{m}:{pin}", mm2_motor, cable=cable)
        s.wire(page, f"{fsh}:1", f"{tsh}:1", mm2_motor)
        s.wire(page, f"{tsh}:2", f"{m}:PE", mm2_motor, via=[(x0 + 32, 224.0)], cable=cable)
        cores = ["U", "V", "W", "GNYE", "SH"]
        shields = ["SH"]
    return cable, cores, shields


def control_column(s, page, x0, n, first_on_page, zone_tag, desc):
    """Stop, start with hold contact, breaker aux contact, coil and running lamp of feeder n."""
    f24 = s.feed(page, "+24V", (x0, 24.0))
    if first_on_page:
        s0 = s.sym(page, "iec/operators/emergency_stop", (x0, 40.0), s.tag(zone_tag))
        pin_in, pin_out = "11", "12"
    else:
        s0 = s.sym(page, "iec/contacts/nc", (x0, 40.0), s.tag(zone_tag))
        pin_in, pin_out = None, None
    stop = s.sym(page, "iec/operators/pushbutton_nc", (x0, 64.0), s.tag(f"S{n}1"))
    start = s.sym(page, "iec/operators/pushbutton_no", (x0, 96.0), s.tag(f"S{n}2"))
    hold = s.sym(page, "iec/contacts/no", (x0 + 16, 96.0), s.tag(f"K{n}"))
    qa = s.sym(page, "iec/contacts/nc", (x0, 128.0), s.tag(f"Q{n}"))
    coil = s.sym(page, "iec/coils/contactor", (x0, 152.0), s.tag(f"K{n}"))
    f0 = s.feed(page, "0V", (x0, 176.0))
    j1 = s.junction(page, (x0, 88.0))
    j2 = s.junction(page, (x0, 120.0))
    l24 = s.feed(page, "+24V", (x0 + 48, 24.0))
    lk = s.sym(page, "iec/contacts/no", (x0 + 48, 40.0), s.tag(f"K{n}"))
    lamp = s.sym(page, "iec/signalling/lamp_green", (x0 + 48, 64.0), s.tag(f"H{n}"))
    l0 = s.feed(page, "0V", (x0 + 48, 88.0))
    return dict(f24=f24, s0=s0, stop=stop, start=start, hold=hold, qa=qa, coil=coil, f0=f0, j1=j1, j2=j2,
                l24=l24, lk=lk, lamp=lamp, l0=l0, x0=x0, first=first_on_page)


def wire_control(s, page, c, s0_pins):
    x0 = c["x0"]
    w = lambda a, b, via=None: s.wire(page, a, b, 0.75, via)
    w(f"{c['f24']}:1", f"{c['s0']}:{s0_pins[0]}")
    w(f"{c['s0']}:{s0_pins[1]}", f"{c['stop']}:11")
    w(f"{c['stop']}:12", c["j1"])
    w(c["j1"], f"{c['start']}:13")
    w(c["j1"], f"{c['hold']}:13", [(x0 + 16, 88.0)])
    w(f"{c['start']}:14", c["j2"])
    w(f"{c['hold']}:14", c["j2"], [(x0 + 16, 120.0)])
    w(c["j2"], f"{c['qa']}:11")
    w(f"{c['qa']}:12", f"{c['coil']}:A1")
    w(f"{c['coil']}:A2", f"{c['f0']}:1", [(x0, 172.0), (x0 + 8, 172.0), (x0 + 8, 188.0), (x0, 188.0)])
    xl = x0 + 48
    w(f"{c['l24']}:1", f"{c['lk']}:23")
    w(f"{c['lk']}:24", f"{c['lamp']}:X1")
    w(f"{c['lamp']}:X2", f"{c['l0']}:1", [(xl, 84.0), (xl + 8, 84.0), (xl + 8, 100.0), (xl, 100.0)])


def feeder_devices(s, n, kind, mpcb, kont, motor, cable_cat, vfd=None, desc=""):
    s.device(s.tag(f"Q{n}"), f"{desc} motor protection", catalog=CAT[mpcb])
    s.device(s.tag(f"K{n}"), f"{desc} contactor", catalog=CAT[kont])
    if vfd:
        s.device(s.tag(f"U{n}"), f"{desc} frequency drive", catalog=CAT[vfd])
    s.device(f"{s.plant}+FLD-M{n}", desc, catalog=CAT[motor])
    s.device(s.tag(f"S{n}1"), f"{desc} stop", catalog=CAT["stop"])
    s.device(s.tag(f"S{n}2"), f"{desc} start", catalog=CAT["start"])
    s.device(s.tag(f"H{n}"), f"{desc} running", catalog=CAT["lamp"])


# -- star-delta starter (drawn like examples/motor-control-centre, pages 3 and 5) ---------------------
# Tags per feeder n: Q{n} protection, K{n} mains contactor, K{n}1 star, K{n}2 delta, K{n}3 changeover timer.
def star_delta_power(s, page, x0, n, strip, mm2):
    """Breaker, mains/star/delta contactors, six motor terminals and PE, 6-terminal motor; returns cable data."""
    L = [s.feed(page, p, (x0 + 8 * i, 24.0)) for i, p in enumerate(("L1", "L2", "L3"))]
    fpe = s.feed(page, "PE", (x0 + 24, 24.0), pe=True)
    q = s.sym(page, "iec/protection/motor_protection_breaker", (x0, 48.0), s.tag(f"Q{n}"))
    km = s.sym(page, "iec/contactors/main_3p", (x0, 84.0), s.tag(f"K{n}"))
    ks = s.sym(page, "iec/contactors/main_3p", (x0 + 60, 84.0), s.tag(f"K{n}1"))
    kd = s.sym(page, "iec/contactors/main_3p", (x0 + 120, 84.0), s.tag(f"K{n}2"))
    t_in = [s.term(page, strip, f"{n}{c}", (x0 + 8 * i, 116.0)) for i, c in enumerate(("U1", "V1", "W1"))]
    t_pe = s.term(page, strip, f"{n}PE", (x0 + 24, 116.0), "terminal_pe")
    # the winding ends in the order W2, U2, V2 (as in the example MCC)
    t_out = [s.term(page, strip, f"{n}{c}", (x0 + 60 + 8 * i, 124.0)) for i, c in enumerate(("W2", "U2", "V2"))]
    m = s.sym(page, "iec/motors/motor_3ph_6t", (x0, 160.0), f"{s.plant}+FLD-M{n}")
    jb = [s.junction(page, (x0 + 8 * i, 70.0 + 4 * i)) for i in range(3)]
    jstar = [s.junction(page, (x0 + 60 + 8 * i, 108.0 + 4 * i)) for i in range(3)]
    jdel = [s.junction(page, (x0 + 120 + 8 * i, 76.0)) for i in range(3)]
    for i, pin in enumerate(("1", "3", "5")):
        s.wire(page, f"{L[i]}:1", f"{q}:{pin}", mm2)
    for i in range(3):
        s.wire(page, f"{q}:{2 * i + 2}", jb[i], mm2)
        s.wire(page, jb[i], f"{km}:{2 * i + 1}", mm2)
        s.wire(page, jb[i], f"{ks}:{2 * i + 1}", mm2, [(x0 + 60 + 8 * i, 70.0 + 4 * i)])
        s.wire(page, f"{km}:{2 * i + 2}", f"{t_in[i]}:1", mm2)
        s.wire(page, f"{ks}:{2 * i + 2}", jstar[i], mm2)
        s.wire(page, jstar[i], f"{t_out[i]}:1", mm2)
        s.wire(page, f"{kd}:{2 * i + 2}", jstar[i], mm2, [(x0 + 120 + 8 * i, 108.0 + 4 * i)])
        s.wire(page, f"{kd}:{2 * i + 1}", jdel[i], mm2)
    s.wire(page, jdel[0], jdel[1], mm2)
    s.wire(page, jdel[1], jdel[2], mm2)
    s.wire(page, f"{fpe}:1", f"{t_pe}:1", mm2)
    cable = f"{s.plant}-W{n}"
    for i, pin in enumerate(("U1", "V1", "W1")):
        s.wire(page, f"{t_in[i]}:2", f"{m}:{pin}", mm2, cable=cable)
    for i, pin in enumerate(("W2", "U2", "V2")):
        s.wire(page, f"{t_out[i]}:2", f"{m}:{pin}", mm2, [(x0 + 60 + 8 * i, 200.0 + 4 * i), (x0 + (16, 0, 8)[i], 200.0 + 4 * i)],
               cable=cable)
    s.wire(page, f"{t_pe}:2", f"{m}:PE", mm2, cable=cable)
    return cable, ["U1", "V1", "W1", "W2", "U2", "V2", "GNYE"], []


def star_delta_control(s, page, x0, n, zone_tag, desc):
    """Stop/start/seal-in/emergency stop column of the mains contactor plus the changeover: an on-delay timer
    and the star and delta contactor coils with their mutual interlocks."""
    c = control_column(s, page, x0, n, True, zone_tag, desc)
    wire_control(s, page, c, ("11", "12"))
    w = lambda a, b, via=None: s.wire(page, a, b, 0.75, via)

    def coil_return(x, ycoil, coil):
        f0 = s.feed(page, "0V", (x, ycoil + 24.0))
        w(f"{coil}:A2", f"{f0}:1", [(x, ycoil + 20.0), (x + 8, ycoil + 20.0), (x + 8, ycoil + 36.0), (x, ycoil + 36.0)])

    xt = x0 + 96.0  # timer
    f = s.feed(page, "+24V", (xt, 24.0))
    kc = s.sym(page, "iec/contacts/no", (xt, 40.0), s.tag(f"K{n}"))
    tm = s.sym(page, "iec/coils/timer_on_delay", (xt, 64.0), s.tag(f"K{n}3"))
    w(f"{f}:1", f"{kc}:33")
    w(f"{kc}:34", f"{tm}:A1")
    coil_return(xt, 64.0, tm)
    xs = x0 + 144.0  # star contactor, drops after the delay, locked against delta
    f = s.feed(page, "+24V", (xs, 24.0))
    kc = s.sym(page, "iec/contacts/no", (xs, 40.0), s.tag(f"K{n}"))
    td = s.sym(page, "iec/contacts/nc_delay_on", (xs, 64.0), s.tag(f"K{n}3"))
    lk = s.sym(page, "iec/contacts/nc", (xs, 88.0), s.tag(f"K{n}2"))
    cs = s.sym(page, "iec/coils/contactor", (xs, 112.0), s.tag(f"K{n}1"))
    w(f"{f}:1", f"{kc}:43")
    w(f"{kc}:44", f"{td}:15")
    w(f"{td}:16", f"{lk}:11")
    w(f"{lk}:12", f"{cs}:A1")
    coil_return(xs, 112.0, cs)
    xd = x0 + 192.0  # delta contactor, pulls in after the delay, locked against star
    f = s.feed(page, "+24V", (xd, 24.0))
    kc = s.sym(page, "iec/contacts/no", (xd, 40.0), s.tag(f"K{n}"))
    td = s.sym(page, "iec/contacts/no_delay_on", (xd, 64.0), s.tag(f"K{n}3"))
    lk = s.sym(page, "iec/contacts/nc", (xd, 88.0), s.tag(f"K{n}1"))
    cd = s.sym(page, "iec/coils/contactor", (xd, 112.0), s.tag(f"K{n}2"))
    w(f"{f}:1", f"{kc}:53")
    w(f"{kc}:54", f"{td}:17")
    w(f"{td}:18", f"{lk}:11")
    w(f"{lk}:12", f"{cd}:A1")
    coil_return(xd, 112.0, cd)


def star_delta_devices(s, n, desc):
    s.device(s.tag(f"Q{n}"), f"{desc} motor protection", article="MPCB-20-25A")
    for suffix, what in (("", "mains contactor"), ("1", "star contactor"), ("2", "delta contactor")):
        s.device(s.tag(f"K{n}{suffix}"), f"{desc} {what}", article="CONT-3P-25A-24VDC")
    s.device(s.tag(f"K{n}3"), f"{desc} changeover timer", article="TIMER-ON-24VDC")
    s.device(f"{s.plant}+FLD-M{n}", desc, article="MOTOR-11KW-4P-IE3")
    for t, d, key in ((f"S{n}1", "stop", "stop"), (f"S{n}2", "start", "start"), (f"H{n}", "running", "lamp")):
        s.device(s.tag(t), f"{desc} {d}", catalog=CAT[key])
