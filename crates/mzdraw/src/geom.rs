//! Small shared geometry: the one crossing test of two segments, used by the drawing checks (`pathcheck`, and the crossing
//! findings that reuse it) and by the painter (`style.crossing_gap`, where the rear bond of a crossing is cut).

/// A segment `(x1, y1, x2, y2)`.
pub type Seg = (f64, f64, f64, f64);

/// Where two segments cross properly (an interior point of both): the parameters `(t, u)` in `(0, 1)` of the point along `a` and
/// along `b`. Segments that only touch at an end, that are parallel or that are collinear do not cross.
pub fn crossing(a: Seg, b: Seg) -> Option<(f64, f64)> {
    let side = |p: (f64, f64), q: (f64, f64), r: (f64, f64)| {
        (q.0 - p.0) * (r.1 - p.1) - (q.1 - p.1) * (r.0 - p.0)
    };
    let (a1, a2, b1, b2) = ((a.0, a.1), (a.2, a.3), (b.0, b.1), (b.2, b.3));
    let (d1, d2, d3, d4) = (
        side(b1, b2, a1),
        side(b1, b2, a2),
        side(a1, a2, b1),
        side(a1, a2, b2),
    );
    if d1 * d2 < -1e-12 && d3 * d4 < -1e-12 {
        // the end points of `a` lie on opposite sides of `b` by d1 and d2: the crossing divides `a` as |d1| : |d2|
        let t = d1 / (d1 - d2);
        let u = d3 / (d3 - d4);
        Some((t, u))
    } else {
        None
    }
}

/// Whether two segments cross properly.
pub fn segments_cross(a: Seg, b: Seg) -> bool {
    crossing(a, b).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cross_gives_its_parameters() {
        let (t, u) = crossing((0.0, 0.0, 10.0, 0.0), (2.0, -1.0, 2.0, 3.0)).unwrap();
        assert!((t - 0.2).abs() < 1e-12 && (u - 0.25).abs() < 1e-12);
    }

    #[test]
    fn touching_parallel_and_collinear_segments_do_not_cross() {
        assert!(!segments_cross((0.0, 0.0, 1.0, 0.0), (1.0, 0.0, 1.0, 1.0)));
        assert!(!segments_cross((0.0, 0.0, 1.0, 0.0), (0.0, 1.0, 1.0, 1.0)));
        assert!(!segments_cross((0.0, 0.0, 2.0, 0.0), (1.0, 0.0, 3.0, 0.0)));
        assert!(!segments_cross((0.0, 0.0, 1.0, 0.0), (2.0, -1.0, 2.0, 1.0)));
    }
}
