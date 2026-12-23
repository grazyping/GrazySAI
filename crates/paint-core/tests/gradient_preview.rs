use paint_core::{filters::{self, Gradient}, pixel::ONE, tile::ColorMap};

#[test]
#[ignore = "manual large-canvas gradient preview measurement"]
fn large_gradient_preview_speed() {
    let g = Gradient {
        from: [240.5, 400.25],
        to: [1800.75, 2600.5],
        circle: false,
        fg: [80, 175, 215],
        bg: Some([255, 255, 255]),
        reverse: false,
        s_curve: false,
    };
    let start = std::time::Instant::now();
    let result = filters::gradient_selected(&ColorMap::new(), 2480, 3508, &g, &Default::default(), false);
    let elapsed = start.elapsed();
    let mut fingerprint = 0u64;
    for y in (0..3508).step_by(127) {
        for x in (0..2480).step_by(113) {
            for c in result.get(x, y) {
                fingerprint = fingerprint.wrapping_mul(1099511628211).wrapping_add(u64::from(c));
            }
        }
    }
    println!("gradient {:?}, fingerprint {fingerprint:016x}", elapsed);
}

#[test]
fn gradient_preserves_unselected_tiles_and_overflow() {
    let mut src = ColorMap::new();
    let blue = [0, 0, ONE as u16, ONE as u16];
    for x in [-1, 1, 80, 140, 179, 255] {
        src.set(x, 1, blue);
    }
    let g = Gradient {
        from: [0.0, 0.0], to: [8.0, 0.0], circle: false,
        fg: [255, 0, 0], bg: Some([255, 0, 0]), reverse: false, s_curve: false,
    };
    let result = filters::gradient(&src, 150, 63, &g, &|x, _| if !(4..128).contains(&x) { ONE } else { 0 }, false);
    for x in [-1, 80, 179, 255] {
        assert_eq!(result.get(x, 1), blue);
    }
    for x in [1, 140] {
        assert_eq!(result.get(x, 1), [ONE as u16, 0, 0, ONE as u16]);
    }
}

#[test]
fn alpha_locked_gradient_does_not_allocate_blank_tiles() {
    let mut src = ColorMap::new();
    src.set(20, 20, [0, 0, 0, ONE as u16]);
    let g = Gradient {
        from: [0.0, 0.0], to: [128.0, 0.0], circle: false,
        fg: [255, 0, 0], bg: Some([255, 0, 0]), reverse: false, s_curve: false,
    };
    let result = filters::gradient(&src, 512, 512, &g, &|_, _| ONE, true);
    assert_eq!(result.tiles.len(), 1);
    assert_eq!(result.get(20, 20), [ONE as u16, 0, 0, ONE as u16]);
}

#[test]
fn sparse_gradient_matches_per_pixel_coverage() {
    let mut src = ColorMap::new();
    for x in [-1, 20, 64, 100, 139, 166, 192] {
        src.set(x, 8, [100, 200, 300, 400]);
    }
    let mut sel = paint_core::selection::Selection::default();
    for masked in [false, true] {
        if masked {
            sel.mask.set(20, 8, 12345);
            sel.mask.set(139, 8, ONE as u16);
            sel.mask.set(192, 8, ONE as u16);
        }
        for preserve in [false, true] {
            for circle in [false, true] {
                for bg in [None, Some([255, 12, 44])] {
                    let g = Gradient {
                        from: [0.5, 10.0], to: [136.0, 70.5], circle,
                        fg: [32, 234, 144], bg, reverse: true, s_curve: circle,
                    };
                    let actual = filters::gradient_selected(&src, 140, 86, &g, &sel, preserve);
                    let expected = filters::gradient(&src, 140, 86, &g, &|x, y| sel.amount(x, y), preserve);
                    assert!(actual == expected, "mask={masked}, preserve={preserve}, circle={circle}, bg={bg:?}");
                }
            }
        }
    }
}

#[test]
fn tiny_selection_on_large_canvas_only_visits_mask_tiles() {
    let mut sel = paint_core::selection::Selection::default();
    sel.mask.set(29999, 29999, ONE as u16);
    let g = Gradient {
        from: [0.0, 0.0], to: [128.0, 0.0], circle: false,
        fg: [255, 0, 0], bg: Some([0, 255, 0]), reverse: false, s_curve: false,
    };
    let result = filters::gradient_selected(&ColorMap::new(), 30000, 30000, &g, &sel, false);
    assert_eq!(result.tiles.len(), 1);
    assert_eq!(result.get(29999, 29999), [0, ONE as u16, 0, ONE as u16]);
}
