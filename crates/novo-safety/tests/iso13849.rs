use novo_safety::*;

fn rel(a: f64, b: f64) -> f64 {
    ((a - b) / b).abs()
}

fn sub(cat: Category, years: f64, dc: f64, ccf: u32) -> Subsystem {
    Subsystem {
        name: "t".into(),
        category: cat,
        channel1: vec![Component::new("c", years)],
        channel2: vec![],
        dc_avg_percent: dc,
        ccf_score: ccf,
    }
}

#[test]
fn category_b_matches_table_k1_anchors() {
    // Table K.1 category B: 3 years 3.80E-05, 100 years 1.14E-06.
    let r = sub(Category::B, 3.0, 0.0, 0).calculate();
    assert!(rel(r.pfhd, 3.80e-5) < 0.01, "got {}", r.pfhd);
    let r = sub(Category::B, 100.0, 0.0, 0).calculate();
    assert!(rel(r.pfhd, 1.14e-6) < 0.01, "got {}", r.pfhd);
    assert_eq!(
        r.pl,
        PerformanceLevel::B.min(PerformanceLevel::from_pfhd(r.pfhd))
    );
}

#[test]
fn category_4_high_high_is_about_2_47e_8() {
    let r = sub(Category::C4, 100.0, 99.0, 70).calculate();
    assert!(
        rel(r.pfhd, 2.47e-8) < 0.15,
        "error {:.1}% got {}",
        rel(r.pfhd, 2.47e-8) * 100.0,
        r.pfhd
    );
    assert_eq!(r.pl, PerformanceLevel::E);
}

#[test]
fn pl_bands() {
    assert_eq!(PerformanceLevel::from_pfhd(5e-8), PerformanceLevel::E);
    assert_eq!(PerformanceLevel::from_pfhd(2.9e-7), PerformanceLevel::D);
    assert_eq!(PerformanceLevel::from_pfhd(1.7e-6), PerformanceLevel::C);
    assert_eq!(PerformanceLevel::from_pfhd(5e-6), PerformanceLevel::B);
    assert_eq!(PerformanceLevel::from_pfhd(2e-5), PerformanceLevel::A);
}

#[test]
fn risk_graph_corners() {
    use {Frequency::*, Probability::*, Severity::*};
    assert_eq!(required_pl(S1, F1, P1), PerformanceLevel::A);
    assert_eq!(required_pl(S2, F2, P2), PerformanceLevel::E);
    assert_eq!(required_pl(S2, F1, P1), PerformanceLevel::C);
    assert_eq!(required_pl(S2, F2, P1), PerformanceLevel::D);
}

#[test]
fn b10d_to_mttfd() {
    // 220 days x 16 h at 10 s cycle = 1_267_200 operations per year.
    let nop = operations_per_year(220.0, 16.0, 10.0);
    assert!((nop - 1_267_200.0).abs() < 1e-6);
    let m = mttfd_from_b10d(2_000_000.0, nop);
    assert!((m - 15.78).abs() < 0.01, "got {m}");
}

#[test]
fn channel_mttfd_and_dc_avg() {
    let parts = [Component::new("a", 20.0), Component::new("b", 20.0)];
    assert!((channel_mttfd(&parts) - 10.0).abs() < 1e-9);
    // Equal MTTFd parts: plain average of the DC values.
    assert!((dc_avg(&[(20.0, 99.0), (20.0, 60.0)]) - 79.5).abs() < 1e-9);
    // The weaker part dominates.
    assert!(dc_avg(&[(5.0, 0.0), (100.0, 99.0)]) < 20.0);
}

#[test]
fn symmetrisation_two_channels() {
    let s = Subsystem {
        name: "x".into(),
        category: Category::C3,
        channel1: vec![Component::new("a", 30.0)],
        channel2: vec![Component::new("b", 100.0)],
        dc_avg_percent: 90.0,
        ccf_score: 65,
    };
    let r = s.calculate();
    // 2/3 (30 + 100 - 1/(1/30+1/100)) = 2/3 (130 - 23.08) = 71.28
    assert!(
        (r.mttfd_years - 71.28).abs() < 0.01,
        "got {}",
        r.mttfd_years
    );
}

#[test]
fn category_rules_become_problems() {
    let r = sub(Category::C3, 50.0, 90.0, 50).calculate();
    assert!(r.problems.iter().any(|p| p.message.contains("CCF")));
    assert_eq!(r.pl, PerformanceLevel::None);
    let r = sub(Category::C4, 50.0, 90.0, 70).calculate();
    assert!(r.problems.iter().any(|p| p.message.contains("category 4")));
    let r = sub(Category::B, 2.0, 0.0, 0).calculate();
    assert!(
        r.problems
            .iter()
            .any(|p| p.message.contains("below 3 years"))
    );
}

#[test]
fn category_caps_pl() {
    // Category 1 with very high MTTFd cannot exceed PL c.
    let r = sub(Category::C1, 100.0, 0.0, 0).calculate();
    assert!(r.pl <= PerformanceLevel::C);
    let r = sub(Category::B, 100.0, 0.0, 0).calculate();
    assert!(r.pl <= PerformanceLevel::B);
}

#[test]
fn mttfd_is_capped_at_100_years() {
    let r = sub(Category::B, 400.0, 0.0, 0).calculate();
    assert_eq!(r.mttfd_years, 100.0);
}

#[test]
fn better_diagnostics_never_worsen_pfhd() {
    for cat in [Category::C2, Category::C3] {
        let lo = sub(cat, 50.0, 60.0, 70).calculate().pfhd;
        let mid = sub(cat, 50.0, 90.0, 70).calculate().pfhd;
        let hi = sub(cat, 50.0, 99.0, 70).calculate().pfhd;
        assert!(lo > mid && mid > hi, "{cat:?}: {lo} {mid} {hi}");
    }
}

#[test]
fn series_adds_pfhd_and_limits_pl() {
    let sensor = sub(Category::C3, 100.0, 99.0, 70).calculate();
    let logic = sub(Category::C4, 100.0, 99.0, 70).calculate();
    let actuator = sub(Category::C3, 100.0, 90.0, 70).calculate();
    let c = combine_series(&[sensor.clone(), logic.clone(), actuator.clone()]);
    assert!(rel(c.pfhd, sensor.pfhd + logic.pfhd + actuator.pfhd) < 1e-12);
    let weak = sub(Category::B, 100.0, 0.0, 0).calculate();
    assert!(combine_series(&[logic, weak]).pl <= PerformanceLevel::B);
}

#[test]
fn parallel_beats_either_alone() {
    let a = sub(Category::C1, 100.0, 0.0, 0).calculate();
    let b = sub(Category::C1, 100.0, 0.0, 0).calculate();
    let c = combine_parallel(&a, &b, 0.05);
    assert!(c.pfhd < a.pfhd);
}

#[test]
fn an_mttfd_of_zero_gives_no_rate_above_one_per_hour() {
    // Hardware test LSC-11: MTTFd 0 printed a PFHd of 9.97e7 /h.
    let r = sub(Category::B, 0.0, 0.0, 0).calculate();
    assert!(r.pfhd <= 1.0, "{}", r.pfhd);
    assert_eq!(r.pl, PerformanceLevel::None);
    assert!(!r.problems.is_empty());
}

#[test]
fn an_mttfd_of_zero_is_capped_in_the_two_channel_categories_too() {
    // Hardware test LSC-11 follow-up: the cap holds for C3 and C4, not only B.
    for cat in [Category::C3, Category::C4] {
        let r = sub(cat, 0.0, 99.0, 70).calculate();
        assert!(r.pfhd.is_finite() && r.pfhd <= 1.0, "{cat:?}: {}", r.pfhd);
        assert_eq!(r.pl, PerformanceLevel::None, "{cat:?}");
        assert!(!r.problems.is_empty(), "{cat:?}");
    }
}

// Wear-out and test interval (IFA Report 2/2017 examples 17 and 18; Siemens contactor case).
#[test]
fn wear_out_matches_the_ifa_examples() {
    // Example 17: make contact B10d 1e5 at 21,120 operations a year: 4.7 y, replace.
    let t = wear_out_years(1e5, 21_120.0);
    assert!((t - 4.7).abs() < 0.05, "got {t}");
    assert!((replace_after_years(1e5, 21_120.0) - t).abs() < 1e-12);
    // Example 18: B10d 1e5 at 5,840 operations a year: 17.1 y.
    assert!((wear_out_years(1e5, 5_840.0) - 17.1).abs() < 0.05);
}

#[test]
fn replacement_is_never_later_than_the_20_year_mission() {
    // Siemens case: B10d 1.37e6, 52 operations a year: wear-out 26,300 y, replace at 20 y.
    assert!(wear_out_years(1.37e6, 52.0) > 26_000.0);
    assert_eq!(replace_after_years(1.37e6, 52.0), 20.0);
    assert_eq!(replace_after_years(1e5, 0.0), 20.0);
}

#[test]
fn category_2_test_rate_is_100_times_the_demand_rate() {
    // One demand an hour: test at least every 36 s.
    assert!((cat2_max_test_interval_hours(1.0) - 0.01).abs() < 1e-12);
    assert!(cat2_max_test_interval_hours(0.0).is_infinite());
}

// Worked examples of IFA Report 2/2017 (chapter 8), own inputs and wording.
fn two_channel(cat: Category, c1: &[f64], c2: &[f64], dc: f64, ccf: u32) -> Subsystem {
    let parts = |v: &[f64]| v.iter().map(|y| Component::new("p", *y)).collect();
    Subsystem {
        name: "ifa".into(),
        category: cat,
        channel1: parts(c1),
        channel2: parts(c2),
        dc_avg_percent: dc,
        ccf_score: ccf,
    }
}

#[test]
fn ifa_example_17_caps_each_channel_before_symmetrising() {
    // Unequal channels as in example 17 (one capped at 100 y, the other 34.5 y).
    let r = two_channel(
        Category::C3,
        &[473.0, 40.0],
        &[3000.0, 100.0, 140.0],
        62.0,
        65,
    )
    .calculate();
    assert!(r.mttfd_years < 70.0, "got {}", r.mttfd_years);
    let r = two_channel(Category::C3, &[3940.0], &[25.4], 66.2, 65).calculate();
    // Example 18: 3,940 y caps to 100 first; symmetrised value is 70 y.
    assert!((r.mttfd_years - 70.0).abs() < 0.5, "got {}", r.mttfd_years);
    assert_eq!(r.pl, PerformanceLevel::D);
    // Whole function PFHd 1.6e-7 in the report.
    assert!(rel(r.pfhd, 1.6e-7) < 0.25, "got {}", r.pfhd);
}

#[test]
fn ifa_example_17_low_dc_pfhd_is_not_pessimistic() {
    // Subsystem with MTTFd 68.9 y, DC 60 %, CCF 65: report about 1.5e-7.
    let r = sub(Category::C3, 68.9, 60.0, 65).calculate();
    assert!(rel(r.pfhd, 1.5e-7) < 0.12, "got {}", r.pfhd);
    assert_eq!(r.pl, PerformanceLevel::D);
}

#[test]
fn ifa_example_21_category_3_is_pl_d_by_table_6() {
    // MTTFd 84 y, DC 99 %, CCF 70: sensor and actuator PFHd 3.0e-8 in the report. Table 6 of
    // ISO 13849-1:2016 has no category 3 column for DCavg high and gives PL d at best; the
    // PFHd alone would be in the band of PL e, and the table governs.
    let r = sub(Category::C3, 84.0, 99.0, 70).calculate();
    assert!(rel(r.pfhd, 3.0e-8) < 0.15, "got {}", r.pfhd);
    assert_eq!(r.pl_from_pfhd, PerformanceLevel::E);
    assert_eq!(r.pl, PerformanceLevel::D);
    assert!(sub(Category::C3, 84.0, 90.0, 70).calculate().pl <= PerformanceLevel::D);
}

#[test]
fn ifa_example_22_muting_is_pl_d() {
    let r = sub(Category::C3, 35.0, 60.0, 65).calculate();
    assert!(rel(r.pfhd, 5.2e-7) < 0.15, "got {}", r.pfhd);
    assert_eq!(r.pl, PerformanceLevel::D);
}

#[test]
fn category_4_allows_2500_years_per_channel() {
    let r = sub(Category::C4, 1000.0, 99.0, 70).calculate();
    assert_eq!(r.mttfd_years, 1000.0);
    let r = sub(Category::C4, 9000.0, 99.0, 70).calculate();
    assert_eq!(r.mttfd_years, 2500.0);
    let r = sub(Category::C3, 9000.0, 99.0, 70).calculate();
    assert_eq!(r.mttfd_years, 100.0);
}

/// Every cell of Table 6 of ISO 13849-1:2016 (category, DCavg band, MTTFd low/medium/high).
#[test]
fn table_6_every_cell() {
    use Category::*;
    use PerformanceLevel::{A, B, C, D, E};
    let cells: &[(Category, Dc, [Option<PerformanceLevel>; 3])] = &[
        (Category::B, Dc::None, [Some(A), Some(B), Some(B)]),
        (C1, Dc::None, [None, None, Some(C)]),
        (C2, Dc::Low, [Some(A), Some(B), Some(C)]),
        (C2, Dc::Medium, [Some(B), Some(C), Some(D)]),
        (C3, Dc::Low, [Some(B), Some(C), Some(D)]),
        (C3, Dc::Medium, [Some(C), Some(D), Some(D)]),
        (C4, Dc::High, [None, None, Some(E)]),
    ];
    for (cat, dc, row) in cells {
        for (m, want) in [Mttfd::Low, Mttfd::Medium, Mttfd::High]
            .into_iter()
            .zip(row)
        {
            assert_eq!(
                table6_pl(*cat, *dc, m),
                *want,
                "category {} {dc:?} {m:?}",
                cat.label()
            );
        }
    }
    // Where the table has no DCavg high column, the last column is used; never a better row.
    for m in [Mttfd::Low, Mttfd::Medium, Mttfd::High] {
        assert_eq!(table6_pl(C2, Dc::High, m), table6_pl(C2, Dc::Medium, m));
        assert_eq!(table6_pl(C3, Dc::High, m), table6_pl(C3, Dc::Medium, m));
    }
}

/// The two bugs found against the norm: the PL a subsystem gets never exceeds Table 6.
#[test]
fn the_calculation_never_exceeds_table_6() {
    // Category 2, DCavg low, MTTFd 100 years: Table 6 gives c (the old model gave d).
    assert_eq!(
        sub(Category::C2, 100.0, 60.0, 65).calculate().pl,
        PerformanceLevel::C
    );
    // Category 3, DCavg 99 %, high MTTFd: no PL e; only category 4 reaches e.
    assert_eq!(
        sub(Category::C3, 100.0, 99.0, 65).calculate().pl,
        PerformanceLevel::D
    );
    assert_eq!(
        sub(Category::C4, 100.0, 99.0, 65).calculate().pl,
        PerformanceLevel::E
    );
    // Every combination of category, DCavg and MTTFd stays within its cell.
    for cat in [
        Category::B,
        Category::C1,
        Category::C2,
        Category::C3,
        Category::C4,
    ] {
        for dc in [0.0, 60.0, 90.0, 99.0] {
            for years in [5.0, 15.0, 100.0] {
                let r = sub(cat, years, dc, 70).calculate();
                if let (Some(level), true) = (r.mttfd_level, r.problems.is_empty()) {
                    let cell = table6_pl(cat, r.dc, level).expect("no problem means a cell");
                    assert!(
                        r.pl <= cell,
                        "{} {dc} {years}: {} above {}",
                        cat.label(),
                        r.pl,
                        cell
                    );
                }
            }
        }
    }
}

/// Table K.1 values the norm gives (47 and 100 years) are used as they stand; anything else is
/// the closed-form estimate and says so.
#[test]
fn table_k1_values_are_used_where_the_norm_gives_them() {
    let rows: &[(Category, f64, f64, f64)] = &[
        (Category::C1, 0.0, 47.0, 2.43e-6),
        (Category::C2, 60.0, 47.0, 1.24e-6),
        (Category::C2, 90.0, 47.0, 6.49e-7),
        (Category::C3, 60.0, 47.0, 3.35e-7),
        (Category::C3, 90.0, 47.0, 1.34e-7),
        (Category::C4, 99.0, 47.0, 5.76e-8),
        (Category::C1, 0.0, 100.0, 1.14e-6),
        (Category::C2, 60.0, 100.0, 5.28e-7),
        (Category::C2, 90.0, 100.0, 2.29e-7),
        (Category::C3, 60.0, 100.0, 1.01e-7),
        (Category::C3, 90.0, 100.0, 4.29e-8),
        (Category::C4, 99.0, 100.0, 2.47e-8),
    ];
    for (cat, dc, years, want) in rows {
        let r = sub(*cat, *years, *dc, 70).calculate();
        assert!(r.pfhd_from_table, "category {} {dc} {years}", cat.label());
        assert_eq!(r.pfhd, *want, "category {} {dc} {years}", cat.label());
    }
    // Category 3, DCavg 90 %, 47 years: the closed form gave 1.10e-7, the table gives 1.34e-7.
    let r = sub(Category::C3, 47.0, 90.0, 70).calculate();
    assert_eq!(r.pfhd, 1.34e-7);
    assert_eq!(r.pl, PerformanceLevel::D);
    // Between the table rows it is the estimate, labelled so.
    let r = sub(Category::C3, 60.0, 90.0, 70).calculate();
    assert!(!r.pfhd_from_table);
    // A failed CCF score is outside the table's assumptions.
    assert!(
        !sub(Category::C3, 47.0, 90.0, 40)
            .calculate()
            .pfhd_from_table
    );
}

/// Walk PC2-64: categories B and 1 take no credit for diagnostics, so a DCavg left at its
/// default 90 percent is left out of the rating instead of turning the PL into "below a".
#[test]
fn category_1_ignores_the_typed_diagnostic_coverage() {
    use novo_safety::{Category, Component, Subsystem};
    let part = || Component {
        name: "Part".into(),
        mttfd_years: 60.0,
    };
    let make = |dc: f64| {
        Subsystem {
            name: "Sensor".into(),
            category: Category::C1,
            channel1: vec![part()],
            channel2: vec![],
            dc_avg_percent: dc,
            ccf_score: 65,
        }
        .calculate()
    };
    let (typed, zero) = (make(90.0), make(0.0));
    assert!(typed.problems.is_empty(), "{:?}", typed.problems);
    assert_eq!(typed.pl, zero.pl);
    assert_eq!(typed.pl.to_string(), "PL c");
}
