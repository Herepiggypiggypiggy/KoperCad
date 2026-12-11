//! A scene as a binary glTF 2.0 file (`.glb`): the cabinet as the 3D view
//! shows it, for viewers in a browser or any other glTF tool.
//!
//! Units: the file is in metres, Y up, Z towards the viewer (the scene's own
//! axes, so the front of the cabinet looks along -Z). One root node scales the
//! scene's millimetres by 0.001, the items under it keep millimetres.
//! Materials are flat colours (as the 3D view); enclosure walls and the door
//! are see-through. Marks (collisions and the like) are not exported.

use crate::mesh::{MeshData, MeshLibrary, profile_mesh, slotted_mesh, slotted_rail_mesh, unit_box};
use crate::palette::{
    DEVICE_LIGHT, DIN_RAIL, DUCT_RAL7030, ENCLOSURE_RAL7035, GHOST_DOOR_PCT, GHOST_WALL_PCT,
    PLATE_GALVANISED, WireColor, wire_rgba,
};
use crate::scene::{Item, ItemKind, Profile, Scene, Shape};
use glam::{Mat4, Vec3};
use std::collections::HashMap;
use std::fmt::Write as _;

/// Sides of a wire tube.
const TUBE_SIDES: usize = 8;

/// What the file is named inside and who wrote it.
#[derive(Debug, Clone)]
pub struct GlbOptions {
    pub name: String,
    /// Draw the fingers and slots of slotted ducts (about 1000 triangles a
    /// metre), as the 3D view does up close. Off: a solid section, as it draws them from afar.
    pub slotted_ducts: bool,
}

impl Default for GlbOptions {
    fn default() -> Self {
        Self {
            name: "Cabinet".into(),
            slotted_ducts: true,
        }
    }
}

struct Prim {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    colors: Option<Vec<[u8; 4]>>,
    indices: Vec<u32>,
}

#[derive(Default)]
struct Builder {
    bin: Vec<u8>,
    views: Vec<String>,
    accessors: Vec<String>,
    meshes: Vec<String>,
    materials: Vec<String>,
    material_ids: HashMap<(u8, u8, u8, u8, bool), usize>,
    mesh_ids: HashMap<String, usize>,
    nodes: Vec<String>,
    children: Vec<usize>,
}

fn linear(c: u8) -> f32 {
    let c = f32::from(c) / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            c if (c as u32) < 0x20 => {
                let _ = write!(o, "\\u{:04x}", c as u32);
            }
            c => o.push(c),
        }
    }
    o
}

fn num(v: f32) -> String {
    if v.is_finite() {
        format!("{v}")
    } else {
        "0".into()
    }
}

impl Builder {
    fn pad(&mut self) {
        while !self.bin.len().is_multiple_of(4) {
            self.bin.push(0);
        }
    }

    fn view(&mut self, bytes: &[u8], target: u32) -> usize {
        self.pad();
        let off = self.bin.len();
        self.bin.extend_from_slice(bytes);
        self.views.push(format!(
            "{{\"buffer\":0,\"byteOffset\":{off},\"byteLength\":{},\"target\":{target}}}",
            bytes.len()
        ));
        self.views.len() - 1
    }

    fn accessor(&mut self, view: usize, ty: &str, comp: u32, count: usize, extra: &str) -> usize {
        self.accessors.push(format!(
            "{{\"bufferView\":{view},\"componentType\":{comp},\"count\":{count},\"type\":\"{ty}\"{extra}}}"
        ));
        self.accessors.len() - 1
    }

    fn material(&mut self, rgb: [u8; 3], alpha: f32, metal: bool) -> usize {
        let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
        let key = (rgb[0], rgb[1], rgb[2], a, metal);
        if let Some(&m) = self.material_ids.get(&key) {
            return m;
        }
        let blend = a < 255;
        let (metallic, rough) = if metal { (0.6, 0.45) } else { (0.0, 0.6) };
        let mut s = format!(
            "{{\"pbrMetallicRoughness\":{{\"baseColorFactor\":[{},{},{},{}],\"metallicFactor\":{metallic},\"roughnessFactor\":{rough}}}",
            num(linear(rgb[0])),
            num(linear(rgb[1])),
            num(linear(rgb[2])),
            num(f32::from(a) / 255.0)
        );
        if blend {
            s.push_str(",\"alphaMode\":\"BLEND\",\"doubleSided\":true");
        }
        s.push('}');
        self.materials.push(s);
        let id = self.materials.len() - 1;
        self.material_ids.insert(key, id);
        id
    }

    fn mesh(&mut self, name: &str, prim: &Prim, material: usize) -> usize {
        let flat = |v: &[[f32; 3]]| -> Vec<u8> {
            v.iter().flatten().flat_map(|f| f.to_le_bytes()).collect()
        };
        let mut lo = [f32::INFINITY; 3];
        let mut hi = [f32::NEG_INFINITY; 3];
        for p in &prim.positions {
            for i in 0..3 {
                lo[i] = lo[i].min(p[i]);
                hi[i] = hi[i].max(p[i]);
            }
        }
        let n = prim.positions.len();
        let v = self.view(&flat(&prim.positions), 34962);
        let pos = self.accessor(
            v,
            "VEC3",
            5126,
            n,
            &format!(
                ",\"min\":[{},{},{}],\"max\":[{},{},{}]",
                num(lo[0]),
                num(lo[1]),
                num(lo[2]),
                num(hi[0]),
                num(hi[1]),
                num(hi[2])
            ),
        );
        // glTF wants unit normals; some generated meshes carry unnormalised ones.
        let unit: Vec<[f32; 3]> = prim
            .normals
            .iter()
            .map(|n| {
                Vec3::from_array(*n)
                    .try_normalize()
                    .unwrap_or(Vec3::Z)
                    .to_array()
            })
            .collect();
        let v = self.view(&flat(&unit), 34962);
        let nor = self.accessor(v, "VEC3", 5126, n, "");
        let mut attrs = format!("\"POSITION\":{pos},\"NORMAL\":{nor}");
        if let Some(c) = &prim.colors {
            let bytes: Vec<u8> = c.iter().flatten().copied().collect();
            let v = self.view(&bytes, 34962);
            let acc = self.accessor(v, "VEC4", 5121, n, ",\"normalized\":true");
            let _ = write!(attrs, ",\"COLOR_0\":{acc}");
        }
        let small = n <= usize::from(u16::MAX);
        let ib: Vec<u8> = if small {
            prim.indices
                .iter()
                .flat_map(|i| (*i as u16).to_le_bytes())
                .collect()
        } else {
            prim.indices.iter().flat_map(|i| i.to_le_bytes()).collect()
        };
        let v = self.view(&ib, 34963);
        let idx = self.accessor(
            v,
            "SCALAR",
            if small { 5123 } else { 5125 },
            prim.indices.len(),
            "",
        );
        self.meshes.push(format!(
            "{{\"name\":\"{}\",\"primitives\":[{{\"attributes\":{{{attrs}}},\"indices\":{idx},\"material\":{material},\"mode\":4}}]}}",
            esc(name)
        ));
        self.meshes.len() - 1
    }

    fn node(&mut self, name: &str, mesh: usize, matrix: Option<Mat4>) {
        let mut s = format!("{{\"name\":\"{}\",\"mesh\":{mesh}", esc(name));
        if let Some(m) = matrix {
            let a = m.to_cols_array();
            let _ = write!(
                s,
                ",\"matrix\":[{}]",
                a.iter().map(|f| num(*f)).collect::<Vec<_>>().join(",")
            );
        }
        s.push('}');
        self.nodes.push(s);
        let id = self.nodes.len() - 1;
        self.children.push(id);
    }
}

fn prim_of(m: &MeshData, tint: Option<[u8; 3]>) -> Prim {
    let colors = m.is_coloured().then(|| {
        let own = tint.unwrap_or([200, 200, 200]);
        m.colors
            .iter()
            .map(|c| {
                if c[3] == 0 {
                    [own[0], own[1], own[2], 255]
                } else {
                    *c
                }
            })
            .collect()
    });
    Prim {
        positions: m.positions.clone(),
        normals: m.normals.clone(),
        colors,
        indices: m.indices.clone(),
    }
}

fn base_color(kind: ItemKind) -> ([u8; 3], f32, bool) {
    let c = |m: crate::palette::Material| [m.color[0], m.color[1], m.color[2]];
    match kind {
        ItemKind::Plate => (c(PLATE_GALVANISED), 1.0, true),
        ItemKind::Rail => (c(DIN_RAIL), 1.0, true),
        ItemKind::Duct => (c(DUCT_RAL7030), 1.0, false),
        ItemKind::Door => (
            c(ENCLOSURE_RAL7035),
            f32::from(GHOST_DOOR_PCT) / 100.0,
            false,
        ),
        ItemKind::Enclosure => (
            c(ENCLOSURE_RAL7035),
            f32::from(GHOST_WALL_PCT) / 100.0,
            false,
        ),
        _ => (c(DEVICE_LIGHT), 1.0, false),
    }
}

/// The tube of a wire through `points`, in the scene's millimetres.
fn tube(points: &[Vec3], radius: f32) -> Option<Prim> {
    let mut pts: Vec<Vec3> = Vec::with_capacity(points.len());
    for p in points {
        if pts.last().is_none_or(|q| q.distance(*p) > 1e-3) {
            pts.push(*p);
        }
    }
    if pts.len() < 2 {
        return None;
    }
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut indices = Vec::new();
    let mut prev_n: Option<Vec3> = None;
    for (i, p) in pts.iter().enumerate() {
        let before = if i > 0 {
            (*p - pts[i - 1]).normalize_or_zero()
        } else {
            Vec3::ZERO
        };
        let after = if i + 1 < pts.len() {
            (pts[i + 1] - *p).normalize_or_zero()
        } else {
            Vec3::ZERO
        };
        let t = (before + after).normalize_or_zero();
        let t = if t == Vec3::ZERO { before + after } else { t };
        let seed = prev_n.unwrap_or_else(|| if t.y.abs() < 0.9 { Vec3::Y } else { Vec3::X });
        let n1 = (seed - t * seed.dot(t)).normalize_or_zero();
        let n1 = if n1 == Vec3::ZERO { Vec3::X } else { n1 };
        let n2 = t.cross(n1);
        prev_n = Some(n1);
        for s in 0..TUBE_SIDES {
            let a = s as f32 / TUBE_SIDES as f32 * std::f32::consts::TAU;
            let dir = n1 * a.cos() + n2 * a.sin();
            let q = *p + dir * radius;
            positions.push(q.to_array());
            normals.push(dir.to_array());
        }
    }
    let ring = TUBE_SIDES as u32;
    for i in 0..(pts.len() as u32 - 1) {
        for s in 0..ring {
            let s1 = (s + 1) % ring;
            let (a, b, c, d) = (
                i * ring + s,
                i * ring + s1,
                (i + 1) * ring + s,
                (i + 1) * ring + s1,
            );
            indices.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }
    Some(Prim {
        positions,
        normals,
        colors: None,
        indices,
    })
}

/// Mesh key, mesh and the scale to put on the node for one item.
fn resolve(item: &Item, library: &MeshLibrary, slots: bool) -> (String, MeshData, Vec3) {
    let s = item.size;
    match item.shape {
        Shape::Profile(Profile::SlottedChannel) if slots => (
            format!("slotted:{}:{}:{}", s.x, s.y, s.z),
            slotted_mesh(s.x, s.y, s.z),
            Vec3::ONE,
        ),
        // The solid section the 3D view uses when the slots are too small
        // to tell apart: a few triangles instead of tens of thousands.
        Shape::Profile(Profile::SlottedChannel) => (
            format!("channel:{}:{}", s.y, s.z),
            profile_mesh(Profile::Channel, s.y, s.z),
            Vec3::new(s.x, 1.0, 1.0),
        ),
        Shape::Profile(p @ (Profile::TopHat35x7_5 | Profile::TopHat35x15)) => (
            format!("rail:{p:?}:{}", s.x),
            slotted_rail_mesh(p, s.x),
            Vec3::ONE,
        ),
        Shape::Profile(p) => (
            format!("profile:{p:?}:{}:{}", s.y, s.z),
            profile_mesh(p, s.y, s.z),
            Vec3::new(s.x, 1.0, 1.0),
        ),
        Shape::Part(k) => match library.get(k) {
            Some(g) if !g.lods.is_empty() => {
                let m = &g.lods[0];
                let e = m.bounds.size();
                let f = |size: f32, ext: f32| if ext > 1e-6 { size / ext } else { 1.0 };
                (
                    format!("part:{}:{:?}", k.0, item.tint),
                    m.clone(),
                    Vec3::new(f(s.x, e.x), f(s.y, e.y), f(s.z, e.z)),
                )
            }
            _ => ("box".into(), unit_box(), s),
        },
        Shape::Box => ("box".into(), unit_box(), s),
    }
}

/// The binary glTF of `scene`. `library` holds the shapes of `Shape::Part`
/// items (a missing one is a box).
pub fn to_glb(scene: &Scene, library: &MeshLibrary, options: &GlbOptions) -> Vec<u8> {
    let mut b = Builder::default();
    for item in &scene.items {
        if item.size.x <= 0.0 || item.size.y <= 0.0 || item.size.z <= 0.0 {
            continue;
        }
        let (rgb, alpha, metal) = base_color(item.id.kind);
        let rgb = item.tint.filter(|_| alpha >= 1.0).unwrap_or(rgb);
        let (key, mesh, scale) = resolve(item, library, options.slotted_ducts);
        let colored = mesh.is_coloured();
        let mat = b.material(if colored { [255, 255, 255] } else { rgb }, alpha, metal);
        let mkey = format!(
            "{key}|{mat}|{}",
            if colored {
                format!("{rgb:?}")
            } else {
                String::new()
            }
        );
        let mesh_id = match b.mesh_ids.get(&mkey) {
            Some(&m) => m,
            None => {
                let prim = prim_of(&mesh, Some(rgb));
                let id = b.mesh(&key, &prim, mat);
                b.mesh_ids.insert(mkey, id);
                id
            }
        };
        let matrix = scene.world_matrix(item) * Mat4::from_scale(scale);
        let name = item
            .label
            .as_deref()
            .map(str::to_owned)
            .unwrap_or_else(|| format!("{:?} {}", item.id.kind, item.id.raw));
        b.node(&name, mesh_id, Some(matrix));
    }
    for w in &scene.wires {
        let Some(prim) = tube(&w.points, w.radius.max(0.2)) else {
            continue;
        };
        let rgb = w.tint.unwrap_or_else(|| {
            let c = wire_rgba(WireColor::Unknown).0;
            [c[0], c[1], c[2]]
        });
        let mat = b.material(rgb, 1.0, false);
        let name = w
            .label
            .as_deref()
            .map(str::to_owned)
            .unwrap_or_else(|| format!("Wire {}", w.id.raw));
        let id = b.mesh(&name, &prim, mat);
        b.node(&name, id, None);
    }

    let root = b.nodes.len();
    let kids = b
        .children
        .iter()
        .map(usize::to_string)
        .collect::<Vec<_>>()
        .join(",");
    b.nodes.push(format!(
        "{{\"name\":\"{}\",\"scale\":[0.001,0.001,0.001],\"children\":[{kids}]}}",
        esc(&options.name)
    ));
    b.pad();
    let json = format!(
        "{{\"asset\":{{\"version\":\"2.0\",\"generator\":\"KoperCAD\"}},\"scene\":0,\"scenes\":[{{\"nodes\":[{root}]}}],\"nodes\":[{}],\"meshes\":[{}],\"materials\":[{}],\"accessors\":[{}],\"bufferViews\":[{}],\"buffers\":[{{\"byteLength\":{}}}]}}",
        b.nodes.join(","),
        b.meshes.join(","),
        b.materials.join(","),
        b.accessors.join(","),
        b.views.join(","),
        b.bin.len()
    );
    let mut json = json.into_bytes();
    while json.len() % 4 != 0 {
        json.push(b' ');
    }
    let total = 12 + 8 + json.len() + 8 + b.bin.len();
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(b"glTF");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&(json.len() as u32).to_le_bytes());
    out.extend_from_slice(&0x4E4F_534Au32.to_le_bytes());
    out.extend_from_slice(&json);
    out.extend_from_slice(&(b.bin.len() as u32).to_le_bytes());
    out.extend_from_slice(&0x004E_4942u32.to_le_bytes());
    out.extend_from_slice(&b.bin);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::{ItemId, PlateFrame, Pose, Wire};

    fn scene() -> Scene {
        let mut s = Scene::new(PlateFrame {
            width: 400.0,
            height: 600.0,
        });
        let mut plate = Item::new(
            ItemId::new(ItemKind::Plate, 1),
            Shape::Box,
            Pose::IDENTITY,
            Vec3::new(400.0, 600.0, 3.0),
        );
        plate.label = Some("Plate".into());
        s.push(plate);
        let mut dev = Item::new(
            ItemId::new(ItemKind::Device, 2),
            Shape::Box,
            Pose::at(Vec3::new(10.0, 20.0, 3.0)),
            Vec3::new(45.0, 90.0, 60.0),
        );
        dev.tint = Some([70, 100, 200]);
        s.push(dev);
        s.wires.push(Wire {
            id: ItemId::new(ItemKind::Wire, 3),
            points: vec![
                Vec3::ZERO,
                Vec3::new(50.0, 0.0, 0.0),
                Vec3::new(50.0, 40.0, 0.0),
            ],
            radius: 1.0,
            tint: Some([180, 40, 40]),
            stripe: None,
            mark: crate::scene::Mark::None,
            label: None,
        });
        s
    }

    #[test]
    fn writes_a_well_formed_glb() {
        let glb = to_glb(&scene(), &MeshLibrary::new(), &GlbOptions::default());
        assert_eq!(&glb[0..4], b"glTF");
        let total = u32::from_le_bytes(glb[8..12].try_into().unwrap()) as usize;
        assert_eq!(total, glb.len());
        let jlen = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
        assert_eq!(jlen % 4, 0);
        let json = std::str::from_utf8(&glb[20..20 + jlen]).unwrap();
        assert!(json.contains("\"version\":\"2.0\""));
        assert!(json.contains("\"scale\":[0.001,0.001,0.001]"));
        // Plate and device share the box mesh, the wire has its own.
        assert_eq!(json.matches("\"primitives\"").count(), 3);
        let blen_at = 20 + jlen;
        let blen = u32::from_le_bytes(glb[blen_at..blen_at + 4].try_into().unwrap()) as usize;
        assert_eq!(blen_at + 8 + blen, glb.len());
    }

    #[test]
    fn a_translucent_wall_blends_and_an_opaque_item_does_not() {
        let mut s = scene();
        s.push(Item::new(
            ItemId::new(ItemKind::Enclosure, 9),
            Shape::Box,
            Pose::IDENTITY,
            Vec3::new(400.0, 600.0, 250.0),
        ));
        let glb = to_glb(&s, &MeshLibrary::new(), &GlbOptions::default());
        let text = String::from_utf8_lossy(&glb);
        assert_eq!(text.matches("\"alphaMode\":\"BLEND\"").count(), 1);
    }

    #[test]
    fn normals_are_written_as_unit_vectors() {
        let mut s = scene();
        let id = ItemId::new(ItemKind::Device, 7);
        let mut dev = Item::new(id, Shape::Box, Pose::IDENTITY, Vec3::new(10.0, 10.0, 10.0));
        dev.tint = None;
        s.push(dev);
        let glb = to_glb(&s, &MeshLibrary::new(), &GlbOptions::default());
        let jlen = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
        let bin = &glb[20 + jlen + 8..];
        // Every normal accessor's data is unit length: read all floats of the
        // buffer that follow the positions of the first mesh (box: 24 vertices).
        let f = |i: usize| f32::from_le_bytes(bin[i * 4..i * 4 + 4].try_into().unwrap());
        for v in 0..24 {
            let o = 24 * 3 + v * 3;
            let len = (f(o).powi(2) + f(o + 1).powi(2) + f(o + 2).powi(2)).sqrt();
            assert!((len - 1.0).abs() < 1e-5, "normal {v} has length {len}");
        }
    }

    #[test]
    fn a_degenerate_wire_is_left_out() {
        assert!(tube(&[Vec3::ZERO, Vec3::ZERO], 1.0).is_none());
        assert!(tube(&[Vec3::ZERO], 1.0).is_none());
    }
}
