//! Part of the former single-file `single_line.rs`; no behaviour change.

use super::*;

pub(super) struct Inputs<'a> {
    pub(super) project: &'a Project,
    pub(super) netlist: &'a Netlist,
    pub(super) tables: &'a TableSet,
    pub(super) proposed: &'a BTreeMap<WireId, f64>,
    pub(super) voltage: f64,
    pub(super) grouping: &'a BTreeMap<WireId, u32>,
}

pub(super) struct RunFacts {
    pub(super) voltage: Figure,
    pub(super) three_phase: bool,
    /// One line conductor: the voltage is the stated line voltage over √3.
    pub(super) phase_to_neutral: bool,
}

/// `lines` is the line conductors of the circuit, or the poles of the device
/// when the drawing does not say.
pub(super) fn run_facts(inputs: &Inputs<'_>, net: NetId, lines: usize) -> RunFacts {
    let potential = inputs
        .netlist
        .net(net)
        .potential()
        .and_then(|p| inputs.project.potential(p));
    match potential {
        Some(p) if p.voltage.is_some_and(|v| v > 0.0) => {
            let v = p.voltage.unwrap_or(inputs.voltage);
            let line = p.kind == PotentialKind::Line && v >= 380.0;
            if line && lines == 1 {
                return RunFacts {
                    voltage: Figure::calculated(v / 3.0_f64.sqrt()),
                    three_phase: false,
                    phase_to_neutral: true,
                };
            }
            RunFacts {
                voltage: Figure::stated(v),
                three_phase: line && lines >= 3,
                phase_to_neutral: false,
            }
        }
        _ if lines == 1 && inputs.voltage >= 380.0 => RunFacts {
            voltage: Figure::new(inputs.voltage / 3.0_f64.sqrt(), Origin::Assumed),
            three_phase: false,
            phase_to_neutral: true,
        },
        _ => RunFacts {
            voltage: Figure::new(inputs.voltage, Origin::Assumed),
            three_phase: lines >= 3,
            phase_to_neutral: false,
        },
    }
}

pub(super) fn section_of(inputs: &Inputs<'_>, wire: &novo_core::Wire) -> Figure {
    match wire_section(inputs.project, wire) {
        Some(s) => Figure::stated(s),
        None => inputs
            .proposed
            .get(&wire.id)
            .map_or(Figure::MISSING, |s| Figure::new(*s, Origin::Proposed)),
    }
}

pub(super) fn wire_label(wire: &novo_core::Wire) -> String {
    wire.number
        .as_deref()
        .filter(|n| !n.is_empty())
        .map_or_else(|| "unnumbered wire".to_owned(), |n| format!("wire {n}"))
}

pub(super) struct RunInput {
    pub(super) route: Route,
    pub(super) current: Figure,
    pub(super) facts: RunFacts,
    pub(super) poles: usize,
    pub(super) protector: Option<(String, f64)>,
    pub(super) inline: Vec<String>,
}

pub(super) fn build_link(inputs: &Inputs<'_>, run: RunInput) -> Link {
    let project = inputs.project;
    let supply = if run.facts.three_phase {
        Supply::ThreePhase
    } else {
        Supply::TwoWire
    };
    let voltage = run.facts.voltage.value.unwrap_or(inputs.voltage);
    let mut segments = Vec::new();
    let mut complete = true;
    let mut reasons = Vec::new();
    let mut fail_codes: Vec<&'static str> = Vec::new();
    let mut method_origin = Origin::Assumed;
    let mut iz_defaults: Vec<&'static str> = Vec::new();
    let mut pf_stated = false;
    let mut method = Method::C;
    let mut insulation = Insulation::Pvc;
    let mut iz: Option<f64> = None;
    let mut thinnest: Option<f64> = None;
    let mut pf = Figure::new(1.0, Origin::Assumed);
    let mut sum_drop = 0.0;
    let mut sum_length = 0.0;
    let mut any_length = false;
    let mut guessed_length = false;
    let mut any_drop = false;
    let mut weakest_label = String::new();
    for id in &run.route.wires {
        let Some(wire) = project.wire(*id) else {
            continue;
        };
        let section = section_of(inputs, wire);
        let length = wire_length(project, wire).map_or(Figure::MISSING, Figure::stated);
        let ins = wire_insulation(project, wire);
        let power_factor =
            wire_number(project, wire, "power_factor").filter(|pf| (0.1..=1.0).contains(pf));
        if let Some(f) = power_factor {
            pf = Figure::stated(f);
            pf_stated = true;
        }
        // Equal cables side by side share the current: each carries its part, and the run's rating
        // is that of one cable derated for the bundle, times their number.
        let pieces = novo_core::parallel_count(&wire.properties);
        let each = f64::from(pieces);
        let drop = match (length.value, section.value, run.current.value) {
            (Some(l), Some(s), Some(i)) => {
                let mut r = Run::new(l, s, i / each, supply, voltage);
                r.power_factor = power_factor.unwrap_or(1.0);
                r.temperature_c = ins.max_temperature();
                r.drop_percent().map_or(Figure::MISSING, Figure::calculated)
            }
            _ => Figure::MISSING,
        };
        if length.is_missing() || section.is_missing() {
            complete = false;
        }
        if let Some(l) = length.value {
            guessed_length |=
                crate::calc_checks::is_estimate(&wire.properties, crate::calc_checks::LENGTH_M);
            sum_length += l;
            any_length = true;
        }
        if let Some(d) = drop.value {
            sum_drop += d;
            any_drop = true;
        }
        if let Some(s) = section.value {
            if thinnest.is_none_or(|t| s < t) {
                thinnest = Some(s);
                insulation = ins;
            }
            let m_text = installation_method_text(project, wire).or_else(|| {
                match project
                    .info()
                    .properties
                    .get(keys::DEFAULT_INSTALLATION_METHOD)
                {
                    Some(novo_core::Value::Text(t)) => Some(t.clone()),
                    _ => None,
                }
            });
            let parsed = m_text.as_deref().and_then(Method::parse);
            let m = parsed.unwrap_or(Method::C);
            let ambient = wire_number(project, wire, AMBIENT_C);
            let stated_grouping =
                wire_number(project, wire, GROUPED_CIRCUITS).filter(|n| *n >= 1.0);
            let duct_grouping = inputs.grouping.get(id).copied();
            let grouping = stated_grouping.or_else(|| duct_grouping.map(f64::from));
            let circuit = Circuit {
                design_current: run.current.value.unwrap_or(0.0) / each,
                device_rating: run.protector.as_ref().map_or(0.0, |p| p.1) / each,
                section_mm2: s,
                insulation: ins,
                method: m,
                loaded: if run.facts.three_phase {
                    Loaded::Three
                } else {
                    Loaded::Two
                },
                ambient_c: ambient.unwrap_or(30.0),
                grouped_circuits: crate::calc_checks::bunch(stated_grouping, duct_grouping, pieces),
            };
            if let Some(z) = circuit.rating_with(inputs.tables).map(|z| z * each)
                && iz.is_none_or(|old| z < old)
            {
                iz = Some(z);
                method = m;
                method_origin = if parsed.is_some() {
                    Origin::Stated
                } else {
                    Origin::Assumed
                };
                weakest_label = wire_label(wire);
                iz_defaults.clear();
                if parsed.is_none() {
                    iz_defaults.push("installation method C");
                }
                if ambient.is_none() {
                    iz_defaults.push("30 °C");
                }
                if grouping.is_none() {
                    iz_defaults.push("one circuit");
                }
            }
        }
        segments.push(Segment {
            wire: *id,
            label: wire_label(wire),
            cable: project
                .core_of_wire(*id)
                .and_then(|(c, _)| project.cable(c))
                .map(|c| c.tag.to_string()),
            section_mm2: section,
            length_m: length,
            insulation: ins,
            drop_percent: drop,
        });
    }
    if segments.is_empty() {
        complete = true;
    }
    let iz_fig = iz.map_or(Figure::MISSING, |z| {
        if iz_defaults.is_empty() {
            Figure::calculated(z)
        } else {
            Figure::new(z, Origin::Assumed)
        }
    });
    let drop_pf_assumed = !pf_stated && any_drop;
    let drop_origin = |v: f64| {
        if drop_pf_assumed {
            Figure::new(v, Origin::Assumed)
        } else {
            Figure::calculated(v)
        }
    };
    let mut status = Status::Pass;
    let worsen = |to: Status, status: &mut Status| {
        let rank = |s: Status| match s {
            Status::Pass => 0,
            Status::Unknown => 1,
            Status::Warning => 2,
            Status::Fail => 3,
        };
        if rank(to) > rank(*status) {
            *status = to;
        }
    };
    if let (Some(ib), Some(z)) = (run.current.value, iz) {
        if ib > z {
            worsen(Status::Fail, &mut status);
            fail_codes.push("Ib > Iz");
            reasons.push(format!(
                "load {} A is above the cable rating Iz {} A ({weakest_label})",
                fmt(ib),
                fmt(z)
            ));
        } else if let Some((tag, in_a)) = &run.protector
            && *in_a > z
        {
            worsen(Status::Fail, &mut status);
            fail_codes.push("In > Iz");
            reasons.push(format!(
                "{tag} {} A is above the cable rating Iz {} A: the cable is not protected against overload",
                fmt(*in_a),
                fmt(z)
            ));
        }
    } else if !segments.is_empty() {
        worsen(Status::Unknown, &mut status);
        reasons.push(
            "cable rating cannot be judged: the current or a cross-section is missing".to_owned(),
        );
    }
    if !complete {
        worsen(Status::Unknown, &mut status);
        reasons.push("a wire of the run has no length or no cross-section".to_owned());
    }
    if !run.route.traced {
        reasons.push(
            "the path between the two devices could not be followed: every wire of the net is counted"
                .to_owned(),
        );
    }
    Link {
        segments,
        poles: run.poles,
        voltage_v: run.facts.voltage,
        three_phase: run.facts.three_phase,
        length_m: if any_length {
            // One guessed wire makes the sum a guess (PW-C-081).
            let origin = if guessed_length {
                Origin::Assumed
            } else {
                Origin::Stated
            };
            Figure::new(sum_length, origin)
        } else {
            Figure::MISSING
        },
        section_mm2: thinnest.map_or(Figure::MISSING, |s| {
            let proposed = run.route.wires.iter().any(|w| {
                inputs.proposed.contains_key(w)
                    && project
                        .wire(*w)
                        .is_some_and(|wire| wire_section(project, wire).is_none())
            });
            Figure::new(
                s,
                if proposed {
                    Origin::Proposed
                } else {
                    Origin::Stated
                },
            )
        }),
        insulation,
        method,
        method_origin,
        current_a: run.current,
        power_factor: pf,
        iz_defaults,
        drop_pf_assumed,
        drop_percent: if any_drop {
            drop_origin(sum_drop)
        } else {
            Figure::MISSING
        },
        drop_total_percent: Figure::MISSING,
        total_complete: complete,
        iz_a: iz_fig,
        protected_by: run.protector,
        complete,
        traced: run.route.traced,
        inline: run.inline,
        status,
        reasons,
        fail_codes,
    }
}
