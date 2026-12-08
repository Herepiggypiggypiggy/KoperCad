//! The edits the assistant can make. Each one runs inside a `Tx` on a
//! draft copy of the project and, when the person applies the change set,
//! again inside one transaction on the real project, so the arguments are
//! written in the names an engineer uses (page names, `-K1` tags, `tag:pin`
//! addresses), never in ids that only exist in one copy.

use super::resolve::{self, text_of};
use crate::tools::EditAction;
use novo_core::{
    AnyId, DeviceTag, ModelError, Placement, Point, PotentialKind, Project, Rotation, Tx,
    Value as ModelValue,
};
use novo_editor::edit::{self, PlaceOptions, Transform};
use novo_editor::geometry::Target;
use novo_parts::MacroFile;
use novo_symbols::Library;
use serde_json::{Value, json};

/// What an action needs besides the transaction.
pub struct Env<'a> {
    pub library: &'a Library,
    pub macros: &'a [MacroFile],
    /// The part picker's catalog, for `assign_catalog_part`.
    pub catalog: &'a novo_parts::Catalog,
}

fn reason(action: &str, e: impl std::fmt::Display) -> ModelError {
    ModelError::Refused {
        what: action.to_string(),
        reason: e.to_string(),
    }
}

/// Actions that can leave wires without a number.
const DRAWS_WIRES: &[&str] = &[
    "build_circuit",
    "place_macro",
    "connect",
    "terminate_pin",
    "safety_circuit",
    "plc_io",
    "add_cables",
    "build_machine",
    "insert_in_wire",
    "insert_page",
    "move_to_page",
    "replace_device",
    "remove_and_heal",
];

/// Runs one action. `Err` carries a sentence for the model. Wires the action
/// drew get their numbers right away (stable fill, the project's own scheme):
/// a model that forgets `number_wires` no longer leaves unnumbered wires.
pub fn run(tx: &mut Tx<'_>, env: &Env<'_>, action: &str, args: &Value) -> Result<String, String> {
    if !DRAWS_WIRES.contains(&action) {
        return run_action(tx, env, action, args);
    }
    let before: std::collections::BTreeSet<_> = tx.project().wires().map(|w| w.id).collect();
    let mut said = run_action(tx, env, action, args)?;
    let fresh: Vec<_> = tx
        .project()
        .wires()
        .map(|w| w.id)
        .filter(|id| !before.contains(id))
        .collect();
    if !fresh.is_empty() {
        let scheme = novo_numbering::Scheme::load(tx.project());
        let plan = novo_numbering::plan(
            tx.project(),
            &scheme,
            novo_numbering::Mode::Fill,
            &novo_numbering::Scope::Wires(fresh),
        );
        if let Ok(n) = plan.apply(tx)
            && n > 0
        {
            said.push_str(&format!(" ({n} new wire numbers filled in)"));
        }
    }
    Ok(said)
}

/// Like [`run`] but leaves the new wires unnumbered: for evaluation setups,
/// which stand for projects a person drew by hand.
pub fn run_unnumbered(
    tx: &mut Tx<'_>,
    env: &Env<'_>,
    action: &str,
    args: &Value,
) -> Result<String, String> {
    run_action(tx, env, action, args)
}

fn run_action(
    tx: &mut Tx<'_>,
    env: &Env<'_>,
    action: &str,
    args: &Value,
) -> Result<String, String> {
    match action {
        "add_page" => add_page(tx, args),
        "rename_page" => rename_page(tx, args),
        "add_device" => add_device(tx, args),
        "set_page" => set_page(tx, args),
        "build_circuit" => super::build::build_circuit(tx, env, args),
        "place_macro" => place_macro(tx, env, args),
        "place_symbol" => place_symbol(tx, env, args),
        "connect" => connect(tx, env, args),
        "terminate_pin" => terminate_pin(tx, env, args),
        "safety_circuit" => super::safety::safety_circuit(tx, env, args),
        "plc_io" => super::plcio::plc_io(tx, env, args),
        "add_cables" => super::field::add_cables(tx, env, args),
        "build_machine" => super::machine::build_machine(tx, env, args),
        "supply_pins" => super::supply::supply_pins(tx, env, args),
        "set_property" => set_property(tx, args),
        "describe_device" => describe_device(tx, args),
        "select_standards" => select_standards(tx, args),
        "rename_device" => rename_device(tx, args),
        "assign_part" => assign_part(tx, args),
        "set_wire_number" => set_wire_number(tx, args),
        "number_wires" => number_wires(tx),
        "remove_device" => remove_device(tx, args),
        "remove_wire" => remove_wire(tx, args),
        "clean_leftovers" => super::leftovers::clean(tx, args),
        "move_device" => move_device(tx, args),
        "make_room" => super::edit_ops::make_room(tx, env.library, args),
        "tidy_wires" => super::edit_ops::tidy_wires(tx, args),
        "insert_in_wire" => super::edit_wire::insert_in_wire(tx, env, args),
        "insert_page" => super::multipage::insert_page(tx, env, args),
        "move_to_page" => super::multipage::move_to_page(tx, env, args),
        "replace_device" => super::edit_wire::replace_device(tx, env, args),
        "remove_and_heal" => super::edit_wire::remove_and_heal(tx, args),
        "add_cabinet" => super::cabinet::add_cabinet(tx, args),
        "set_cabinet_plate" => super::cabinet::set_cabinet_plate(tx, args),
        "add_cabinet_rail" => super::cabinet::add_cabinet_rail(tx, args),
        "add_cabinet_duct" => super::cabinet::add_cabinet_duct(tx, args),
        "set_cabinet_interior" => super::cabinet::set_cabinet_interior(tx, args),
        "run_autopilot" => super::studies::run_autopilot(tx, args),
        "place_in_cabinet" => super::cabinet::place_in_cabinet(tx, args),
        "turn_in_cabinet" => super::cabinet::turn_in_cabinet(tx, args),
        "unplace_from_cabinet" => super::cabinet::unplace_from_cabinet(tx, args),
        "build_cabinet" => super::cabinet_build::build_cabinet(tx, env, args),
        "place_all_in_cabinet" => super::cabinet::place_all_in_cabinet(tx, args),
        "set_cabinet_entries" => super::cable_entries::set_cabinet_entries(tx, args),
        "assign_cable_entries" => super::cable_entries::assign_cable_entries(tx, args),
        "assign_catalog_part" => super::cabinet::assign_catalog_part(tx, env.catalog, args),
        other => Err(format!("unknown action {other:?}")),
    }
}

/// Runs an action as its own step on `project` (a draft), returning what it did.
pub fn run_on(
    project: &mut Project,
    env: &Env<'_>,
    action: &str,
    args: &Value,
) -> Result<String, String> {
    project
        .transact(format!("Claude: {action}"), |tx| {
            run(tx, env, action, args).map_err(|e| reason(action, e))
        })
        .map(|(summary, _)| summary)
        .map_err(|e| match e {
            ModelError::Refused { reason, .. } => reason,
            other => other.to_string(),
        })
}

fn need(args: &Value, key: &str) -> Result<String, String> {
    text_of(&args[key]).ok_or_else(|| format!("{key} is missing"))
}

fn num(args: &Value, key: &str) -> Result<Option<f64>, String> {
    match &args[key] {
        Value::Null => Ok(None),
        v => v
            .as_f64()
            .filter(|x| x.is_finite() && x.abs() < 100_000.0)
            .map(Some)
            .ok_or_else(|| format!("{key} must be a number in millimetres")),
    }
}

/// All actions with their argument schemas, as shown to the model.
pub fn catalogue() -> Vec<EditAction> {
    let page =
        json!({"type": "string", "description": "page name, e.g. \"1\" (see project_outline)"});
    let device = json!({"type": "string", "description": "device tag such as -K1"});
    let pin = json!({"type": ["string", "object"], "description":
        "tag:pin such as -K1:A1; add #2 when the device has two symbols with that pin name; \
         terminals are -X1:3.1 (upper pin) or -X1:3.2 (lower pin)"});
    let enclosure = json!({"type": "string", "description":
        "enclosure tag such as +CAB1; may be left out when the project has only one"});
    vec![
        EditAction {
            name: "add_page",
            description: "Adds an empty schematic page at the end.",
            schema: json!({"type": "object", "properties": {
                "name": {"type": "string"}, "title": {"type": "string"}}, "required": ["name"]}),
        },
        EditAction {
            name: "rename_page",
            description: "Renames a page (references print the page name).",
            schema: json!({"type": "object", "properties": {
                "page": page, "name": {"type": "string"}}, "required": ["page", "name"]}),
        },
        EditAction {
            name: "add_device",
            description: "Adds a device with a tag and description that is not drawn on a page \
                          yet (rarely what you want: place_symbol and place_macro create devices).",
            schema: json!({"type": "object", "properties": {
                "tag": {"type": "string"}, "description": {"type": "string"}}, "required": ["tag"]}),
        },
        EditAction {
            name: "set_page",
            description: "Renames a page and/or sets its title.",
            schema: json!({"type": "object", "properties": {
                "page": page, "name": {"type": "string"}, "title": {"type": "string"}},
                "required": ["page"]}),
        },
        EditAction {
            name: "build_circuit",
            description: "Builds a circuit from what is connected, with no coordinates: you give \
                          columns of devices (signal flows down each column, columns run left to \
                          right) and the pin-to-pin connections; the program places the devices \
                          on a grid inside the page frame in a free region of a page that is \
                          already drawn (when none is big enough it opens a gap with make_room and \
                          says so), and draws the \
                          wires with the same router a person uses. Use it for every circuit that \
                          is not a ready macro. A device is {ref, symbol} with an optional \
                          rotation, or parent (a ref of a device it is a contact of); connections \
                          are [\"S1:14\", \"K1:A1\"] with refs and pin names from list_symbols. \
                          All or nothing: if one connection fails, nothing is built and every \
                          failure is named. Answers with the tag of every ref. Then view_page.",
            schema: json!({"type": "object", "properties": {
                "page": page,
                "columns": {"type": "array", "description": "columns left to right, each a list of devices top to bottom",
                    "items": {"type": "array", "items": {"type": "object", "properties": {
                        "ref": {"type": "string"}, "symbol": {"type": "string"},
                        "rotation": {"type": "integer", "enum": [0, 90, 180, 270]},
                        "parent": {"type": "string"}}, "required": ["ref", "symbol"]}}},
                "connections": {"type": "array", "description": "pairs of pins, e.g. [\"F1:2\", \"K1:1\"]",
                    "items": {"type": "array", "items": {"type": "string"}, "minItems": 2, "maxItems": 2}},
                "x": {"type": "number", "description": "top left in mm; leave out x and y to let the program choose"},
                "y": {"type": "number"}},
                "required": ["page", "columns"]}),
        },
        EditAction {
            name: "place_macro",
            description: "Places a ready-made circuit from list_macros (motor starter, reversing \
                          starter, E-stop chain, PLC input card, power supply ...). It comes \
                          wired inside, with tags and wire numbers assigned. Prefer this to \
                          drawing a standard circuit symbol by symbol. Returns the tags it \
                          created and the pins left open to connect.",
            schema: json!({"type": "object", "properties": {
                "macro": {"type": "string", "description": "name from list_macros"},
                "page": page,
                "x": {"type": "number"}, "y": {"type": "number"},
                "parameters": {"type": "object", "description": "macro parameters by name"}},
                "required": ["macro", "page"]}),
        },
        EditAction {
            name: "place_symbol",
            description: "Places one library symbol (see list_symbols) as a tagged device with the \
                          next free tag for its letter. Pins that land on a wire connect.",
            schema: json!({"type": "object", "properties": {
                "symbol": {"type": "string", "description": "id such as iec/coils/relay, or an alias"},
                "page": page,
                "x": {"type": "number", "description": "mm; leave out x and y to put it in free space right of the drawing"},
                "y": {"type": "number"},
                "rotation": {"type": "integer", "enum": [0, 90, 180, 270]},
                "parent": {"type": "string", "description":
                    "give an existing tag (-K1) to add a contact or coil function to that device"},
                "potential": {"type": "string", "description": "for feed symbols: L1, L2, L3, N, PE, L+, L-"}},
                "required": ["symbol", "page"]}),
        },
        EditAction {
            name: "connect",
            description: "Draws a wire between two pins, routed at right angles. When the pins are on \
                          different pages it draws an interruption point next to each pin with \
                          the same name (give name, e.g. L1 or 24V, to choose it), which is how \
                          a wire continues on another page; the cross references follow.",
            schema: json!({"type": "object", "properties": {"from": pin, "to": pin,
                "terminal": {"type": ["string", "boolean"], "description": "true, or a strip such as -X1: the wire passes a feed-through terminal drawn beside the first pin (field wiring)"},
                "name": {"type": "string", "description": "for pins on different pages: the name of the continuation (all interruption points with one name are one node)"},
                "via": {"type": "array", "description": "optional corner points [[x, y], ...] in mm; \
                         without them the program tries the direct route and then a route around the drawing"}},
                "required": ["from", "to"]}),
        },
        EditAction {
            name: "terminate_pin",
            description: "Ends an open pin on a terminal: places a terminal on the terminal strip \
                          just beyond the pin (in the direction the wire leaves it) and wires \
                          it. With potential (L1, L2, L3, N, PE, 24V ...) the terminal is the \
                          incoming feed of that potential. Use it to complete supply and \
                          field connections.",
            schema: json!({"type": "object", "properties": {
                "pin": pin,
                "potential": {"type": "string"},
                "distance": {"type": "number", "description": "mm from the pin, default 25"}},
                "required": ["pin"]}),
        },
        EditAction {
            name: "safety_circuit",
            description: "Draws the emergency stop and guard door circuit of a machine as one \
                          recipe: estops two-channel emergency stops and doors guard door \
                          switches in series on both channels of a two-channel safety relay \
                          (channel 1 S11 to S12, channel 2 S21 to S22), a reset button on S34, \
                          the relay supplied and its output contacts fed. outputs: relay pin to \
                          target pairs such as [\"14\", \"-K1:A1\"] (the contactor may be on \
                          another page). function (name, severity S1 or S2, frequency F1 or F2, \
                          avoidance P1 or P2, category B to 4, actuators: tags, replace) \
                          registers the safety function bound to these devices. Severity, \
                          frequency, avoidance and category come from the person's risk \
                          assessment: ask for them, never assume them (without all four the \
                          function is not registered); an existing function of the same name \
                          is refused unless replace is true. It stays NOT RATED until the \
                          devices carry B10d or MTTFd from their data sheets: never invent \
                          those. A calculation aid, not a certification.",
            schema: json!({"type": "object", "properties": {
                "page": page, "title": {"type": "string"},
                "estops": {"type": "integer", "description": "two-channel emergency stops, default 1"},
                "doors": {"type": "integer", "description": "guard door switches, default 0"},
                "reset": {"type": "boolean", "description": "reset button on S34, default true"},
                "supply": {"type": "string", "description": "relay and reset supply potential, default 24V"},
                "output_supply": {"type": "string", "description": "feed of the output contacts, default the supply"},
                "outputs": {"type": "array", "items": {"type": "array", "items": {"type": "string"}, "minItems": 2, "maxItems": 2}},
                "function": {"type": "object", "properties": {
                    "name": {"type": "string"}, "severity": {"type": "string", "enum": ["S1", "S2"]},
                    "frequency": {"type": "string", "enum": ["F1", "F2"]},
                    "avoidance": {"type": "string", "enum": ["P1", "P2"]},
                    "category": {"type": "string", "enum": ["B", "1", "2", "3", "4"]},
                    "actuators": {"type": "array", "items": {"type": "string"}},
                    "replace": {"type": "boolean"}}}},
                "required": ["page"]}),
        },
        EditAction {
            name: "plc_io",
            description: "Builds the PLC I/O pages of a machine from its signals, as the I/O list \
                          import does: the cards the signals need, a page and a terminal strip \
                          per card, the channels with their field terminals and wires, every \
                          signal on its own channel and address, spares left free. A signal is \
                          {tag, description, type} with type DI, DQ, RO, AI or AQ, optional \
                          address (kept when it fits) and station. Answers with the address of \
                          every signal: use it for the signal list and say it to the person. \
                          All or nothing.",
            schema: json!({"type": "object", "properties": {
                "signals": {"type": "array", "items": {"type": "object", "properties": {
                    "tag": {"type": "string", "description": "the sensor or actuator, e.g. S1 or Y3"},
                    "description": {"type": "string"},
                    "type": {"type": "string", "enum": ["DI", "DQ", "RO", "AI", "AQ"]},
                    "address": {"type": "string", "description": "e.g. %I0.3 when the PLC program already fixes it"},
                    "station": {"type": "string"}},
                    "required": ["tag", "type"]}},
                "card_letter": {"type": "string", "description": "device letter of new cards, default A"},
                "digital_per_card": {"type": "integer", "enum": [8, 16, 32]},
                "analog_per_card": {"type": "integer", "enum": [2, 4, 8]},
                "keep_addresses": {"type": "boolean"}},
                "required": ["signals"]}),
        },
        EditAction {
            name: "add_cables",
            description: "Turns the wires that leave the cabinet into cables, as the Cables \
                          window proposes them: wires between devices of different locations \
                          (+FLD-M1 in the field, +CAB-K1 in the cabinet) that run pin to pin, \
                          grouped by device pair, with cores sized by the conductors. Run it \
                          after the field wiring is drawn; answers with the cable tags and types.",
            schema: json!({"type": "object", "properties": {}}),
        },
        EditAction {
            name: "build_machine",
            description: "Builds a whole machine over several pages in one step, with no coordinates. \
                          pages: a list of {name, title, columns, connections} where columns and \
                          connections are as in build_circuit and every ref is unique over the \
                          machine (so -M1 is one device on every page that shows it; a device may \
                          have parent set to the ref of a device on an earlier page). links: pin \
                          pairs between pages [\"F1:2\", \"K1:A1\", \"24V\"], drawn as named \
                          interruption points on both pages. Per page, supply: potential to the \
                          pins fed from outside, [\"Q1:1\"] style with refs. Plan the pages first \
                          (supply, power, control, PLC I/O, terminals). All or nothing. Then \
                          view_page each page and run_checks.",
            schema: json!({"type": "object", "properties": {
                "pages": {"type": "array", "items": {"type": "object", "properties": {
                    "name": {"type": "string"}, "title": {"type": "string"},
                    "columns": {"type": "array", "items": {"type": "array", "items": {"type": "object", "properties": {
                        "ref": {"type": "string"}, "symbol": {"type": "string"},
                        "rotation": {"type": "integer", "enum": [0, 90, 180, 270]},
                        "parent": {"type": "string"}}, "required": ["ref", "symbol"]}}},
                    "connections": {"type": "array", "items": {"type": "array", "items": {"type": "string"}, "minItems": 2, "maxItems": 2}},
                    "supply": {"type": "object", "additionalProperties": {"type": "array", "items": {"type": "string"}}}},
                    "required": ["name", "columns"]}},
                "links": {"type": "array", "items": {"type": "array", "items": {"type": "string"}, "minItems": 2, "maxItems": 3}},
                "plc": {"type": "object", "description": "the arguments of plc_io (signals ...): the PLC I/O pages are built after the pages and links"}},
                "required": ["pages"]}),
        },
        EditAction {
            name: "supply_pins",
            description: "Ends the open supply entries of a circuit in one step: for each \
                          potential (L1, L2, L3, N, PE, 24V, 0V ...) the pins it feeds; each \
                          pin gets a feed terminal drawn where the wire leaves it. Use it after \
                          place_macro or build_circuit, once per page, so no circuit stays half \
                          supplied. Without supply it lists the open entries. All or nothing.",
            schema: json!({"type": "object", "properties": {
                "page": page,
                "supply": {"type": "object", "description": "potential to a list of pins, e.g. {\"L1\": [\"-F1:1\"], \"N\": [\"-K1:A2\"]}",
                    "additionalProperties": {"type": "array", "items": {"type": "string"}}},
                "distance": {"type": "number", "description": "mm from the pin to the terminal, default 25"}}}),
        },
        EditAction {
            name: "set_property",
            description: "Sets one named property of a device (text, number or true/false).",
            schema: json!({"type": "object", "properties": {
                "device": device, "key": {"type": "string"},
                "value": {"type": ["string", "number", "boolean"]}},
                "required": ["device", "key", "value"]}),
        },
        EditAction {
            name: "describe_device",
            description: "Sets the description text of a device (what the Device list and labels show).",
            schema: json!({"type": "object", "properties": {
                "device": device, "text": {"type": "string"}}, "required": ["device", "text"]}),
        },
        EditAction {
            name: "select_standards",
            description: "Chooses which standards the program's standards report checks the \
                          project against: any of iec60204, nfpa79, ul508a (empty list turns \
                          it off). Only change this when the person named a standard.",
            schema: json!({"type": "object", "properties": {
                "ids": {"type": "array", "items": {"type": "string", "enum": ["iec60204", "nfpa79", "ul508a"]}}},
                "required": ["ids"]}),
        },
        EditAction {
            name: "rename_device",
            description: "Gives a device a new tag everywhere it is used.",
            schema: json!({"type": "object", "properties": {
                "device": device, "tag": {"type": "string", "description": "IEC 81346 tag such as -K7"}},
                "required": ["device", "tag"]}),
        },
        EditAction {
            name: "assign_part",
            description: "Assigns a part that is already in the project (section parts) to a \
                          device. Never invent a part or order number.",
            schema: json!({"type": "object", "properties": {
                "device": device,
                "part": {"type": "string", "description": "\"Manufacturer OrderNumber\" or the order number"}},
                "required": ["device", "part"]}),
        },
        EditAction {
            name: "set_wire_number",
            description: "Sets the number printed on the wire at a pin (and its whole net); an \
                          empty number clears it. The number is then fixed against numbering \
                          runs. Give pin (tag:pin) or wire_id from section wires.",
            schema: json!({"type": "object", "properties": {
                "pin": pin, "wire_id": {"type": "integer"}, "number": {"type": "string"}},
                "required": ["number"]}),
        },
        EditAction {
            name: "number_wires",
            description: "Numbers every wire that has no number yet with the project's numbering \
                          scheme, continuing the existing series. Existing numbers are not touched.",
            schema: json!({"type": "object", "properties": {}}),
        },
        EditAction {
            name: "remove_device",
            description: "Deletes a device with all its symbols and the wires on them.",
            schema: json!({"type": "object", "properties": {"device": device}, "required": ["device"]}),
        },
        EditAction {
            name: "clean_leftovers",
            description: "Takes out what this draft left behind: interruption points and \
                          terminals it created that have no wire at all. Nothing the project \
                          already had is touched, and anything still wired (a lone interruption \
                          point, an open pin) is listed in the answer, not removed. Call it before \
                          your final run_checks on a machine build or after removing devices.",
            schema: json!({"type": "object", "properties": {}}),
        },
        EditAction {
            name: "remove_wire",
            description: "Takes one wire out: the wire between pin from and pin to (tag:pin), or the one \
                          wire at pin from, or wire_id from section wires. Use it to undo a wrong \
                          connection; the devices stay. Run number_wires afterwards if nets were split.",
            schema: json!({"type": "object", "properties": {
                "from": pin, "to": pin, "wire_id": {"type": "integer"}}}),
        },
        EditAction {
            name: "move_device",
            description: "Moves all symbols of a device by dx, dy millimetres (positive is right and down). \
                          A device that was already in the project is not moved unless the person asked \
                          for it: then add existing_ok: true. Devices you added in this change set move freely.",
            schema: json!({"type": "object", "properties": {
                "device": device, "dx": {"type": "number"}, "dy": {"type": "number"},
                "existing_ok": {"type": "boolean", "description": "true only when the person asked to move this existing device"}},
                "required": ["device", "dx", "dy"]}),
        },
        EditAction {
            name: "insert_page",
            description: "Adds a page and puts it right after an existing page in the reading \
                          order. No page is renamed, so the references that print page names stay \
                          valid.",
            schema: json!({"type": "object", "properties": {
                "name": {"type": "string"}, "after": {"type": "string", "description": "name of the page it follows"},
                "title": {"type": "string"}}, "required": ["name", "after"]}),
        },
        EditAction {
            name: "move_to_page",
            description: "Moves whole devices (all their symbols) to another page. Wires between \
                          the moved parts go with them; a wire to a part that stays becomes an \
                          interruption point on each side with the same name, so the connection \
                          and the cross references survive. Without x and y the program picks a \
                          free region of the target page (opening a gap if it has to).",
            schema: json!({"type": "object", "properties": {
                "devices": {"type": "array", "items": {"type": "string"}, "description": "tags such as -H1"},
                "page": page, "x": {"type": "number"}, "y": {"type": "number"}},
                "required": ["devices", "page"]}),
        },
        EditAction {
            name: "make_room",
            description: "Opens a gap in an already drawn page for a new circuit: pushes every part \
                          right of right_of_x (or below below_y) away by `by` mm. Wires between \
                          moved parts keep their shape, wires across the gap are re-routed, tags \
                          and cross-references stay. Pick the cut in an empty gap between parts \
                          (page_map: columns_x, rows_y). Fails, changing nothing, if something \
                          would leave the frame or reach the title block.",
            schema: json!({"type": "object", "properties": {
                "page": page.clone(), "right_of_x": {"type": "number"},
                "below_y": {"type": "number"}, "by": {"type": "number"}},
                "required": ["page", "by"]}),
        },
        EditAction {
            name: "tidy_wires",
            description: "Re-routes wires with the program's router: those on the given devices, \
                          or every wire of a page. Use it after move_device or make_room when \
                          a wire looks bent. Hand-drawn wires are kept unless include_hand_drawn.",
            schema: json!({"type": "object", "properties": {
                "devices": {"type": "array", "items": {"type": "string"}},
                "page": page.clone(), "include_hand_drawn": {"type": "boolean"}}}),
        },
        EditAction {
            name: "insert_in_wire",
            description: "Puts a two-pin part (fuse, lamp, contact, switch, resistor) into an \
                          existing wire, in series: the part is turned to lie along the wire, \
                          both halves keep the wire's route and everything else stays. Name the \
                          wire with between [pinA, pinB], pin or wire_id; at is mm from the \
                          start of its longest straight piece (default the middle). Refuses, \
                          changing nothing, when the piece is too short or something stands \
                          there, and says how much to open with make_room. Run number_wires \
                          afterwards for the new half.",
            schema: json!({"type": "object", "properties": {
                "symbol": {"type": "string"},
                "between": {"type": "array", "items": pin.clone()},
                "pin": pin.clone(), "wire_id": {"type": "integer"},
                "at": {"type": "number"},
                "parent": {"type": "string", "description":
                    "add the part as a contact or coil function of an existing device"}},
                "required": ["symbol"]}),
        },
        EditAction {
            name: "replace_device",
            description: "Swaps the symbol of a device for another with the same number of pins, \
                          keeping its tag, place, properties and wires (re-routed). Use it to \
                          change a fuse for a breaker or a lamp for a beacon; to change ratings \
                          use set_property instead.",
            schema: json!({"type": "object", "properties": {
                "device": device.clone(), "symbol": {"type": "string"}},
                "required": ["device", "symbol"]}),
        },
        EditAction {
            name: "remove_and_heal",
            description: "Deletes an in-line two-pin device and joins the wire across the gap \
                          (the upstream wire number is kept). Use it instead of remove_device \
                          when the circuit must stay connected; remove_device leaves the open \
                          ends.",
            schema: json!({"type": "object", "properties": {"device": device.clone()},
                "required": ["device"]}),
        },
        EditAction {
            name: "add_cabinet",
            description: "Creates an enclosure (cabinet) with a tag such as +CAB1 and, with \
                          width and height, its mounting plate. Devices belong to it by the \
                          location in their tag.",
            schema: json!({"type": "object", "properties": {
                "tag": {"type": "string", "description": "location tag, e.g. +CAB1"},
                "description": {"type": "string"},
                "width": {"type": "number"}, "height": {"type": "number"},
                "margin": {"type": "number"}}, "required": ["tag"]}),
        },
        EditAction {
            name: "set_cabinet_plate",
            description: "Sets the mounting plate of an enclosure (cabinet) in millimetres. \
                          Needed before rails and devices can be placed. See section cabinet.",
            schema: json!({"type": "object", "properties": {
                "enclosure": enclosure.clone(), "width": {"type": "number"},
                "height": {"type": "number"}, "margin": {"type": "number", "description": "free border, default 10"}},
                "required": ["width", "height"]}),
        },
        EditAction {
            name: "add_cabinet_rail",
            description: "Adds a DIN rail on the plate: x, y is its start in mm from the plate's \
                          top left, running right for length, or down when vertical.",
            schema: json!({"type": "object", "properties": {
                "enclosure": enclosure.clone(), "x": {"type": "number"}, "y": {"type": "number"},
                "length": {"type": "number"}, "vertical": {"type": "boolean"}},
                "required": ["x", "y", "length"]}),
        },
        EditAction {
            name: "place_in_cabinet",
            description: "Places a device on the plate with its top left at x, y mm (or moves it \
                          there). It snaps onto a DIN rail whose line runs through its centre. \
                          Read section cabinet first; check layout_problems afterwards.",
            schema: json!({"type": "object", "properties": {
                "enclosure": enclosure.clone(), "device": device,
                "x": {"type": "number"}, "y": {"type": "number"}, "rotated": {"type": "boolean"},
                "surface": {"type": "string", "description":
                    "plate (default), door, left, right, roof or floor; x, y are then on that surface"}},
                "required": ["device", "x", "y"]}),
        },
        EditAction {
            name: "add_cabinet_duct",
            description: "Adds a wiring duct on the plate (centre line starts at x, y, runs right \
                          for length, or down when vertical). class keeps power and signal \
                          wiring apart: power, signal or mixed. Ducts matter for wire lengths, \
                          fill and the heat picture.",
            schema: json!({"type": "object", "properties": {
                "enclosure": enclosure.clone(), "x": {"type": "number"}, "y": {"type": "number"},
                "length": {"type": "number"}, "width": {"type": "number", "description": "default 40"},
                "height": {"type": "number", "description": "default 60"},
                "vertical": {"type": "boolean"}, "class": {"type": "string"}},
                "required": ["x", "y", "length"]}),
        },
        EditAction {
            name: "set_cabinet_interior",
            description: "Sets the interior of an enclosure in mm (what the 3D view draws and \
                          the door and heat checks use): width, height, depth (needed the first \
                          time), plate_setback, door_hinge left/right/none, door_angle, \
                          door_inner (depth of door-mounted parts), front_clearance and \
                          hinge_side_clearance (free room outside).",
            schema: json!({"type": "object", "properties": {
                "enclosure": enclosure.clone(), "width": {"type": "number"}, "height": {"type": "number"},
                "depth": {"type": "number"}, "plate_setback": {"type": "number"},
                "door_hinge": {"type": "string"}, "door_angle": {"type": "number"},
                "door_inner": {"type": "number"}, "front_clearance": {"type": "number"},
                "hinge_side_clearance": {"type": "number"}}}),
        },
        EditAction {
            name: "run_autopilot",
            description: "Fills in what Autopilot proposes (wire sizes and colours from the \
                          calculations, wire numbers, cable types, cabinet entry points). Read \
                          autopilot_plan first. Assumed rows are skipped unless \
                          include_assumed is true; kinds narrows it to Size, Colour, Number, \
                          Cable or \"Entry point\". Sizes from planning tables are planning \
                          values, not a verified cable selection.",
            schema: json!({"type": "object", "properties": {
                "include_assumed": {"type": "boolean"},
                "kinds": {"type": "array", "items": {"type": "string"}}}}),
        },
        EditAction {
            name: "turn_in_cabinet",
            description: "Turns a placed device by 90 degrees.",
            schema: json!({"type": "object", "properties": {"device": device}, "required": ["device"]}),
        },
        EditAction {
            name: "unplace_from_cabinet",
            description: "Takes a device off the plate (the device itself stays in the project).",
            schema: json!({"type": "object", "properties": {"device": device}, "required": ["device"]}),
        },
        EditAction {
            name: "build_cabinet",
            description: "Lays out the cabinet for you: say which enclosure and KoperCAD does the \
                          geometry with the same engines as the Cabinet workspace. It makes the \
                          enclosure if there is none, picks the smallest standard plate that holds \
                          every device with spare room (or uses width and height if you give \
                          them), places every device of the schematic on DIN rails by the rules \
                          (power on top, heavy and hot parts at the bottom, hot parts away from \
                          heat-sensitive ones), adds wiring ducts between the rows, sends pilot \
                          devices to the door when it has one, and routes the wires. Use this \
                          instead of place_in_cabinet with coordinates. Assign parts first \
                          (search_catalog, assign_catalog_part): a device without a part has a \
                          guessed size (find parts, then build_cabinet again with rebuild true). Then call view_cabinet and fix what it lists.",
            schema: json!({"type": "object", "properties": {
                "enclosure": enclosure,
                "width": {"type": "number", "description": "plate width in mm; leave out to let KoperCAD pick"},
                "height": {"type": "number", "description": "plate height in mm; leave out to let KoperCAD pick"},
                "margin": {"type": "number"},
                "keep_plate": {"type": "boolean", "description": "do not change an existing plate"},
                "rebuild": {"type": "boolean", "description": "take every device off the plate first and place them all again (untangles a heap)"},
                "assign_parts": {"type": "boolean", "description": "default true: give devices without a part the catalog part when the match is clear, so sizes are real"},
                "reserve": {"type": "boolean", "description": "default true: leave about a quarter of the plate free"}}}),
        },
        EditAction {
            name: "place_all_in_cabinet",
            description: "Places every device that is not on the plate yet, on new rails below \
                          what is there (the Cabinet's Place all). Assign parts first: a device without a part has a \
                          guessed size. Devices without room are named in the answer.",
            schema: json!({"type": "object", "properties": {"enclosure": enclosure}}),
        },
        EditAction {
            name: "set_cabinet_entries",
            description: "Adds, changes or removes cable entries (glands and holes where cables \
                          leave the enclosure) like the Cabinet's Entries tab. Each entry has a \
                          name, a wall (bottom, top, left, right, roof, floor), x and y in plate \
                          mm (on the plate edge of that wall) and a size: a gland such as M25 or \
                          PG21 (typical clamping ranges, see the cabinet section's entries) or \
                          \"hole 22\". Optional emc_gland (360 degree shield contact), part \
                          (order number) and cables (cable tags the designer assigns). Items \
                          with an existing name change only the fields you give.",
            schema: json!({"type": "object", "properties": {
                "enclosure": enclosure,
                "entries": {"type": "array", "items": {"type": "object", "properties": {
                    "name": {"type": "string"}, "wall": {"type": "string"},
                    "x": {"type": "number"}, "y": {"type": "number"},
                    "size": {"type": "string"}, "emc_gland": {"type": "boolean"},
                    "depth": {"type": "number"},
                    "part": {"type": "string"},
                    "cables": {"type": "array", "items": {"type": "string"}}},
                    "required": ["name"]}},
                "remove": {"type": "array", "items": {"type": "string"}}}}),
        },
        EditAction {
            name: "assign_cable_entries",
            description: "Writes the proposed entry of every cable that leaves the enclosure into \
                          the entries (the Entries tab's Assign cables). The proposal prefers the \
                          wall the cable goes toward, a gland whose range holds the cable, an EMC \
                          gland for a shielded cable and keeps power and signal cables apart. \
                          add_entries true first adds one gland per cable that has none, along \
                          the bottom edge (Propose entries). Cable diameters from the cores are \
                          estimates; say so.",
            schema: json!({"type": "object", "properties": {
                "enclosure": enclosure,
                "add_entries": {"type": "boolean"}}}),
        },
        EditAction {
            name: "assign_catalog_part",
            description: "Assigns a part from the part catalog (search_catalog) to a device and \
                          copies it into the project with its size and data. Copy manufacturer \
                          and order number exactly from search_catalog; add=true keeps the \
                          device's other parts (an auxiliary contact block).",
            schema: json!({"type": "object", "properties": {
                "device": device, "manufacturer": {"type": "string"},
                "order_number": {"type": "string"}, "add": {"type": "boolean"}},
                "required": ["device", "order_number"]}),
        },
    ]
}

fn add_page(tx: &mut Tx<'_>, args: &Value) -> Result<String, String> {
    let name = need(args, "name")?;
    if tx.project().pages().any(|p| p.name == name) {
        return Err(format!("a page {name} already exists"));
    }
    let title = text_of(&args["title"]).unwrap_or_default();
    tx.execute(novo_core::Command::AddPage {
        name: name.clone(),
        title: title.clone(),
        kind: Default::default(),
        format: Default::default(),
        structure: Default::default(),
    })
    .map_err(|e| e.to_string())?;
    Ok(if title.is_empty() {
        format!("Add page {name}")
    } else {
        format!("Add page {name} ({title})")
    })
}

fn set_page(tx: &mut Tx<'_>, args: &Value) -> Result<String, String> {
    let page = resolve::page_arg(tx.project(), args)?;
    let old = tx
        .project()
        .page(page)
        .map(|p| p.name.clone())
        .unwrap_or_default();
    let mut said = Vec::new();
    if let Some(name) = text_of(&args["name"]) {
        if tx.project().pages().any(|p| p.name == name && p.id != page) {
            return Err(format!("a page {name} already exists"));
        }
        tx.execute(novo_core::Command::RenamePage {
            page,
            name: name.clone(),
        })
        .map_err(|e| e.to_string())?;
        said.push(format!("name {name}"));
    }
    if let Some(title) = args["title"].as_str() {
        tx.update::<novo_core::Page>(page, |p| p.title = title.trim().to_string())
            .map_err(|e| e.to_string())?;
        said.push(format!("title {:?}", title.trim()));
    }
    if said.is_empty() {
        return Err("give a name and/or a title".into());
    }
    Ok(format!("Page {old}: set {}", said.join(", ")))
}

fn origin(project: &Project, page: novo_core::PageId, args: &Value) -> Result<Point, String> {
    match (num(args, "x")?, num(args, "y")?) {
        (Some(x), Some(y)) => Ok(Point::new(x, y)),
        (None, None) => Ok(novo_workflow::macro_place::free_origin(project, page, 30.0)),
        _ => Err("give both x and y, or neither".into()),
    }
}

fn place_macro(tx: &mut Tx<'_>, env: &Env<'_>, args: &Value) -> Result<String, String> {
    let wanted = need(args, "macro")?;
    let file = env
        .macros
        .iter()
        .find(|m| m.name.eq_ignore_ascii_case(&wanted))
        .ok_or_else(|| {
            let names: Vec<&str> = env.macros.iter().map(|m| m.name.as_str()).collect();
            format!("there is no macro {wanted:?}. Macros: {names:?}")
        })?;
    let page = resolve::page_arg(tx.project(), args)?;
    let at = match (num(args, "x")?, num(args, "y")?) {
        (None, None) => {
            let b = novo_workflow::macro_place::definition_bounds(&file.definition);
            tx.project()
                .page(page)
                .map(|p| super::layout::macro_origin(tx.project(), env.library, p, b.min, b.size))
                .map(Ok)
                .unwrap_or_else(|| origin(tx.project(), page, args))?
        }
        _ => origin(tx.project(), page, args)?,
    };
    let mut options = novo_workflow::macro_place::PlaceOptions {
        parts: file
            .extra
            .get("parts")
            .map(novo_workflow::macro_place::parts_from_json)
            .unwrap_or_default(),
        values: file
            .definition
            .parameters
            .iter()
            .map(|p| (p.name.clone(), p.default.clone()))
            .collect(),
        wire_numbers: novo_workflow::macro_place::WireNumbers::Auto,
        grid: None,
    };
    if let Some(given) = args["parameters"].as_object() {
        for (k, v) in given {
            if !file.definition.parameters.iter().any(|p| &p.name == k) {
                let names: Vec<&str> = file
                    .definition
                    .parameters
                    .iter()
                    .map(|p| p.name.as_str())
                    .collect();
                return Err(format!(
                    "macro {wanted:?} has no parameter {k:?}. Parameters: {names:?}"
                ));
            }
            let value = to_model_value(v)
                .ok_or_else(|| format!("parameter {k} must be text, a number or true/false"))?;
            options.values.retain(|(n, _)| n != k);
            options.values.push((k.clone(), value));
        }
    }
    let before: std::collections::BTreeSet<u64> =
        tx.project().symbols().map(|s| s.id.raw()).collect();
    let placed =
        novo_workflow::macro_place::place_macro(tx, file.definition.clone(), page, at, &options)
            .map_err(|e| e.to_string())?;
    let mut tags: Vec<String> = placed.report.tags.iter().map(ToString::to_string).collect();
    tags.sort();
    let pname = tx
        .project()
        .page(page)
        .map(|p| p.name.clone())
        .unwrap_or_default();
    let open = open_pins_since(tx.project(), &before);
    let mut s = format!(
        "Place macro {} on page {pname}: devices {}",
        file.name,
        tags.join(", ")
    );
    if !open.is_empty() {
        s.push_str(&format!(
            ". Pins left open for you to connect: {}",
            open.join(", ")
        ));
    }
    Ok(s)
}

/// Pins on the symbols that were not there before that have no wire:
/// `-K1:A2` for a device, `{"symbol_id":57,"pin":"1"}` for a terminal or a
/// symbol without a device.
fn open_pins_since(project: &Project, before: &std::collections::BTreeSet<u64>) -> Vec<String> {
    let mut out = Vec::new();
    for s in project.symbols().filter(|s| !before.contains(&s.id.raw())) {
        for (i, p) in s.pins.iter().enumerate() {
            if p.optional
                || project
                    .wires_at(novo_core::Endpoint::pin(s.id, i as u16))
                    .next()
                    .is_some()
            {
                continue;
            }
            out.push(match s.device().and_then(|d| project.device(d)) {
                Some(d) => format!("{}:{}", d.tag, p.name),
                None => format!(
                    "{} pin {} (symbol {})",
                    super::resolve::friendly_symbol(&s.symbol.0),
                    p.name,
                    s.id.raw()
                ),
            });
        }
    }
    out
}

fn to_model_value(v: &Value) -> Option<ModelValue> {
    Some(match v {
        Value::String(s) => ModelValue::Text(s.clone()),
        Value::Bool(b) => ModelValue::Bool(*b),
        Value::Number(n) => match n.as_i64() {
            Some(i) => ModelValue::Int(i),
            None => ModelValue::Float(n.as_f64()?),
        },
        _ => return None,
    })
}

fn potential_kind(name: &str) -> PotentialKind {
    match name.to_ascii_uppercase().as_str() {
        "N" => PotentialKind::Neutral,
        "PE" => PotentialKind::ProtectiveEarth,
        "PEN" => PotentialKind::Pen,
        "L+" | "24V" | "+24V" => PotentialKind::DcPositive,
        "L-" | "M" | "0V" => PotentialKind::DcNegative,
        n if n.starts_with('L') => PotentialKind::Line,
        _ => PotentialKind::Signal,
    }
}

fn place_symbol(tx: &mut Tx<'_>, env: &Env<'_>, args: &Value) -> Result<String, String> {
    let wanted = need(args, "symbol")?;
    let symbol = env
        .library
        .get(&wanted)
        .or_else(|| env.library.by_alias(&wanted))
        .ok_or_else(|| format!("there is no symbol {wanted:?}; use list_symbols to search"))?;
    let page = resolve::page_arg(tx.project(), args)?;
    let rotation_arg = args["rotation"].as_u64().unwrap_or(0);
    let at = match (num(args, "x")?, num(args, "y")?) {
        (None, None) => {
            let rot = match rotation_arg {
                90 => Rotation::R90,
                180 => Rotation::R180,
                270 => Rotation::R270,
                _ => Rotation::R0,
            };
            tx.project()
                .page(page)
                .and_then(|p| {
                    super::layout::free_slot(tx.project(), env.library, p, &symbol.id, rot)
                })
                .map(Ok)
                .unwrap_or_else(|| origin(tx.project(), page, args))?
        }
        _ => origin(tx.project(), page, args)?,
    };
    let rotation = match args["rotation"].as_u64().unwrap_or(0) {
        0 => Rotation::R0,
        90 => Rotation::R90,
        180 => Rotation::R180,
        270 => Rotation::R270,
        other => return Err(format!("rotation must be 0, 90, 180 or 270, not {other}")),
    };
    let mut options = PlaceOptions::new();
    if let Some(parent) = text_of(&args["parent"]) {
        options.parent =
            Some(DeviceTag::parse(&parent).map_err(|e| format!("parent {parent:?}: {e}"))?);
    }
    if let Some(name) = text_of(&args["potential"]) {
        let (id, _) = tx
            .ensure_potential(novo_core::PotentialSpec::new(
                &name,
                potential_kind(&name),
                None,
            ))
            .map_err(|e| e.to_string())?;
        options.potential = Some(id);
    }
    let placement = Placement {
        origin: at,
        rotation,
        mirrored: false,
    };
    let id = edit::place(tx, page, symbol, placement, &options).map_err(|e| e.to_string())?;
    let project = tx.project();
    let s = project.symbol(id).ok_or("the symbol was not placed")?;
    let who = s
        .device()
        .and_then(|d| project.device(d))
        .map(|d| d.tag.to_string())
        .unwrap_or_else(|| "no device".into());
    let pins: Vec<String> = (0..s.pins.len() as u16)
        .filter_map(|i| {
            let p = s.pin_position(i)?;
            Some(format!(
                "{} at ({:.0}, {:.0})",
                s.pins[usize::from(i)].name,
                p.x,
                p.y
            ))
        })
        .collect();
    let r = super::layout::symbol_rect(env.library, s);
    let pname = project
        .page(page)
        .map(|p| p.name.clone())
        .unwrap_or_default();
    Ok(format!(
        "Place {} as {who} on page {pname} at ({:.0}, {:.0}) mm; covers x {:.0} to {:.0}, y {:.0} to {:.0} mm; pins {}",
        symbol.name,
        at.x,
        at.y,
        r.min_x,
        r.max_x,
        r.min_y,
        r.max_y,
        pins.join(", ")
    ))
}

fn via_points(args: &Value) -> Result<Option<Vec<Point>>, String> {
    let Some(list) = args["via"].as_array() else {
        return Ok(None);
    };
    list.iter()
        .map(|p| {
            let xy = p.as_array().filter(|a| a.len() == 2);
            match xy.and_then(|a| Some((a[0].as_f64()?, a[1].as_f64()?))) {
                Some((x, y)) if x.abs() < 100_000.0 && y.abs() < 100_000.0 => Ok(Point::new(x, y)),
                _ => Err("via must be a list of [x, y] points in millimetres".to_string()),
            }
        })
        .collect::<Result<Vec<_>, _>>()
        .map(Some)
}

fn connect(tx: &mut Tx<'_>, env: &Env<'_>, args: &Value) -> Result<String, String> {
    let from = resolve::pin(tx.project(), &args["from"])?;
    let to = resolve::pin(tx.project(), &args["to"])?;
    if !args["terminal"].is_null() && args["terminal"] != json!(false) {
        return super::field::connect_via_terminal(tx, env, from, to, args);
    }
    if from.page != to.page {
        return super::link::connect_across(tx, env, from, to, args);
    }
    if from.end == to.end {
        return Err("a wire needs two different pins".into());
    }
    let (start, end) = (
        Target::Endpoint(from.end, from.at),
        Target::Endpoint(to.end, to.at),
    );
    // The straight orthogonal route first; if another wire is in the way, a
    // channel just outside the drawing. A route the person gave is the only one tried.
    let mut candidates: Vec<(Vec<Point>, Option<f64>)> = Vec::new();
    match via_points(args)? {
        Some(v) => candidates.push((v, None)),
        None => {
            candidates.push((Vec::new(), None));
            // Parallel runs (the three phases between neighbouring breakers) each get
            // their own lane just above or below the pins, before going round the drawing.
            for d in [5.0, 8.0, 11.0, 14.0, 17.0, 20.0, 24.0] {
                let up = from.at.y.min(to.at.y) - d;
                let down = from.at.y.max(to.at.y) + d;
                for y in [up, down] {
                    candidates.push((vec![Point::new(from.at.x, y), Point::new(to.at.x, y)], None));
                }
            }
            let right = novo_workflow::macro_place::free_origin(tx.project(), from.page, 0.0).x;
            for k in 1..=4 {
                let x = right + 10.0 * f64::from(k);
                candidates.push((
                    vec![Point::new(x, from.at.y), Point::new(x, to.at.y)],
                    Some(x),
                ));
            }
        }
    }
    let mut routed = None;
    for (corners, channel) in candidates {
        if edit::check_draw(tx.project(), from.page, start, &corners, end).is_ok() {
            routed = Some((corners, channel));
            break;
        }
    }
    let Some((corners, channel)) = routed else {
        // No route of our own and the person gave none: continue the wire with two
        // interruption points of one name instead of failing (same as between pages).
        if args["via"].is_null() {
            return super::link::connect_across(tx, env, from, to, args).map(|said| {
                format!("{said} (no clean route on the page, so the wire is continued by name)")
            });
        }
        return Err(
            "no clean route: every route tried would run along another wire. Give via \
                    points ([[x, y], ...] in mm) that go through free space, or move one of the \
                    devices first"
                .into(),
        );
    };
    edit::draw_wire(tx, from.page, start, &corners, end).map_err(|e| e.to_string())?;
    let name = |v: &Value| match v {
        Value::String(s) => s.clone(),
        other => format!("{} pin {}", other["device"], other["pin"]),
    };
    let how = match channel {
        Some(x) => format!(" (routed around the drawing at x = {x:.0} mm)"),
        None if !corners.is_empty() => " (via your points)".to_string(),
        None => String::new(),
    };
    Ok(format!(
        "Wire {} to {}{how}",
        name(&args["from"]),
        name(&args["to"])
    ))
}

fn set_property(tx: &mut Tx<'_>, args: &Value) -> Result<String, String> {
    let device = resolve::device_arg(tx.project(), args)?;
    let tag = tx
        .project()
        .device(device)
        .map(|d| d.tag.to_string())
        .unwrap_or_default();
    let key = need(args, "key")?;
    if key.chars().count() > 60 {
        return Err("key is longer than 60 characters".into());
    }
    if let Value::String(s) = &args["value"]
        && s.chars().count() > 500
    {
        return Err("value is longer than 500 characters".into());
    }
    let value =
        to_model_value(&args["value"]).ok_or("value must be text, a number or true/false")?;
    let shown = match &args["value"] {
        Value::String(s) => format!("{s:?}"),
        other => other.to_string(),
    };
    tx.set_property(AnyId::Device(device), key.clone(), Some(value))
        .map_err(|e| e.to_string())?;
    Ok(format!("Set {key} of {tag} to {shown}"))
}

fn rename_device(tx: &mut Tx<'_>, args: &Value) -> Result<String, String> {
    let device = resolve::device_arg(tx.project(), args)?;
    let old = tx
        .project()
        .device(device)
        .map(|d| d.tag.to_string())
        .unwrap_or_default();
    let tag = need(args, "tag")?;
    let parsed = DeviceTag::parse(&tag).map_err(|e| format!("tag {tag:?}: {e}"))?;
    if let Some(why) = novo_editor::naming::tag_conflict(tx.project(), device, &parsed) {
        return Err(why);
    }
    edit::rename(tx, device, parsed).map_err(|e| e.to_string())?;
    Ok(format!("Rename device {old} to {tag}"))
}

fn assign_part(tx: &mut Tx<'_>, args: &Value) -> Result<String, String> {
    let device = resolve::device_arg(tx.project(), args)?;
    let tag = tx
        .project()
        .device(device)
        .map(|d| d.tag.to_string())
        .unwrap_or_default();
    let part = resolve::part_arg(tx.project(), args)?;
    let name = tx
        .project()
        .part(part)
        .map(|p| {
            format!("{} {}", p.manufacturer, p.order_number)
                .trim()
                .to_string()
        })
        .unwrap_or_default();
    tx.assign_part(device, part).map_err(|e| e.to_string())?;
    Ok(format!("Assign part {name} to {tag}"))
}

fn set_wire_number(tx: &mut Tx<'_>, args: &Value) -> Result<String, String> {
    let wire = if let Some(id) = args["wire_id"].as_u64() {
        tx.project()
            .wire(id.into())
            .map(|w| w.id)
            .ok_or_else(|| format!("there is no wire with id {id} (see section wires)"))?
    } else {
        let at = resolve::pin(tx.project(), &args["pin"])?;
        let wires: Vec<_> = tx.project().wires_at(at.end).collect();
        match wires.as_slice() {
            [one] => *one,
            [] => return Err("there is no wire on that pin yet; connect it first".into()),
            _ => {
                return Err(
                    "several wires leave that pin; number the net at a pin with one wire".into(),
                );
            }
        }
    };
    let number = match &args["number"] {
        Value::String(s) => s.trim().to_string(),
        Value::Number(n) => n.to_string(),
        _ => return Err("number must be text; use an empty text to clear it".into()),
    };
    if number.chars().count() > 40 {
        return Err("number is longer than 40 characters".into());
    }
    if number.chars().any(char::is_control) {
        return Err("number must not contain control characters or line breaks".into());
    }
    let name = tx
        .project()
        .wire(wire)
        .map(|w| resolve::wire_description(tx.project(), w))
        .unwrap_or_default();
    novo_numbering::set_number(tx, wire, &number).map_err(|e| e.to_string())?;
    Ok(if number.is_empty() {
        format!("Clear the number of {name} and its net")
    } else {
        format!(
            "Number {name} and its net {number}. The number is fixed: numbering runs leave it alone"
        )
    })
}

fn number_wires(tx: &mut Tx<'_>) -> Result<String, String> {
    let n = novo_numbering::number_new_wires(tx).map_err(|e| e.to_string())?;
    Ok(format!(
        "Number the {} that had no number",
        plural(n, "wire")
    ))
}

fn device_symbols(project: &Project, device: novo_core::DeviceId) -> Vec<AnyId> {
    project
        .symbols_of_device(device)
        .into_iter()
        .map(|s| AnyId::Symbol(s.id))
        .collect()
}

fn remove_device(tx: &mut Tx<'_>, args: &Value) -> Result<String, String> {
    let device = resolve::device_arg(tx.project(), args)?;
    let tag = tx
        .project()
        .device(device)
        .map(|d| d.tag.to_string())
        .unwrap_or_default();
    let symbols = device_symbols(tx.project(), device);
    let wires_before = tx.project().wires().count();
    if symbols.is_empty() {
        tx.remove(AnyId::Device(device))
            .map_err(|e| e.to_string())?;
    } else {
        edit::delete(tx, &symbols).map_err(|e| e.to_string())?;
    }
    let gone = wires_before.saturating_sub(tx.project().wires().count());
    Ok(format!(
        "Delete device {tag} with {} and {}",
        plural(symbols.len(), "symbol"),
        plural(gone, "wire")
    ))
}

fn remove_wire(tx: &mut Tx<'_>, args: &Value) -> Result<String, String> {
    let wire = if let Some(id) = args["wire_id"].as_u64() {
        tx.project()
            .wire(id.into())
            .map(|w| w.id)
            .ok_or_else(|| format!("there is no wire with id {id} (see section wires)"))?
    } else {
        let from = resolve::pin(tx.project(), &args["from"])?;
        let at: Vec<_> = tx.project().wires_at(from.end).collect();
        if args["to"].is_null() {
            match at.as_slice() {
                [one] => *one,
                [] => return Err("there is no wire on that pin".into()),
                _ => return Err("several wires leave that pin; also give to".into()),
            }
        } else {
            let to = resolve::pin(tx.project(), &args["to"])?;
            *at.iter()
                .find(|id| {
                    tx.project()
                        .wire(**id)
                        .is_some_and(|w| w.from == to.end || w.to == to.end)
                })
                .ok_or("there is no wire between those two pins")?
        }
    };
    let name = tx
        .project()
        .wire(wire)
        .map(|w| resolve::wire_description(tx.project(), w))
        .unwrap_or_default();
    tx.remove(AnyId::Wire(wire)).map_err(|e| e.to_string())?;
    Ok(format!("Remove {name}"))
}

fn move_device(tx: &mut Tx<'_>, args: &Value) -> Result<String, String> {
    let device = resolve::device_arg(tx.project(), args)?;
    let tag = tx
        .project()
        .device(device)
        .map(|d| d.tag.to_string())
        .unwrap_or_default();
    let (dx, dy) = (
        num(args, "dx")?.ok_or("dx is missing")?,
        num(args, "dy")?.ok_or("dy is missing")?,
    );
    let symbols = device_symbols(tx.project(), device);
    if symbols.is_empty() {
        return Err(format!("{tag} is not drawn on any page"));
    }
    edit::transform(tx, &symbols, Transform::Move(Point::new(dx, dy)))
        .map_err(|e| e.to_string())?;
    Ok(format!("Move {tag} by ({dx:.0}, {dy:.0}) mm"))
}

fn opposite(d: novo_core::Direction) -> novo_core::Direction {
    use novo_core::Direction::*;
    match d {
        Up => Down,
        Down => Up,
        Left => Right,
        Right => Left,
    }
}

fn terminate_pin(tx: &mut Tx<'_>, env: &Env<'_>, args: &Value) -> Result<String, String> {
    let pin = resolve::pin(tx.project(), &args["pin"])?;
    if tx.project().wires_at(pin.end).next().is_some() {
        return Err("that pin already has a wire".into());
    }
    let leaves = novo_editor::geometry::endpoint_direction(tx.project(), pin.end)
        .ok_or("that pin has no wire direction")?;
    let distance = num(args, "distance")?.unwrap_or(25.0).clamp(10.0, 200.0);
    let v = leaves.vector();
    let snap = |x: f64| (x / 2.5).round() * 2.5;
    let spot = Point::new(
        snap(pin.at.x + v.x * distance),
        snap(pin.at.y + v.y * distance),
    );
    let potential = text_of(&args["potential"]);
    let key = match potential.as_deref().map(str::to_ascii_uppercase).as_deref() {
        Some("PE") => "iec/terminals/terminal_pe_end",
        Some("N") => "iec/terminals/terminal_n_end",
        _ => "iec/terminals/terminal_end",
    };
    let symbol = env
        .library
        .get(key)
        .ok_or_else(|| format!("symbol {key} is missing"))?;
    let mut options = PlaceOptions::new();
    options.auto_connect = false;
    let id = edit::place(tx, pin.page, symbol, Placement::at(spot), &options)
        .map_err(|e| e.to_string())?;
    for _ in 0..4 {
        let faces = tx.project().symbol(id).and_then(|s| s.pin_direction(0));
        if faces == Some(opposite(leaves)) {
            break;
        }
        edit::transform(tx, &[AnyId::Symbol(id)], Transform::Rotate(spot))
            .map_err(|e| e.to_string())?;
    }
    let end = novo_core::Endpoint::pin(id, 0);
    let to = tx
        .project()
        .endpoint_position(end)
        .ok_or("the terminal has no position")?;
    edit::draw_wire(
        tx,
        pin.page,
        Target::Endpoint(pin.end, pin.at),
        &[],
        Target::Endpoint(end, to),
    )
    .map_err(|e| e.to_string())?;
    let mut said = String::new();
    if let Some(name) = &potential {
        let (pot, _) = tx
            .ensure_potential(novo_core::PotentialSpec::new(
                name,
                potential_kind(name),
                None,
            ))
            .map_err(|e| e.to_string())?;
        let terminals = match tx.project().symbol(id).map(|s| s.role.clone()) {
            Some(novo_core::SymbolRole::Terminal { terminals }) => terminals,
            _ => Vec::new(),
        };
        for t in terminals {
            tx.set_terminal_feed(t, Some(pot))
                .map_err(|e| e.to_string())?;
        }
        said = format!(" feeding {name}");
    }
    let project = tx.project();
    let label = project
        .symbol(id)
        .and_then(|s| match &s.role {
            novo_core::SymbolRole::Terminal { terminals } => terminals.first().copied(),
            _ => None,
        })
        .and_then(|t| project.terminal_designation(t))
        .unwrap_or_else(|| "a terminal".into());
    let from = match &args["pin"] {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    };
    Ok(format!("Terminate {from} on terminal {label}{said}"))
}

fn describe_device(tx: &mut Tx<'_>, args: &Value) -> Result<String, String> {
    let device = resolve::device_arg(tx.project(), args)?;
    let tag = tx
        .project()
        .device(device)
        .map(|d| d.tag.to_string())
        .unwrap_or_default();
    let text = args["text"]
        .as_str()
        .ok_or("text is missing")?
        .trim()
        .to_string();
    if text.chars().count() > 200 || text.chars().any(char::is_control) {
        return Err("text is longer than 200 characters or has control characters".into());
    }
    tx.update::<novo_core::Device>(device, |d| d.description = text.clone())
        .map_err(|e| e.to_string())?;
    Ok(format!("Describe {tag} as {text:?}"))
}

fn select_standards(tx: &mut Tx<'_>, args: &Value) -> Result<String, String> {
    let ids = args["ids"].as_array().ok_or("ids must be a list")?;
    let mut sets = Vec::new();
    for id in ids {
        let id = id.as_str().unwrap_or_default();
        sets.push(
            novo_checks::standards::StandardSet::parse(id).ok_or_else(|| {
                format!("unknown standard {id:?}; use iec60204, nfpa79 or ul508a")
            })?,
        );
    }
    novo_checks::standards::select(tx, &sets).map_err(|e| e.to_string())?;
    Ok(if sets.is_empty() {
        "Turn the standards report off".to_string()
    } else {
        format!(
            "Check the project against {}",
            sets.iter()
                .map(|s| s.short())
                .collect::<Vec<_>>()
                .join(", ")
        )
    })
}

fn rename_page(tx: &mut Tx<'_>, args: &Value) -> Result<String, String> {
    let page = resolve::page_arg(tx.project(), args)?;
    let old = tx
        .project()
        .page(page)
        .map(|p| p.name.clone())
        .unwrap_or_default();
    let name = need(args, "name")?;
    if tx.project().pages().any(|p| p.name == name && p.id != page) {
        return Err(format!("a page {name} already exists"));
    }
    tx.execute(novo_core::Command::RenamePage {
        page,
        name: name.clone(),
    })
    .map_err(|e| e.to_string())?;
    Ok(format!("Rename page {old} to {name}"))
}

fn add_device(tx: &mut Tx<'_>, args: &Value) -> Result<String, String> {
    let tag = need(args, "tag")?;
    let parsed = DeviceTag::parse(&tag).map_err(|e| format!("tag {tag:?}: {e}"))?;
    if tx.project().devices().any(|d| d.tag.to_string() == tag) {
        return Err(format!("a device {tag} already exists"));
    }
    let description = args["description"].as_str().unwrap_or_default().to_string();
    tx.add_device(parsed, description.clone())
        .map_err(|e| e.to_string())?;
    Ok(if description.is_empty() {
        format!("Add device {tag}")
    } else {
        format!("Add device {tag} ({description})")
    })
}

/// What a step would replace, for the card only. Computed from the draft
/// before the step runs and never sent back to the model: old values and part
/// names can be above the agreed scope.
pub fn note_before(project: &Project, action: &str, args: &Value) -> Option<String> {
    if action == "set_wire_number" {
        let wire = args["wire_id"].as_u64().map(|id| id.into()).or_else(|| {
            let at = resolve::pin(project, &args["pin"]).ok()?;
            let mut wires = project.wires_at(at.end);
            let first = wires.next()?;
            wires.next().is_none().then_some(first)
        })?;
        let wire = project.wire(wire)?;
        let name = resolve::wire_description(project, wire);
        return Some(match &wire.number {
            Some(old) => format!("Replaces the current number of {name}: {old}"),
            None => {
                let mut c = name.chars();
                let cap: String = c
                    .next()
                    .map(|f| f.to_uppercase().chain(c).collect())
                    .unwrap_or_default();
                format!("{cap} has no number yet.")
            }
        });
    }
    let device_id = resolve::device_arg(project, args).ok()?;
    let device = project.device(device_id)?;
    match action {
        "remove_device" | "remove_and_heal" | "replace_device" | "rename_device" => {
            let own: Vec<_> = project
                .symbols()
                .filter(|s| s.device() == Some(device_id))
                .map(|s| s.id)
                .collect();
            let first = own.first().copied();
            let own: Vec<_> = first.into_iter().collect();
            let note = super::xrefs::also_drawn_note(project, device_id, &own);
            if action == "rename_device" {
                note.map(|n| {
                    n.replace(
                        "Removing the device takes those with it.",
                        "They follow the new tag.",
                    )
                })
            } else if action == "replace_device" {
                note.map(|n| {
                    n.replace(
                        "Removing the device takes those with it.",
                        "Check they still fit the new part.",
                    )
                })
            } else {
                note
            }
        }
        "set_property" => {
            let key = args["key"].as_str()?.trim();
            Some(match device.properties.get(key) {
                Some(old) => format!("Replaces the current value: {old}"),
                None => "There is no value yet.".into(),
            })
        }
        "assign_part" if !device.parts.is_empty() => Some(format!(
            "This device already has {} assigned.",
            plural(device.parts.len(), "part")
        )),
        "describe_device" if !device.description.is_empty() => Some(format!(
            "Replaces the current description: {:?}",
            device.description
        )),
        _ => None,
    }
}

fn plural(n: usize, word: &str) -> String {
    if n == 1 {
        format!("1 {word}")
    } else {
        format!("{n} {word}s")
    }
}
