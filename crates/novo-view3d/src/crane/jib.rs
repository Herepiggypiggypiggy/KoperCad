//! The slewing jib crane picture: a mast on a foundation, the slew ring, a jib (a box girder) that
//! turns about the mast with a counterweight, and the generic crane's trolley, drum, rope, hook
//! block and load riding on it at the outreach.
//!
//! The hoist parts are the ones of the generic crane: the generic crane is built for a girder
//! as long as the jib (along +z, the jib at slew angle 0), the parts that belong to the trolley
//! and the hook are kept, the runway, end trucks, columns and the girder are dropped, and the kept
//! parts are turned about the mast's vertical axis by the slew angle. So the rope, the swing, the
//! limit flags and the user's own hoist unit work as they do for the bridge crane.
//!
//! The slew angle is clockwise seen from above, 0 with the jib along +z. Model, not a design: the
//! proportions are generic, the jib is a straight box girder (no tie rod), and the mast is a
//! single column.

use super::*;
use crate::crane::CraneLayout;

/// The size of the jib and its mast, in metres. The hook height, the load and the hoist limit
/// marks come from the generic [`CraneLayout`] and [`CraneState`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JibLayout {
    /// Length of the jib from the mast axis to its free end, m.
    pub reach_m: f32,
    /// Height of the underside of the jib above the floor, m.
    pub mast_m: f32,
}

impl Default for JibLayout {
    fn default() -> Self {
        Self {
            reach_m: 7.0,
            mast_m: 6.0,
        }
    }
}

/// What turns: the jib's angle and the end limits of the slew.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct JibState {
    /// Slew angle, radians, clockwise seen from above, 0 with the jib along +z.
    pub slew_rad: f32,
    /// Slew end limits as angles, radians, the same way round: `Upper` is the clockwise one.
    pub limits: Vec<TravelMark>,
}

const RAW_JIB: u64 = 5000;
const RAW_MAST: u64 = 5001;
const RAW_PAD: u64 = 5002;
const RAW_RING: u64 = 5003;
const RAW_COUNTERWEIGHT: u64 = 5004;
const RAW_SLEW_GEAR: u64 = 5005;
const RAW_SLEW_MOTOR: u64 = 5006;
const RAW_SLEW_FLAG: u64 = 5100;
const RAW_JIB_FLOOR: u64 = 5200;

/// The ids of the generic crane's items that stay: the trolley and what hangs from it.
fn kept(raw: u64) -> bool {
    matches!(raw, 7..=15 | 17 | 20..=29 | 34..=39 | 50..=59 | 70..=89 | 200..=999)
        || raw >= RAW_USER_HOIST
}

/// The scene for one frame. `crane` carries the hook height, the swing, the hoist limit marks,
/// the lamps and the user's hoist unit as for the bridge crane; its bridge and trolley numbers are
/// not used: the trolley stands `outreach_m` out along the jib.
pub fn build(
    layout: &CraneLayout,
    jib: &JibLayout,
    outreach_m: f32,
    crane: &CraneState,
    turn: &JibState,
) -> Scene {
    let reach = jib.reach_m.max(outreach_m + 1.5);
    // The generic crane the hoist parts are taken from: its girder is the jib (along +z at x = 0),
    // its girder bottom is the jib underside.
    let generic = CraneLayout {
        runway_m: 1.0,
        span_m: reach,
        rail_m: (jib.mast_m - size::TRUCK_HEIGHT / 1000.0).max(0.5),
        ..*layout
    };
    let state = CraneState {
        bridge_m: 0.0,
        trolley_m: outreach_m,
        bridge_limits: Vec::new(),
        trolley_limits: Vec::new(),
        ..crane.clone()
    };
    let base = build_generic(&generic, &state);
    let mut scene = Scene::new(PlateFrame {
        width: reach * 1000.0,
        height: jib.mast_m * 1000.0,
    });
    let turn_q = Quat::from_rotation_y(-turn.slew_rad);
    let others = ItemKind::Other;
    // Fixed: floor, foundation, mast.
    let half = (reach + 3.0) * 1000.0;
    scene.push(boxed(
        RAW_JIB_FLOOR,
        ItemKind::Plate,
        Vec3::new(-half, -60.0, -half),
        Vec3::new(2.0 * half, 60.0, 2.0 * half),
        FLOOR,
    ));
    scene.push(boxed(
        RAW_PAD,
        others,
        Vec3::new(-700.0, 0.0, -700.0),
        Vec3::new(1400.0, 500.0, 1400.0),
        CONCRETE,
    ));
    let jib_bottom = generic.rail_m * 1000.0 + size::TRUCK_HEIGHT;
    let ring_y = jib_bottom - 160.0;
    scene.push(part_item(
        RAW_MAST,
        others,
        Part::Beam {
            h: 450,
            b: 450,
            len: mm((ring_y - 500.0).max(1.0)),
        },
        Vec3::new(0.0, 500.0, 0.0),
        Quat::from_rotation_x(-FRAC_PI_2),
        STEEL,
    ));
    // The slew ring (a wheel with its axle upright) where the jib turns on the mast.
    scene.push(part_item(
        RAW_RING,
        others,
        Part::Wheel { dia: 1100, w: 160 },
        Vec3::new(0.0, ring_y - 80.0, 0.0),
        Quat::from_rotation_x(-FRAC_PI_2),
        WHEEL,
    ));
    // Slew end limits: upright flags on the foundation at their angles, red clockwise, amber the
    // other way.
    for (k, mark) in turn.limits.iter().enumerate() {
        let mut flag = boxed(
            RAW_SLEW_FLAG + k as u64,
            others,
            Vec3::new(-size::TRAVEL_FLAG[2] * 0.5, 500.0, 900.0),
            Vec3::new(
                size::TRAVEL_FLAG[2],
                size::TRAVEL_FLAG[1] * 0.6,
                size::TRAVEL_FLAG[0] * 0.4,
            ),
            match mark.kind {
                LimitFlag::Upper => UPPER_FLAG,
                LimitFlag::Lower => LOWER_FLAG,
            },
        );
        let q = Quat::from_rotation_y(-mark.position_m);
        flag.pose = Pose {
            translation: q * flag.pose.translation,
            rotation: q * flag.pose.rotation,
        };
        scene.push(flag);
    }
    // Turning: the jib girder, the counterweight behind the mast, the slew drive on the ring and
    // everything the generic crane carries on its trolley.
    let mut turning: Vec<Item> = vec![
        part_item(
            RAW_JIB,
            others,
            Part::BoxGirder {
                w: mm(size::GIRDER_WIDTH),
                d: mm(size::GIRDER_DEPTH),
                len: mm(reach * 1000.0 + 1200.0),
            },
            Vec3::new(0.0, jib_bottom, -1200.0),
            Quat::IDENTITY,
            GIRDER,
        ),
        boxed(
            RAW_COUNTERWEIGHT,
            others,
            Vec3::new(-450.0, jib_bottom - 100.0, -1900.0),
            Vec3::new(900.0, 700.0, 700.0),
            LOAD,
        ),
        part_item(
            RAW_SLEW_GEAR,
            others,
            Part::Gearbox {
                w: 260,
                h: 300,
                l: 260,
            },
            Vec3::new(0.0, ring_y - 300.0, -620.0),
            Quat::IDENTITY,
            GEARBOX,
        ),
        part_item(
            RAW_SLEW_MOTOR,
            others,
            Part::Motor { dia: 230, len: 460 },
            Vec3::new(0.0, ring_y - 300.0, -620.0 + 130.0),
            Quat::from_rotation_x(-FRAC_PI_2) * Quat::IDENTITY,
            MOTOR,
        ),
    ];
    for it in base.items {
        if kept(it.id.raw) {
            turning.push(it);
        }
    }
    for mut it in turning {
        it.pose = Pose {
            translation: turn_q * it.pose.translation,
            rotation: turn_q * it.pose.rotation,
        };
        scene.push(it);
    }
    scene.revision = 1;
    scene
}

/// The box around the machine (the jib, its mast and the hook) of a scene made by [`build`].
pub fn bounds(scene: &Scene) -> crate::math::Aabb {
    machine_bounds(scene)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block_xz(s: &Scene) -> (f32, f32) {
        let it = s.get(ItemId::new(ItemKind::Other, RAW_BLOCK)).unwrap();
        let b = s.world_bounds(it);
        ((b.min.x + b.max.x) * 0.5, (b.min.z + b.max.z) * 0.5)
    }

    fn at(slew: f32) -> Scene {
        build(
            &CraneLayout::default(),
            &JibLayout::default(),
            5.0,
            &CraneState::default(),
            &JibState {
                slew_rad: slew,
                limits: Vec::new(),
            },
        )
    }

    #[test]
    fn the_jib_has_no_runway_trucks_or_bridge_girder_and_does_carry_the_hook() {
        let s = at(0.0);
        for raw in [RAW_BEAM, RAW_TRUCK, RAW_GIRDER, RAW_RUNWAY_RAIL, RAW_COLUMN] {
            assert!(s.get(ItemId::new(ItemKind::Other, raw)).is_none(), "{raw}");
        }
        for raw in [
            RAW_JIB,
            RAW_MAST,
            RAW_RING,
            RAW_TROLLEY,
            RAW_DRUM,
            RAW_BLOCK,
            RAW_HOOK,
        ] {
            assert!(s.get(ItemId::new(ItemKind::Other, raw)).is_some(), "{raw}");
        }
    }

    #[test]
    fn the_hook_stays_at_the_outreach_whatever_the_angle_and_turns_clockwise_seen_from_above() {
        let (x0, z0) = block_xz(&at(0.0));
        let radius = (x0 * x0 + z0 * z0).sqrt();
        assert!(radius > 5000.0 && radius < 5900.0, "{radius}");
        for deg in [30.0f32, 90.0, 200.0, -120.0] {
            let (x, z) = block_xz(&at(deg.to_radians()));
            assert!(((x * x + z * z).sqrt() - radius).abs() < 1.0, "{deg}");
        }
        // Seen from above with +x to the right and +z down the screen, clockwise takes the jib
        // from +z (down) to -x (left).
        let (x90, z90) = block_xz(&at(std::f32::consts::FRAC_PI_2));
        assert!(
            x90 < -radius * 0.9 && z90.abs() < radius * 0.2,
            "{x90} {z90}"
        );
    }

    #[test]
    fn slew_limits_stand_as_flags_on_the_foundation() {
        let s = build(
            &CraneLayout::default(),
            &JibLayout::default(),
            5.0,
            &CraneState::default(),
            &JibState {
                slew_rad: 0.0,
                limits: vec![
                    TravelMark {
                        position_m: 4.5,
                        kind: LimitFlag::Upper,
                    },
                    TravelMark {
                        position_m: -4.5,
                        kind: LimitFlag::Lower,
                    },
                ],
            },
        );
        assert!(s.get(ItemId::new(ItemKind::Other, RAW_SLEW_FLAG)).is_some());
        assert!(
            s.get(ItemId::new(ItemKind::Other, RAW_SLEW_FLAG + 1))
                .is_some()
        );
    }
}
