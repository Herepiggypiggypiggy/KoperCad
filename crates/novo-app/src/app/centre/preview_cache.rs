//! The on-disk cache of the Start centre previews, so a preview is not built
//! and drawn again after every restart. One small binary file per template or
//! example in `%LOCALAPPDATA%\KoperCAD\cache\start-preview` (per user, no
//! admin rights). A file is only used when its key matches: the key hashes the
//! command id, the program's version and the identity of the running program
//! file (size and modification time), so a new build never reads a preview a
//! older one drew. A file that is missing, cut short, damaged or of another
//! format is ignored and drawn again; nothing here can fail a preview.

use std::path::PathBuf;

use novo_canvas::{Anchor, Color, Label, Primitive, Shape, Stroke, Vec2, WidthUnit};
use novo_pdf::DrawOp;

use super::start_preview::{Preview, PreviewSheet, compute};

const MAGIC: &[u8; 8] = b"KCPREV01";
/// A file larger than this is not read (a sheet is a few hundred kB at most).
const MAX_FILE: u64 = 64 * 1024 * 1024;

/// The preview of `id` from the cache, or built, drawn and then kept.
pub(super) fn load_or_compute(id: &str) -> Option<Preview> {
    let key = key(id);
    let path = path_of(id);
    if let Some(path) = &path
        && let Some(preview) = read(path, key)
    {
        return Some(preview);
    }
    let preview = compute(id)?;
    if let Some(path) = &path {
        write(path, key, &preview);
    }
    Some(preview)
}

fn path_of(id: &str) -> Option<PathBuf> {
    // The unit tests of the app never write into the real profile.
    if cfg!(test) {
        return None;
    }
    let name: String = id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    Some(
        crate::cache_dir()?
            .join("start-preview")
            .join(format!("{name}.kcprev")),
    )
}

/// FNV-1a over the id, the version and the running program's size and time.
pub(super) fn key(id: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut feed = |bytes: &[u8]| {
        for b in bytes {
            h ^= u64::from(*b);
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
        h ^= 0xff;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    };
    feed(id.as_bytes());
    feed(env!("CARGO_PKG_VERSION").as_bytes());
    if let Ok(exe) = std::env::current_exe()
        && let Ok(meta) = std::fs::metadata(exe)
    {
        feed(&meta.len().to_le_bytes());
        let secs = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_secs());
        feed(&secs.to_le_bytes());
    }
    h
}

fn write(path: &std::path::Path, key: u64, preview: &Preview) {
    let Some(dir) = path.parent() else { return };
    if std::fs::create_dir_all(dir).is_err() {
        return;
    }
    // Written beside the target and renamed, so a reader never sees half a file.
    let tmp = path.with_extension("tmp");
    if std::fs::write(&tmp, encode(key, preview)).is_ok() && std::fs::rename(&tmp, path).is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
}

fn read(path: &std::path::Path, key: u64) -> Option<Preview> {
    if std::fs::metadata(path).ok()?.len() > MAX_FILE {
        return None;
    }
    decode(&std::fs::read(path).ok()?, key)
}

// ---- format -------------------------------------------------------------------

pub(super) fn encode(key: u64, p: &Preview) -> Vec<u8> {
    let mut o = Vec::new();
    o.extend_from_slice(MAGIC);
    o.extend_from_slice(&key.to_le_bytes());
    for n in [p.pages, p.devices, p.wires] {
        o.extend_from_slice(&(n as u32).to_le_bytes());
    }
    match p.cabinet {
        Some((w, h, d)) => {
            o.push(1);
            for v in [w, h, d] {
                o.extend_from_slice(&v.to_le_bytes());
            }
        }
        None => o.push(0),
    }
    let Some(sheet) = &p.sheet else {
        o.push(0);
        return o;
    };
    o.push(1);
    f32s(&mut o, &[sheet.size_mm.0, sheet.size_mm.1]);
    // Pictures are left out: the small preview of an example shows its drawing.
    let count = |op: &&DrawOp| !matches!(op, DrawOp::Photo(_));
    o.extend_from_slice(&(sheet.ops.iter().filter(count).count() as u32).to_le_bytes());
    for op in &sheet.ops {
        match op {
            DrawOp::Photo(_) => {}
            DrawOp::Primitive(prim) => {
                o.push(0);
                shape(&mut o, &prim.shape);
                match &prim.stroke {
                    Some(s) => {
                        o.push(1);
                        f32s(&mut o, &[s.width]);
                        o.push(u8::from(s.unit == WidthUnit::Screen));
                        o.extend_from_slice(&s.color.0);
                    }
                    None => o.push(0),
                }
                match prim.fill {
                    Some(c) => {
                        o.push(1);
                        o.extend_from_slice(&c.0);
                    }
                    None => o.push(0),
                }
            }
            DrawOp::Label(l) => {
                o.push(1);
                f32s(&mut o, &[l.pos.x, l.pos.y, l.height, l.rotation]);
                o.extend_from_slice(&l.color.0);
                o.push(ANCHORS.iter().position(|a| *a == l.anchor).unwrap_or(6) as u8);
                o.extend_from_slice(&(l.text.len() as u32).to_le_bytes());
                o.extend_from_slice(l.text.as_bytes());
            }
        }
    }
    o
}

const ANCHORS: [Anchor; 9] = [
    Anchor::TopLeft,
    Anchor::TopCenter,
    Anchor::TopRight,
    Anchor::CenterLeft,
    Anchor::Center,
    Anchor::CenterRight,
    Anchor::BottomLeft,
    Anchor::BottomCenter,
    Anchor::BottomRight,
];

fn f32s(o: &mut Vec<u8>, v: &[f32]) {
    for x in v {
        o.extend_from_slice(&x.to_le_bytes());
    }
}

fn shape(o: &mut Vec<u8>, s: &Shape) {
    match s {
        Shape::Line { a, b } => {
            o.push(0);
            f32s(o, &[a.x, a.y, b.x, b.y]);
        }
        Shape::Polyline { points, closed } => {
            o.push(1);
            o.push(u8::from(*closed));
            o.extend_from_slice(&(points.len() as u32).to_le_bytes());
            for p in points {
                f32s(o, &[p.x, p.y]);
            }
        }
        Shape::Rect { min, max } => {
            o.push(2);
            f32s(o, &[min.x, min.y, max.x, max.y]);
        }
        Shape::Circle { center, radius } => {
            o.push(3);
            f32s(o, &[center.x, center.y, *radius]);
        }
        Shape::Arc {
            center,
            radius,
            start,
            sweep,
        } => {
            o.push(4);
            f32s(o, &[center.x, center.y, *radius, *start, *sweep]);
        }
    }
}

/// A reader that returns `None` instead of reading past the end.
struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        if self.0.len() < n {
            return None;
        }
        let (head, rest) = self.0.split_at(n);
        self.0 = rest;
        Some(head)
    }
    fn u8(&mut self) -> Option<u8> {
        self.take(1).map(|b| b[0])
    }
    fn u32(&mut self) -> Option<u32> {
        self.take(4)
            .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
    }
    fn f32(&mut self) -> Option<f32> {
        self.take(4)
            .map(|b| f32::from_le_bytes(b.try_into().unwrap()))
            .filter(|v| v.is_finite())
    }
    fn f64(&mut self) -> Option<f64> {
        self.take(8)
            .map(|b| f64::from_le_bytes(b.try_into().unwrap()))
            .filter(|v| v.is_finite())
    }
    fn vec2(&mut self) -> Option<Vec2> {
        Some(Vec2::new(self.f32()?, self.f32()?))
    }
    fn color(&mut self) -> Option<Color> {
        let b = self.take(4)?;
        Some(Color([b[0], b[1], b[2], b[3]]))
    }
}

pub(super) fn decode(bytes: &[u8], key: u64) -> Option<Preview> {
    let mut r = Reader(bytes);
    if r.take(8)? != MAGIC || u64::from_le_bytes(r.take(8)?.try_into().ok()?) != key {
        return None;
    }
    let (pages, devices, wires) = (r.u32()? as usize, r.u32()? as usize, r.u32()? as usize);
    let cabinet = match r.u8()? {
        0 => None,
        1 => Some((r.f64()?, r.f64()?, r.f64()?)),
        _ => return None,
    };
    let sheet = match r.u8()? {
        0 => None,
        1 => {
            let size_mm = (r.f32()?, r.f32()?);
            let count = r.u32()? as usize;
            // Every op takes at least two bytes: a count beyond that is damage.
            if count > r.0.len() / 2 {
                return None;
            }
            let mut ops = Vec::with_capacity(count);
            for _ in 0..count {
                ops.push(match r.u8()? {
                    0 => {
                        let shape = read_shape(&mut r)?;
                        let stroke = match r.u8()? {
                            0 => None,
                            1 => {
                                let width = r.f32()?;
                                let unit = if r.u8()? == 1 {
                                    WidthUnit::Screen
                                } else {
                                    WidthUnit::World
                                };
                                Some(Stroke {
                                    width,
                                    unit,
                                    color: r.color()?,
                                })
                            }
                            _ => return None,
                        };
                        let fill = match r.u8()? {
                            0 => None,
                            1 => Some(r.color()?),
                            _ => return None,
                        };
                        DrawOp::Primitive(Primitive {
                            shape,
                            stroke,
                            fill,
                        })
                    }
                    1 => {
                        let (pos, height, rotation) = {
                            let pos = r.vec2()?;
                            (pos, r.f32()?, r.f32()?)
                        };
                        let color = r.color()?;
                        let anchor = *ANCHORS.get(r.u8()? as usize)?;
                        let len = r.u32()? as usize;
                        let text = String::from_utf8(r.take(len)?.to_vec()).ok()?;
                        let mut l = Label::new(pos, text, height);
                        l.color = color;
                        l.anchor = anchor;
                        l.rotation = rotation;
                        DrawOp::Label(l)
                    }
                    _ => return None,
                });
            }
            Some(PreviewSheet { size_mm, ops })
        }
        _ => return None,
    };
    r.0.is_empty().then_some(Preview {
        sheet,
        pages,
        devices,
        wires,
        cabinet,
    })
}

fn read_shape(r: &mut Reader<'_>) -> Option<Shape> {
    Some(match r.u8()? {
        0 => Shape::Line {
            a: r.vec2()?,
            b: r.vec2()?,
        },
        1 => {
            let closed = r.u8()? == 1;
            let n = r.u32()? as usize;
            if n > r.0.len() / 8 {
                return None;
            }
            let points = (0..n).map(|_| r.vec2()).collect::<Option<Vec<_>>>()?;
            Shape::Polyline { points, closed }
        }
        2 => Shape::Rect {
            min: r.vec2()?,
            max: r.vec2()?,
        },
        3 => Shape::Circle {
            center: r.vec2()?,
            radius: r.f32()?,
        },
        4 => Shape::Arc {
            center: r.vec2()?,
            radius: r.f32()?,
            start: r.f32()?,
            sweep: r.f32()?,
        },
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Preview {
        compute("file.example_pump").expect("the pump example draws")
    }

    #[test]
    fn a_preview_survives_the_file_and_comes_back_the_same() {
        let preview = sample();
        let bytes = encode(7, &preview);
        let back = decode(&bytes, 7).expect("decodes");
        assert_eq!(encode(7, &back), bytes, "same bytes after a round trip");
        assert_eq!(
            (back.pages, back.devices, back.wires, back.cabinet),
            (
                preview.pages,
                preview.devices,
                preview.wires,
                preview.cabinet
            )
        );
        assert_eq!(
            back.sheet.as_ref().map(|s| s.ops.len()),
            preview.sheet.as_ref().map(|s| s.ops.len())
        );
    }

    #[test]
    fn another_key_or_a_damaged_file_is_ignored() {
        let bytes = encode(7, &sample());
        assert!(decode(&bytes, 8).is_none(), "a new build's key");
        // Every cut-short file, and a file with trailing junk.
        for cut in (0..bytes.len()).step_by(bytes.len() / 200 + 1) {
            assert!(decode(&bytes[..cut], 7).is_none(), "cut at {cut}");
        }
        let mut longer = bytes.clone();
        longer.push(0);
        assert!(decode(&longer, 7).is_none());
        // Bytes changed anywhere never panic.
        for at in (16..bytes.len()).step_by(bytes.len() / 300 + 1) {
            let mut bad = bytes.clone();
            bad[at] = bad[at].wrapping_add(0x5b);
            let _ = decode(&bad, 7);
        }
        // A count that claims more than the file holds.
        let mut huge = bytes.clone();
        let at = 8 + 8 + 12 + 1 + 24 + 1 + 8;
        huge[at..at + 4].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(decode(&huge, 7).is_none());
    }

    #[test]
    fn write_then_read_through_a_folder_and_a_new_key_misses() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("start-preview").join("x.kcprev");
        let preview = sample();
        write(&path, 42, &preview);
        assert!(read(&path, 42).is_some());
        assert!(read(&path, 43).is_none(), "another build");
        assert!(read(&dir.path().join("missing"), 42).is_none());
        std::fs::write(&path, b"junk").unwrap();
        assert!(read(&path, 42).is_none());
    }

    #[test]
    fn the_key_depends_on_the_command_and_is_stable() {
        assert_eq!(key("file.example_pump"), key("file.example_pump"));
        assert_ne!(key("file.example_pump"), key("file.example_door"));
    }
}
