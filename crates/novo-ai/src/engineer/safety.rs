//! `safety_circuit`: the emergency stop and guard door circuit of a machine as one recipe.
//!
//! Claude says how many two-channel emergency stops and guard door switches there are and
//! what the safety relay drops; the program draws the chain the way a panel builder wires a
//! two-channel safety relay: channel 1 from S11 through every 11-12 contact back to S12,
//! channel 2 from S21 through every 21-22 contact back to S22, a reset button on S34, the
//! relay supplied on A1 and A2 and its output contacts fed. It can register the safety
//! function in the project (the Safety functions window) with the devices bound by tag.
//! **No reliability numbers are invented**: the function stays "not rated" until a B10d or
//! MTTFd from the data sheets is given, and the answer says so. Not a certification.

use super::actions::{Env, run};
use super::machine::tags_of;
use super::resolve::{self, text_of};
use novo_checks::safety::{Block, FUNCTIONS_KEY, PartRef, Role, SafetyFunction, encode, functions};
use novo_core::Point;
use novo_core::Tx;
use serde_json::{Value, json};
use std::collections::BTreeMap;

const ESTOP: &str = "iec/safety/emergency_stop_2ch";
const DOOR: &str = "iec/safety/door_switch_nc";
const RELAY: &str = "iec/safety/relay";
/// Room between the relay and the chain, in mm.
const GAP: f64 = 36.0;
const RESET: &str = "iec/operators/pushbutton_no";

fn count(args: &Value, key: &str, default: u64, max: u64) -> Result<u64, String> {
    match args.get(key).filter(|v| !v.is_null()) {
        None => Ok(default),
        Some(v) => v
            .as_u64()
            .filter(|n| *n <= max)
            .ok_or_else(|| format!("{key} must be a whole number from 0 to {max}")),
    }
}

pub fn safety_circuit(tx: &mut Tx<'_>, env: &Env<'_>, args: &Value) -> Result<String, String> {
    let page = text_of(&args["page"]).ok_or("page is missing")?;
    let estops = count(args, "estops", 1, 6)?;
    let doors = count(args, "doors", 0, 6)?;
    if estops + doors == 0 {
        return Err("a safety circuit needs at least one emergency stop or guard door".into());
    }
    // refuse before anything is drawn: a value outside its list, or a function that would
    // overwrite one of the same name
    if let Some(f) = args.get("function").filter(|f| f.is_object()) {
        for (k, ok) in [
            ("severity", &["S1", "S2"][..]),
            ("frequency", &["F1", "F2"]),
            ("avoidance", &["P1", "P2"]),
            ("category", &["B", "1", "2", "3", "4"]),
        ] {
            if let Some(v) = text_of(&f[k])
                && !ok.contains(&v.as_str())
            {
                return Err(format!("function {k} must be one of {}", ok.join(", ")));
            }
        }
        let name = text_of(&f["name"]).unwrap_or_else(|| "Emergency stop".into());
        if functions(tx.project()).iter().any(|x| x.name == name)
            && f["replace"].as_bool() != Some(true)
        {
            return Err(format!(
                "a safety function named \"{name}\" already exists: give another name, or \
                 replace: true to overwrite it"
            ));
        }
    }
    let reset = args["reset"].as_bool().unwrap_or(true);
    let supply = text_of(&args["supply"]).unwrap_or_else(|| "24V".into());
    let output_supply = text_of(&args["output_supply"]).unwrap_or_else(|| supply.clone());
    if !tx.project().pages().any(|p| p.name == page) {
        let mut a = json!({"name": page});
        if let Some(t) = text_of(&args["title"]) {
            a["title"] = json!(t);
        }
        run(tx, env, "add_page", &a)?;
    }
    // the chain, in order: emergency stops first, then guard doors
    let mut chain: Vec<String> = Vec::new();
    let mut devices = Vec::new();
    for i in 1..=estops {
        chain.push(format!("E{i}"));
        devices.push(json!({"ref": format!("E{i}"), "symbol": ESTOP}));
    }
    for i in 1..=doors {
        chain.push(format!("D{i}"));
        devices.push(json!({"ref": format!("D{i}"), "symbol": DOOR}));
    }
    // The relay hangs at the top with its pins down, the chain below it. The two channels run
    // as two parallel lines, so the wires between relay and chain are routed here with corner
    // points on separate levels (the general router would run them on top of each other).
    let mut top = vec![json!([{"ref": "SR", "symbol": RELAY, "rotation": 180}])];
    if reset {
        top.push(json!([{"ref": "R", "symbol": RESET}]));
    }
    let first = run(
        tx,
        env,
        "build_circuit",
        &json!({"page": page, "columns": top, "x": 110.0, "y": 50.0}),
    )
    .map_err(|e| format!("safety circuit: {e}"))?;
    let mut tags: BTreeMap<String, String> = tags_of(&first).into_iter().collect();
    let relay = tags.get("SR").cloned().ok_or("no tag for SR")?;
    let relay_y = pin_at(tx, &format!("{relay}:S11"))?.at.y;
    let relay_x = pin_at(tx, &format!("{relay}:S11"))?.at.x;
    let second = run(
        tx,
        env,
        "build_circuit",
        &json!({"page": page, "columns": [devices],
                "x": relay_x - 40.0, "y": relay_y + GAP}),
    )
    .map_err(|e| format!("safety circuit: {e}"))?;
    tags.extend(tags_of(&second));
    let tag = |r: &str| {
        tags.get(r)
            .cloned()
            .ok_or_else(|| format!("no tag for {r}"))
    };
    // pins, read from the drawn symbols
    let at = |tx: &Tx<'_>, r: &str, pin: &str| -> Result<Point, String> {
        Ok(pin_at(tx, &format!("{}:{pin}", tag(r)?))?.at)
    };
    let last = &chain[chain.len() - 1];
    let right = chain
        .iter()
        .filter_map(|r| tags.get(r))
        .filter_map(|t| pin_at(tx, &format!("{t}:21")).ok())
        .map(|p| p.at.x)
        .fold(f64::MIN, f64::max)
        + 14.0;
    let bottom = at(tx, last, "12")?.y;
    let mut wires: Vec<(String, String, Vec<Point>)> = Vec::new();
    for (k, (src, ret, a, b)) in [("S11", "S12", "11", "12"), ("S21", "S22", "21", "22")]
        .into_iter()
        .enumerate()
    {
        let k = k as f64;
        let s = at(tx, "SR", src)?;
        let e1 = at(tx, &chain[0], a)?;
        let level = relay_y + 6.0 + 4.0 * k;
        wires.push((
            format!("{relay}:{src}"),
            format!("{}:{a}", tag(&chain[0])?),
            vec![Point::new(s.x, level), Point::new(e1.x, level)],
        ));
        for w in chain.windows(2) {
            wires.push((
                format!("{}:{b}", tag(&w[0])?),
                format!("{}:{a}", tag(&w[1])?),
                Vec::new(),
            ));
        }
        let r = at(tx, "SR", ret)?;
        let d = at(tx, last, b)?;
        let down = bottom + 8.0 + 4.0 * k;
        let out = right + 6.0 * k;
        let back = relay_y + 14.0 + 4.0 * k;
        wires.push((
            format!("{}:{b}", tag(last)?),
            format!("{relay}:{ret}"),
            vec![
                Point::new(d.x, down),
                Point::new(out, down),
                Point::new(out, back),
                Point::new(r.x, back),
            ],
        ));
    }
    if reset {
        let rb = at(tx, "R", "14")?;
        let s34 = at(tx, "SR", "S34")?;
        let level = relay_y + 22.0;
        wires.push((
            format!("{}:14", tag("R")?),
            format!("{relay}:S34"),
            vec![Point::new(rb.x, level), Point::new(s34.x, level)],
        ));
    }
    for (from, to, via) in wires {
        let mut c = json!({"from": from, "to": to});
        if !via.is_empty() {
            c["via"] = json!(via.iter().map(|p| json!([p.x, p.y])).collect::<Vec<_>>());
        }
        run(tx, env, "connect", &c).map_err(|e| format!("safety circuit: {from} to {to}: {e}"))?;
    }
    // supply: relay coil, reset button and the feed of the output contacts
    let mut feeds: BTreeMap<String, Vec<String>> = BTreeMap::new();
    feeds
        .entry(supply.clone())
        .or_default()
        .push(format!("{relay}:A1"));
    feeds
        .entry("0V".into())
        .or_default()
        .push(format!("{relay}:A2"));
    if reset {
        feeds
            .entry(supply.clone())
            .or_default()
            .push(format!("{}:13", tag("R")?));
    }
    for c in ["13", "23"] {
        feeds
            .entry(output_supply.clone())
            .or_default()
            .push(format!("{relay}:{c}"));
    }
    run(
        tx,
        env,
        "supply_pins",
        &json!({"page": page, "supply": feeds}),
    )
    .map_err(|e| format!("safety circuit supply: {e}"))?;
    // outputs: relay contact pin to a pin elsewhere (a contactor coil on another page)
    let mut wired = Vec::new();
    for o in args["outputs"].as_array().map(Vec::as_slice).unwrap_or(&[]) {
        let (Some(pin), Some(to)) = (o[0].as_str(), o[1].as_str()) else {
            return Err(format!(
                "{o}: an output is [\"14\", \"-K1:A1\"] (relay pin, target)"
            ));
        };
        run(
            tx,
            env,
            "connect",
            &json!({"from": format!("{relay}:{pin}"), "to": to}),
        )
        .map_err(|e| format!("output {pin} to {to}: {e}"))?;
        wired.push(format!("{pin} to {to}"));
    }
    // the safety function, bound by tag; no reliability numbers are invented
    let mut note = String::new();
    // The risk graph values and the category come from the person's risk assessment: none of
    // them is assumed. Without all four the circuit is built and the function is not registered.
    let function = args.get("function").filter(|f| f.is_object());
    let missing: Vec<&str> = function
        .map(|f| {
            ["severity", "frequency", "avoidance", "category"]
                .into_iter()
                .filter(|k| text_of(&f[*k]).is_none())
                .collect()
        })
        .unwrap_or_default();
    if !missing.is_empty() {
        note = format!(
            " The safety function is NOT registered: {} not given. They come from the risk \
             assessment (severity S1 or S2, frequency F1 or F2, avoidance P1 or P2, category B \
             to 4) and are not assumed; ask the person, then call safety_circuit's function again \
             or add the function in the Safety functions window.",
            missing.join(", ")
        );
    }
    if let Some(f) = function.filter(|_| missing.is_empty()) {
        let name = text_of(&f["name"]).unwrap_or_else(|| "Emergency stop".into());
        let pick = |k: &str, _d: &str, ok: &[&str]| -> Result<String, String> {
            let v = text_of(&f[k]).unwrap_or_default();
            ok.contains(&v.as_str())
                .then_some(v)
                .ok_or_else(|| format!("function {k} must be one of {}", ok.join(", ")))
        };
        let mut sf = SafetyFunction::new(name.clone());
        sf.severity = pick("severity", "S2", &["S1", "S2"])?;
        sf.frequency = pick("frequency", "F1", &["F1", "F2"])?;
        sf.avoidance = pick("avoidance", "P1", &["P1", "P2"])?;
        let category = pick("category", "3", &["B", "1", "2", "3", "4"])?;
        let bound = |r: &String, label: &str| -> Result<PartRef, String> {
            let mut p = PartRef::new(label);
            p.device = Some(tag(r)?);
            Ok(p)
        };
        let mut sensor = Block::new(Role::Sensor, "Emergency stops and guard doors");
        sensor.category = category.clone();
        sensor.channel1 = chain
            .iter()
            .map(|r| {
                bound(
                    r,
                    if r.starts_with('E') {
                        "Emergency stop"
                    } else {
                        "Guard door"
                    },
                )
            })
            .collect::<Result<_, _>>()?;
        // both channels pass through the same devices: each stop and door has two contacts
        sensor.channel2 = sensor.channel1.clone();
        let mut logic = Block::new(Role::Logic, "Safety relay");
        logic.category = category.clone();
        logic.channel1 = vec![bound(&"SR".to_string(), "Safety relay")?];
        logic.channel2 = logic.channel1.clone();
        let mut actuator = Block::new(Role::Actuator, "Contactors");
        actuator.category = category;
        actuator.channel1 = f["actuators"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(|t| {
                let mut p = PartRef::new(format!("Contactor {t}"));
                p.device = Some(t.to_string());
                p
            })
            .collect();
        if actuator.channel1.is_empty() {
            actuator.channel1 = vec![PartRef::new("Contactor")];
        }
        actuator.channel2 = actuator.channel1.clone();
        sf.blocks = vec![sensor, logic, actuator];
        let mut list = functions(tx.project());
        list.retain(|x| x.name != name);
        list.push(sf);
        novo_checks::standards::set_info_property(tx, FUNCTIONS_KEY, encode(&list))
            .map_err(|e| e.to_string())?;
        note = format!(
            " Safety function \"{name}\" is in the project, bound to these devices, and stays \
             not rated until B10d or MTTFd values from the data sheets are on the devices \
             (nothing was assumed); a calculation aid, not a certification."
        );
    }
    let outs = if wired.is_empty() {
        format!("relay outputs {relay}:14 and {relay}:24 are free to feed the contactors",)
    } else {
        format!("outputs {}", wired.join(", "))
    };
    Ok(format!(
        "Safety circuit on page {page}: {estops} emergency stop(s), {doors} guard door(s), relay {relay}, two channels, {}; {outs}.{note} Tags: {}",
        if reset {
            "reset button on S34"
        } else {
            "automatic reset"
        },
        tags.iter()
            .map(|(r, t)| format!("{r} = {t}"))
            .collect::<Vec<_>>()
            .join(", ")
    ))
}

fn pin_at(tx: &Tx<'_>, spec: &str) -> Result<resolve::PinRef, String> {
    resolve::pin(tx.project(), &json!(spec))
}

#[cfg(test)]
mod tests {
    use crate::consent::DataScope;
    use crate::engineer::snapshot::snapshot_of;
    use crate::engineer::{EngineerHost, Resources, layout};
    use serde_json::json;

    fn full() -> serde_json::Value {
        json!({"name": "Emergency stop", "severity": "S2", "frequency": "F1",
               "avoidance": "P1", "category": "3"})
    }

    fn host() -> EngineerHost {
        let mut h = EngineerHost::new(
            novo_core::Project::new("T"),
            Vec::new(),
            DataScope::Project,
            Resources::new(Vec::new()),
            Box::new(|p| snapshot_of(p, &[], DataScope::Project)),
        );
        h.apply("add_page", &json!({"name": "1"})).unwrap();
        h
    }

    #[test]
    fn two_estops_and_a_door_make_a_clean_two_channel_chain() {
        let mut h = host();
        let said = h
            .apply(
                "safety_circuit",
                &json!({"page": "1", "estops": 2, "doors": 1}),
            )
            .unwrap();
        assert!(
            said.contains("2 emergency stop(s), 1 guard door(s)"),
            "{said}"
        );
        let p = h.draft();
        // 2 chains of 3 devices + reset + 2 supply wires... at least the 8 chain wires
        assert!(p.wires().count() >= 8, "{}", p.wires().count());
        let found = layout::audit(p, crate::engineer::host::library());
        assert!(found.iter().all(|l| l.severity != "warning"), "{found:?}");
        println!(
            "PROBLEMS {:?}",
            crate::engineer::verify::problems(p)
                .iter()
                .filter(|l| l.severity != "info")
                .map(|l| l.message.clone())
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn the_function_is_registered_and_not_rated_without_data() {
        let mut h = host();
        let said = h
            .apply(
                "safety_circuit",
                &json!({"page": "1", "estops": 1,
                        "function": full()}),
            )
            .unwrap();
        assert!(said.contains("not rated"), "{said}");
        let list = novo_checks::safety::functions(h.draft());
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].blocks.len(), 3);
        let rating = novo_checks::safety::rate(h.draft(), &list[0]);
        assert_eq!(rating.met(), None, "{rating:?}");
    }

    #[test]
    fn a_category_3_function_is_registered_as_two_channel() {
        let mut h = host();
        h.apply(
            "safety_circuit",
            &json!({"page": "1", "estops": 2, "doors": 1,
                    "function": {"name": "Emergency stop", "category": "3",
                                 "severity": "S2", "frequency": "F1", "avoidance": "P1",
                                 "actuators": ["-K1", "-K2"]}}),
        )
        .unwrap();
        let list = novo_checks::safety::functions(h.draft());
        assert_eq!(list.len(), 1);
        for b in &list[0].blocks {
            assert_eq!(b.category, "3");
            assert!(!b.channel1.is_empty(), "{b:?}");
            assert_eq!(b.channel1.len(), b.channel2.len(), "{b:?}");
            let d1: Vec<_> = b.channel1.iter().map(|p| p.device.clone()).collect();
            let d2: Vec<_> = b.channel2.iter().map(|p| p.device.clone()).collect();
            assert_eq!(d1, d2, "{b:?}");
        }
        assert_eq!(list[0].blocks[0].channel1.len(), 3);
    }

    #[test]
    fn missing_risk_values_are_not_assumed_and_the_circuit_is_still_built() {
        let mut h = host();
        let said = h
            .apply(
                "safety_circuit",
                &json!({"page": "1", "function": {"name": "Emergency stop", "category": "3"}}),
            )
            .unwrap();
        assert!(said.contains("NOT registered"), "{said}");
        assert!(said.contains("severity, frequency, avoidance"), "{said}");
        assert!(novo_checks::safety::functions(h.draft()).is_empty());
        assert!(h.draft().symbols().count() > 0);
    }

    #[test]
    fn a_function_of_the_same_name_is_not_overwritten() {
        let mut h = host();
        h.apply("safety_circuit", &json!({"page": "1", "function": full()}))
            .unwrap();
        let before = novo_checks::safety::functions(h.draft());
        let symbols = h.draft().symbols().count();
        let e = h
            .apply("safety_circuit", &json!({"page": "1", "function": full()}))
            .unwrap_err();
        assert!(e.contains("already exists"), "{e}");
        assert_eq!(h.draft().symbols().count(), symbols);
        assert_eq!(
            novo_checks::safety::functions(h.draft()).len(),
            before.len()
        );
        let mut replace = full();
        replace["replace"] = json!(true);
        h.apply("add_page", &json!({"name": "2"})).unwrap();
        h.apply("safety_circuit", &json!({"page": "2", "function": replace}))
            .unwrap();
        assert_eq!(novo_checks::safety::functions(h.draft()).len(), 1);
    }

    #[test]
    fn nothing_to_stop_or_a_bad_level_is_refused() {
        let mut h = host();
        assert!(
            h.apply("safety_circuit", &json!({"page": "1", "estops": 0}))
                .is_err()
        );
        let e = h
            .apply(
                "safety_circuit",
                &json!({"page": "1", "function": {"severity": "S9"}}),
            )
            .unwrap_err();
        assert!(e.contains("severity"), "{e}");
        assert_eq!(h.draft().symbols().count(), 0);
    }
}
