//! Reads the parts of a VRM 0.x character that she needs: a glTF file with a skeleton, face shapes and springs.

use glam::{Mat4, Quat, Vec2, Vec3, Vec4};
use serde_json::Value;
use std::collections::HashMap;
use tiny_skia::Pixmap;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Vertex {
    pub position: Vec3,
    pub normal: Vec3,
    pub uv: Vec2,
    pub joints: [u16; 4],
    pub weights: [f32; 4],
}

pub struct Node {
    pub parent: Option<usize>,
    pub children: Vec<usize>,
    pub position: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
}

pub struct Mesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub parts: Vec<Part>,
    /// Position changes of the face shapes.
    pub shapes: Vec<Vec<Vec3>>,
    /// The nodes that move this mesh, with the matrix into each node's own space.
    pub joints: Vec<(usize, Mat4)>,
}

/// Some of the triangles of a mesh, with one material.
pub struct Part {
    pub start: u32,
    pub count: u32,
    pub material: usize,
}

/// What something is made of decides how it takes the light. The numbers are used by the shader.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    /// Eyes, brows and mouth: just as they are painted.
    Painted = 0,
    Skin = 1,
    Face = 2,
    Cloth = 3,
    Leather = 4,
    Hair = 5,
}

pub struct Material {
    pub color: Vec4,
    pub shade: Vec4,
    pub texture: Option<usize>,
    pub shade_texture: Option<usize>,
    /// Pixels less solid than this are left out. Zero for blended materials.
    pub cutoff: f32,
    pub blended: bool,
    pub two_sided: bool,
    pub shade_shift: f32,
    pub shade_toony: f32,
    /// In metres.
    pub outline: f32,
    pub outline_color: Vec4,
    pub order: i64,
    /// The skin of the face, which can blush.
    pub face: bool,
    pub kind: Kind,
    /// Fine relief, like the strands of her hair.
    pub relief: Option<usize>,
    /// The ring of light on her hair, and its colour.
    pub shine: Option<usize>,
    pub shine_color: Vec4,
}

pub struct Spring {
    pub stiffness: f32,
    pub gravity: Vec3,
    pub drag: f32,
    pub radius: f32,
    pub roots: Vec<usize>,
    pub colliders: Vec<Collider>,
}

#[derive(Clone, Copy)]
pub struct Collider {
    pub node: usize,
    pub offset: Vec3,
    pub radius: f32,
}

pub struct Model {
    pub nodes: Vec<Node>,
    /// Parents always come before their children here.
    pub order: Vec<usize>,
    pub meshes: Vec<Mesh>,
    pub materials: Vec<Material>,
    /// How many textures its file has
    pub textures: usize,
    pub bones: HashMap<String, usize>,
    /// Face shapes by name: mesh, shape and weight.
    pub expressions: HashMap<String, Vec<(usize, usize, f32)>>,
    pub springs: Vec<Spring>,
}

/// Bigger textures would only cost memory: she is never drawn that large.
const MAX_TEXTURE: u32 = 2048;

struct File<'a> {
    json: Value,
    data: &'a [u8],
}

fn index(v: &Value) -> Option<usize> {
    v.as_u64().map(|n| n as usize)
}

fn number(v: &Value, default: f32) -> f32 {
    v.as_f64().map_or(default, |n| n as f32)
}

fn list(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

fn floats<const N: usize>(v: &Value, default: [f32; N]) -> [f32; N] {
    let mut out = default;
    for (to, from) in out.iter_mut().zip(list(v)) {
        *to = number(from, *to);
    }
    out
}

/// VRM 0.x stores its own vectors as { x, y, z } in Unity's mirrored space.
fn unity(v: &Value) -> Vec3 {
    Vec3::new(number(&v["x"], 0.0), number(&v["y"], 0.0), -number(&v["z"], 0.0))
}

fn word(b: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?) as usize)
}

impl<'a> File<'a> {
    fn open(bytes: &'a [u8]) -> Option<File<'a>> {
        if bytes.get(..4)? != b"glTF" {
            return None;
        }
        let json_end = 20 + word(bytes, 12)?;
        let json = serde_json::from_slice(bytes.get(20..json_end)?).ok()?;
        let data = bytes.get(json_end + 8..json_end + 8 + word(bytes, json_end)?)?;
        Some(File { json, data })
    }

    fn view(&self, i: usize) -> Option<&'a [u8]> {
        let v = &self.json["bufferViews"][i];
        let start = index(&v["byteOffset"]).unwrap_or(0);
        self.data.get(start..start + index(&v["byteLength"])?)
    }

    /// Every number of an accessor, in order.
    fn numbers(&self, accessor: &Value) -> Option<Vec<f32>> {
        let a = &self.json["accessors"][index(accessor)?];
        let per_item = match a["type"].as_str()? {
            "SCALAR" => 1,
            "VEC2" => 2,
            "VEC3" => 3,
            "VEC4" => 4,
            "MAT4" => 16,
            _ => return None,
        };
        let count = index(&a["count"])?;
        let mut out = vec![0.0; count * per_item];
        let kind = a["componentType"].as_u64()?;
        if let Some(view) = index(&a["bufferView"]) {
            let bytes = self.view(view)?.get(index(&a["byteOffset"]).unwrap_or(0)..)?;
            let size = component_size(kind)?;
            let stride = index(&self.json["bufferViews"][view]["byteStride"]).unwrap_or(size * per_item);
            for item in 0..count {
                for n in 0..per_item {
                    out[item * per_item + n] = component(bytes, item * stride + n * size, kind)?;
                }
            }
        }
        // Face shapes often store only the points that move.
        let sparse = &a["sparse"];
        if let Some(changed) = index(&sparse["count"]) {
            let places = self.view(index(&sparse["indices"]["bufferView"])?)?.get(index(&sparse["indices"]["byteOffset"]).unwrap_or(0)..)?;
            let values = self.view(index(&sparse["values"]["bufferView"])?)?.get(index(&sparse["values"]["byteOffset"]).unwrap_or(0)..)?;
            let place_kind = sparse["indices"]["componentType"].as_u64()?;
            for i in 0..changed {
                let item = component(places, i * component_size(place_kind)?, place_kind)? as usize;
                for n in 0..per_item {
                    *out.get_mut(item * per_item + n)? = component(values, (i * per_item + n) * component_size(kind)?, kind)?;
                }
            }
        }
        if a["normalized"].as_bool() == Some(true) {
            let max = match kind {
                5121 => 255.0,
                5123 => 65535.0,
                _ => 1.0,
            };
            out.iter_mut().for_each(|n| *n /= max);
        }
        Some(out)
    }

    fn vectors(&self, accessor: &Value) -> Option<Vec<Vec3>> {
        Some(self.numbers(accessor)?.chunks_exact(3).map(Vec3::from_slice).collect())
    }
}

fn component_size(kind: u64) -> Option<usize> {
    match kind {
        5120 | 5121 => Some(1),
        5122 | 5123 => Some(2),
        5125 | 5126 => Some(4),
        _ => None,
    }
}

fn component(b: &[u8], at: usize, kind: u64) -> Option<f32> {
    Some(match kind {
        5121 => *b.get(at)? as f32,
        5123 => u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?) as f32,
        // Exact up to 16 million, far more points than she has.
        5125 => word(b, at)? as f32,
        5126 => f32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?),
        _ => return None,
    })
}

/// None if the file is damaged or not a VRM 0.x character.
pub fn load(bytes: &[u8]) -> Option<Model> {
    let file = File::open(bytes)?;
    let json = &file.json;
    let vrm = &json["extensions"]["VRM"];

    let mut nodes: Vec<Node> = list(&json["nodes"])
        .iter()
        .map(|n| Node {
            parent: None,
            children: list(&n["children"]).iter().filter_map(index).collect(),
            position: Vec3::from_array(floats(&n["translation"], [0.0; 3])),
            rotation: Quat::from_array(floats(&n["rotation"], [0.0, 0.0, 0.0, 1.0])),
            scale: Vec3::from_array(floats(&n["scale"], [1.0; 3])),
        })
        .collect();
    for parent in 0..nodes.len() {
        for child in nodes[parent].children.clone() {
            nodes.get_mut(child)?.parent = Some(parent);
        }
    }
    let mut order: Vec<usize> = (0..nodes.len()).filter(|&n| nodes[n].parent.is_none()).collect();
    let mut done = 0;
    while done < order.len() && order.len() <= nodes.len() {
        order.extend(&nodes[order[done]].children);
        done += 1;
    }
    if order.len() != nodes.len() {
        return None;
    }

    let mut meshes = Vec::new();
    for (m, mesh) in list(&json["meshes"]).iter().enumerate() {
        let skin = list(&json["nodes"]).iter().find(|n| index(&n["mesh"]) == Some(m)).and_then(|n| index(&n["skin"]))?;
        meshes.push(read_mesh(&file, mesh, &json["skins"][skin], nodes.len())?);
    }

    let textures = list(&json["textures"]).len();
    let materials = list(&vrm["materialProperties"]).iter().map(|m| read_material(m, textures)).collect::<Vec<_>>();
    if meshes.iter().flat_map(|m| &m.parts).any(|p| p.material >= materials.len()) {
        return None;
    }

    let bones: HashMap<_, _> = list(&vrm["humanoid"]["humanBones"])
        .iter()
        .filter_map(|b| Some((b["bone"].as_str()?.to_string(), index(&b["node"]).filter(|&n| n < nodes.len())?)))
        .collect();
    let expressions: HashMap<String, Vec<(usize, usize, f32)>> = list(&vrm["blendShapeMaster"]["blendShapeGroups"])
        .iter()
        .filter_map(|g| {
            let binds = list(&g["binds"]).iter().filter_map(|b| Some((index(&b["mesh"])?, index(&b["index"])?, number(&b["weight"], 0.0) / 100.0)));
            Some((g["name"].as_str()?.to_lowercase(), binds.filter(|b| meshes.get(b.0).is_some_and(|m| b.1 < m.shapes.len())).collect()))
        })
        .collect();

    // Most of the shapes of a face belong to no expression.
    let used = |mesh, shape| expressions.values().flatten().any(|b: &(usize, usize, f32)| (b.0, b.1) == (mesh, shape));
    for (m, mesh) in meshes.iter_mut().enumerate() {
        mesh.shapes.iter_mut().enumerate().filter(|(i, _)| !used(m, *i)).for_each(|(_, s)| *s = Vec::new());
    }

    let physics = &vrm["secondaryAnimation"];
    let groups = list(&physics["colliderGroups"]);
    let springs = list(&physics["boneGroups"])
        .iter()
        .filter(|g| g["comment"].as_str() != Some("Bust"))
        .map(|g| Spring {
            stiffness: number(&g["stiffiness"], 1.0), // spelled like this in the format
            gravity: unity(&g["gravityDir"]) * number(&g["gravityPower"], 0.0),
            drag: number(&g["dragForce"], 0.4),
            radius: number(&g["hitRadius"], 0.0),
            roots: list(&g["bones"]).iter().filter_map(index).filter(|&n| n < nodes.len()).collect(),
            colliders: list(&g["colliderGroups"])
                .iter()
                .filter_map(|c| groups.get(index(c)?))
                .flat_map(|group| list(&group["colliders"]).iter().filter_map(|c| Some(Collider { node: index(&group["node"])?, offset: unity(&c["offset"]), radius: number(&c["radius"], 0.0) })))
                .filter(|c| c.node < nodes.len())
                .collect(),
        })
        .collect();
    Some(Model { nodes, order, meshes, materials, textures: list(&file.json["textures"]).len(), bones, expressions, springs })
}

/// The pictures that her materials use, with colours multiplied by alpha. They are large and only the
/// graphics card needs them, so they are not kept with the model.
pub fn textures(bytes: &[u8], model: &Model) -> Option<Vec<Option<Pixmap>>> {
    let file = File::open(bytes)?;
    let used = |i: usize| model.materials.iter().any(|m| [m.texture, m.shade_texture, m.relief, m.shine].contains(&Some(i)));
    let read = |(i, texture): (usize, &Value)| {
        if !used(i) {
            return Some(None);
        }
        let image = &file.json["images"][index(&texture["source"])?];
        let map = Pixmap::decode_png(file.view(index(&image["bufferView"])?)?).ok()?;
        Some(Some(shrink(map)))
    };
    list(&file.json["textures"]).iter().enumerate().map(read).collect()
}

fn read_mesh(file: &File, mesh: &Value, skin: &Value, nodes: usize) -> Option<Mesh> {
    let joints: Vec<usize> = list(&skin["joints"]).iter().filter_map(index).collect();
    let inverse = file.numbers(&skin["inverseBindMatrices"])?;
    let joints: Vec<_> = joints.into_iter().zip(inverse.chunks_exact(16).map(Mat4::from_cols_slice)).collect();
    let mut out = Mesh { vertices: Vec::new(), indices: Vec::new(), parts: Vec::new(), shapes: Vec::new(), joints };
    let mut first_vertex = HashMap::new();
    for part in list(&mesh["primitives"]) {
        let a = &part["attributes"];
        // Parts usually share their points, so read those only once.
        let shared = index(&a["POSITION"])?;
        let base = match first_vertex.get(&shared) {
            Some(&base) => base,
            None => {
                let base = out.vertices.len();
                first_vertex.insert(shared, base);
                let (positions, normals) = (file.vectors(&a["POSITION"])?, file.vectors(&a["NORMAL"])?);
                let (uv, joints, weights) = (file.numbers(&a["TEXCOORD_0"])?, file.numbers(&a["JOINTS_0"])?, file.numbers(&a["WEIGHTS_0"])?);
                for (i, position) in positions.into_iter().enumerate() {
                    let j = joints.get(i * 4..i * 4 + 4)?;
                    out.vertices.push(Vertex {
                        position,
                        normal: *normals.get(i)?,
                        uv: Vec2::from_slice(uv.get(i * 2..i * 2 + 2)?),
                        joints: [j[0] as u16, j[1] as u16, j[2] as u16, j[3] as u16],
                        weights: weights.get(i * 4..i * 4 + 4)?.try_into().ok()?,
                    });
                }
                for (i, target) in list(&part["targets"]).iter().enumerate() {
                    if out.shapes.len() <= i {
                        out.shapes.push(Vec::new());
                    }
                    out.shapes[i].resize(base, Vec3::ZERO);
                    out.shapes[i].extend(file.vectors(&target["POSITION"])?);
                }
                base
            }
        };
        let start = out.indices.len();
        out.indices.extend(file.numbers(&part["indices"])?.into_iter().map(|i| i as u32 + base as u32));
        out.parts.push(Part { start: start as u32, count: (out.indices.len() - start) as u32, material: index(&part["material"])? });
    }
    let points = out.vertices.len();
    out.shapes.iter_mut().for_each(|s| s.resize(points, Vec3::ZERO));
    let sound = out.indices.iter().all(|&i| (i as usize) < points)
        && out.joints.iter().all(|j| j.0 < nodes)
        && out.vertices.iter().all(|v| v.joints.iter().all(|&j| (j as usize) < out.joints.len()));
    sound.then_some(out)
}

fn read_material(m: &Value, textures: usize) -> Material {
    let (f, v, t) = (&m["floatProperties"], &m["vectorProperties"], &m["textureProperties"]);
    let mode = number(&f["_BlendMode"], 0.0) as i32;
    let texture = |name: &str| index(&t[name]).filter(|&i| i < textures);
    let name = m["name"].as_str().unwrap_or("");
    let kind = [("HAIR", Kind::Hair), ("Face_00_SKIN", Kind::Face), ("_SKIN", Kind::Skin), ("Shoes", Kind::Leather), ("_CLOTH", Kind::Cloth)].into_iter().find(|k| name.contains(k.0)).map_or(Kind::Painted, |k| k.1);
    // Only her hair shines.
    let shine_color = Vec4::from_array(floats(&v["_EmissionColor"], [0.0; 4]));
    let shines = shine_color.truncate().length() > 0.0;
    Material {
        color: Vec4::from_array(floats(&v["_Color"], [1.0; 4])),
        shade: Vec4::from_array(floats(&v["_ShadeColor"], [1.0; 4])),
        texture: texture("_MainTex"),
        shade_texture: texture("_ShadeTexture").or(texture("_MainTex")),
        cutoff: if mode == 1 { number(&f["_Cutoff"], 0.5) } else { 0.0 },
        blended: mode >= 2,
        two_sided: number(&f["_CullMode"], 2.0) == 0.0,
        shade_shift: number(&f["_ShadeShift"], 0.0),
        shade_toony: number(&f["_ShadeToony"], 0.9),
        outline: if number(&f["_OutlineWidthMode"], 0.0) > 0.0 { number(&f["_OutlineWidth"], 0.0) * 0.01 } else { 0.0 },
        outline_color: Vec4::from_array(floats(&v["_OutlineColor"], [0.0, 0.0, 0.0, 1.0])),
        order: m["renderQueue"].as_i64().unwrap_or(2000),
        face: kind == Kind::Face,
        kind,
        relief: texture("_BumpMap").filter(|_| [Kind::Hair, Kind::Skin].contains(&kind)),
        shine: texture("_EmissionMap").filter(|_| shines),
        shine_color,
    }
}

/// A picture of half the size, each pixel the average of four. None if it cannot get any smaller.
pub fn half(map: &Pixmap) -> Option<Pixmap> {
    let mut half = Pixmap::new(map.width() / 2, map.height() / 2)?;
    let (w, from) = (map.width() as usize * 4, map.data());
    let half_width = half.width() as usize * 4;
    for (y, row) in half.data_mut().chunks_exact_mut(half_width).enumerate() {
        let (above, below) = (&from[y * 2 * w..][..w], &from[(y * 2 + 1) * w..][..w]);
        for (x, out) in row.iter_mut().enumerate() {
            let at = x / 4 * 8 + x % 4;
            *out = ((above[at] as u32 + above[at + 4] as u32 + below[at] as u32 + below[at + 4] as u32 + 2) / 4) as u8;
        }
    }
    Some(half)
}

/// Halves a picture until it is small enough.
fn shrink(mut map: Pixmap) -> Pixmap {
    while map.width().max(map.height()) > MAX_TEXTURE {
        let Some(smaller) = half(&map) else { break };
        map = smaller;
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &[u8] = include_bytes!("../model/companion.vrm");

    #[test]
    fn reads_her() {
        let her = load(FILE).unwrap();
        assert!(her.meshes.iter().all(|m| !m.parts.is_empty()) && !her.springs.is_empty());
        for bone in ["hips", "head", "leftUpperArm", "rightLowerLeg", "leftEye", "rightIndexProximal"] {
            assert!(her.bones.contains_key(bone), "{bone}");
        }
        for name in ["joy", "angry", "sorrow", "fun", "blink", "a", "surprised"] {
            let binds = &her.expressions[name];
            assert!(!binds.is_empty() && binds.iter().any(|b| her.meshes[b.0].shapes[b.1].iter().any(|v| v.length() > 1e-4)), "{name} must move something");
        }
        assert_eq!(her.materials.iter().filter(|m| m.face).count(), 1, "she needs a face to blush");
        let pictures = textures(FILE, &her).unwrap();
        assert!(pictures.iter().flatten().all(|t| t.width() <= MAX_TEXTURE));
        assert!(her.materials.iter().filter_map(|m| m.texture).all(|t| pictures[t].is_some()));
        assert!(her.nodes.iter().all(|n| n.rotation.is_near_identity()), "poses rely on a neutral skeleton");
    }

    #[test]
    fn refuses_damaged_files() {
        assert!(load(b"").is_none() && load(b"glTF").is_none() && load(&FILE[..4000]).is_none() && load(&FILE[..FILE.len() / 2]).is_none());
    }
}
