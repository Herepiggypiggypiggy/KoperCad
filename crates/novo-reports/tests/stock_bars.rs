//! The saw plan for rails and ducts.

use novo_reports::cut_plan;

#[test]
fn pieces_share_bars_and_the_saw_takes_its_cut() {
    let (bars, long) = cut_plan(&[900.0, 1200.0, 750.0, 500.0], 2000.0, 3.0);
    assert!(long.is_empty());
    // 1200 + 750, then 900 + 500.
    assert_eq!(bars, vec![vec![1, 2], vec![0, 3]]);
}

#[test]
fn two_halves_do_not_fit_one_bar_because_of_the_cut() {
    assert_eq!(cut_plan(&[1000.0, 1000.0], 2000.0, 3.0).0.len(), 2);
    assert_eq!(cut_plan(&[2000.0], 2000.0, 3.0).0.len(), 1);
    assert_eq!(cut_plan(&[997.0, 1000.0], 2000.0, 3.0).0.len(), 1);
}

#[test]
fn a_piece_longer_than_a_bar_is_said() {
    let (bars, long) = cut_plan(&[2400.0, 300.0], 2000.0, 3.0);
    assert_eq!((bars, long), (vec![vec![1]], vec![0]));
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
