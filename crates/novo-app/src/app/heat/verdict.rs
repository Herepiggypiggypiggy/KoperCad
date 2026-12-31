//! The one-sentence verdict at the top of the 3D Heat panel: is the cabinet
//! fine, tight or too hot, and which device decides it. Built from the
//! solver's per-device margins (`crate::app::heat::spots::rows`), so it says exactly what
//! the hot-spot list says, shorter. It is a model result and is labelled so.

use novo_cfd::CfdSnapshot;
use novo_thermal::Status;

use crate::app::heat::spots::Row;

/// How the verdict reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tone {
    Fine,
    Tight,
    TooHot,
    /// Nothing to judge: no losses, or no limits known.
    Unknown,
}

/// The sentence in three parts so the device name can be a button.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Verdict {
    pub tone: Tone,
    pub lead: String,
    /// The device that decides it: id and tag.
    pub device: Option<(u64, String)>,
    pub tail: String,
    /// False when the run ended without converging: the verdict is a
    /// reading, not a result to rely on.
    pub firm: bool,
}

impl Verdict {
    /// The whole sentence as plain text.
    pub(crate) fn text(&self) -> String {
        match &self.device {
            Some((_, tag)) => format!("{}{tag}{}", self.lead, self.tail),
            None => format!("{}{}", self.lead, self.tail),
        }
    }
}

fn plural(n: usize) -> String {
    if n == 1 {
        String::from("1 device has")
    } else {
        format!("{n} devices have")
    }
}

/// The verdict for a result; `None` when the result has no device data at
/// all (a stub or synthetic field).
pub(crate) fn verdict(snap: &CfdSnapshot, tag_of: &dyn Fn(u64) -> String) -> Option<Verdict> {
    let mut v = judged(snap, tag_of)?;
    // A run that stopped without converging is not a firm result: the same
    // cabinet can read a few kelvin differently on the next run. The sentence
    // says so in its first words, wherever it is shown or saved.
    if !snap.progress.converged {
        v.firm = false;
        // "Not final: Fine" says both in one breath (walk PC2-02): a good result that has
        // not converged only names the hottest device so far.
        v.lead = match v.tone {
            Tone::Fine => format!("{NOT_FINAL}hottest so far "),
            _ => format!("{NOT_FINAL}{}", v.lead),
        };
    }
    Some(v)
}

/// Lead of a verdict from a run that had not converged.
pub(crate) const NOT_FINAL: &str = "Not converged, not final: ";

fn judged(snap: &CfdSnapshot, tag_of: &dyn Fn(u64) -> String) -> Option<Verdict> {
    if snap.devices.is_empty() {
        return None;
    }
    let rows = crate::app::heat::spots::rows(snap, tag_of, usize::MAX);
    let Some(first) = rows.first() else {
        return Some(Verdict {
            tone: Tone::Unknown,
            firm: true,
            lead: String::from(
                "No device in this result gives off heat, so there is nothing to judge.",
            ),
            device: None,
            tail: String::new(),
        });
    };
    let no_limit = rows.iter().filter(|r| r.status == Status::NoLimit).count();
    let no_limit_note = if no_limit > 0 {
        format!(" {} no limit data.", plural(no_limit))
    } else {
        String::new()
    };
    let device = Some((first.id, first.tag.clone()));
    let its_limit = if first.air_limit {
        "its air limit"
    } else {
        "its limit"
    };
    Some(match first.status {
        Status::Over => {
            let more = rows.iter().filter(|r| r.status == Status::Over).count() - 1;
            let more = if more > 0 {
                format!(" ({more} more over)")
            } else {
                String::new()
            };
            let over = -first.margin_k.unwrap_or(0.0);
            // Under half a kelvin "0 K over" would read as no excess at all.
            let by = if over < 0.5 {
                String::from("just over")
            } else {
                format!("{over:.0} K over")
            };
            // Beside an air limit the figure is the surface, and says so (PW-A-053).
            let at = at_surface(first);
            Verdict {
                tone: Tone::TooHot,
                firm: true,
                lead: String::from("Too hot: "),
                device,
                tail: format!(
                    " reaches {:.0} °C{at}, {by} {its_limit}{more}.{no_limit_note}",
                    first.surface_c
                ),
            }
        }
        Status::Marginal => Verdict {
            tone: Tone::Tight,
            firm: true,
            lead: String::from("Tight: "),
            device,
            tail: marginal_tail(first, &no_limit_note),
        },
        Status::Ok => Verdict {
            tone: Tone::Fine,
            firm: true,
            lead: String::from("Fine. Hottest "),
            device,
            tail: {
                let under = first.margin_k.unwrap_or(0.0);
                let at = at_surface(first);
                if under < 0.5 {
                    format!(
                        " {:.0} °C{at}, at {its_limit}.{no_limit_note}",
                        first.surface_c
                    )
                } else {
                    format!(
                        " {:.0} °C{at}, {under:.0} K under {its_limit}.{no_limit_note}",
                        first.surface_c
                    )
                }
            },
        },
        Status::NoLimit => Verdict {
            tone: Tone::Unknown,
            firm: true,
            lead: String::from("No limits are known, so this cannot be judged. Hottest "),
            device,
            tail: format!(" {:.0} °C.", first.surface_c),
        },
    })
}

/// Words after a temperature when the limit beside it is the air's, not the surface's.
fn at_surface(r: &Row) -> &'static str {
    if r.air_limit { " at the surface" } else { "" }
}

fn marginal_tail(r: &Row, no_limit_note: &str) -> String {
    let under = r.margin_k.unwrap_or(0.0);
    let its_limit = if r.air_limit {
        "its air limit"
    } else {
        "its limit"
    };
    // Under half a kelvin "0 K under" claims a side it cannot claim.
    let place = if under < 0.5 && r.air_limit {
        format!("is at {its_limit} (its surface is {:.0} °C)", r.surface_c)
    } else if under < 0.5 {
        format!("is at its limit ({:.0} °C)", r.surface_c)
    } else {
        // The air limit is not the surface temperature: say which is which (PW-A-053).
        if r.air_limit {
            format!(
                "is {under:.0} K under {its_limit} (its surface is {:.0} °C)",
                r.surface_c
            )
        } else {
            format!("is {under:.0} K under {its_limit} at {:.0} °C", r.surface_c)
        }
    };
    match r.margin_pessimistic_k {
        Some(p) if p < 0.0 => format!(
            " {place}, but the model's uncertainty band reaches {:.0} K over.{no_limit_note}",
            -p
        ),
        _ => format!(" {place}.{no_limit_note}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::heat::three_d_tests::snapshot;
    use novo_layout::Rect;
    use novo_thermal::DeviceResult;

    fn dev(
        id: u64,
        surface: f64,
        status: Status,
        margin: Option<f64>,
        pess: Option<f64>,
    ) -> DeviceResult {
        DeviceResult {
            id,
            footprint: Rect {
                x: 0.0,
                y: 0.0,
                w: 10.0,
                h: 10.0,
            },
            loss_w: 5.0,
            surface_c: surface,
            air_c: surface - 5.0,
            h_w_m2k: 8.0,
            plate_share: 0.2,
            surface_band_c: (surface, surface),
            air_band_c: (surface, surface),
            rated_max_ambient_c: None,
            rated_max_surface_c: None,
            margin_k: margin,
            margin_pessimistic_k: pess,
            status,
        }
    }

    fn tag(id: u64) -> String {
        format!("-F{id}")
    }

    fn with(devices: Vec<DeviceResult>) -> Option<Verdict> {
        let mut s = snapshot();
        s.devices = devices;
        verdict(&s, &tag)
    }

    #[test]
    fn a_cabinet_inside_its_limits_is_fine_and_names_the_hottest() {
        let v = with(vec![
            dev(1, 49.0, Status::Ok, Some(20.0), Some(15.0)),
            dev(2, 57.0, Status::Ok, Some(8.0), Some(5.0)),
        ])
        .unwrap();
        assert_eq!(v.tone, Tone::Fine);
        assert_eq!(v.device, Some((2, "-F2".into())));
        assert_eq!(v.text(), "Fine. Hottest -F2 57 °C, 8 K under its limit.");
    }

    #[test]
    fn the_hottest_device_is_named_even_when_another_is_tighter() {
        // -F1 is hotter, -F2 has the smaller margin: the sentence says
        // "Hottest", so it names -F1 and quotes -F1's own margin.
        let v = with(vec![
            dev(1, 80.0, Status::Ok, Some(25.0), Some(20.0)),
            dev(2, 60.0, Status::Ok, Some(3.0), Some(2.0)),
        ])
        .unwrap();
        assert_eq!(v.device, Some((1, "-F1".into())));
        assert_eq!(v.text(), "Fine. Hottest -F1 80 °C, 25 K under its limit.");
    }

    #[test]
    fn a_device_over_its_limit_decides_and_the_others_are_counted() {
        let v = with(vec![
            dev(1, 90.0, Status::Over, Some(-3.0), Some(-6.0)),
            dev(2, 80.0, Status::Over, Some(-1.0), Some(-2.0)),
            dev(3, 50.0, Status::Ok, Some(30.0), Some(25.0)),
        ])
        .unwrap();
        assert_eq!(v.tone, Tone::TooHot);
        assert_eq!(
            v.text(),
            "Too hot: -F1 reaches 90 °C, 3 K over its limit (1 more over)."
        );
    }

    #[test]
    fn a_margin_to_the_rated_ambient_says_air_limit_in_every_verdict() {
        // Air 47 C against a rated ambient of 60 C: the ambient rating governs.
        let air = |surface: f64, status, margin, pess| {
            let mut d = dev(1, surface, status, margin, pess);
            d.rated_max_ambient_c = Some(60.0);
            d
        };
        let v = with(vec![air(52.0, Status::Ok, Some(8.0), Some(6.0))]).unwrap();
        assert_eq!(
            v.text(),
            "Fine. Hottest -F1 52 °C at the surface, 8 K under its air limit."
        );
        let v = with(vec![air(52.0, Status::Over, Some(-3.0), Some(-5.0))]).unwrap();
        assert_eq!(
            v.text(),
            "Too hot: -F1 reaches 52 °C at the surface, 3 K over its air limit."
        );
        let v = with(vec![air(52.0, Status::Marginal, Some(2.0), Some(-3.0))]).unwrap();
        assert!(
            v.text()
                .contains("2 K under its air limit (its surface is 52 °C)"),
            "{}",
            v.text()
        );
        // The surface rating tighter than the air one: the old words.
        let mut d = air(52.0, Status::Ok, Some(3.0), Some(2.0));
        d.rated_max_surface_c = Some(55.0);
        let v = with(vec![d]).unwrap();
        assert_eq!(v.text(), "Fine. Hottest -F1 52 °C, 3 K under its limit.");
    }

    #[test]
    fn a_tight_device_says_where_the_uncertainty_band_goes() {
        let v = with(vec![dev(4, 70.0, Status::Marginal, Some(2.0), Some(-3.0))]).unwrap();
        assert_eq!(v.tone, Tone::Tight);
        assert!(v.text().contains("2 K under its limit at 70 °C"));
        assert!(v.text().contains("reaches 3 K over"));
    }

    #[test]
    fn under_half_a_kelvin_claims_no_side_of_the_limit() {
        let v = with(vec![dev(1, 83.0, Status::Marginal, Some(0.2), Some(-2.0))]).unwrap();
        assert_eq!(
            v.text(),
            "Tight: -F1 is at its limit (83 °C), but the model's uncertainty band reaches 2 K over."
        );
        let v = with(vec![dev(1, 83.0, Status::Ok, Some(0.3), Some(0.1))]).unwrap();
        assert_eq!(v.text(), "Fine. Hottest -F1 83 °C, at its limit.");
        let v = with(vec![dev(1, 83.0, Status::Over, Some(-0.3), Some(-1.0))]).unwrap();
        assert_eq!(v.text(), "Too hot: -F1 reaches 83 °C, just over its limit.");
    }

    #[test]
    fn devices_without_limits_are_mentioned_not_judged() {
        let v = with(vec![
            dev(1, 50.0, Status::Ok, Some(20.0), Some(20.0)),
            dev(2, 95.0, Status::NoLimit, None, None),
        ])
        .unwrap();
        assert!(
            v.text().ends_with("1 device has no limit data."),
            "{}",
            v.text()
        );
        let v = with(vec![dev(2, 95.0, Status::NoLimit, None, None)]).unwrap();
        assert_eq!(v.tone, Tone::Unknown);
        assert!(v.text().contains("cannot be judged") && v.text().contains("95 °C"));
    }

    #[test]
    fn no_devices_means_no_verdict_and_no_losses_means_nothing_to_judge() {
        assert!(with(vec![]).is_none());
        let mut d = dev(1, 30.0, Status::Ok, Some(50.0), Some(50.0));
        d.loss_w = 0.0;
        assert_eq!(with(vec![d]).unwrap().tone, Tone::Unknown);
    }

    #[test]
    fn a_good_result_that_did_not_converge_is_not_called_fine() {
        let mut s = snapshot();
        s.devices = vec![dev(1, 40.0, Status::Ok, Some(20.0), Some(15.0))];
        s.progress.converged = false;
        let text = verdict(&s, &tag).unwrap().text();
        assert!(text.starts_with(NOT_FINAL), "{text}");
        assert!(!text.contains("Fine"), "{text}");
        assert!(text.contains("hottest so far -F1"), "{text}");
    }

    #[test]
    fn a_run_that_did_not_converge_is_never_a_firm_verdict() {
        let mut s = snapshot();
        s.devices = vec![dev(1, 87.0, Status::Over, Some(-1.0), Some(-3.0))];
        s.progress.converged = false;
        let v = verdict(&s, &tag).unwrap();
        assert!(!v.firm);
        assert!(v.text().starts_with(NOT_FINAL), "{}", v.text());
        assert!(
            v.text().contains("Too hot: -F1"),
            "the finding is still said"
        );
        s.progress.converged = true;
        let v = verdict(&s, &tag).unwrap();
        assert!(v.firm);
        assert!(!v.text().contains("Not converged"));
    }
}
