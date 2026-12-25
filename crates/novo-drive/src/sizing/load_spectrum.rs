//! Load spectrum sheet of a hoist (crane kit): the mean-cube load factor of a list of lifts.
//!
//! The person lists the loads that are lifted and how often (lifts per hour or per shift: only the
//! ratio counts). The sheet gives each load as a share of the rated load, the share of all lifts
//! and the mean-cube factor `sum(share_of_lifts x (load / rated)^3)`, the usual way to put a
//! mixed duty into one number. It does NOT name a class: the class limits come from standards we
//! do not hold, so the report says the class was not judged. A planning aid.

use crate::error::{self, InputError};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lift {
    pub load_kg: f64,
    /// How many of these lifts (any consistent unit).
    pub count: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Spectrum {
    pub rated_kg: f64,
    pub total_count: f64,
    /// Per input lift: share of the rated load and share of all lifts.
    pub rows: Vec<(f64, f64)>,
    pub mean_cube: f64,
}

pub fn load_spectrum(rated_kg: f64, lifts: &[Lift]) -> Result<Spectrum, InputError> {
    error::positive("rated_kg", rated_kg)?;
    let mut total = 0.0;
    for l in lifts {
        error::non_negative("load_kg", l.load_kg)?;
        error::non_negative("count", l.count)?;
        if l.load_kg > rated_kg {
            return Err(InputError::Inconsistent {
                what: "a listed load is above the rated load",
            });
        }
        total += l.count;
    }
    if total <= 0.0 {
        return Err(InputError::Inconsistent {
            what: "no lifts are listed",
        });
    }
    let rows: Vec<(f64, f64)> = lifts
        .iter()
        .map(|l| (l.load_kg / rated_kg, l.count / total))
        .collect();
    let mean_cube = rows.iter().map(|(p, s)| s * p * p * p).sum();
    Ok(Spectrum {
        rated_kg,
        total_count: total,
        rows,
        mean_cube,
    })
}

impl Spectrum {
    pub fn report(&self) -> String {
        let mut out = String::from("Load spectrum sheet (a planning aid; not a design approval)\n");
        out.push_str(&format!("Rated load: {:.0} kg\n", self.rated_kg));
        for (p, s) in &self.rows {
            out.push_str(&format!(
                "Load {:.0} % of rated: {:.1} % of the lifts\n",
                p * 100.0,
                s * 100.0
            ));
        }
        out.push_str(&format!("Mean-cube factor: {:.3}\n", self.mean_cube));
        out.push_str("Class: not judged, the class limits are not in this kit\n");
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mean_cube_matches_the_hand_calculation() {
        // Half the lifts at the rated load, half at half of it: 0.5 x 1 + 0.5 x 0.125 = 0.5625.
        let s = load_spectrum(
            1000.0,
            &[
                Lift {
                    load_kg: 1000.0,
                    count: 10.0,
                },
                Lift {
                    load_kg: 500.0,
                    count: 10.0,
                },
            ],
        )
        .unwrap();
        assert!((s.mean_cube - 0.5625).abs() < 1e-12);
        assert!(s.report().contains("Class: not judged"));
    }

    #[test]
    fn a_load_above_the_rating_or_no_lifts_is_refused() {
        assert!(
            load_spectrum(
                100.0,
                &[Lift {
                    load_kg: 120.0,
                    count: 1.0
                }]
            )
            .is_err()
        );
        assert!(load_spectrum(100.0, &[]).is_err());
        assert!(
            load_spectrum(
                100.0,
                &[Lift {
                    load_kg: 50.0,
                    count: 0.0
                }]
            )
            .is_err()
        );
    }
}
