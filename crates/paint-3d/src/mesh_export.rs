//! Static geometry exporters. Positions are in metres, Y up.
use crate::{
    model::{err, Model, Res, MAX_TRIANGLES, MAX_VERTICES},
    render::{geometry_of, Geo},
    Object,
};
use std::io::Write;

pub fn encode(m: &Model, ext: &str) -> Res<Vec<u8>> {
    crate::render::check_size(std::iter::once(m))?;
    let g = geometry_of(std::iter::once((&Object::new(0), m)));
    if g.tris.is_empty()
        || g.pos.len() > MAX_VERTICES
        || g.tris.len() > MAX_TRIANGLES
        || g.pos.iter().any(|p| !p.is_finite())
        || g.tris.iter().flatten().any(|&i| i as usize >= g.pos.len())
    {
        return err("Invalid mesh");
    }
    let mut b = vec![];
    match ext {
        "stl" => {
            b.resize(80, 0);
            int(&mut b, g.tris.len() as i32);
            for t in &g.tris {
                let [a, c, d] = t.map(|i| g.pos[i as usize]);
                let n = (c - a).cross(d - a).normalize_or_zero();
                for p in [n, a, c, d] {
                    floats(&mut b, p.to_array())
                }
                b.extend([0, 0]);
            }
        }
        "ply" => {
            writeln!(b,"ply\nformat binary_little_endian 1.0\nelement vertex {}\nproperty float x\nproperty float y\nproperty float z\nelement face {}\nproperty list uchar int vertex_indices\nend_header",g.pos.len(),g.tris.len()).unwrap();
            for p in g.pos {
                floats(&mut b, p.to_array())
            }
            for t in g.tris {
                b.push(3);
                for i in t {
                    int(&mut b, i as i32)
                }
            }
        }
        "dae" => dae(&mut b, &g),
        "pmx" => pmx(&mut b, &g),
        "fbx" => fbx(&mut b, &g),
        _ => return err("Unsupported 3D format"),
    }
    Ok(b)
}
fn int(b: &mut Vec<u8>, i: i32) {
    b.extend(i.to_le_bytes())
}
fn floats(b: &mut Vec<u8>, v: impl IntoIterator<Item = f32>) {
    for x in v {
        b.extend(x.to_le_bytes())
    }
}
fn string(b: &mut Vec<u8>, s: &str) {
    int(b, s.len() as i32);
    b.extend(s.as_bytes())
}
fn pmx(b: &mut Vec<u8>, g: &Geo) {
    b.extend(b"PMX ");
    floats(b, [2.]);
    b.extend([8, 1, 0, 4, 4, 4, 4, 4, 4]);
    for s in ["Mesh", "Mesh", "", ""] {
        string(b, s)
    }
    int(b, g.pos.len() as i32);
    let mut normals = vec![glam::Vec3::ZERO; g.pos.len()];
    for t in &g.tris {
        let [a, c, d] = t.map(|i| g.pos[i as usize]);
        let n = (c - a).cross(d - a);
        for &i in t {
            normals[i as usize] += n
        }
    }
    for (i, p) in g.pos.iter().enumerate() {
        let n = g.nrm[i]
            .try_normalize()
            .or_else(|| normals[i].try_normalize())
            .unwrap_or(glam::Vec3::Y);
        floats(
            b,
            [
                p.x / 0.08,
                p.y / 0.08,
                -p.z / 0.08,
                n.x,
                n.y,
                -n.z,
                g.uv[i].x,
                g.uv[i].y,
            ],
        );
        b.push(0);
        int(b, 0);
        floats(b, [1.]);
    }
    let count = (3 * g.tris.len()) as i32;
    int(b, count);
    for &[a, c, d] in &g.tris {
        for i in [a, d, c] {
            int(b, i as i32)
        }
    }
    int(b, 0);
    int(b, 1);
    string(b, "Mesh");
    string(b, "Mesh");
    floats(b, [1., 1., 1., 1., 0., 0., 0., 1., 0.4, 0.4, 0.4]);
    b.push(1);
    floats(b, [0.; 5]);
    int(b, -1);
    int(b, -1);
    b.extend([0, 1, 0]);
    string(b, "");
    int(b, count);
    // BDEF1 binds the entire mesh to one stationary root.
    int(b, 1);
    string(b, "Root");
    string(b, "Root");
    floats(b, [0.; 3]);
    int(b, -1);
    int(b, 0);
    b.extend([30, 0]);
    floats(b, [0., 1., 0.]);
    int(b, 0);
    int(b, 2);
    string(b, "Root");
    string(b, "Root");
    b.push(1);
    int(b, 1);
    b.push(0);
    int(b, 0);
    string(b, "表情");
    string(b, "Exp");
    b.push(1);
    int(b, 0);
    int(b, 0);
    int(b, 0);
}
fn dae(b: &mut Vec<u8>, g: &Geo) {
    write!(b,r##"<?xml version="1.0" encoding="utf-8"?>
<COLLADA xmlns="http://www.collada.org/2005/11/COLLADASchema" version="1.4.1">
<asset><created>1970-01-01T00:00:00Z</created><modified>1970-01-01T00:00:00Z</modified><unit meter="1" name="meter"/><up_axis>Y_UP</up_axis></asset>
<library_geometries><geometry id="g"><mesh><source id="p"><float_array id="pa" count="{}">"##,g.pos.len()*3).unwrap();
    for p in &g.pos {
        write!(b, "{} {} {} ", p.x, p.y, p.z).unwrap()
    }
    write!(b,r##"</float_array><technique_common><accessor source="#pa" count="{}" stride="3"><param name="X" type="float"/><param name="Y" type="float"/><param name="Z" type="float"/></accessor></technique_common></source>
 <vertices id="v"><input semantic="POSITION" source="#p"/></vertices>
 <triangles count="{}"><input semantic="VERTEX" source="#v" offset="0"/><p>"##,g.pos.len(),g.tris.len()).unwrap();
    for i in g.tris.iter().flatten() {
        write!(b, "{i} ").unwrap()
    }
    b.extend(br##"</p></triangles></mesh></geometry></library_geometries>
 <library_visual_scenes><visual_scene id="Scene"><node id="Mesh"><instance_geometry url="#g"/></node></visual_scene></library_visual_scenes><scene><instance_visual_scene url="#Scene"/></scene></COLLADA>"##);
}
fn fbx(b: &mut Vec<u8>, g: &Geo) {
    b.extend(
        br#"; FBX 7.4.0 project file
FBXHeaderExtension: {
 FBXHeaderVersion: 1003
 FBXVersion: 7400
 Creator: "GrazySAI"
}
GlobalSettings: {
 Version: 1000
 Properties70: {
  P: "UpAxis", "int", "Integer", "",1
  P: "UpAxisSign", "int", "Integer", "",1
  P: "FrontAxis", "int", "Integer", "",2
  P: "FrontAxisSign", "int", "Integer", "",1
  P: "CoordAxis", "int", "Integer", "",0
  P: "CoordAxisSign", "int", "Integer", "",1
  P: "UnitScaleFactor", "double", "Number", "",100
 }
}
Objects: {
 Geometry: 1, "Geometry::Mesh", "Mesh" {
  GeometryVersion: 124
"#,
    );
    write!(b, "  Vertices: *{} {{\n   a: ", g.pos.len() * 3).unwrap();
    for (i, p) in g.pos.iter().enumerate() {
        if i > 0 {
            b.push(b',')
        }
        writeln!(b, "{},{},{}", p.x, p.y, p.z).unwrap()
    }
    write!(
        b,
        "  }}\n  PolygonVertexIndex: *{} {{\n   a: ",
        g.tris.len() * 3
    )
    .unwrap();
    for (i, [a, c, d]) in g.tris.iter().enumerate() {
        if i > 0 {
            b.push(b',')
        }
        writeln!(b, "{a},{c},{}", !(*d as i32)).unwrap()
    }
    b.extend(
        br#"  }
 }
 Model: 2, "Model::Mesh", "Mesh" {
  Version: 232
 }
}
Connections: {
 C: "OO",1,2
 C: "OO",2,0
}
"#,
    );
}
