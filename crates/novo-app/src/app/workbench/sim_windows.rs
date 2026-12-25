//! The fault, hoist, drive, winch and motor frequency windows and their runs.

/// The fault, hoist, drive, winch and motor frequency windows and their runs.
#[derive(Default)]
pub(crate) struct SimWindows {
    /// The Fault scenarios window, while it is open.
    pub(in crate::app) faults: Option<crate::app::faults::FaultsWindow>,
    /// The Add fault window (`sim.add_fault`), while it is open.
    pub(in crate::app) add_fault: Option<crate::app::faults::AddFault>,
    /// The Hoist run window and the run in it.
    pub(in crate::app) hoist: crate::app::hoist_run::HoistRun,
    pub(in crate::app) drive_run: crate::app::drive_run::DriveRun,
    /// The Winch scenarios window (`sim.winches`) and its last run.
    pub(in crate::app) winches: crate::app::winch_scenarios::WinchScenarios,
    /// How fast the process windows below and the circuit run.
    pub(in crate::app) process: crate::app::process_sim::ProcessClock,
    /// The Filter plant window (`sim.filter_plant`) and its water.
    pub(in crate::app) filter_plant: crate::app::filter_plant::FilterPlant,
    /// The Air unit window (`sim.air_unit`) and its air.
    pub(in crate::app) air_unit: crate::app::air_unit::AirUnitWindow,
    /// The Booster set window (`sim.booster`) and its water.
    pub(in crate::app) booster_set: crate::app::booster_set::BoosterSet,
    /// The Dosing window (`sim.dosing`) and its tanks.
    pub(in crate::app) dosing_tank: crate::app::dosing_tank::DosingTank,
    /// The Cooling water window (`sim.cooling`) and its basin and tower.
    pub(in crate::app) cooling_loop: crate::app::cooling_loop::CoolingLoop,
    /// The Pump curves window (`sim.pump_curves`).
    pub(in crate::app) pump_curves: crate::app::pump_curves::PumpCurves,
    /// The Pump pit window (`sim.pit`) and its water.
    pub(in crate::app) pump_pit: crate::app::pump_pit::PumpPit,
    /// The Station tests window (`sim.station_tests`).
    pub(in crate::app) station_tests: crate::app::station_tests::StationTests,
    pub(in crate::app) motor_freq: crate::app::motor_freq::MotorFreq,
}
