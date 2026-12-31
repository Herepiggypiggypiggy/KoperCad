//! The saw plan for rails and ducts.

/// Two rails of 999 mm share one 2000 mm bar: the Cut list's plan and its 2 mm saw cut.
#[test]
fn the_report_cuts_as_the_cut_list_does() {
    use novo_core::{Command, DeviceTag, Project, RailKind};
    use novo_reports::{Report, StockBars};
    let mut p = Project::new("t");
    p.transact("rails", |tx| {
        let cab = tx.add_structure(DeviceTag::parse("+CAB")?, "Cabinet", true)?;
        tx.set_plate(
            cab,
            Some(novo_core::MountingPlate {
                width: 1200.0,
                height: 800.0,
                margin: 0.0,
            }),
        )?;
        for y in [100.0, 300.0] {
            tx.execute(Command::AddRail {
                structure: cab,
                x: 0.0,
                y,
                length: 999.0,
                kind: RailKind::DinRail,
                vertical: false,
                width: 0.0,
                height: 0.0,
            })?;
        }
        Ok(())
    })
    .unwrap();
    let rows = StockBars.generate(&p).sections[0].text_rows();
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0][3..], ["1998", "0"]);
}

/// A rail as long as the stock bar leaves nothing, not a negative length for the saw cut.
#[test]
fn a_rail_of_a_whole_bar_leaves_zero() {
    use novo_core::{Command, DeviceTag, Project, RailKind};
    use novo_reports::{Report, StockBars};
    let mut p = Project::new("t");
    p.transact("rail", |tx| {
        let cab = tx.add_structure(DeviceTag::parse("+CAB")?, "Cabinet", true)?;
        tx.set_plate(
            cab,
            Some(novo_core::MountingPlate {
                width: 2500.0,
                height: 800.0,
                margin: 0.0,
            }),
        )?;
        tx.execute(Command::AddRail {
            structure: cab,
            x: 0.0,
            y: 0.0,
            length: 2000.0,
            kind: RailKind::DinRail,
            vertical: false,
            width: 0.0,
            height: 0.0,
        })?;
        Ok(())
    })
    .unwrap();
    let row = &StockBars.generate(&p).sections[0].text_rows()[0];
    assert_eq!(row[0], "1");
    assert_eq!(row[3..], ["2000", "0"]);
}

#[test]
fn the_stock_bars_report_is_made_only_when_asked_for() {
    use novo_reports::Report;
    assert!(!novo_reports::StockBars.proposed_by_default());
}
