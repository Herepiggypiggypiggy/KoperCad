//! IEC 60204-1 rules. The logic is shared (see `shared`); this file fixes the
//! rule ids, limits and colour scheme of the standard.

use super::rules::*;
use super::shared::{self, Scheme};
use super::{Env, Sink, StandardSet, keys};

pub(super) fn run(e: &Env<'_>, s: &mut Sink) {
    let set = StandardSet::Iec60204;
    if !e.on(set) {
        return;
    }
    shared::supply_disconnect(e, s, set, IEC_SUPPLY_DISCONNECT, IEC_DISCONNECT_LOCKABLE);
    shared::earth_connection(e, s, IEC_PE_CONNECTION);
    shared::pe_size_metric(e, s, IEC_PE_SIZE);
    shared::supply_terminal_marking(e, s, IEC_SUPPLY_MARKING);
    shared::pe_terminal_marking(e, s, IEC_PE_MARKING);
    shared::pe_terminal_present(e, s, IEC_PE_PRESENT);
    shared::min_section(e, s, set, IEC_MIN_SECTION);
    shared::voltage_drop(e, s, set, IEC_VOLTAGE_DROP);
    shared::ampacity_rule(e, s, set, IEC_CONDUCTOR_AMPACITY, shared::Tables::Iec);
    let scheme = Scheme::iec60204(e);
    shared::colours(
        e,
        s,
        &scheme,
        IEC_PE_COLOUR,
        IEC_NEUTRAL_COLOUR,
        IEC_CONDUCTOR_COLOUR,
    );
    // Preferred limits of 9.1.2: 230 V ac at 50 Hz, 277 V ac at 60 Hz, 220 V dc.
    let ac = if e
        .params
        .number(keys::FREQUENCY_HZ)
        .is_some_and(|f| f > 55.0)
    {
        277.0
    } else {
        230.0
    };
    shared::control_voltage(e, s, set, IEC_CONTROL_VOLTAGE, ac, Some(220.0));
    shared::control_supply(e, s, IEC_CONTROL_SUPPLY);
    shared::protection(
        e,
        s,
        IEC_SHORT_CIRCUIT_PROTECTION,
        IEC_CONTROL_PROTECTION,
        IEC_MOTOR_OVERLOAD,
        Some(0.5),
    );
    shared::estop(
        e,
        s,
        IEC_ESTOP_PRESENT,
        IEC_ESTOP_CONTACT,
        IEC_ESTOP_COLOUR,
        IEC_STOP_CATEGORY,
    );
    shared::estop_reset(e, s, IEC_ESTOP_RESET);
    shared::estop_station(e, s, IEC_ESTOP_STATION);
    shared::estop_label(e, s, IEC_ESTOP_LABEL);
    shared::estop_priority(e, s, IEC_ESTOP_PRIORITY);
    shared::coil_return(e, s, IEC_COIL_RETURN);
    shared::pushbutton_colours(e, s, IEC_PUSHBUTTON_COLOUR);
    shared::indicator_colours(e, s, IEC_INDICATOR_COLOUR);
    shared::nameplate(e, s, IEC_NAMEPLATE, false);
    shared::installation_data(e, s, IEC_INSTALLATION_DATA);
    shared::main_document(e, s, IEC_MAIN_DOCUMENT);
    shared::document_list(e, s, IEC_DOCUMENT_LIST);
    shared::phase_sequence(e, s, IEC_PHASE_SEQUENCE);
    shared::earth_fault(e, s, IEC_EARTH_FAULT);
    shared::control_insulation(e, s, IEC_CONTROL_INSULATION_FAULT);
}
