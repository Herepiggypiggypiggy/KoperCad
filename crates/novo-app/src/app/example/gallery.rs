//! The larger example projects (File > Templates and examples): each is drawn with the
//! editor's own commands over several pages, with a laid-out cabinet, and has
//! to open without a single warning or error in Check.

use novo_core::{ChangeSet, Document, Result as ModelResult};

use crate::actions::Action;

/// One example project in the gallery.
pub(crate) struct Entry {
    /// The command that opens it (File > Templates and examples, command palette).
    pub action: Action,
    /// The project name it opens as.
    pub name: &'static str,
    /// The cabinet location that holds its panel (`+CAB`).
    pub cabinet: &'static str,
    pub build: fn(&mut Document) -> ModelResult<ChangeSet>,
}

/// Every gallery example, in the order of the Start centre.
pub(crate) const GALLERY: &[Entry] = &[
    Entry {
        action: Action::OpenMccExample,
        name: super::mcc::MCC_EXAMPLE_NAME,
        cabinet: "+CAB",
        build: super::mcc::build_mcc_example,
    },
    Entry {
        action: Action::OpenPlcExample,
        name: super::plc::PLC_EXAMPLE_NAME,
        cabinet: "+CAB",
        build: super::plc::build_plc_example,
    },
    Entry {
        action: Action::OpenPumpExample,
        name: super::pump::PUMP_EXAMPLE_NAME,
        cabinet: "+CAB",
        build: super::pump::build_pump_example,
    },
    Entry {
        action: Action::OpenDoorExample,
        name: super::door::DOOR_EXAMPLE_NAME,
        cabinet: "+CAB",
        build: super::door::build_door_example,
    },
    Entry {
        action: Action::OpenHoistBasicExample,
        name: super::hoist_basic::HOIST_BASIC_EXAMPLE_NAME,
        cabinet: "+CAB",
        build: super::hoist_basic::build_hoist_basic_example,
    },
    Entry {
        action: Action::OpenLiveDemoExample,
        name: super::live_demo::LIVE_DEMO_EXAMPLE_NAME,
        cabinet: "+CAB",
        build: super::live_demo::build_live_demo_example,
    },
    Entry {
        action: Action::OpenEstopMachineExample,
        name: super::estop_machine::ESTOP_MACHINE_EXAMPLE_NAME,
        cabinet: "+CAB",
        build: super::estop_machine::build_estop_machine_example,
    },
    Entry {
        action: Action::OpenConveyorExample,
        name: super::conveyor::CONVEYOR_EXAMPLE_NAME,
        cabinet: "+CAB",
        build: super::conveyor::build_conveyor_example,
    },
    Entry {
        action: Action::OpenFillingExample,
        name: super::filling::FILLING_EXAMPLE_NAME,
        cabinet: "+CAB",
        build: super::filling::build_filling_example,
    },
    Entry {
        action: Action::OpenSiteExample,
        name: super::site::SITE_EXAMPLE_NAME,
        cabinet: "+CAB1",
        build: super::site::build_site_example,
    },
    Entry {
        action: Action::OpenProcessSiteExample,
        name: super::process_site::PROCESS_SITE_EXAMPLE_NAME,
        cabinet: "+CAB1",
        build: super::process_site::build_process_site_example,
    },
    Entry {
        action: Action::OpenVentilationExample,
        name: super::ventilation::VENTILATION_EXAMPLE_NAME,
        cabinet: "+CAB",
        build: super::ventilation::build_ventilation_example,
    },
    Entry {
        action: Action::OpenWaterExample,
        name: super::water::WATER_EXAMPLE_NAME,
        cabinet: "+CAB",
        build: super::water::build_water_example,
    },
    Entry {
        action: Action::OpenHallExample,
        name: super::hall::HALL_EXAMPLE_NAME,
        cabinet: "+CAB1",
        build: super::hall::build_hall_example,
    },
];
