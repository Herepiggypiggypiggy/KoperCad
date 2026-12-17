//! Colours of the heat view: the "ember" temperature ramp, a diverging ramp
//! for differences and the status mapping of device badges.
//!
//! Plain `[u8; 3]` sRGB so the pure `novo-heatview` engine and the renderers
//! can share it without a UI dependency. Spec: `docs/design/thermal-visuals.md`.

/// Ten stops of the "ember" temperature ramp, cold to hot. Lightness rises
/// monotonically, so the picture survives greyscale and common colour-vision
/// deficiencies; the first stop is lifted off the dark surface, the last is
/// kept off pure white. Its cool end is violet.
pub const RAMP: [[u8; 3]; 10] = [
    [0x1F, 0x0C, 0x48],
    [0x3B, 0x0F, 0x70],
    [0x5F, 0x18, 0x7F],
    [0x8C, 0x29, 0x81],
    [0xB6, 0x36, 0x79],
    [0xDE, 0x49, 0x68],
    [0xF7, 0x70, 0x5C],
    [0xFE, 0x9F, 0x6D],
    [0xFE, 0xCF, 0x92],
    [0xFC, 0xFD, 0xBF],
];

/// Ten stops of the "cividis" ramp (blue to yellow, no violet, made to read
/// the same with common colour-vision deficiencies; stops after the
/// matplotlib map, CC0), cold to hot, the first stop lifted off the dark
/// surface.
pub const CIVIDIS: [[u8; 3]; 10] = [
    [0x0A, 0x2A, 0x5C],
    [0x12, 0x35, 0x70],
    [0x3B, 0x49, 0x6C],
    [0x57, 0x5D, 0x6D],
    [0x70, 0x71, 0x73],
    [0x8A, 0x86, 0x78],
    [0xA6, 0x9D, 0x75],
    [0xC4, 0xB5, 0x6C],
    [0xE4, 0xCF, 0x5B],
    [0xFE, 0xE8, 0x38],
];

/// Greys, dark to light: for print, and for anyone who wants no hue at all.
pub const GREY: [[u8; 3]; 2] = [[0x2A, 0x2B, 0x2E], [0xF2, 0xF2, 0xEE]];

/// The colours of the temperature scale (and the matching air speed scale)
/// the person picks in the Heat panel, Display, Colours. A per-user choice;
/// the map never changes a number, only how it is painted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HeatMap {
    /// Blue to yellow, no violet (the default).
    #[default]
    Cividis,
    /// The earlier violet to cream ramp.
    Ember,
    /// Dark to light grey.
    Grey,
}

impl HeatMap {
    pub const ALL: [HeatMap; 3] = [HeatMap::Cividis, HeatMap::Ember, HeatMap::Grey];

    /// The id kept in the settings file.
    pub fn id(self) -> &'static str {
        match self {
            HeatMap::Cividis => "cividis",
            HeatMap::Ember => "ember",
            HeatMap::Grey => "grey",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            HeatMap::Cividis => "Cividis",
            HeatMap::Ember => "Ember",
            HeatMap::Grey => "Grey",
        }
    }

    /// The map of a settings id; empty and unknown ids are the default.
    pub fn from_id(id: &str) -> HeatMap {
        HeatMap::ALL
            .into_iter()
            .find(|m| m.id() == id)
            .unwrap_or_default()
    }

    fn stops(self) -> &'static [[u8; 3]] {
        match self {
            HeatMap::Cividis => &CIVIDIS,
            HeatMap::Ember => &RAMP,
            HeatMap::Grey => &GREY,
        }
    }

    /// The temperature colour at `t` in 0 (coldest) to 1 (hottest).
    pub fn ramp(self, t: f32) -> [u8; 3] {
        lerp_stops(self.stops(), t)
    }

    /// The air speed colour at `t` in 0 (still) to 1 (fastest): always clear
    /// of the temperature map in use, so the two never read as one scale.
    pub fn speed(self, t: f32) -> [u8; 3] {
        let stops: &[(f32, [u8; 3])] = match self {
            // Against cividis (blue, olive, yellow): a teal to mint run.
            HeatMap::Cividis => &[
                (0.0, [0x1E, 0x8A, 0xA0]),
                (0.5, [0x2F, 0xC4, 0x9A]),
                (1.0, [0xC8, 0xF7, 0xDC]),
            ],
            // Against ember and grey: medium blue through cyan and green to lime.
            HeatMap::Ember | HeatMap::Grey => &[
                (0.0, [60, 120, 255]),
                (0.4, [20, 200, 230]),
                (0.75, [60, 215, 110]),
                (1.0, [205, 240, 40]),
            ],
        };
        let t = if t.is_nan() { 0.0 } else { t.clamp(0.0, 1.0) };
        let k = stops
            .windows(2)
            .position(|w| t <= w[1].0)
            .unwrap_or(stops.len() - 2);
        let (a, b) = (stops[k], stops[k + 1]);
        let f = (t - a.0) / (b.0 - a.0);
        let mix = |i: usize| (a.1[i] as f32 + (b.1[i] as f32 - a.1[i] as f32) * f).round() as u8;
        [mix(0), mix(1), mix(2)]
    }
}

static CURRENT: AtomicU8 = AtomicU8::new(0);

/// The map in use (one per program run: what the Heat panel's Colours says).
pub fn map() -> HeatMap {
    HeatMap::ALL[CURRENT.load(Ordering::Relaxed) as usize % HeatMap::ALL.len()]
}

/// Uses `map` from now on.
pub fn set_map(map: HeatMap) {
    let i = HeatMap::ALL.iter().position(|m| *m == map).unwrap_or(0);
    CURRENT.store(i as u8, Ordering::Relaxed);
}

/// Diverging ramp for "B minus A": cool steel, a neutral middle, ember.
pub const DIVERGING: [[u8; 3]; 5] = [
    [0x3E, 0x6F, 0xA8],
    [0x8F, 0xA8, 0xC8],
    [0x5A, 0x58, 0x55],
    [0xF7, 0x70, 0x5C],
    [0xFC, 0xFD, 0xBF],
];

use std::sync::atomic::{AtomicU8, Ordering};

/// Entries in a lookup table.
pub const LUT_SIZE: usize = 256;

fn lerp_stops(stops: &[[u8; 3]], t: f32) -> [u8; 3] {
    let t = if t.is_nan() { 0.0 } else { t.clamp(0.0, 1.0) };
    let x = t * (stops.len() - 1) as f32;
    let i = (x.floor() as usize).min(stops.len() - 2);
    let f = x - i as f32;
    let mut out = [0u8; 3];
    for (k, o) in out.iter_mut().enumerate() {
        let (a, b) = (stops[i][k] as f32, stops[i + 1][k] as f32);
        *o = (a + (b - a) * f).round() as u8;
    }
    out
}

/// Temperature colour at `t` in 0 (coldest) to 1 (hottest) on the map in use;
/// NaN is cold.
pub fn ramp(t: f32) -> [u8; 3] {
    map().ramp(t)
}

/// Air speed colour at `t` in 0 (still) to 1 (fastest) on the map in use.
pub fn speed(t: f32) -> [u8; 3] {
    map().speed(t)
}

/// Difference colour at `t` in 0 (most negative) to 1 (most positive); 0.5
/// is no change.
pub fn diverging(t: f32) -> [u8; 3] {
    lerp_stops(&DIVERGING, t)
}

/// The temperature ramp as a [`LUT_SIZE`] entry lookup table.
pub fn ramp_lut() -> Vec<[u8; 3]> {
    lut_of(map())
}

/// A map as a [`LUT_SIZE`] entry lookup table.
pub fn lut_of(map: HeatMap) -> Vec<[u8; 3]> {
    (0..LUT_SIZE)
        .map(|i| map.ramp(i as f32 / (LUT_SIZE - 1) as f32))
        .collect()
}

/// Verdict of a device against its limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// No limit known: neutral dot, no judgement.
    Unknown,
    Ok,
    Near,
    Over,
}

/// Verdict from the share of the allowed temperature rise used: below 80%
/// is fine, up to 100% is near, above is over. `ambient`, `value` and
/// `limit` in degrees C.
pub fn verdict(ambient: f64, value: f64, limit: Option<f64>) -> Verdict {
    let Some(limit) = limit else {
        return Verdict::Unknown;
    };
    let allowed = limit - ambient;
    if allowed <= 0.0 {
        return if value > limit {
            Verdict::Over
        } else {
            Verdict::Near
        };
    }
    let share = (value - ambient) / allowed;
    if share > 1.0 {
        Verdict::Over
    } else if share >= 0.8 {
        Verdict::Near
    } else {
        Verdict::Ok
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luma(c: [u8; 3]) -> f32 {
        let lin = |v: u8| {
            let s = v as f32 / 255.0;
            if s <= 0.04045 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * lin(c[0]) + 0.7152 * lin(c[1]) + 0.0722 * lin(c[2])
    }

    #[test]
    fn every_map_rises_in_lightness() {
        for m in HeatMap::ALL {
            let lut = lut_of(m);
            for w in lut.windows(2) {
                assert!(
                    luma(w[1]) >= luma(w[0]) - 1e-4,
                    "{:?}: {:?} then {:?}",
                    m,
                    w[0],
                    w[1]
                );
            }
            assert!(luma(lut[255]) > 3.0 * luma(lut[0]), "{m:?}");
        }
    }

    #[test]
    fn ends_clamp() {
        for m in HeatMap::ALL {
            let stops = m.stops();
            assert_eq!(m.ramp(0.0), stops[0]);
            assert_eq!(m.ramp(1.0), *stops.last().unwrap());
            assert_eq!(m.ramp(-3.0), stops[0]);
            assert_eq!(m.ramp(9.0), *stops.last().unwrap());
            assert_eq!(m.ramp(f32::NAN), stops[0]);
        }
    }

    #[test]
    fn the_default_has_no_violet() {
        assert_eq!(HeatMap::default(), HeatMap::Cividis);
        let violet = |c: &[u8; 3]| {
            let [r, g, b] = c.map(i32::from);
            r > g + 30 && b > g + 30
        };
        assert!(!lut_of(HeatMap::Cividis).iter().any(violet));
        assert!(lut_of(HeatMap::Ember).iter().any(violet));
    }

    #[test]
    fn ids_round_trip_and_unknown_is_the_default() {
        for m in HeatMap::ALL {
            assert_eq!(HeatMap::from_id(m.id()), m);
        }
        assert_eq!(HeatMap::from_id(""), HeatMap::Cividis);
        assert_eq!(HeatMap::from_id("nonsense"), HeatMap::Cividis);
    }

    #[test]
    fn the_speed_scale_stays_clear_of_the_temperature_scale() {
        for m in HeatMap::ALL {
            let temp = lut_of(m);
            for i in 0..=20 {
                let s = m.speed(i as f32 / 20.0);
                let nearest = temp
                    .iter()
                    .map(|c| {
                        (0..3)
                            .map(|k| (c[k] as i32 - s[k] as i32).abs())
                            .sum::<i32>()
                    })
                    .min()
                    .unwrap();
                assert!(
                    nearest > 40,
                    "{m:?} speed {i}/20 {s:?} is {nearest} from the map"
                );
            }
        }
    }

    #[test]
    fn ramp_is_not_the_accent() {
        let accent = [0xC8, 0x8A, 0x5E];
        let near = |a: [u8; 3], b: [u8; 3]| {
            a.iter()
                .zip(b)
                .map(|(x, y)| (*x as i32 - y as i32).abs())
                .sum::<i32>()
                < 20
        };
        for m in HeatMap::ALL {
            assert!(lut_of(m).iter().all(|c| !near(*c, accent)), "{m:?}");
        }
    }

    #[test]
    fn diverging_middle_is_neutral() {
        let m = diverging(0.5);
        assert!(m.iter().max().unwrap() - m.iter().min().unwrap() < 12);
        assert_eq!(diverging(0.0), DIVERGING[0]);
    }

    #[test]
    fn verdicts_follow_the_share_of_allowed_rise() {
        assert_eq!(verdict(35.0, 40.0, None), Verdict::Unknown);
        assert_eq!(verdict(35.0, 55.0, Some(70.0)), Verdict::Ok); // 57%
        assert_eq!(verdict(35.0, 66.0, Some(70.0)), Verdict::Near); // 89%
        assert_eq!(verdict(35.0, 70.0, Some(70.0)), Verdict::Near); // exactly 100%
        assert_eq!(verdict(35.0, 71.0, Some(70.0)), Verdict::Over);
        assert_eq!(verdict(75.0, 71.0, Some(70.0)), Verdict::Over); // limit below ambient
    }
}
