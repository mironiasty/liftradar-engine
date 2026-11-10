//! The core's solid models as binary glTF (`.glb`), to look at them outside the app: in a glTF
//! viewer, in Blender, or as a starting point for a native engine (docs/core-plan.md, step 2c).
//!
//! What a file holds, model units throughout (a pixel of the wide view, x right, y up, z forward;
//! glTF's own frame, so nothing is turned or mirrored):
//!
//! - A model that stands still or moves whole (models::MESHES) is one node with one mesh.
//! - A figure (models::FIGURES) is a node per bone under one root, each bone's rigid part its own
//!   mesh with no skinning, posed at a middling crouch. The root brings it down to the lift's size
//!   (look.json `skierMesh.scale`), as the engines draw it. Two animations move it: `cycle` turns
//!   `phase` once round (pedalling, running, a horse's stride), `carve` leans it left and right.
//!
//! Every vertex carries, beside POSITION, NORMAL and COLOR_0 (its palette color, linear):
//!
//! - `_PALETTE`: its color's index in look::model_palette, listed in the file's `extras`;
//! - `_OUTLINE`: which way, and how far, the ink outline pushes it out;
//! - `_STRETCH` (lift pylons): 1 where it moves down as an instance is stretched taller;
//! - `_TINT` (figures): 1 where the day's jacket color replaces the palette's.
//!
//! The ink outline, the toon light bands and the stretch are the engine's to draw; a viewer shows
//! the plain colored solids.

use serde_json::{Value, json};
use std::collections::HashMap;
use std::f64::consts::TAU;
use trailrider_core::look::{look, model_palette};
use trailrider_core::models::{self, FIGURES, Figure, FigurePose, MESH_FLOATS, MESHES, Mesh, slot};

const FLOAT: u32 = 5126;
const UNSIGNED_SHORT: u32 = 5123;
const UNSIGNED_INT: u32 = 5125;
const ARRAY_BUFFER: u32 = 34962;
const ELEMENT_ARRAY_BUFFER: u32 = 34963;
const TRIANGLES: u32 = 4;

/// A `.glb` starts "glTF", version 2, then its whole length: 12 bytes.
const GLB_MAGIC: &[u8; 4] = b"glTF";
const GLB_VERSION: u32 = 2;
const GLB_HEADER: usize = 12;
/// Each chunk starts with its length and its type: 8 bytes.
const CHUNK_HEADER: usize = 8;
const JSON_CHUNK: &[u8; 4] = b"JSON";
const BIN_CHUNK: &[u8; 4] = b"BIN\0";

/// The pose a figure stands in: the one its height is measured at.
pub const REST: FigurePose = FigurePose { crouch: 0.5, lean: 0.0, turn: 0.0, slope: 0.0, phase: 0.0 };

/// A figure's animation: its name, how long it lasts in seconds, and the pose at each point of it (0 to 1).
type Animation = (&'static str, f64, fn(f64) -> FigurePose);

const ANIMATIONS: [Animation; 2] = [
    ("cycle", 1.0, |u| FigurePose { phase: TAU * u, ..REST }),
    ("carve", 3.0, |u| {
        let s = (TAU * u).sin();
        FigurePose { crouch: 0.3 + 0.5 * s.abs(), lean: 0.8 * s, turn: -0.4 * s, slope: -0.3, phase: 0.0 }
    }),
];

/// Keyframes in each animation, besides the first.
const KEYS: usize = 48;

/// Every model, by name, as a `.glb`: MESHES, then FIGURES.
pub fn models() -> Vec<(&'static str, Vec<u8>)> {
    let meshes = MESHES.iter().map(|&name| (name, mesh_glb(name, &models::mesh(name).expect("a listed model"))));
    let figures = FIGURES.iter().map(|&name| (name, figure_glb(name, &models::figure(name).expect("a listed figure"))));
    meshes.chain(figures).collect()
}

/// A model that stands still or moves whole.
pub fn mesh_glb(name: &str, mesh: &Mesh) -> Vec<u8> {
    let mut gltf = Gltf::default();
    let mesh = gltf.mesh(name, mesh.data.as_chunks::<MESH_FLOATS>().0.iter());
    let node = gltf.node(json!({ "name": name, "mesh": mesh }));
    gltf.finish(node, json!({}))
}

/// A posable figure: a node per bone, standing at REST, with ANIMATIONS.
pub fn figure_glb(name: &str, figure: &Figure) -> Vec<u8> {
    let mut gltf = Gltf::default();
    let mut parts: Vec<Vec<&[f32; MESH_FLOATS]>> = vec![Vec::new(); figure.bones];
    for vertex in figure.mesh.data.as_chunks::<MESH_FLOATS>().0.iter() {
        parts[vertex[slot::BONE] as usize].push(vertex);
    }
    let rest = figure.posed(&REST);
    let bones: Vec<usize> = rest
        .as_chunks::<16>()
        .0
        .iter()
        .enumerate()
        .map(|(bone, matrix)| {
            let (t, r, s) = decompose(matrix);
            let mut node = json!({ "name": format!("bone {bone}"), "translation": t, "rotation": r, "scale": s });
            if !parts[bone].is_empty() {
                node["mesh"] = json!(gltf.mesh(&format!("{name} bone {bone}"), parts[bone].iter().copied()));
            }
            gltf.node(node)
        })
        .collect();
    for (animation, seconds, pose) in ANIMATIONS {
        gltf.animation(animation, figure, &bones, seconds, pose);
    }
    let scale = look().skier_mesh.scale;
    let root = gltf.node(json!({ "name": name, "scale": [scale, scale, scale], "children": bones }));
    gltf.finish(root, json!({ "bones": figure.bones, "height": figure.height, "scale": scale }))
}

/// A bone's matrix (column-major) as glTF's translation, rotation (a quaternion) and scale.
pub fn decompose(m: &[f32]) -> ([f64; 3], [f64; 4], [f64; 3]) {
    let m: Vec<f64> = m.iter().map(|&v| f64::from(v)).collect();
    let column = |c: usize| [m[c * 4], m[c * 4 + 1], m[c * 4 + 2]];
    let (x, y, z) = (column(0), column(1), column(2));
    let len = |v: [f64; 3]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    let det = x[0] * (y[1] * z[2] - y[2] * z[1]) - y[0] * (x[1] * z[2] - x[2] * z[1]) + z[0] * (x[1] * y[2] - x[2] * y[1]);
    let s = [len(x) * det.signum(), len(y), len(z)];
    // r[row][column], scale taken out.
    let r = |row: usize, col: usize| m[col * 4 + row] / s[col];
    let trace = r(0, 0) + r(1, 1) + r(2, 2);
    let q = if trace > 0.0 {
        let k = 0.5 / (trace + 1.0).sqrt();
        [(r(2, 1) - r(1, 2)) * k, (r(0, 2) - r(2, 0)) * k, (r(1, 0) - r(0, 1)) * k, 0.25 / k]
    } else if r(0, 0) > r(1, 1) && r(0, 0) > r(2, 2) {
        let k = 2.0 * (1.0 + r(0, 0) - r(1, 1) - r(2, 2)).sqrt();
        [0.25 * k, (r(0, 1) + r(1, 0)) / k, (r(0, 2) + r(2, 0)) / k, (r(2, 1) - r(1, 2)) / k]
    } else if r(1, 1) > r(2, 2) {
        let k = 2.0 * (1.0 + r(1, 1) - r(0, 0) - r(2, 2)).sqrt();
        [(r(0, 1) + r(1, 0)) / k, 0.25 * k, (r(1, 2) + r(2, 1)) / k, (r(0, 2) - r(2, 0)) / k]
    } else {
        let k = 2.0 * (1.0 + r(2, 2) - r(0, 0) - r(1, 1)).sqrt();
        [(r(0, 2) + r(2, 0)) / k, (r(1, 2) + r(2, 1)) / k, 0.25 * k, (r(1, 0) - r(0, 1)) / k]
    };
    let n = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
    ([m[12], m[13], m[14]], q.map(|v| v / n), s)
}

/// A palette color, `#rrggbb` in sRGB, as glTF's linear RGB.
fn linear(hex: &str) -> [f32; 3] {
    let channel = |at: usize| {
        let c = f64::from(u8::from_str_radix(&hex[at..at + 2], 16).expect("a #rrggbb color")) / 255.0;
        (if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }) as f32
    };
    [channel(1), channel(3), channel(5)]
}

/// A glTF being put together: its JSON's arrays, and the binary buffer they point into.
#[derive(Default)]
struct Gltf {
    bin: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
    meshes: Vec<Value>,
    nodes: Vec<Value>,
    animations: Vec<Value>,
}

impl Gltf {
    fn view(&mut self, bytes: &[u8], target: Option<u32>) -> usize {
        self.bin.resize(self.bin.len().next_multiple_of(4), 0);
        let mut view = json!({ "buffer": 0, "byteOffset": self.bin.len(), "byteLength": bytes.len() });
        if let Some(target) = target {
            view["target"] = json!(target);
        }
        self.bin.extend_from_slice(bytes);
        self.views.push(view);
        self.views.len() - 1
    }

    /// Floats, `width` to an element, as an accessor; with their bounds when `bounds`.
    fn floats(&mut self, values: &[f32], width: usize, target: Option<u32>, bounds: bool) -> usize {
        let bytes: Vec<u8> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
        let view = self.view(&bytes, target);
        let kind = match width {
            1 => "SCALAR",
            3 => "VEC3",
            4 => "VEC4",
            _ => unreachable!("no accessor is {width} floats wide"),
        };
        let mut accessor = json!({ "bufferView": view, "componentType": FLOAT, "count": values.len() / width, "type": kind });
        if bounds {
            let fold = |pick: fn(f32, f32) -> f32| -> Vec<f32> {
                (0..width).map(|c| values.iter().skip(c).step_by(width).copied().reduce(pick).unwrap_or(0.0)).collect()
            };
            accessor["min"] = json!(fold(f32::min));
            accessor["max"] = json!(fold(f32::max));
        }
        self.accessors.push(accessor);
        self.accessors.len() - 1
    }

    fn indices(&mut self, indices: &[u32], vertices: usize) -> usize {
        let (bytes, kind): (Vec<u8>, u32) = if vertices <= usize::from(u16::MAX) {
            (indices.iter().flat_map(|&i| (i as u16).to_le_bytes()).collect(), UNSIGNED_SHORT)
        } else {
            (indices.iter().flat_map(|i| i.to_le_bytes()).collect(), UNSIGNED_INT)
        };
        let view = self.view(&bytes, Some(ELEMENT_ARRAY_BUFFER));
        self.accessors.push(json!({ "bufferView": view, "componentType": kind, "count": indices.len(), "type": "SCALAR" }));
        self.accessors.len() - 1
    }

    /// Triangles, three vertices each in the core's layout, as an indexed mesh; vertices that
    /// are the same in every float are one.
    fn mesh<'v>(&mut self, name: &str, vertices: impl Iterator<Item = &'v [f32; MESH_FLOATS]>) -> usize {
        let mut seen: HashMap<[u32; MESH_FLOATS], u32> = HashMap::new();
        let mut unique: Vec<&[f32; MESH_FLOATS]> = Vec::new();
        let mut indices = Vec::new();
        for vertex in vertices {
            let key: [u32; MESH_FLOATS] = std::array::from_fn(|i| vertex[i].to_bits());
            let index = *seen.entry(key).or_insert_with(|| {
                unique.push(vertex);
                (unique.len() - 1) as u32
            });
            indices.push(index);
        }
        let palette: Vec<[f32; 3]> = model_palette().iter().map(|(_, hex)| linear(hex)).collect();
        let pick = |range: std::ops::Range<usize>| -> Vec<f32> { unique.iter().flat_map(|v| v[range.clone()].to_vec()).collect() };
        let colors: Vec<f32> = unique.iter().flat_map(|v| palette[v[slot::PALETTE] as usize]).collect();
        let mut attributes = json!({
            "POSITION": self.floats(&pick(slot::POSITION), 3, Some(ARRAY_BUFFER), true),
            "NORMAL": self.floats(&pick(slot::NORMAL), 3, Some(ARRAY_BUFFER), false),
            "COLOR_0": self.floats(&colors, 3, Some(ARRAY_BUFFER), false),
            "_PALETTE": self.floats(&pick(slot::PALETTE..slot::PALETTE + 1), 1, Some(ARRAY_BUFFER), false),
            "_OUTLINE": self.floats(&pick(slot::OUTLINE), 3, Some(ARRAY_BUFFER), false),
        });
        for (attribute, at) in [("_STRETCH", slot::STRETCH), ("_TINT", slot::TINT)] {
            let values = pick(at..at + 1);
            if values.iter().any(|&v| v != 0.0) {
                attributes[attribute] = json!(self.floats(&values, 1, Some(ARRAY_BUFFER), false));
            }
        }
        let indices = self.indices(&indices, unique.len());
        self.meshes.push(json!({
            "name": name,
            "primitives": [{ "attributes": attributes, "indices": indices, "material": 0, "mode": TRIANGLES }],
        }));
        self.meshes.len() - 1
    }

    fn node(&mut self, node: Value) -> usize {
        self.nodes.push(node);
        self.nodes.len() - 1
    }

    /// The figure's bones (nodes `bones`) moving through `pose` over `seconds`, in KEYS steps.
    fn animation(&mut self, name: &str, figure: &Figure, bones: &[usize], seconds: f64, pose: fn(f64) -> FigurePose) {
        let times: Vec<f32> = (0..=KEYS).map(|k| (seconds * k as f64 / KEYS as f64) as f32).collect();
        let mut keys = vec![(Vec::new(), Vec::new(), Vec::new()); bones.len()];
        for k in 0..=KEYS {
            let posed = figure.posed(&pose(k as f64 / KEYS as f64));
            for ((ts, rs, ss), matrix) in keys.iter_mut().zip(posed.as_chunks::<16>().0) {
                let (t, mut r, s) = decompose(matrix);
                // The shorter way round from the last key, so the turn between keys is the small one.
                if let Some(last) = rs.len().checked_sub(4).map(|at| &rs[at..])
                    && r.iter().zip(last).map(|(a, &b)| a * f64::from(b)).sum::<f64>() < 0.0
                {
                    r = r.map(|v| -v);
                }
                ts.extend(t.map(|v| v as f32));
                rs.extend(r.map(|v| v as f32));
                ss.extend(s.map(|v| v as f32));
            }
        }
        let input = self.floats(&times, 1, None, true);
        let (mut samplers, mut channels) = (Vec::new(), Vec::new());
        for (&node, (ts, rs, ss)) in bones.iter().zip(&keys) {
            for (path, values, width) in [("translation", ts, 3), ("rotation", rs, 4), ("scale", ss, 3)] {
                let output = self.floats(values, width, None, false);
                channels.push(json!({ "sampler": samplers.len(), "target": { "node": node, "path": path } }));
                samplers.push(json!({ "input": input, "output": output, "interpolation": "LINEAR" }));
            }
        }
        self.animations.push(json!({ "name": name, "samplers": samplers, "channels": channels }));
    }

    /// The `.glb`: the scene is `root`; `extras` go beside the palette in the file's extras.
    fn finish(mut self, root: usize, mut extras: Value) -> Vec<u8> {
        self.bin.resize(self.bin.len().next_multiple_of(4), 0);
        extras["palette"] = json!(model_palette().iter().map(|(name, hex)| json!([name, hex])).collect::<Vec<_>>());
        let mut doc = json!({
            "asset": { "version": "2.0", "generator": "trailrider-export (core/trailrider-export)" },
            "scene": 0,
            "scenes": [{ "nodes": [root] }],
            "nodes": self.nodes,
            "meshes": self.meshes,
            "materials": [{
                "name": "toon",
                "pbrMetallicRoughness": { "baseColorFactor": [1.0, 1.0, 1.0, 1.0], "metallicFactor": 0.0, "roughnessFactor": 1.0 },
            }],
            "accessors": self.accessors,
            "bufferViews": self.views,
            "buffers": [{ "byteLength": self.bin.len() }],
            "extras": extras,
        });
        if !self.animations.is_empty() {
            doc["animations"] = json!(self.animations);
        }
        let mut text = serde_json::to_vec(&doc).expect("plain data");
        text.resize(text.len().next_multiple_of(4), b' ');
        glb(&text, &self.bin)
    }
}

/// The `.glb` container round a glTF's JSON and its binary buffer, both already padded to four bytes.
fn glb(json: &[u8], bin: &[u8]) -> Vec<u8> {
    let total = GLB_HEADER + CHUNK_HEADER + json.len() + CHUNK_HEADER + bin.len();
    let mut glb = Vec::with_capacity(total);
    glb.extend_from_slice(GLB_MAGIC);
    glb.extend_from_slice(&GLB_VERSION.to_le_bytes());
    glb.extend_from_slice(&(total as u32).to_le_bytes());
    for (chunk, kind) in [(json, JSON_CHUNK), (bin, BIN_CHUNK)] {
        glb.extend_from_slice(&(chunk.len() as u32).to_le_bytes());
        glb.extend_from_slice(kind);
        glb.extend_from_slice(chunk);
    }
    glb
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A `.glb` read back: its JSON and its binary buffer.
    fn read(glb: &[u8]) -> (Value, Vec<u8>) {
        let word = |at: usize| u32::from_le_bytes(glb[at..at + 4].try_into().unwrap()) as usize;
        assert_eq!(&glb[0..4], b"glTF");
        assert_eq!((word(4), word(8)), (2, glb.len()));
        let text = word(12);
        assert_eq!(&glb[16..20], b"JSON");
        let doc: Value = serde_json::from_slice(&glb[20..20 + text]).unwrap();
        let bin_at = 20 + text;
        assert_eq!(&glb[bin_at + 4..bin_at + 8], b"BIN\0");
        let bin = glb[bin_at + 8..bin_at + 8 + word(bin_at)].to_vec();
        assert_eq!(doc["buffers"][0]["byteLength"].as_u64().unwrap() as usize, bin.len());
        (doc, bin)
    }

    /// An accessor's values as f64, whatever their type.
    fn values(doc: &Value, bin: &[u8], accessor: usize) -> Vec<f64> {
        let a = &doc["accessors"][accessor];
        let view = &doc["bufferViews"][a["bufferView"].as_u64().unwrap() as usize];
        let at = view["byteOffset"].as_u64().unwrap() as usize;
        let bytes = &bin[at..at + view["byteLength"].as_u64().unwrap() as usize];
        let width = match a["type"].as_str().unwrap() {
            "SCALAR" => 1,
            "VEC3" => 3,
            _ => 4,
        };
        let out: Vec<f64> = match a["componentType"].as_u64().unwrap() as u32 {
            FLOAT => bytes.as_chunks::<4>().0.iter().map(|b| f64::from(f32::from_le_bytes(*b))).collect(),
            UNSIGNED_SHORT => bytes.as_chunks::<2>().0.iter().map(|b| f64::from(u16::from_le_bytes(*b))).collect(),
            _ => bytes.as_chunks::<4>().0.iter().map(|b| f64::from(u32::from_le_bytes(*b))).collect(),
        };
        assert_eq!(out.len(), a["count"].as_u64().unwrap() as usize * width);
        out
    }

    /// A mesh's triangles back in the core's layout, as far as glTF keeps it (no bone).
    fn triangles(doc: &Value, bin: &[u8], mesh: usize) -> Vec<[f32; MESH_FLOATS]> {
        let primitive = &doc["meshes"][mesh]["primitives"][0];
        let attribute = |name: &str| primitive["attributes"].get(name).map(|a| values(doc, bin, a.as_u64().unwrap() as usize));
        let position = attribute("POSITION").unwrap();
        let normal = attribute("NORMAL").unwrap();
        let palette = attribute("_PALETTE").unwrap();
        let outline = attribute("_OUTLINE").unwrap();
        let stretch = attribute("_STRETCH");
        let tint = attribute("_TINT");
        let indices = values(doc, bin, primitive["indices"].as_u64().unwrap() as usize);
        indices
            .iter()
            .map(|&i| {
                let i = i as usize;
                assert!(i < palette.len());
                let at = |v: &[f64], k: usize| v[i * 3 + k] as f32;
                let scalar = |v: &Option<Vec<f64>>| v.as_ref().map_or(0.0, |v| v[i] as f32);
                #[rustfmt::skip]
                let vertex = [
                    at(&position, 0), at(&position, 1), at(&position, 2), scalar(&stretch),
                    at(&normal, 0), at(&normal, 1), at(&normal, 2), 0.0,
                    palette[i] as f32, 0.0, 0.0, scalar(&tint),
                    at(&outline, 0), at(&outline, 1), at(&outline, 2), 0.0,
                ];
                vertex
            })
            .collect()
    }

    /// The bone float cleared, as triangles() gives it back.
    fn boneless(data: &[f32]) -> Vec<[f32; MESH_FLOATS]> {
        data.as_chunks::<MESH_FLOATS>()
            .0
            .iter()
            .map(|v| {
                let mut v = *v;
                v[slot::BONE] = 0.0;
                v
            })
            .collect()
    }

    /// The matrix glTF builds from a translation, rotation and scale.
    fn compose((t, [x, y, z, w], s): ([f64; 3], [f64; 4], [f64; 3])) -> [f64; 16] {
        let r = [
            [1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y - z * w), 2.0 * (x * z + y * w)],
            [2.0 * (x * y + z * w), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z - x * w)],
            [2.0 * (x * z - y * w), 2.0 * (y * z + x * w), 1.0 - 2.0 * (x * x + y * y)],
        ];
        let mut m = [0.0; 16];
        for col in 0..3 {
            for row in 0..3 {
                m[col * 4 + row] = r[row][col] * s[col];
            }
            m[12 + col] = t[col];
        }
        m[15] = 1.0;
        m
    }

    #[test]
    fn every_model_comes_back_as_built() {
        for name in MESHES {
            let mesh = models::mesh(name).unwrap();
            let (doc, bin) = read(&mesh_glb(name, &mesh));
            assert_eq!(triangles(&doc, &bin, 0), boneless(&mesh.data), "{name}");
            assert_eq!(doc["scenes"][0]["nodes"][0], 0);
        }
    }

    #[test]
    fn every_figure_comes_back_part_for_part() {
        for name in FIGURES {
            let figure = models::figure(name).unwrap();
            let (doc, bin) = read(&figure_glb(name, &figure));
            let mut back = Vec::new();
            for bone in 0..figure.bones {
                let expected: Vec<f32> = figure
                    .mesh
                    .data
                    .as_chunks::<MESH_FLOATS>()
                    .0
                    .iter()
                    .filter(|v| v[slot::BONE] as usize == bone)
                    .flatten()
                    .copied()
                    .collect();
                match doc["nodes"][bone].get("mesh") {
                    Some(mesh) => back.extend(triangles(&doc, &bin, mesh.as_u64().unwrap() as usize)),
                    None => assert!(expected.is_empty(), "{name} bone {bone}"),
                }
            }
            let mut built = boneless(&figure.mesh.data);
            // Back bone by bone: the same vertices, grouped by part.
            let order = |v: &[f32; MESH_FLOATS]| v.map(f32::to_bits);
            built.sort_by_key(order);
            back.sort_by_key(order);
            assert_eq!(back, built, "{name}");
            assert_eq!(doc["animations"].as_array().unwrap().len(), ANIMATIONS.len());
        }
    }

    #[test]
    fn bones_are_rigid_and_their_nodes_pose_like_the_core() {
        let poses = [
            REST,
            FigurePose { crouch: 1.0, lean: 0.8, turn: 0.4, slope: -0.45, phase: 1.3 },
            FigurePose { crouch: 0.3, lean: -1.2, turn: -1.5, slope: 0.15, phase: 2.9 },
        ];
        for name in FIGURES {
            let figure = models::figure(name).unwrap();
            for pose in poses {
                let posed = figure.posed(&pose);
                for (bone, m) in posed.as_chunks::<16>().0.iter().enumerate() {
                    let parts = decompose(m);
                    assert!(parts.2.iter().all(|s| (s - 1.0).abs() < 1e-4), "{name} bone {bone}: scale {:?}", parts.2);
                    for (a, b) in compose(parts).iter().zip(m) {
                        assert!((a - f64::from(*b)).abs() < 1e-4, "{name} bone {bone}: {a} vs {b}");
                    }
                }
            }
        }
    }

    #[test]
    fn colors_are_linear() {
        assert_eq!(linear("#000000"), [0.0, 0.0, 0.0]);
        assert_eq!(linear("#ffffff"), [1.0, 1.0, 1.0]);
        assert!((linear("#808080")[0] - 0.2158605).abs() < 1e-6);
    }

    #[test]
    fn normals_are_unit_long() {
        for (name, glb) in models() {
            let (doc, bin) = read(&glb);
            for mesh in doc["meshes"].as_array().unwrap() {
                let normal = values(&doc, &bin, mesh["primitives"][0]["attributes"]["NORMAL"].as_u64().unwrap() as usize);
                for n in normal.as_chunks::<3>().0 {
                    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
                    assert!((len - 1.0).abs() < 1e-3, "{name}: a normal {len} long");
                }
            }
        }
    }
}
