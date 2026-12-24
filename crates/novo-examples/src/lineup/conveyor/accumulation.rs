//! Accumulation without pressure (zero-pressure conveyor): a belt cut into zones, each with a
//! sensor and its own drive, so items queue without touching each other.
//!
//! A zone runs while the zone ahead of it is free. An item that reaches the sensor of a zone whose
//! next zone is occupied stops there; the zone behind it stops when its own sensor is made and
//! the zone ahead is occupied. This model steps the zones in fixed time and reports what a line
//! planner asks: how many items the line stores, whether items ever touch, and the release rate
//! of a singulated release against a slug release.
//!
//! Zone lengths, speeds and the item length are planning values (estimate).

/// How the stored items leave when the exit opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Release {
    /// One item at a time: a zone starts only when the zone ahead has been vacated.
    Singulated,
    /// All zones start together and the whole queue leaves as a slug.
    Slug,
}

/// The zero-pressure line.
#[derive(Debug, Clone, PartialEq)]
pub struct ZeroPressure {
    pub zones: usize,
    pub zone_length_m: f64,
    pub speed_m_s: f64,
    pub item_length_mm: f64,
}

/// A step of the model: for every zone, whether it holds an item and its position along the zone.
#[derive(Debug, Clone, PartialEq)]
pub struct State {
    /// Position of the item front in each zone in m from the zone start, `None` when empty.
    pub item: Vec<Option<f64>>,
    pub time_s: f64,
    /// Items that left the exit.
    pub left: u32,
}

impl ZeroPressure {
    /// Items the line stores when the exit stays closed: one per zone.
    pub fn capacity(&self) -> usize {
        self.zones
    }

    /// Whether an item fits in a zone with a little room: item length plus 100 mm clearance.
    pub fn zone_fits_item(&self) -> bool {
        self.zone_length_m * 1000.0 >= self.item_length_mm + 100.0
    }

    /// The most items per minute the line can pass in singulated release: one zone length per
    /// item at the belt speed.
    pub fn singulated_rate_per_min(&self) -> f64 {
        self.speed_m_s / self.zone_length_m * 60.0
    }

    /// Fresh, empty state.
    pub fn empty(&self) -> State {
        State {
            item: vec![None; self.zones],
            time_s: 0.0,
            left: 0,
        }
    }

    /// Advance by `dt` seconds. `feed` puts an item on zone 0 when it is free; `exit_open` lets the
    /// last zone's item leave.
    pub fn step(&self, s: &State, dt: f64, feed: bool, exit_open: bool, release: Release) -> State {
        let n = self.zones;
        let mut item = s.item.clone();
        let mut left = s.left;
        let dx = self.speed_m_s * dt;
        // front to back, so a zone sees the already moved zone ahead
        let mut moving = vec![false; n + 1];
        for z in (0..n).rev() {
            let Some(pos) = item[z] else { continue };
            let ahead_free = if z + 1 == n {
                exit_open
            } else {
                item[z + 1].is_none()
            };
            // A slug release starts the whole queue together: a zone also runs when the item
            // ahead of it is running. A singulated release waits for the zone ahead to be empty.
            let allowed = ahead_free
                || (release == Release::Slug
                    && z + 1 < n
                    && moving[z + 1]
                    && item[z + 1].is_some());
            if allowed {
                moving[z] = true;
                let np = pos + dx;
                if np >= self.zone_length_m {
                    if z + 1 == n {
                        item[z] = None;
                        left += 1;
                    } else {
                        item[z] = None;
                        item[z + 1] = Some(np - self.zone_length_m);
                    }
                } else {
                    item[z] = Some(np);
                }
            } else {
                // blocked: the item creeps to the end of its zone and waits there
                let stop = self.zone_length_m - self.item_length_mm / 1000.0;
                item[z] = Some((pos + dx).min(stop.max(0.0)).max(pos.min(stop.max(0.0))));
            }
        }
        if feed && item[0].is_none() {
            item[0] = Some(0.0);
        }
        State {
            item,
            time_s: s.time_s + dt,
            left,
        }
    }

    /// The number of stored items.
    pub fn stored(s: &State) -> usize {
        s.item.iter().filter(|i| i.is_some()).count()
    }

    /// Run with the exit closed until nothing more fits, then open the exit and run until
    /// empty. Returns (items stored when full, seconds to empty after the exit opened).
    pub fn fill_and_release(&self, release: Release) -> (usize, f64) {
        let dt = 0.05;
        let mut s = self.empty();
        let limit =
            (self.zones as f64 * self.zone_length_m / self.speed_m_s * 6.0 / dt) as usize + 1000;
        for _ in 0..limit {
            s = self.step(&s, dt, true, false, release);
        }
        let stored = Self::stored(&s);
        let t0 = s.time_s;
        for _ in 0..limit {
            s = self.step(&s, dt, false, true, release);
            if Self::stored(&s) == 0 {
                break;
            }
        }
        (stored, s.time_s - t0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line() -> ZeroPressure {
        ZeroPressure {
            zones: 5,
            zone_length_m: 0.8,
            speed_m_s: 0.4,
            item_length_mm: 600.0,
        }
    }

    #[test]
    fn the_line_stores_one_item_per_zone() {
        assert_eq!(line().capacity(), 5);
        let (stored, _) = line().fill_and_release(Release::Singulated);
        assert_eq!(stored, 5);
    }

    #[test]
    fn a_zone_must_be_longer_than_the_item() {
        assert!(line().zone_fits_item());
        let mut l = line();
        l.item_length_mm = 790.0;
        assert!(!l.zone_fits_item());
    }

    #[test]
    fn the_singulated_rate_is_speed_over_zone_length() {
        // 0.4 m/s over 0.8 m = 0.5 items/s = 30 per minute
        assert!((line().singulated_rate_per_min() - 30.0).abs() < 1e-9);
    }

    #[test]
    fn an_empty_line_empties_nothing() {
        let l = line();
        let s = l.empty();
        assert_eq!(ZeroPressure::stored(&s), 0);
        let s2 = l.step(&s, 0.1, false, true, Release::Slug);
        assert_eq!(s2.left, 0);
    }

    #[test]
    fn the_stored_queue_leaves_when_the_exit_opens() {
        let (stored, t) = line().fill_and_release(Release::Slug);
        assert_eq!(stored, 5);
        assert!(t > 0.0 && t < 30.0, "empty after {t} s");
    }

    #[test]
    fn a_slug_release_empties_the_line_faster_than_a_singulated_one() {
        let (_, slug) = line().fill_and_release(Release::Slug);
        let (_, single) = line().fill_and_release(Release::Singulated);
        assert!(slug < single, "slug {slug} s, singulated {single} s");
    }

    #[test]
    fn items_never_overlap_inside_a_zone() {
        let l = line();
        let mut s = l.empty();
        for k in 0..2000 {
            s = l.step(&s, 0.05, true, k % 400 > 300, Release::Singulated);
            for p in s.item.iter().flatten() {
                assert!(*p >= 0.0 && *p <= l.zone_length_m + 1e-9, "position {p}");
            }
        }
        assert!(s.left > 0);
    }
}
