//! The hand poses and facial expressions share shape keys across the colour,
//! ink and shadow passes.

use web_sys::WebGl2RenderingContext as GL;

use crate::{gfx, Piece};

pub fn load(gl: &GL, bytes: &[u8], props: &[&str]) -> Result<Vec<Piece>, String> {
    let file = gltf::Gltf::from_slice(bytes).map_err(|e| e.to_string())?;
    let blob = file.blob.as_deref().ok_or("camper has no binary chunk")?;
    let mut pieces = Vec::new();
    for mesh in file.meshes() {
        for p in mesh.primitives() {
            let part = match p.material().name() {
                Some("M_Skin") => 0.,
                Some("M_Nail") => 1.,
                Some("M_Jacket") => 2.,
                Some("M_Cuff") => 3.,
                Some("M_Piping") => 4.,
                Some("M_Stitch") => 5.,
                Some(name) => {
                    let Some(i) = props.iter().position(|&n| n == name) else { continue };
                    6. + i as f32
                }
                _ => continue,
            };
            let read = p.reader(|b| (b.index() == 0).then_some(blob));
            let pos: Vec<_> = read.read_positions().ok_or("missing vertices")?.flatten().collect();
            let nrm: Vec<_> = read.read_normals().ok_or("missing normals")?.flatten().collect();
            let uv: Vec<_> = read.read_tex_coords(0).ok_or("missing UVs")?.into_f32().flatten().collect();
            let idx: Vec<_> = read.read_indices().ok_or("missing triangles")?.into_u32().collect();
            let keys: Vec<(Vec<f32>, Vec<f32>)> = read
                .read_morph_targets()
                .filter_map(|(p, n, _)| Some((p?.flatten().collect(), n?.flatten().collect())))
                .collect();
            if part < 2. && keys.len() != 4 {
                return Err(format!("expected four camper hand shapes, found {}", keys.len()));
            }
            let name = p.material().name().unwrap_or_default();
            let mut attrs = vec![(0, 3, &pos[..]), (1, 3, &nrm[..]), (2, 2, &uv[..])];
            if matches!(name, "M_Face" | "M_Ink" | "M_Eye") {
                let expected = if name == "M_Face" { 2 } else { 1 };
                if keys.len() != expected {
                    return Err(format!("missing expression on {name}"));
                }
            }
            let colors: Vec<_>;
            if matches!(name, "M_Face" | "M_Eye" | "M_Hair") {
                colors = read.read_colors(0).ok_or("missing portrait colours")?.into_rgb_f32().flatten().collect();
                attrs.push((11, 3, &colors[..]));
            }
            for (i, (dp, dn)) in keys.iter().enumerate() {
                attrs.push((3 + 2 * i as u32, 3, dp));
                attrs.push((4 + 2 * i as u32, 3, dn));
            }
            pieces.push(Piece { mesh: gfx::mesh(gl, &attrs, Some(&idx)), part });
        }
    }
    if (0..6 + props.len()).any(|i| !pieces.iter().any(|p| p.part == i as f32)) {
        return Err("incomplete camper model".into());
    }
    Ok(pieces)
}
