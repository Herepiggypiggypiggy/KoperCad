//! Dimensions on a page: the distance between two points, with help lines, arrows and the number.
//!
//! A dimension is a [`PageShape`] of the kind [`ShapeKind::Dimension`](crate::page_shape::ShapeKind).
//! The number is always the measured distance; words typed on it follow the number and never take
//! its place, so a dimension cannot say something else than what is drawn.

use serde::{Deserialize, Serialize};

use crate::page_shape::PageShape;

/// Which distance between the two points is measured.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Along {
    /// From point to point.
    #[default]
    Straight,
    /// From left to right only.
    Across,
    /// From top to bottom only.
    Down,
}

impl Along {
    pub const ALL: [Along; 3] = [Self::Straight, Self::Across, Self::Down];

    pub fn label(self) -> &'static str {
        match self {
            Self::Straight => "Straight",
            Self::Across => "Across",
            Self::Down => "Down",
        }
    }
}

/// How a dimension measures.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Measure {
    #[serde(default)]
    pub along: Along,
    /// How far the line stands from what it measures, in mm on paper: above and to the left, or on
    /// the other side when negative.
    #[serde(default = "default_away")]
    pub away_mm: f64,
    /// The scale 1 : n of the drawing it is on.
    #[serde(default = "default_scale")]
    pub scale: f64,
}

fn default_away() -> f64 {
    8.0
}

fn default_scale() -> f64 {
    1.0
}

impl Default for Measure {
    fn default() -> Self {
        Measure {
            along: Along::default(),
            away_mm: default_away(),
            scale: default_scale(),
        }
    }
}

/// How long the arrows are, in mm.
const ARROW_MM: f64 = 2.5;
/// The gap between a measured point and its help line, in mm.
const GAP_MM: f64 = 1.0;
/// How far a help line goes past the dimension line, in mm.
const PAST_MM: f64 = 1.5;

/// A dimension worked out, in mm from the place of the text.
#[derive(Debug, Clone, PartialEq)]
pub struct Dimension {
    /// The line with the arrows, in reading direction.
    pub line: [[f64; 2]; 2],
    /// The line from each measured point to the dimension line; none when it is on it.
    pub help: Vec<[[f64; 2]; 2]>,
    /// The measured distance on paper.
    pub paper_mm: f64,
    /// The number: the distance on paper times the scale.
    pub number: String,
    /// Where the number stands, above the middle of the line.
    pub words_at: [f64; 2],
    /// The angle of the number in radians, clockwise on screen, never upside down.
    pub turn: f64,
}

/// `mm` with one decimal at most.
fn number(mm: f64) -> String {
    let text = format!("{mm:.1}");
    text.strip_suffix(".0").map_or(text.clone(), str::to_owned)
}

impl PageShape {
    /// The shape as it lies on the page after a turn, for the kinds whose words and sides depend on
    /// what is up: `to` is the far point after the turn, `quarter` whether across became down.
    pub fn turned_to(&self, to: [f64; 2], quarter: bool) -> PageShape {
        let mut out = PageShape { to, ..self.clone() };
        if quarter && let Some(measure) = &mut out.measure {
            measure.along = match measure.along {
                Along::Straight => Along::Straight,
                Along::Across => Along::Down,
                Along::Down => Along::Across,
            };
        }
        out
    }

    /// The dimension between the two points of the shape.
    pub fn dimension(&self) -> Dimension {
        let measure = self.measure.unwrap_or_default();
        let to = self.to;
        // The direction in which the number reads: to the right, or from bottom to top.
        let u = match measure.along {
            Along::Across => [1.0, 0.0],
            Along::Down => [0.0, -1.0],
            Along::Straight => {
                let length = to[0].hypot(to[1]);
                if length <= 0.0 {
                    [1.0, 0.0]
                } else {
                    let u = [to[0] / length, to[1] / length];
                    let backwards = u[0] < -1e-6 || (u[0].abs() <= 1e-6 && u[1] > 0.0);
                    if backwards { [-u[0], -u[1]] } else { u }
                }
            }
        };
        // Up from the words, or left of words that read from bottom to top.
        let n = [u[1], -u[0]];
        let dot = |a: [f64; 2], b: [f64; 2]| a[0] * b[0] + a[1] * b[1];
        // Past the outer one of the two points, on the side it stands.
        let side = if measure.away_mm < 0.0 { -1.0 } else { 1.0 };
        let level = (dot(to, n) * side).max(0.0) * side + measure.away_mm;
        let foot = |p: [f64; 2]| {
            let up = level - dot(p, n);
            [p[0] + n[0] * up, p[1] + n[1] * up]
        };
        let mut ends = [[0.0, 0.0], to];
        if dot(to, u) < 0.0 {
            ends.reverse();
        }
        let line = ends.map(foot);
        let help = ends
            .into_iter()
            .filter_map(|p| {
                let far = level - dot(p, n);
                (far.abs() > GAP_MM).then(|| {
                    let at = |d: f64| [p[0] + n[0] * d, p[1] + n[1] * d];
                    [at(GAP_MM * far.signum()), at(far + PAST_MM * far.signum())]
                })
            })
            .collect();
        let paper_mm = dot(to, u).abs();
        Dimension {
            words_at: [
                (line[0][0] + line[1][0]) / 2.0 + n[0],
                (line[0][1] + line[1][1]) / 2.0 + n[1],
            ],
            line,
            help,
            paper_mm,
            number: number(paper_mm * measure.scale),
            turn: u[1].atan2(u[0]),
        }
    }
}

impl Dimension {
    /// Every line to draw.
    pub fn strokes(&self) -> Vec<Vec<[f64; 2]>> {
        let [a, b] = self.line;
        let mut out: Vec<Vec<[f64; 2]>> = self.help.iter().map(|h| h.to_vec()).collect();
        let length = self.paper_mm;
        if length <= 0.0 {
            return out;
        }
        let u = [(b[0] - a[0]) / length, (b[1] - a[1]) / length];
        // Where there is no room for both arrows they point inward from outside.
        let inside = length >= ARROW_MM * 3.0;
        let along =
            |p: [f64; 2], d: f64, s: f64| [p[0] + u[0] * d - u[1] * s, p[1] + u[1] * d + u[0] * s];
        if inside {
            out.push(vec![a, b]);
        } else {
            out.push(vec![
                along(a, -ARROW_MM * 2.0, 0.0),
                along(b, ARROW_MM * 2.0, 0.0),
            ]);
        }
        let back = if inside { ARROW_MM } else { -ARROW_MM };
        let half = ARROW_MM * 0.2;
        out.push(vec![along(a, back, half), a, along(a, back, -half)]);
        out.push(vec![along(b, -back, half), b, along(b, -back, -half)]);
        out
    }

    /// The number with the words typed on the dimension after it.
    pub fn said(&self, words: &str) -> String {
        format!("{} {}", self.number, words.trim())
            .trim_end()
            .to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::page_shape::ShapeKind;

    fn between(to: [f64; 2], along: Along, away_mm: f64, scale: f64) -> PageShape {
        let mut shape = PageShape::new(ShapeKind::Dimension, to);
        shape.measure = Some(Measure {
            along,
            away_mm,
            scale,
        });
        shape
    }

    fn near(a: [f64; 2], b: [f64; 2]) -> bool {
        (a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9
    }

    #[test]
    fn the_number_is_the_distance_at_the_scale_of_the_drawing() {
        assert_eq!(
            between([30.0, 40.0], Along::Straight, 8.0, 1.0)
                .dimension()
                .number,
            "50"
        );
        assert_eq!(
            between([30.0, 40.0], Along::Across, 8.0, 10.0)
                .dimension()
                .number,
            "300"
        );
        assert_eq!(
            between([-30.0, 40.0], Along::Down, 8.0, 0.5)
                .dimension()
                .number,
            "20"
        );
        assert_eq!(
            between([12.34, 0.0], Along::Across, 8.0, 1.0)
                .dimension()
                .number,
            "12.3"
        );
        let d = between([30.0, 0.0], Along::Straight, 8.0, 1.0).dimension();
        assert_eq!(
            (d.said(""), d.said("inside")),
            ("30".into(), "30 inside".into())
        );
    }

    #[test]
    fn the_line_stands_clear_of_both_points_and_reads_upright() {
        // Drawn from right to left, the far point lower: the line is above the higher point.
        let d = between([-60.0, 20.0], Along::Across, 8.0, 1.0).dimension();
        assert!(near(d.line[0], [-60.0, -8.0]) && near(d.line[1], [0.0, -8.0]));
        assert_eq!(d.turn, 0.0);
        assert!(d.words_at[1] < -8.0);
        // On the other side: below the lower point.
        let d = between([-60.0, 20.0], Along::Across, -8.0, 1.0).dimension();
        assert!(near(d.line[0], [-60.0, 28.0]));
        // Down reads from bottom to top, left of what it measures.
        let d = between([0.0, 50.0], Along::Straight, 8.0, 1.0).dimension();
        assert!(near(d.line[0], [-8.0, 50.0]) && near(d.line[1], [-8.0, 0.0]));
        assert!((d.turn + std::f64::consts::FRAC_PI_2).abs() < 1e-9);
        // Never upside down, whichever way it was drawn.
        for to in [
            [50.0, 50.0],
            [-50.0, 50.0],
            [50.0, -50.0],
            [-50.0, -50.0],
            [0.0, -50.0],
        ] {
            let turn = between(to, Along::Straight, 8.0, 1.0).dimension().turn;
            assert!(
                turn.abs() <= std::f64::consts::FRAC_PI_2 + 1e-9,
                "{to:?} {turn}"
            );
        }
    }

    #[test]
    fn help_lines_start_clear_of_the_points_and_arrows_fit() {
        let d = between([60.0, 0.0], Along::Straight, 8.0, 1.0).dimension();
        assert_eq!(d.help.len(), 2);
        assert!(near(d.help[0][0], [0.0, -1.0]) && near(d.help[0][1], [0.0, -9.5]));
        assert_eq!(d.strokes().len(), 5);
        // No room between the points: the arrows stand outside.
        let small = between([4.0, 0.0], Along::Straight, 8.0, 1.0).dimension();
        let line = &small.strokes()[2];
        assert!(line[0][0] < 0.0 && line[1][0] > 4.0);
        // On the points themselves there is nothing to help.
        assert!(
            between([60.0, 0.0], Along::Straight, 0.0, 1.0)
                .dimension()
                .help
                .is_empty()
        );
    }

    #[test]
    fn a_dimension_reads_back_and_a_bad_scale_does_not() {
        let shape = between([60.0, 0.0], Along::Down, -4.0, 10.0);
        assert_eq!(PageShape::parse(&shape.to_text()), Some(shape));
        let bad = between([60.0, 0.0], Along::Down, f64::NAN, 10.0);
        assert_eq!(PageShape::parse(&bad.to_text()), None);
    }
}
