//! Canvas history stores a whole layer tree. Prepare native vector data before
//! changing the document, then install it in the same history step as the pixels.
use kurbo::{Affine, Point};
use paint_core::{layer::VectorData, resample::Mode, Document, Layer};
use paint_formats::{sai2_text as text, sai2_vector as vector};
use std::{collections::HashMap, io};

#[derive(Clone, Copy)]
pub(super) enum CanvasEdit {
    Turn(u8),
    Trim,
    Frame(u32, u32, i32, i32),
    Scale(u32, u32, Mode),
    Flatten,
}
impl CanvasEdit {
    pub(super) fn apply(self, doc: &mut Document) -> io::Result<bool> {
        let (w, h) = (doc.width as f64, doc.height as f64);
        let matrix = match self {
            Self::Turn(0) => Affine::new([-1., 0., 0., 1., w, 0.]),
            Self::Turn(1) => Affine::new([1., 0., 0., -1., 0., h]),
            Self::Turn(2) => Affine::new([0., -1., 1., 0., 0., w]),
            Self::Turn(_) => Affine::new([0., 1., -1., 0., h, 0.]),
            Self::Trim => {
                let Some((x, y, r, b)) = doc.selection.canvas_bounds(doc.width, doc.height) else {
                    return Ok(false);
                };
                return Self::Frame((r - x) as u32, (b - y) as u32, -x, -y).apply(doc);
            }
            Self::Frame(_, _, dx, dy) => Affine::translate((dx as f64, dy as f64)),
            Self::Scale(nw, nh, _) => Affine::scale_non_uniform(nw as f64 / w, nh as f64 / h),
            Self::Flatten => {
                doc.flatten_layers();
                return Ok(true);
            }
        };
        let mut changed = HashMap::new();
        prepare(&doc.layers, matrix, &mut changed)?;
        match self {
            Self::Turn(0) => doc.flip_canvas(true),
            Self::Turn(1) => doc.flip_canvas(false),
            Self::Turn(n) => doc.rotate_canvas(n != 2),
            Self::Frame(nw, nh, dx, dy) => doc.reframe_canvas(nw, nh, dx, dy),
            Self::Scale(nw, nh, mode) => doc.resample_canvas(nw, nh, mode),
            Self::Trim | Self::Flatten => unreachable!(),
        };
        install(&mut doc.layers, &mut changed);
        Ok(true)
    }
}
type Changes = HashMap<u64, (VectorData, paint_core::tile::ColorMap)>;
fn prepare(layers: &[Layer], m: Affine, out: &mut Changes) -> io::Result<()> {
    let [a, b, c, d, _, _] = m.as_coeffs();
    let relative = |[x, y]: [f64; 2]| [a * x + c * y, b * x + d * y];
    let absolute = |[x, y]: [f64; 2]| {
        let p = m * Point::new(x, y);
        [p.x, p.y]
    };
    for l in layers {
        if let Some(children) = &l.children {
            prepare(children, m, out)?;
        }
        let Some(v) = &l.vector else { continue };
        let mut pixels = paint_core::tile::ColorMap::new();
        let raw = match &v.kind {
            b"shap" | b"liwk" => {
                let line = v.kind == *b"liwk";
                let mut shapes = vector::parse(&v.raw, line)?;
                for s in &mut shapes {
                    if let vector::Style::Linework { size, .. } = &mut s.style {
                        // SAI2 has one width per stroke, even for anisotropic scaling.
                        *size *= m.determinant().abs().sqrt() as f32;
                    }
                    for path in &mut s.paths {
                        path.offset = absolute(path.offset);
                        for n in &mut path.points {
                            n.point = relative(n.point);
                            n.handle_in = relative(n.handle_in);
                            n.handle_out = relative(n.handle_out);
                        }
                    }
                }
                pixels = paint_formats::linework::render_layer_shapes(&shapes, line);
                vector::write(&shapes, line)
            }
            b"text" => {
                let mut t = text::parse(&v.raw).ok_or_else(|| io::Error::other("SAI2 text"))?;
                [t.x, t.y] = absolute([t.x, t.y]);
                let [u, vv, r, s] = t.matrix;
                let ([u, vv], [r, s]) = (relative([u, vv]), relative([r, s]));
                t.matrix = [u, vv, r, s];
                let raw = patch_text(&v.raw, &t)?;
                text::render(&t, &mut pixels);
                raw
            }
            _ => continue,
        };
        out.insert(l.uid, (VectorData { kind: v.kind, raw }, pixels));
    }
    Ok(())
}

// Keep opaque font, formatting and extension blocks byte-for-byte.
fn patch_text(raw: &[u8], t: &text::TextLayer) -> io::Result<Vec<u8>> {
    if raw.len() < 24 {
        return Err(io::Error::other("SAI2 text"));
    }
    let mut bytes = raw.to_vec();
    bytes[4..12].copy_from_slice(&t.x.to_le_bytes());
    bytes[12..20].copy_from_slice(&t.y.to_le_bytes());
    let mut at = 24;
    let mut found = false;
    let matrix = t
        .matrix
        .into_iter()
        .flat_map(f64::to_le_bytes)
        .collect::<Vec<_>>();
    while let Some(header) = raw.get(at..at + 8) {
        let n = u32::from_le_bytes(header[4..].try_into().unwrap()) as usize;
        at += 8;
        if n > raw.len() - at {
            break;
        }
        if &header[..4] == b"tvec" && n >= 32 {
            bytes[at..at + 32].copy_from_slice(&matrix);
            found = true;
        }
        at += n;
    }
    if !found {
        bytes.splice(
            24..24,
            b"tvec"
                .iter()
                .copied()
                .chain(32u32.to_le_bytes())
                .chain(matrix),
        );
    }
    Ok(bytes)
}
fn install(layers: &mut [Layer], changes: &mut Changes) {
    for l in layers {
        if let Some((v, pixels)) = changes.remove(&l.uid) {
            l.vector = Some(v);
            l.pixels = pixels;
        }
        if let Some(children) = &mut l.children {
            install(children, changes);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use paint_formats::linework as lw;
    fn sample() -> Document {
        let mut d = Document::new(128, 96);
        let mut line = Layer::new("line");
        let mut v = lw::empty();
        v.raw = lw::append(
            &v.raw,
            &lw::plot_nodes(&[[10., 20.], [40., 20.]], false, false),
            false,
            &lw::LineStyle {
                size: 4.,
                rgb: [255, 0, 0],
                density: 1.,
                hardness: 4,
            },
        )
        .unwrap();
        line.vector = Some(v);
        line.pixels = lw::render(&line).unwrap();
        let mut label = Layer::new("label");
        let t = text::TextLayer::new(
            10.,
            20.,
            text::TextRun {
                font: "DejaVu Sans".into(),
                size: 20.,
                color: [0; 3],
                style: 0,
                text: "Hello".into(),
            },
        );
        text::render(&t, &mut label.pixels);
        label.vector = Some(VectorData {
            kind: *b"text",
            raw: text::to_bytes(&t),
        });
        d.layers = vec![Layer::folder("folder", vec![line, label])];
        d
    }
    #[test]
    fn nested_text_and_curves_transform_together() {
        for (op, expected) in [
            (CanvasEdit::Turn(0), [118., 20.]),
            (CanvasEdit::Turn(1), [10., 76.]),
            (CanvasEdit::Turn(2), [20., 118.]),
            (CanvasEdit::Turn(3), [76., 10.]),
            (CanvasEdit::Frame(160, 120, 8, 3), [18., 23.]),
            (CanvasEdit::Scale(256, 192, Mode::Nearest), [20., 40.]),
            (CanvasEdit::Trim, [8., 15.]),
        ] {
            let mut d = sample();
            d.selection.mask = paint_core::selection::rect(2., 5., 80., 70.);
            assert!(op.apply(&mut d).unwrap());
            let l = d.layer(&[0, 0]).unwrap();
            let raw = &l.vector.as_ref().unwrap().raw;
            let shapes = vector::parse(raw, true).unwrap();
            assert_eq!(shapes[0].paths[0].offset, expected);
            assert!(lw::render(l).unwrap() == l.pixels);
            let label = d.layer(&[0, 1]).unwrap();
            let t = text::parse(&label.vector.as_ref().unwrap().raw).unwrap();
            assert_eq!([t.x, t.y], expected);
            assert_eq!(t.text(), "Hello");
            let path = std::env::temp_dir().join(format!("gs-nested-{}.sai2", std::process::id()));
            paint_formats::sai2_write::save(&d, &path).unwrap();
            let loaded = paint_formats::sai2_doc::load(&path).unwrap().document;
            std::fs::remove_file(path).unwrap();
            let reopened = loaded.layer(&[0, 1]).unwrap().vector.as_ref().unwrap();
            assert_eq!(text::parse(&reopened.raw).unwrap(), t);
            for i in [0, 1] {
                assert!(loaded.layer(&[0, i]).unwrap().pixels == d.layer(&[0, i]).unwrap().pixels);
            }
            assert_eq!(d.undo_steps(), 1);
            d.undo().unwrap();
            assert_eq!((d.width, d.height), (128, 96));
        }
    }
    #[test]
    fn bad_curves_do_not_partially_turn_canvas() {
        let mut d = sample();
        d.layer_mut(&[0, 0])
            .unwrap()
            .vector
            .as_mut()
            .unwrap()
            .raw
            .truncate(5);
        assert!(CanvasEdit::Turn(3).apply(&mut d).is_err());
        assert_eq!((d.width, d.height), (128, 96));
        assert!(!d.can_undo());
    }
    #[test]
    fn scaled_text_has_no_grid_holes() {
        let mut d = sample();
        let count = |d: &Document| {
            d.layer(&[0, 1])
                .unwrap()
                .pixels
                .tiles
                .values()
                .map(|t| t.0.iter().filter(|p| p[3] > 0).count())
                .sum::<usize>()
        };
        let before = count(&d);
        if before == 0 {
            return;
        }
        CanvasEdit::Scale(256, 192, Mode::Nearest)
            .apply(&mut d)
            .unwrap();
        assert!(count(&d) > 2 * before);
    }
}
