# R003L Governed Minimal Numeric Remediation Diff (`CE-R003K-001`)

* **Task ID**: `TASK-ELF-R003L-CRITICAL-NUMERIC-REMEDIATION`

* **Timestamp (UTC)**: `2026-12-27T08:39:34Z`

* **Linked Counterexamples**: `CE-R003K-001` (CRITICAL `RUST_NUMERIC_DEFECT`), `K04_10_anisotropic_subnormal_tetrahedron`, `K04_12_subnormal_with_vertex_permutation_INVERTED`, `K04_15_ADVERSARIAL_COPLANAR_SUBNORMAL_FALSE_NEGATIVE`, and 7 `classify_tet_normalized` vs `validate_tet_fast` divergences.

* **Authorized Files Modified (Isolated Generation `gen-003-r003l-remediated` ONLY)**:

  * `src/numeric.rs`: before `98e5379b52a268f05371eec9326ffa44b416aebc46ccd554d167a5acfe8a44a8` -> after `5fb61e7a4db00a14eafa6536b4f3564b9c15b60a79307f630904cf8359e1dd40`

  * `tests/r003h_integration_tests.rs`: before `97b665dd9c2d4f393aa30c9abada185379160572b766debcae446f2ea7382edf` -> after `9ed7953c9164835b5504c0b711269ec72a75ee2a73c325c53dddeaf0cbf2fc59`

* **Prior Generation (`gen-001-r003h-pre-remediation`)**: Strictly Read-Only untouched.

## Rationale

1. Replaced reciprocal multiplication (`inv_s = 1.0 / s; e[k] * inv_s`) with direct division (`e[k] / s`) in both `classify_tet_normalized` and `validate_tet_fast`, eliminating `+inf` overflow for `s < 1.0 / f64::MAX` (`5.562684646268003e-309`) and the resulting `0.0 * +inf = NaN` corruption.

2. Added explicit fail-closed non-finite guards on normalized edge vectors `u`, `max_u_sq`, `max_u_len`, `ref_u_vol`, `det_u`, `err_bound`, and `rel_q` so no IEEE-754 `NaN` comparison can ever fall through to `ValidPositive`.

3. Aligned `validate_tet_fast` with `classify_tet_normalized` (including `face_non_degenerate_local` and explicit finiteness checks) so both validators share an identical safety contract.

## Unified Diff: `src/numeric.rs`

```
--- gen-001-r003h-pre-remediation/src/numeric.rs
+++ gen-003-r003l-remediated/src/numeric.rs
@@ -149,8 +149,19 @@
         labels.push("COLLAPSED_FACE");
     }
 
-    let inv_s = 1.0 / s;
-    let u = edges.map(|e| [e[0] * inv_s, e[1] * inv_s, e[2] * inv_s]);
+    // CE-R003K-001 fix: direct division `e[k] / s` eliminates `1.0 / s` reciprocal overflow
+    // on subnormal and tiny normal scales (s < 5.562684646268003e-309).
+    let u = edges.map(|e| [e[0] / s, e[1] / s, e[2] / s]);
+    if !u.iter().all(|v| finite3(*v)) {
+        labels.push("NON_FINITE_NORMALIZED_METRIC");
+        return TetClassification {
+            primary: TetPrimaryClass::NumericallyUncertain,
+            labels,
+            scale_s: s,
+            det_u: f64::NAN,
+            rel_q: f64::NAN,
+        };
+    }
     let c0 = cross3(u[0], u[1]);
     let det_u = dot3(c0, u[2]);
 
@@ -158,7 +169,27 @@
     let max_u_len = max_u_sq.sqrt();
     let ref_u_vol = max_u_len * max_u_len * max_u_len;
     let err_bound = 32.0 * f64::EPSILON * ref_u_vol;
-    let rel_q = det_u / ref_u_vol;
+    let rel_q = if ref_u_vol > 0.0 { det_u / ref_u_vol } else { f64::NAN };
+
+    // Explicit fail-closed non-finite guard: prevents IEEE-754 NaN comparisons
+    // from falling through to ValidPositive.
+    if !(max_u_sq.is_finite()
+        && max_u_len.is_finite()
+        && ref_u_vol.is_finite()
+        && ref_u_vol > 0.0
+        && det_u.is_finite()
+        && err_bound.is_finite()
+        && rel_q.is_finite())
+    {
+        labels.push("NON_FINITE_NORMALIZED_METRIC");
+        return TetClassification {
+            primary: TetPrimaryClass::NumericallyUncertain,
+            labels,
+            scale_s: s,
+            det_u,
+            rel_q,
+        };
+    }
 
     if det_u == 0.0 {
         if !labels.contains(&"COLLAPSED_EDGE") && !labels.contains(&"COLLAPSED_FACE") {
@@ -292,13 +323,24 @@
     {
         return None;
     }
-    let inv_s = 1.0 / s;
-    let u1 = [e1[0] * inv_s, e1[1] * inv_s, e1[2] * inv_s];
-    let u2 = [e2[0] * inv_s, e2[1] * inv_s, e2[2] * inv_s];
-    let u3 = [e3[0] * inv_s, e3[1] * inv_s, e3[2] * inv_s];
-    let u12 = [e12[0] * inv_s, e12[1] * inv_s, e12[2] * inv_s];
-    let u13 = [e13[0] * inv_s, e13[1] * inv_s, e13[2] * inv_s];
-    let u23 = [e23[0] * inv_s, e23[1] * inv_s, e23[2] * inv_s];
+    // CE-R003K-001 fix: direct division `e[k] / s` + explicit finiteness and face-degeneracy
+    // consistency with classify_tet_normalized.
+    if !(face_non_degenerate_local(e1, e2)
+        && face_non_degenerate_local(e1, e3)
+        && face_non_degenerate_local(e2, e3)
+        && face_non_degenerate_local(e12, e13))
+    {
+        return None;
+    }
+    let u1 = [e1[0] / s, e1[1] / s, e1[2] / s];
+    let u2 = [e2[0] / s, e2[1] / s, e2[2] / s];
+    let u3 = [e3[0] / s, e3[1] / s, e3[2] / s];
+    let u12 = [e12[0] / s, e12[1] / s, e12[2] / s];
+    let u13 = [e13[0] / s, e13[1] / s, e13[2] / s];
+    let u23 = [e23[0] / s, e23[1] / s, e23[2] / s];
+    if !(finite3(u1) && finite3(u2) && finite3(u3) && finite3(u12) && finite3(u13) && finite3(u23)) {
+        return None;
+    }
 
     let c0 = cross3(u1, u2);
     let det_u = dot3(c0, u3);
@@ -311,7 +353,17 @@
     let max_u_len = max_u_sq.sqrt();
     let ref_u_vol = max_u_len * max_u_len * max_u_len;
     let err_bound = 32.0 * f64::EPSILON * ref_u_vol;
-    if det_u > err_bound && (det_u / ref_u_vol) >= 1e-12 {
+    let rel_q = if ref_u_vol > 0.0 { det_u / ref_u_vol } else { f64::NAN };
+    if max_u_sq.is_finite()
+        && max_u_len.is_finite()
+        && ref_u_vol.is_finite()
+        && ref_u_vol > 0.0
+        && det_u.is_finite()
+        && err_bound.is_finite()
+        && rel_q.is_finite()
+        && det_u > err_bound
+        && rel_q >= 1e-12
+    {
         Some((det_u, s))
     } else {
         None

```

## Unified Diff: `tests/r003h_integration_tests.rs`

```
--- gen-001-r003h-pre-remediation/tests/r003h_integration_tests.rs
+++ gen-003-r003l-remediated/tests/r003h_integration_tests.rs
@@ -286,3 +286,39 @@
     cb_r.confirm_reset(true).unwrap();
     assert_eq!(cb_r.state(), CbState::Closed);
 }
+
+#[test]
+fn test_r003l_ce_r003k_001_subnormal_and_non_finite_guards() {
+    use elf::numeric::{classify_tet_normalized, validate_tet_fast, TetPrimaryClass};
+
+    // 1. ADV_SUBNORMAL (1e-315): now both classify & fast agree on VALID_POSITIVE with finite det_u=1.0
+    let adv_sub = [[0.0, 0.0, 0.0], [1e-315, 0.0, 0.0], [0.0, 1e-315, 0.0], [0.0, 0.0, 1e-315]];
+    let c_sub = classify_tet_normalized(&adv_sub);
+    assert_eq!(c_sub.primary, TetPrimaryClass::ValidPositive);
+    assert!(c_sub.det_u.is_finite());
+    assert!(validate_tet_fast(&adv_sub).is_some());
+
+    // 2. K04_12: Inverted subnormal MUST be INVERTED (was CRITICAL FALSE_NEGATIVE in R003K)
+    let inv_sub = [[0.0, 0.0, 0.0], [0.0, 1e-315, 0.0], [1e-315, 0.0, 0.0], [0.0, 0.0, 1e-315]];
+    let c_inv = classify_tet_normalized(&inv_sub);
+    assert_eq!(c_inv.primary, TetPrimaryClass::Inverted);
+    assert!(validate_tet_fast(&inv_sub).is_none());
+
+    // 3. K04_15: Coplanar subnormal MUST be Collapsed (was CRITICAL FALSE_NEGATIVE in R003K)
+    let cop_sub = [[0.0, 0.0, 0.0], [1e-315, 0.0, 0.0], [0.0, 1e-315, 0.0], [0.5e-315, 0.5e-315, 0.0]];
+    let c_cop = classify_tet_normalized(&cop_sub);
+    assert_eq!(c_cop.primary, TetPrimaryClass::Collapsed);
+    assert!(validate_tet_fast(&cop_sub).is_none());
+
+    // 4. K04_10: Anisotropic subnormal MUST NOT be ValidPositive (was CRITICAL FALSE_NEGATIVE in R003K)
+    let aniso_sub = [[0.0, 0.0, 0.0], [1e-310, 0.0, 0.0], [0.0, 1e-320, 0.0], [0.0, 0.0, 1e-320]];
+    let c_aniso = classify_tet_normalized(&aniso_sub);
+    assert_ne!(c_aniso.primary, TetPrimaryClass::ValidPositive);
+    assert!(validate_tet_fast(&aniso_sub).is_none());
+
+    // 5. Minimum positive subnormal (5e-324): finite & consistent
+    let min_sub = [[0.0, 0.0, 0.0], [5e-324, 0.0, 0.0], [0.0, 5e-324, 0.0], [0.0, 0.0, 5e-324]];
+    let c_min = classify_tet_normalized(&min_sub);
+    assert_eq!(c_min.primary, TetPrimaryClass::ValidPositive);
+    assert!(validate_tet_fast(&min_sub).is_some());
+}

```