//! Triangle meshes without a scene hierarchy. Counts in imported files are untrusted.
use crate::model::{err, Error, Mesh, Model, Node, Prim, Res, MAX_TRIANGLES, MAX_VERTICES};
use glam::{Quat, Vec3};

pub(crate) fn mesh(prims: Vec<Prim>) -> Model {
    let triangles = prims.iter().map(|p| p.idx.len() / 3).sum();
    Model {
        roots: vec![0],
        nodes: vec![Node {
            name: "Mesh".into(),
            parent: None,
            children: vec![],
            t: Vec3::ZERO,
            r: Quat::IDENTITY,
            s: Vec3::ONE,
            mesh: Some(0),
            skin: None,
            joint: false,
        }],
        meshes: vec![Mesh {
            name: "Mesh".into(),
            prims,
            ..Default::default()
        }],
        triangles,
        ..Default::default()
    }
}

fn plain() -> Prim {
    Prim {
        color: [1.; 4],
        double: true,
        ..Default::default()
    }
}

fn invalid() -> Error {
    Error("Invalid or unsupported triangle mesh".into())
}

fn add_facet(p: &mut Prim, tri: [Vec3; 3]) -> Res<()> {
    if p.pos.len() + 3 > MAX_VERTICES || !tri.iter().all(|v| v.is_finite()) {
        return Err(invalid());
    }
    let i = p.pos.len() as u32;
    p.idx.extend([i, i + 1, i + 2]);
    p.pos.extend(tri);
    Ok(())
}

pub fn stl(data: &[u8]) -> Res<Model> {
    let mut p = plain();
    if let Some(header) = data.get(80..84) {
        let n = u32::from_le_bytes(header.try_into().unwrap()) as usize;
        if n <= MAX_VERTICES / 3 && data.len() == 84 + 50 * n {
            for facet in data[84..].as_chunks::<50>().0 {
                let mut f = facet[12..48]
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .copied()
                    .map(f32::from_le_bytes);
                add_facet(
                    &mut p,
                    std::array::from_fn(|_| {
                        Vec3::new(f.next().unwrap(), f.next().unwrap(), f.next().unwrap())
                    }),
                )?;
            }
            return Ok(mesh(vec![p]));
        }
    }
    let text = std::str::from_utf8(data).map_err(|_| invalid())?;
    if !text.trim_start().starts_with("solid") {
        return Err(invalid());
    }
    let mut tri = [Vec3::ZERO; 3];
    let mut count = 0;
    for line in text.lines() {
        let mut fields = line.split_ascii_whitespace();
        match fields.next() {
            Some("vertex") if count < 3 => {
                let mut value = || {
                    fields
                        .next()
                        .and_then(|n| n.parse().ok())
                        .ok_or_else(invalid)
                };
                tri[count] = Vec3::new(value()?, value()?, value()?);
                count += 1;
            }
            Some("endfacet") if count == 3 => {
                add_facet(&mut p, tri)?;
                count = 0;
            }
            Some("vertex" | "endfacet") => return Err(invalid()),
            _ => {}
        }
    }
    if count != 0 {
        return Err(invalid());
    }
    Ok(mesh(vec![p]))
}

#[derive(Clone, Copy)]
enum Scalar {
    I8,
    U8,
    I16,
    U16,
    I32,
    U32,
    F32,
    F64,
}

impl Scalar {
    fn parse(s: &str) -> Res<Self> {
        Ok(match s {
            "char" | "int8" => Self::I8,
            "uchar" | "uint8" => Self::U8,
            "short" | "int16" => Self::I16,
            "ushort" | "uint16" => Self::U16,
            "int" | "int32" => Self::I32,
            "uint" | "uint32" => Self::U32,
            "float" | "float32" => Self::F32,
            "double" | "float64" => Self::F64,
            _ => return Err(invalid()),
        })
    }
}
enum Values<'a> {
    Text(std::str::SplitAsciiWhitespace<'a>),
    Binary(&'a [u8], bool),
}
impl Values<'_> {
    fn read(&mut self, ty: Scalar) -> Res<f64> {
        let value = match self {
            Self::Text(it) => it.next().and_then(|s| s.parse().ok()).ok_or_else(invalid)?,
            Self::Binary(data, big) => {
                macro_rules! read {
                    ($ty:ty) => {{
                        let (mut bytes, rest) = data
                            .split_first_chunk::<{ std::mem::size_of::<$ty>() }>()
                            .map(|(v, r)| (*v, r))
                            .ok_or_else(invalid)?;
                        *data = rest;
                        if *big {
                            bytes.reverse()
                        }
                        f64::from(<$ty>::from_le_bytes(bytes))
                    }};
                }
                match ty {
                    Scalar::I8 => read!(i8),
                    Scalar::U8 => read!(u8),
                    Scalar::I16 => read!(i16),
                    Scalar::U16 => read!(u16),
                    Scalar::I32 => read!(i32),
                    Scalar::U32 => read!(u32),
                    Scalar::F32 => read!(f32),
                    Scalar::F64 => read!(f64),
                }
            }
        };
        if !value.is_finite() {
            return Err(invalid());
        }
        Ok(value)
    }
    fn index(&mut self, ty: Scalar, limit: usize) -> Res<usize> {
        let n = self.read(ty)?;
        if n < 0.0 || n.fract() != 0.0 || n >= limit as f64 {
            return Err(invalid());
        }
        Ok(n as usize)
    }
}

pub fn ply(mut data: &[u8]) -> Res<Model> {
    let mut format = None;
    let mut elements = Vec::new();
    let mut header_size = 0;
    loop {
        let at = data.iter().position(|b| *b == b'\n').ok_or_else(invalid)?;
        header_size += at + 1;
        if header_size > 65536 {
            return Err(invalid());
        }
        let line = std::str::from_utf8(&data[..at]).map_err(|_| invalid())?;
        data = &data[at + 1..];
        let words: Vec<_> = line.split_ascii_whitespace().collect();
        match words.as_slice() {
            ["ply"] if header_size == at + 1 => {}
            _ if header_size == at + 1 => return Err(invalid()),
            ["format", f, "1.0"] => format = Some(*f),
            ["comment" | "obj_info", ..] | [] => {}
            ["element", name, n] => {
                let count = n.parse::<usize>().map_err(|_| invalid())?;
                if count > MAX_VERTICES {
                    return Err(invalid());
                }
                elements.push((*name, count, Vec::new()));
            }
            ["property", ty, name] => {
                elements
                    .last_mut()
                    .ok_or_else(invalid)?
                    .2
                    .push((*name, None, Scalar::parse(ty)?))
            }
            ["property", "list", size, ty, name] => elements
                .last_mut()
                .ok_or_else(invalid)?
                .2
                .push((*name, Some(Scalar::parse(size)?), Scalar::parse(ty)?)),
            ["end_header"] => break,
            _ => return Err(invalid()),
        }
    }
    let mut values = match format {
        Some("ascii") => Values::Text(
            std::str::from_utf8(data)
                .map_err(|_| invalid())?
                .split_ascii_whitespace(),
        ),
        Some("binary_little_endian") => Values::Binary(data, false),
        Some("binary_big_endian") => Values::Binary(data, true),
        _ => return err("PLY: unsupported encoding"),
    };
    let mut p = plain();
    for (kind, n, properties) in elements {
        if properties.is_empty() {
            return Err(invalid());
        }
        for _ in 0..n {
            let mut v = Vec3::NAN;
            let mut normal = Vec3::NAN;
            for &(name, list, ty) in &properties {
                if let Some(size) = list {
                    let count = values.index(size, MAX_VERTICES + 1)?;
                    if kind == "face" && matches!(name, "vertex_indices" | "vertex_index") {
                        if count < 3 || p.idx.len() / 3 + count - 2 > MAX_TRIANGLES {
                            return Err(invalid());
                        }
                        let mut next = || values.index(ty, p.pos.len()).map(|x| x as u32);
                        let first = next()?;
                        let mut prev = next()?;
                        for _ in 2..count {
                            let last = next()?;
                            p.idx.extend([first, prev, last]);
                            prev = last;
                        }
                    } else {
                        for _ in 0..count {
                            values.read(ty)?;
                        }
                    }
                } else {
                    let f = values.read(ty)? as f32;
                    match name {
                        "x" => v.x = f,
                        "y" => v.y = f,
                        "z" => v.z = f,
                        "nx" => normal.x = f,
                        "ny" => normal.y = f,
                        "nz" => normal.z = f,
                        _ => {}
                    }
                }
            }
            if kind == "vertex" {
                if !v.is_finite() || p.pos.len() >= MAX_VERTICES {
                    return Err(invalid());
                }
                p.pos.push(v);
                if normal.is_finite() {
                    p.nrm.push(normal.normalize_or_zero())
                }
            }
        }
    }
    if p.nrm.len() != p.pos.len() {
        p.nrm.clear()
    }
    Ok(mesh(vec![p]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ascii_stl_checks_vertices() {
        let text = "solid mesh\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 1 0 0\nvertex 0 1 0\nendloop\nendfacet\nendsolid mesh";
        assert_eq!(stl(text.as_bytes()).unwrap().triangles, 1);
        assert!(stl(text.replace("1 0 0", "NaN 0 0").as_bytes()).is_err());
        assert!(stl(&[0; 85]).is_err());
    }

    #[test]
    fn ply_quad_and_bad_indices() {
        let header = "ply\nformat ascii 1.0\nelement vertex 4\nproperty float x\nproperty float y\nproperty float z\nelement face 1\nproperty list uchar int vertex_indices\nend_header\n";
        let text = format!("{header}0 0 0 1 0 0 1 1 0 0 1 0 4 0 1 2 ");
        assert_eq!(ply(format!("{text}3").as_bytes()).unwrap().triangles, 2);
        assert!(ply(format!("{text}4").as_bytes()).is_err());
        assert!(ply(text.as_bytes()).is_err());
        let mut bytes = header.replace("ascii", "binary_big_endian").into_bytes();
        for x in [0f32, 0., 0., 1., 0., 0., 1., 1., 0., 0., 1., 0.] {
            bytes.extend(x.to_be_bytes());
        }
        bytes.push(4);
        for i in 0i32..4 {
            bytes.extend(i.to_be_bytes());
        }
        assert_eq!(ply(&bytes).unwrap().triangles, 2);
    }
}
