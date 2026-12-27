//! Scale-normalized geometric predicates (global L_inf + per-face local L_inf).

pub const F64_MIN_NORMAL: f64 = f64::MIN_POSITIVE; // 2.2250738585072014e-308

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TetPrimaryClass {
    ValidPositive,
    Inverted,
    Collapsed,
    NearDegenerate,
    NonFiniteInput,
    NumericallyUncertain,
    OutOfSupportedRange,
}

impl TetPrimaryClass {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::ValidPositive => "VALID_POSITIVE",
            Self::Inverted => "INVERTED",
            Self::Collapsed => "COLLAPSED",
            Self::NearDegenerate => "NEAR_DEGENERATE",
            Self::NonFiniteInput => "NON_FINITE_INPUT",
            Self::NumericallyUncertain => "NUMERICALLY_UNCERTAIN",
            Self::OutOfSupportedRange => "OUT_OF_SUPPORTED_RANGE",
        }
    }
}

#[derive(Debug, Clone)]
pub struct TetClassification {
    pub primary: TetPrimaryClass,
    pub labels: Vec<&'static str>,
    pub scale_s: f64,
    pub det_u: f64,
    pub rel_q: f64,
}

#[inline]
fn sub3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline]
fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline]
fn cross3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[inline]
fn linf3(v: [f64; 3]) -> f64 {
    v[0].abs().max(v[1].abs()).max(v[2].abs())
}

#[inline]
fn finite3(v: [f64; 3]) -> bool {
    v[0].is_finite() && v[1].is_finite() && v[2].is_finite()
}

/// Per-face local L_inf edge normalization (eliminates O(L^4) anisotropic face-area underflow).
#[inline]
fn face_non_degenerate_local(ea: [f64; 3], eb: [f64; 3]) -> bool {
    let sa = linf3(ea);
    let sb = linf3(eb);
    if sa == 0.0 || sb == 0.0 {
        return false;
    }
    let ua = [ea[0] / sa, ea[1] / sa, ea[2] / sa];
    let ub = [eb[0] / sb, eb[1] / sb, eb[2] / sb];
    linf3(cross3(ua, ub)) > 0.0
}

pub fn classify_tet_normalized(verts: &[[f64; 3]; 4]) -> TetClassification {
    if !verts.iter().all(|v| finite3(*v)) {
        return TetClassification {
            primary: TetPrimaryClass::NonFiniteInput,
            labels: vec!["NON_FINITE_COORD"],
            scale_s: f64::NAN,
            det_u: f64::NAN,
            rel_q: f64::NAN,
        };
    }

    let [p0, p1, p2, p3] = *verts;
    let e1 = sub3(p1, p0);
    let e2 = sub3(p2, p0);
    let e3 = sub3(p3, p0);
    let e12 = sub3(p2, p1);
    let e13 = sub3(p3, p1);
    let e23 = sub3(p3, p2);
    let edges = [e1, e2, e3, e12, e13, e23];

    if !edges.iter().all(|e| finite3(*e)) {
        return TetClassification {
            primary: TetPrimaryClass::OutOfSupportedRange,
            labels: vec!["EDGE_SUBTRACTION_OVERFLOW"],
            scale_s: f64::INFINITY,
            det_u: f64::NAN,
            rel_q: f64::NAN,
        };
    }

    let edge_linf = [
        linf3(e1),
        linf3(e2),
        linf3(e3),
        linf3(e12),
        linf3(e13),
        linf3(e23),
    ];
    let s = edge_linf.iter().copied().fold(0.0_f64, f64::max);
    if s == 0.0 {
        return TetClassification {
            primary: TetPrimaryClass::Collapsed,
            labels: vec!["COLLAPSED_EDGE", "COLLAPSED_FACE", "ZERO_VOLUME_TET"],
            scale_s: 0.0,
            det_u: 0.0,
            rel_q: 0.0,
        };
    }
    if !s.is_finite() {
        return TetClassification {
            primary: TetPrimaryClass::OutOfSupportedRange,
            labels: vec!["SCALE_OVERFLOW"],
            scale_s: s,
            det_u: f64::NAN,
            rel_q: f64::NAN,
        };
    }

    let mut labels: Vec<&'static str> = Vec::new();
    if edge_linf.contains(&0.0) {
        labels.push("COLLAPSED_EDGE");
    }

    let faces_ok = face_non_degenerate_local(e1, e2)
        && face_non_degenerate_local(e1, e3)
        && face_non_degenerate_local(e2, e3)
        && face_non_degenerate_local(e12, e13);
    if !faces_ok {
        labels.push("COLLAPSED_FACE");
    }

    // CE-R003K-001 fix: direct division `e[k] / s` eliminates `1.0 / s` reciprocal overflow
    // on subnormal and tiny normal scales (s < 5.562684646268003e-309).
    let u = edges.map(|e| [e[0] / s, e[1] / s, e[2] / s]);
    if !u.iter().all(|v| finite3(*v)) {
        labels.push("NON_FINITE_NORMALIZED_METRIC");
        return TetClassification {
            primary: TetPrimaryClass::NumericallyUncertain,
            labels,
            scale_s: s,
            det_u: f64::NAN,
            rel_q: f64::NAN,
        };
    }
    let c0 = cross3(u[0], u[1]);
    let det_u = dot3(c0, u[2]);

    let max_u_sq = u.iter().map(|v| dot3(*v, *v)).fold(0.0_f64, f64::max);
    let max_u_len = max_u_sq.sqrt();
    let ref_u_vol = max_u_len * max_u_len * max_u_len;
    let err_bound = 32.0 * f64::EPSILON * ref_u_vol;
    let rel_q = if ref_u_vol > 0.0 { det_u / ref_u_vol } else { f64::NAN };

    // Explicit fail-closed non-finite guard: prevents IEEE-754 NaN comparisons
    // from falling through to ValidPositive.
    if !(max_u_sq.is_finite()
        && max_u_len.is_finite()
        && ref_u_vol.is_finite()
        && ref_u_vol > 0.0
        && det_u.is_finite()
        && err_bound.is_finite()
        && rel_q.is_finite())
    {
        labels.push("NON_FINITE_NORMALIZED_METRIC");
        return TetClassification {
            primary: TetPrimaryClass::NumericallyUncertain,
            labels,
            scale_s: s,
            det_u,
            rel_q,
        };
    }

    if det_u == 0.0 {
        if !labels.contains(&"COLLAPSED_EDGE") && !labels.contains(&"COLLAPSED_FACE") {
            let n1 = [e1[0] / edge_linf[0], e1[1] / edge_linf[0], e1[2] / edge_linf[0]];
            let n2 = [e2[0] / edge_linf[1], e2[1] / edge_linf[1], e2[2] / edge_linf[1]];
            let n3 = [e3[0] / edge_linf[2], e3[1] / edge_linf[2], e3[2] / edge_linf[2]];
            let det_local = dot3(cross3(n1, n2), n3);
            if det_local > 0.0 {
                labels.push("NEAR_ZERO_POSITIVE_DETJ");
                return TetClassification {
                    primary: TetPrimaryClass::NearDegenerate,
                    labels,
                    scale_s: s,
                    det_u,
                    rel_q,
                };
            }
            if det_local < 0.0 {
                labels.push("INVERTED_TET");
                labels.push("NEAR_ZERO_NEGATIVE_DETJ");
                return TetClassification {
                    primary: TetPrimaryClass::Inverted,
                    labels,
                    scale_s: s,
                    det_u,
                    rel_q,
                };
            }
        }
        labels.push("ZERO_VOLUME_TET");
        if !labels.contains(&"COLLAPSED_EDGE") && !labels.contains(&"COLLAPSED_FACE") {
            labels.push("COPLANAR_TET_VERTICES");
        }
        return TetClassification {
            primary: TetPrimaryClass::Collapsed,
            labels,
            scale_s: s,
            det_u,
            rel_q,
        };
    }

    if det_u.abs() <= err_bound {
        labels.push(if det_u < 0.0 {
            "NEAR_ZERO_NEGATIVE_DETJ"
        } else {
            "NEAR_ZERO_POSITIVE_DETJ"
        });
        return TetClassification {
            primary: TetPrimaryClass::NumericallyUncertain,
            labels,
            scale_s: s,
            det_u,
            rel_q,
        };
    }

    if det_u < 0.0 {
        labels.push("INVERTED_TET");
        if rel_q.abs() < 1e-12 {
            labels.push("NEAR_ZERO_NEGATIVE_DETJ");
        }
        return TetClassification {
            primary: TetPrimaryClass::Inverted,
            labels,
            scale_s: s,
            det_u,
            rel_q,
        };
    }

    if !labels.is_empty() {
        return TetClassification {
            primary: TetPrimaryClass::Collapsed,
            labels,
            scale_s: s,
            det_u,
            rel_q,
        };
    }

    if rel_q < 1e-12 {
        labels.push("NEAR_ZERO_POSITIVE_DETJ");
        return TetClassification {
            primary: TetPrimaryClass::NearDegenerate,
            labels,
            scale_s: s,
            det_u,
            rel_q,
        };
    }

    TetClassification {
        primary: TetPrimaryClass::ValidPositive,
        labels: vec!["VALID_POSITIVE_TET"],
        scale_s: s,
        det_u,
        rel_q,
    }
}

/// Fast-path single-tet validator returning `Some((det_u, scale_s))` if strictly valid positive.
#[inline]
pub fn validate_tet_fast(verts: &[[f64; 3]; 4]) -> Option<(f64, f64)> {
    let [p0, p1, p2, p3] = *verts;
    if !(finite3(p0) && finite3(p1) && finite3(p2) && finite3(p3)) {
        return None;
    }
    let e1 = sub3(p1, p0);
    let e2 = sub3(p2, p0);
    let e3 = sub3(p3, p0);
    let e12 = sub3(p2, p1);
    let e13 = sub3(p3, p1);
    let e23 = sub3(p3, p2);

    let s1 = linf3(e1);
    let s2 = linf3(e2);
    let s3 = linf3(e3);
    let s12 = linf3(e12);
    let s13 = linf3(e13);
    let s23 = linf3(e23);
    let s = s1.max(s2).max(s3).max(s12).max(s13).max(s23);
    if !s.is_finite()
        || s <= 0.0
        || s1 == 0.0
        || s2 == 0.0
        || s3 == 0.0
        || s12 == 0.0
        || s13 == 0.0
        || s23 == 0.0
    {
        return None;
    }
    // CE-R003K-001 fix: direct division `e[k] / s` + explicit finiteness and face-degeneracy
    // consistency with classify_tet_normalized.
    if !(face_non_degenerate_local(e1, e2)
        && face_non_degenerate_local(e1, e3)
        && face_non_degenerate_local(e2, e3)
        && face_non_degenerate_local(e12, e13))
    {
        return None;
    }
    let u1 = [e1[0] / s, e1[1] / s, e1[2] / s];
    let u2 = [e2[0] / s, e2[1] / s, e2[2] / s];
    let u3 = [e3[0] / s, e3[1] / s, e3[2] / s];
    let u12 = [e12[0] / s, e12[1] / s, e12[2] / s];
    let u13 = [e13[0] / s, e13[1] / s, e13[2] / s];
    let u23 = [e23[0] / s, e23[1] / s, e23[2] / s];
    if !(finite3(u1) && finite3(u2) && finite3(u3) && finite3(u12) && finite3(u13) && finite3(u23)) {
        return None;
    }

    let c0 = cross3(u1, u2);
    let det_u = dot3(c0, u3);
    let max_u_sq = dot3(u1, u1)
        .max(dot3(u2, u2))
        .max(dot3(u3, u3))
        .max(dot3(u12, u12))
        .max(dot3(u13, u13))
        .max(dot3(u23, u23));
    let max_u_len = max_u_sq.sqrt();
    let ref_u_vol = max_u_len * max_u_len * max_u_len;
    let err_bound = 32.0 * f64::EPSILON * ref_u_vol;
    let rel_q = if ref_u_vol > 0.0 { det_u / ref_u_vol } else { f64::NAN };
    if max_u_sq.is_finite()
        && max_u_len.is_finite()
        && ref_u_vol.is_finite()
        && ref_u_vol > 0.0
        && det_u.is_finite()
        && err_bound.is_finite()
        && rel_q.is_finite()
        && det_u > err_bound
        && rel_q >= 1e-12
    {
        Some((det_u, s))
    } else {
        None
    }
}
