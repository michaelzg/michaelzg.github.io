//! Reads the packed models: node hierarchy and mesh primitives. `_source/pack.py` writes them from the Blender
//! exports and describes the format.

use glam::{Quat, Vec3};
use web_sys::WebGl2RenderingContext as GL;

use crate::gfx::{self, Mesh};

/// How far a shape key moves each position and normal.
#[derive(Clone)]
pub struct Key {
    pub pos: Vec<[f32; 3]>,
    pub nrm: Vec<[f32; 3]>,
}

#[derive(Clone)]
pub struct Prim {
    pub pos: Vec<[f32; 3]>,
    pub nrm: Vec<[f32; 3]>,
    pub uv: Option<Vec<[f32; 2]>>,
    pub color: Option<Vec<[f32; 3]>>,
    pub keys: Vec<Key>,
    pub idx: Vec<u32>,
    pub material: String,
}

impl Prim {
    /// Positions, normals and UVs at 0 to 2, two attributes for each shape key from 3, and vertex colours at 11.
    pub fn upload(&self, gl: &GL) -> Mesh {
        let blank;
        let uv = match &self.uv {
            Some(uv) => uv.as_flattened(),
            None => {
                blank = vec![0.0; self.pos.len() * 2];
                &blank
            }
        };
        let mut attrs = vec![(0, 3, self.pos.as_flattened()), (1, 3, self.nrm.as_flattened()), (2, 2, uv)];
        for (i, key) in (0..).zip(&self.keys) {
            attrs.push((3 + 2 * i, 3, key.pos.as_flattened()));
            attrs.push((4 + 2 * i, 3, key.nrm.as_flattened()));
        }
        if let Some(color) = &self.color {
            attrs.push((11, 3, color.as_flattened()));
        }
        gfx::mesh(gl, &attrs, Some(&self.idx))
    }

    /// Reflect in x, for the other one of a pair.
    pub fn mirror(&mut self) {
        for v in self.pos.iter_mut().chain(&mut self.nrm) {
            v[0] = -v[0];
        }
        for triangle in self.idx.as_chunks_mut::<3>().0 {
            triangle.swap(1, 2);
        }
    }
}

pub struct NodeData {
    pub name: String,
    pub parent: Option<usize>,
    pub t: Vec3,
    pub r: Quat,
    pub s: Vec3,
    pub mesh: Option<usize>,
}

pub struct Asset {
    pub nodes: Vec<NodeData>,
    /// Parents always come before their children.
    pub order: Vec<usize>,
    pub meshes: Vec<Vec<Prim>>,
}

/// Takes values off the front of the file, and nothing once it runs out.
struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn bytes(&mut self, n: usize) -> Option<&'a [u8]> {
        let (head, rest) = self.0.split_at_checked(n)?;
        self.0 = rest;
        Some(head)
    }
    fn array<const N: usize>(&mut self) -> Option<[u8; N]> {
        self.bytes(N)?.try_into().ok()
    }
    fn u8(&mut self) -> Option<u8> {
        self.array().map(|[b]| b)
    }
    fn u16(&mut self) -> Option<usize> {
        self.array().map(|b| u16::from_le_bytes(b) as usize)
    }
    fn u32(&mut self) -> Option<usize> {
        self.array().map(|b| u32::from_le_bytes(b) as usize)
    }
    /// An index, or nothing where the file says -1.
    fn link(&mut self) -> Option<Option<usize>> {
        self.array().map(|b| usize::try_from(i16::from_le_bytes(b)).ok())
    }
    fn floats<const N: usize>(&mut self) -> Option<[f32; N]> {
        let bytes = self.bytes(4 * N)?.as_chunks().0;
        Some(std::array::from_fn(|i| f32::from_le_bytes(bytes[i])))
    }
    fn text(&mut self) -> Option<String> {
        let n = self.u8()? as usize;
        String::from_utf8(self.bytes(n)?.to_vec()).ok()
    }

    /// Undo `steps` in pack.py: each number is the distance from the one before, low bytes first.
    fn steps<const N: usize>(&mut self, count: usize) -> Option<Vec<[u16; N]>> {
        let (low, high) = self.bytes(count.checked_mul(2 * N)?)?.split_at(count * N);
        let mut out = vec![[0; N]; count];
        for k in 0..N {
            let mut at = 0u16;
            for (i, v) in out.iter_mut().enumerate() {
                let z = u16::from_le_bytes([low[k * count + i], high[k * count + i]]);
                at = at.wrapping_add((z >> 1) ^ (z & 1).wrapping_neg());
                v[k] = at;
            }
        }
        Some(out)
    }

    /// Signed numbers on a grid of 2^-bits.
    fn grid<const N: usize>(&mut self, count: usize, bits: u8) -> Option<Vec<[f32; N]>> {
        let cell = (-f32::from(bits)).exp2();
        Some(self.steps(count)?.into_iter().map(|v| v.map(|q| f32::from(q as i16) * cell)).collect())
    }

    fn prim(&mut self) -> Option<Prim> {
        let material = self.text()?;
        let (count, indices) = (self.u32()?, self.u32()?);
        let [bits, has_uv, uv_bits, has_color, keys] = self.array()?;
        let pos = self.grid(count, bits)?;
        let nrm = self.steps(count)?.into_iter().map(unfold).collect();
        let idx = self.steps(indices)?.into_iter().map(|[i]| u32::from(i)).collect();
        let uv = if has_uv != 0 { Some(self.grid(count, uv_bits)?) } else { None };
        let color = if has_color != 0 {
            Some(self.steps(count)?.into_iter().map(|c| c.map(|v| f32::from(v) / 65535.0)).collect())
        } else {
            None
        };
        let keys = (0..keys)
            .map(|_| Some(Key { pos: self.grid(count, bits)?, nrm: self.grid(count, TURN)? }))
            .collect::<Option<_>>()?;
        Some(Prim { pos, nrm, uv, color, keys, idx, material })
    }

    fn asset(&mut self) -> Option<Asset> {
        let (nodes, meshes) = (self.u16()?, self.u16()?);
        let nodes: Vec<NodeData> = (0..nodes)
            .map(|_| {
                Some(NodeData {
                    name: self.text()?,
                    parent: self.link()?,
                    mesh: self.link()?,
                    t: self.floats()?.into(),
                    r: Quat::from_array(self.floats()?),
                    s: self.floats()?.into(),
                })
            })
            .collect::<Option<_>>()?;
        let meshes = (0..meshes)
            .map(|_| (0..self.u16()?).map(|_| self.prim()).collect())
            .collect::<Option<_>>()?;
        let mut children = vec![Vec::new(); nodes.len()];
        for (i, n) in nodes.iter().enumerate() {
            if let Some(parent) = n.parent {
                children.get_mut(parent)?.push(i);
            }
        }
        let mut order = Vec::with_capacity(nodes.len());
        let mut stack: Vec<usize> = (0..nodes.len()).filter(|&i| nodes[i].parent.is_none()).rev().collect();
        while let Some(i) = stack.pop() {
            order.push(i);
            stack.extend(children[i].iter().rev());
        }
        Some(Asset { nodes, order, meshes })
    }
}

/// Bits after the point in a shape key's normals, as in pack.py.
const TURN: u8 = 12;

/// Undo `fold` in pack.py: a direction flattened onto an octahedron.
fn unfold(v: [u16; 2]) -> [f32; 3] {
    let [x, y] = v.map(|q| f32::from(q as i16) / 2047.0);
    let z = 1.0 - x.abs() - y.abs();
    let (x, y) = if z < 0.0 { ((1.0 - y.abs()).copysign(x), (1.0 - x.abs()).copysign(y)) } else { (x, y) };
    Vec3::new(x, y, z).normalize().into()
}

pub fn load(bytes: &[u8]) -> Result<Asset, String> {
    let body = bytes.strip_prefix(b"HRT1").ok_or("not a packed model")?;
    Reader(body).asset().ok_or_else(|| "the packed model is cut short".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Fails when a model has been rebuilt in Blender but not packed again.
    #[test]
    fn packed_models_match_the_blender_exports() {
        macro_rules! pairs {
            ($($name:literal)*) => {
                [$(($name, &include_bytes!(concat!("../../models/", $name, ".glb"))[..],
                    &include_bytes!(concat!("../../../models/", $name, ".bin"))[..])),*]
            };
        }
        for (name, source, packed) in pairs!("campfire" "visitors" "camper" "toast" "pets" "owl") {
            let source = gltf::Gltf::from_slice(source).unwrap();
            let asset = load(packed).unwrap();
            assert_eq!(source.nodes().count(), asset.nodes.len(), "{name}");
            for (a, b) in source.nodes().zip(&asset.nodes) {
                let (t, r, s) = a.transform().decomposed();
                assert_eq!((a.name().unwrap(), a.mesh().map(|m| m.index())), (b.name.as_str(), b.mesh));
                assert!(Vec3::from(t).abs_diff_eq(b.t, 1e-6) && Vec3::from(s).abs_diff_eq(b.s, 1e-6));
                assert!(Quat::from_array(r).abs_diff_eq(b.r, 1e-6));
                for child in a.children() {
                    assert_eq!(asset.nodes[child.index()].parent, Some(a.index()));
                }
            }
            assert_eq!(source.meshes().count(), asset.meshes.len(), "{name}");
            for (mesh, prims) in source.meshes().zip(&asset.meshes) {
                assert_eq!(mesh.primitives().count(), prims.len());
                // the parts of a mesh share a grid fine enough for the farthest vertex or move among them
                let reach = prims.iter().flat_map(|p| p.keys.iter().map(|k| &k.pos).chain([&p.pos]))
                    .flat_map(|v| v.as_flattened()).fold(0f32, |a, v| a.max(v.abs()));
                let cell = (reach / 8000.).max(1. / 16000.);
                for (a, b) in mesh.primitives().zip(prims) {
                    let what = format!("{} in {name}", b.material);
                    let read = a.reader(|_| source.blob.as_deref());
                    assert_eq!(a.material().name(), Some(b.material.as_str()));
                    assert!(read.read_indices().unwrap().into_u32().eq(b.idx.iter().copied()), "{what}");
                    let near = |a: [f32; 3], b: &[f32; 3], by: f32| Vec3::from(a).abs_diff_eq((*b).into(), by);
                    assert_eq!(read.read_positions().unwrap().count(), b.pos.len(), "{what}");
                    assert!(read.read_positions().unwrap().zip(&b.pos).all(|(a, b)| near(a, b, cell)), "{what}");
                    assert!(read.read_normals().unwrap().zip(&b.nrm).all(|(a, b)| near(a, b, 0.0015)), "{what}");
                    assert_eq!(read.read_tex_coords(0).is_some(), b.uv.is_some(), "{what}");
                    if let Some(uv) = &b.uv {
                        let same = read.read_tex_coords(0).unwrap().into_f32().zip(uv)
                            .all(|(a, b)| (a[0] - b[0]).abs() < 3e-4 && (a[1] - b[1]).abs() < 3e-4);
                        assert!(same, "{what}");
                    }
                    assert_eq!(read.read_colors(0).is_some(), b.color.is_some(), "{what}");
                    if let Some(color) = &b.color {
                        let source = read.read_colors(0).unwrap().into_rgb_f32();
                        assert!(source.zip(color).all(|(a, b)| near(a, b, 1e-5)), "{what}");
                    }
                    assert_eq!(read.read_morph_targets().count(), b.keys.len(), "{what}");
                    for ((p, n, _), key) in read.read_morph_targets().zip(&b.keys) {
                        assert!(p.unwrap().zip(&key.pos).all(|(a, b)| near(a, b, 2. * cell)), "{what}");
                        assert!(n.unwrap().zip(&key.nrm).all(|(a, b)| near(a, b, 2e-4)), "{what}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_damaged_model_is_refused() {
        let good = include_bytes!("../../../models/owl.bin");
        assert!(load(b"glTF").is_err());
        for cut in [4, 9, 300, good.len() - 1] {
            assert!(load(&good[..cut]).is_err(), "accepted {cut} bytes");
        }
    }
}
