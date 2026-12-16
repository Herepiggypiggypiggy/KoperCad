//! Hand-computed cases for the IEC 62061 route (analytic, not SISTEMA).
use novo_safety::*;

fn near(a: f64, b: f64, tol: f64) -> bool {
    ((a - b) / b).abs() < tol
}

fn sub(arch: Arch, l: f64, dc: f64, score: u32) -> SilSubsystem {
    SilSubsystem {
        arch,
        dc1: dc,
        dc2: dc,
        ccf_score: score,
        t1_h: 175_200.0,
        t2_h: 1.0,
        ..SilSubsystem::basic("t", l)
    }
}

#[test]
fn bands() {
    assert_eq!(Sil::from_pfh(2e-5), Sil::None);
    assert_eq!(Sil::from_pfh(5e-6), Sil::Sil1);
    assert_eq!(Sil::from_pfh(5e-7), Sil::Sil2);
    assert_eq!(Sil::from_pfh(5e-8), Sil::Sil3);
    assert_eq!(Sil::from_pfh(5e-10), Sil::Sil3);
}

#[test]
fn claim_table_corners() {
    assert_eq!(Sil::claim_limit(50.0, 0), Sil::None);
    assert_eq!(Sil::claim_limit(50.0, 1), Sil::Sil1);
    assert_eq!(Sil::claim_limit(60.0, 0), Sil::Sil1);
    assert_eq!(Sil::claim_limit(95.0, 0), Sil::Sil2);
    assert_eq!(Sil::claim_limit(95.0, 1), Sil::Sil3);
    assert_eq!(Sil::claim_limit(99.0, 0), Sil::Sil3);
    assert_eq!(Sil::claim_limit(10.0, 5), Sil::Sil2);
}

#[test]
fn beta_steps() {
    assert_eq!(beta_from_score(10), 0.10);
    assert_eq!(beta_from_score(50), 0.05);
    assert_eq!(beta_from_score(70), 0.02);
    assert_eq!(beta_from_score(90), 0.01);
}

#[test]
fn lambda_from_b10d() {
    // 1e6 cycles B10d, 10 operations per hour: 0.1 * 10 / 1e6 = 1e-6 per hour.
    assert!(near(lambda_d_from_b10d(1e6, 10.0), 1e-6, 1e-12));
    assert!(near(lambda_d_from_mttfd(100.0), 1.0 / 876_000.0, 1e-12));
}

#[test]
fn architecture_a_is_the_failure_rate_and_limited_by_sff() {
    let r = sub(Arch::A, 1e-7, 0.0, 65).calculate();
    assert!(near(r.pfh, 1e-7, 1e-12));
    assert_eq!(r.sil_from_pfh, Sil::Sil2);
    // SFF 50 percent with no fault tolerance: no claim.
    assert_eq!(r.sil, Sil::None);
    let mut s = sub(Arch::A, 1e-7, 0.0, 65);
    s.sff_percent = Some(92.0);
    assert_eq!(s.calculate().sil, Sil::Sil2);
}

#[test]
fn architecture_b_by_hand() {
    // (1-0.05)^2 * 1e-12 * 175200 + 0.05 * 1e-6 = 2.0814e-7
    let r = sub(Arch::B, 1e-6, 0.0, 50).calculate();
    assert!(near(r.pfh, 2.0814e-7, 1e-3), "{}", r.pfh);
    assert_eq!(r.hft, 1);
    assert_eq!(r.sil, Sil::Sil1); // SFF 50, HFT 1
}

#[test]
fn architecture_c_by_hand() {
    let r = sub(Arch::C, 1e-6, 0.9, 65).calculate();
    assert!(near(r.pfh, 1e-7, 1e-9));
    assert!(near(r.sff_percent, 95.0, 1e-9));
    assert_eq!(r.sil, Sil::Sil2); // PFH 1e-7 is SIL 2, limit SFF 95 HFT 0 is SIL 2
}

#[test]
fn architecture_d_by_hand() {
    // 0.9604 * (9e-13 + 1.752e-8) + 2e-8 = 3.6827e-8
    let r = sub(Arch::D, 1e-6, 0.9, 70).calculate();
    assert!(near(r.pfh, 3.6827e-8, 1e-3), "{}", r.pfh);
    assert_eq!(r.sil, Sil::Sil3);
}

#[test]
fn common_cause_dominates_for_good_redundancy() {
    let low = sub(Arch::D, 1e-6, 0.99, 90).calculate();
    let high = sub(Arch::D, 1e-6, 0.99, 20).calculate();
    assert!(high.pfh > 5.0 * low.pfh);
    // PFH is bounded below by beta * lambda.
    assert!(low.pfh >= 0.01 * 1e-6);
}

#[test]
fn bad_intervals_give_no_sil() {
    let mut s = sub(Arch::D, 1e-6, 0.9, 70);
    s.t2_h = 0.0;
    let r = s.calculate();
    assert_eq!(r.sil, Sil::None);
    assert!(!r.problems.is_empty());
}

#[test]
fn series_adds_pfh_and_keeps_weakest_claim() {
    let a = sub(Arch::D, 1e-6, 0.99, 90).calculate();
    let b = sub(Arch::A, 1e-8, 0.0, 65).calculate(); // no claim (SFF 50, HFT 0)
    let c = combine_sil_series(&[a.clone(), b.clone()]);
    assert!(near(c.pfh, a.pfh + b.pfh, 1e-12));
    assert_eq!(c.sil, Sil::None);
    let c2 = combine_sil_series(&[a.clone(), a]);
    assert_eq!(c2.sil, Sil::Sil3);
}

#[test]
fn pl_maps_to_sil() {
    assert_eq!(Sil::from_pl(PerformanceLevel::C), Sil::Sil1);
    assert_eq!(Sil::from_pl(PerformanceLevel::D), Sil::Sil2);
    assert_eq!(Sil::from_pl(PerformanceLevel::E), Sil::Sil3);
}

fn facts(kind: Kind) -> StopFacts {
    StopFacts {
        kind,
        category: Some(StopCategory::C0),
        delay_s: None,
        reset: Reset::Manual,
        restart_on_reset: false,
        latching: true,
    }
}

#[test]
fn stop_rules() {
    assert!(stop_findings(&facts(Kind::EmergencyStop)).is_empty());
    let mut f = facts(Kind::EmergencyStop);
    f.category = Some(StopCategory::C2);
    assert_eq!(stop_findings(&f).len(), 1);
    f.category = Some(StopCategory::C1);
    assert!(stop_findings(&f)[0].contains("delay"));
    f.delay_s = Some(2.0);
    assert!(stop_findings(&f).is_empty());
    f.reset = Reset::Automatic;
    f.restart_on_reset = true;
    f.latching = false;
    assert_eq!(stop_findings(&f).len(), 3);
    f.category = None;
    assert_eq!(stop_findings(&f).len(), 4);
    // Category 2 is fine for a protective stop.
    let mut g = facts(Kind::ProtectiveStop);
    g.category = Some(StopCategory::C2);
    assert!(stop_findings(&g).is_empty());
}

/// Independent check without the closed form: the average probability of a
/// 1oo2 pair failing dangerously within a proof test interval, integrated
/// from the exact unavailability `(1 - e^(-l t))^2`, is `(1 - e^(-l T))^2 / T`
/// per hour. With beta = 0 (score 90 gives 1 percent, so it is added back)
/// architecture B must agree for small `l T`.
#[test]
fn architecture_b_agrees_with_the_exact_one_out_of_two_average() {
    let l = 1e-6;
    let t = 8760.0;
    let mut s = sub(Arch::B, l, 0.0, 90);
    s.t1_h = t;
    let r = s.calculate();
    let exact = (1.0 - (-l * t).exp()).powi(2) / t;
    // Remove the common cause part (beta * lambda) and the (1-beta)^2 factor.
    let beta = r.beta;
    let redundant = (r.pfh - beta * l) / (1.0 - beta).powi(2);
    assert!(near(redundant, exact, 0.01), "{redundant} vs {exact}");
}

/// The dominant term for a well tested pair is the common cause share, the
/// shape that the usual relay-pair examples use: PFH close to beta * lambda.
#[test]
fn a_relay_pair_with_ten_percent_beta_is_beta_times_lambda() {
    let l = 1e-8;
    let mut s = sub(Arch::B, l, 0.0, 10); // score 10 gives beta 10 percent
    s.t1_h = 1.0;
    let r = s.calculate();
    assert_eq!(r.beta, 0.10);
    assert!(near(r.pfh, 0.10 * l, 0.001), "{}", r.pfh);
}

/// IEC 62061 asks for an SFF analysis (6.7.7); a derived value is flagged as an assumption.
#[test]
fn a_derived_sff_is_flagged_as_assumed_and_a_stated_one_is_not() {
    let mut s = SilSubsystem::basic("t", 1e-7);
    assert!(s.calculate().sff_assumed);
    s.sff_percent = Some(92.0);
    assert!(!s.calculate().sff_assumed);
}
