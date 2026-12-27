# R003K Tracer Remediation Diff & Proposed Rust Fix (UNAPPLIED — HUMAN REVIEW REQUIRED)

* **Task ID**: `TASK-ELF-R003K-SUBNORMAL-TRACER-FALSIFICATION`

* **Rust Crate Modified**: **NO** (`rust_crate.modification: PROHIBITED` strictly enforced; `src/numeric.rs` untouched)

* **Linked Counterexamples**:

  * `CE-R003K-001` (`RUST_NUMERIC_DEFECT`, CRITICAL): `src/numeric.rs:152-153` (`inv_s = 1.0 / s` overflows to `+inf` for `s < 5.562684646268003e-309`; `0.0 * +inf = NaN`; lines 163–253 fall through to `VALID_POSITIVE` on `NaN`, causing **FALSE_NEGATIVE** on `K04_12_subnormal_with_vertex_permutation_INVERTED` and `K04_15_ADVERSARIAL_COPLANAR_SUBNORMAL_FALSE_NEGATIVE`, and divergence against `validate_tet_fast` which returns `None`).

  * `CE-R003K-002` (`TRACER_NAN_PROPAGATION`, HIGH): `elf_r003j_runner.py::trace_numeric_conditions` mirrored `inv_s = 1.0 / s` without `INVALID_NUMERIC_TRACE` / `NOT_EVALUATED` handling.

## 1. Applied Isolated Tracer Remediation (R003J -> R003K)

```
--- elf_r003j_runner.py::trace_numeric_conditions (R003J)
+++ elf_r003k_runner.py::remediated_tracer_r003k (R003K)
@@ -1,6 +1,19 @@
     inv_s = 1.0 / s
+    if not math.isfinite(inv_s):
+        return {
+            "status": "INVALID_NUMERIC_TRACE",
+            "scale_s": s,
+            "inv_s": inv_s,
+            "det_u": "NOT_EVALUATED",
+            "err_bound": "NOT_EVALUATED",
+            "rel_q": "NOT_EVALUATED",
+            "first_triggered": "C3B_INV_S_OVERFLOW_1_DIV_S_INF",
+        }
     u = edges * inv_s
-    c0 = np.cross(u[0], u[1])
-    det_u = float(np.dot(c0, u[2]))
-    # BUG: when s < 1.0/f64::MAX (~5.5627e-309), inv_s=+inf, 0.0*inf=NaN,
-    # and all NaN comparisons evaluate to False -> silent fall-through to NONE_VALID_POSITIVE.
+    det_u = float(np.dot(np.cross(u[0], u[1]), u[2]))
+    if not (math.isfinite(det_u) and math.isfinite(err_bound) and math.isfinite(rel_q)):
+        return {
+            "status": "INVALID_NUMERIC_TRACE",
+            "first_triggered": "C3C_NON_FINITE_NORMALIZED_INTERMEDIATE",
+            ...
+        }


```

## 2. Proposed Minimal Rust Remediation for Human Gate Approval (NOT APPLIED IN R003K)

In `elf_crate/src/numeric.rs` (`classify_tet_normalized` lines 152–153 and `validate_tet_fast` lines 295–301):

1. Replace `let inv_s = 1.0 / s; e[k] * inv_s` with direct division `e[k] / s` (which never overflows for any finite positive `s > 0.0`, including all subnormals down to `5e-324`!).

2. Add an explicit fail-closed `NaN`/non-finite guard right before line 163:

   ```
   if !(det_u.is_finite() && ref_u_vol.is_finite() && err_bound.is_finite() && rel_q.is_finite()) {
       labels.push("NON_FINITE_NORMALIZED_METRIC");
       return TetClassification {
           primary: TetPrimaryClass::NumericallyUncertain,
           labels,
           scale_s: s,
           det_u,
           rel_q,
       };
   }
   
   ```