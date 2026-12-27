# R003N Contract & Evidence Remediation Diff

* **Task ID**: `TASK-ELF-R003N-CONTRACT-ATOMICITY-EVIDENCE-FALSIFICATION`

* **Revision**: `R003N` (Date: `2026-12-27`)

* **Baseline Generation (READ-ONLY)**: `gen-003-r003l-remediated` (untouched verified: `True`)

* **Remediation Generation (ISOLATED)**: `gen-004-r003n-remediated`

* **Modified Crate Files**: `src/fem.rs, tests/r003h_integration_tests.rs`

* **Prohibited Files Untouched** (`intersect.rs`, `sparse.rs`, `numeric.rs`, `api.rs`, `errors.rs`): `True`

## 1. Change Registry

| change_id | Counterexample | Scope | Status | Before SHA-256 | After SHA-256 | 
| ----- | ----- | ----- | ----- | ----- | ----- | 
| `CHANGE-R003N-001` | `CE-R003M-001` | `elf_crate/src/fem.rs` (`fem_audit_exhaustive`) | REMEDIATED_AND_VERIFIED | `25c89153c52dff33f813afe2f1258b32aa15f4cb459d5eab6fe60a7e979c72d2` | `3052273b51a33067b31ab5c806f1f0264931875a806069cd650187087a342bed` | 
| `CHANGE-R003N-001T` | `CE-R003M-001` | `elf_crate/tests/r003h_integration_tests.rs` | REGRESSION_ADDED | `9ed7953c9164835b5504c0b711269ec72a75ee2a73c325c53dddeaf0cbf2fc59` | `9741302d0ba4d7e076c9f1382a29a432a3d1b8cba8d3d364f2e842c3e9d7522a` | 
| `CHANGE-R003N-002` | `CE-R003N-EVIDENCE-001` | Isolated R003N harness & evidence generator | REMEDIATED_AND_VERIFIED | `R003M conflated post_or_reuse_sha256` | `Separated pre_sha256 / post_sha256 / reuse_sha256` | 
| `HOLD-R003N-003` | `CE-R003M-002` | `q = phys_vol * 0.25` subnormal output | **CONTRACT_UNDEFINED (HOLD)** | No unapproved threshold added | Awaiting Human Gate decision (Option A vs Option B) | 

## 2. Subnormal Output Contract Analysis (`CE-R003M-002`, N03)

* **Existing Code Contract**: `src/fem.rs:133` explicitly guards `phys_vol < F64_MIN_NORMAL` (`CE-R003F-006`), while `src/fem.rs:165` checks `staged.iter().all(|v| v.is_finite())` only. Neither `api.rs`, `fem.rs`, nor `errors.rs` defines whether `q = phys_vol * 0.25` / `out_nodal_mass` is `STRICT_NORMAL_ONLY` or `FINITE_SUBNORMAL_ALLOWED`.

* **Classification**: **`CONTRACT_UNDEFINED`** -> per N03/N05 policy, **zero unapproved threshold was added** and remediation is held for Human Gate.

* **Exact IEEE-754 `Decimal(100)` Risk Proof**:

  * Zero-underflow of `q` is impossible (`q >= F64_MIN_NORMAL / 4 = 5.562684646268003e-309 >> 5e-324`).

  * **HOWEVER**, for `phys_vol in [2^-1022, 2^-1021)` (reproduced at `s = 5.20e-103`, `phys_vol = 2.343e-308`, `q = 5.859e-309`), `q` is subnormal AND **`1.0 / q` overflows to `+inf` in `f64`** (`1 / 5.5627e-309 = 2^1024 > f64::MAX = 1.797693e+308`) if any downstream Fairy solver computes inverse lumped mass `M^-1 = 1.0 / out_nodal_mass[i]`.

* **Human Gate Options**:

  * **Option A (`STRICT_NORMAL_ONLY`)**: Gate `q >= F64_MIN_NORMAL` (equivalently `phys_vol >= 4.0 * F64_MIN_NORMAL`) in both `fem_integrate_scatter` and `fem_audit_exhaustive` (guarantees both normal `q` and finite `1.0 / q <= 4.494e+307`).

  * **Option B (`FINITE_SUBNORMAL_ALLOWED`)**: Explicitly document `out_nodal_mass` as finite-only and require downstream `1/M` consumers to guard `M >= F64_MIN_NORMAL`.

## 3. Unified Diff (`CHANGE-R003N-001`: `src/fem.rs`)

```
--- gen-003-r003l/src/fem.rs
+++ gen-004-r003n/src/fem.rs
@@ -8,6 +8,11 @@
 use crate::scratch::ElfScratchPool;
 use crate::transaction::{TransactionMachine, TransactionState};
 
+/// Exhaustive read-only FEM audit matching `fem_integrate_scatter` contracts:
+/// (1) normalized geometric orientation via `validate_tet_fast` / `classify_tet_normalized`,
+/// (2) per-element f64 physical volume representability (`phys_vol.is_finite() && phys_vol >= F64_MIN_NORMAL`),
+/// (3) shared-node staged accumulation finiteness (`staged[node].is_finite()`).
+/// Does not mutate external output buffers or trip the circuit breaker.
 pub fn fem_audit_exhaustive(
     nodes: &[[f64; 3]],
     tets: &[[i32; 4]],
@@ -19,17 +24,44 @@
 
     let mut fault_ids = Vec::new();
     let mut fault_classes = Vec::new();
+    let mut staged = vec![0.0_f64; nodes.len()];
     for (eid, tet) in tets.iter().enumerate() {
-        let verts = [
-            nodes[tet[0] as usize],
-            nodes[tet[1] as usize],
-            nodes[tet[2] as usize],
-            nodes[tet[3] as usize],
-        ];
-        if validate_tet_fast(&verts).is_none() {
-            let c = classify_tet_normalized(&verts);
-            fault_ids.push(eid);
-            fault_classes.push(format!("{}:{}", c.primary.as_str(), c.labels.join("|")));
+        let i0 = tet[0] as usize;
+        let i1 = tet[1] as usize;
+        let i2 = tet[2] as usize;
+        let i3 = tet[3] as usize;
+        let verts = [nodes[i0], nodes[i1], nodes[i2], nodes[i3]];
+        match validate_tet_fast(&verts) {
+            None => {
+                let c = classify_tet_normalized(&verts);
+                fault_ids.push(eid);
+                fault_classes.push(format!("{}:{}", c.primary.as_str(), c.labels.join("|")));
+            }
+            Some((det_u, s)) => {
+                let phys_vol = (det_u * (1.0 / 6.0)) * (s * s * s);
+                if !phys_vol.is_finite() || phys_vol < F64_MIN_NORMAL {
+                    fault_ids.push(eid);
+                    fault_classes.push(
+                        "PHYSICAL_OUTPUT_UNREPRESENTABLE:SUBNORMAL_OR_FLOAT64_RANGE".to_string(),
+                    );
+                } else {
+                    let q = phys_vol * 0.25;
+                    staged[i0] += q;
+                    staged[i1] += q;
+                    staged[i2] += q;
+                    staged[i3] += q;
+                    if !staged[i0].is_finite()
+                        || !staged[i1].is_finite()
+                        || !staged[i2].is_finite()
+                        || !staged[i3].is_finite()
+                    {
+                        fault_ids.push(eid);
+                        fault_classes.push(
+                            "PHYSICAL_OUTPUT_UNREPRESENTABLE:NON_FINITE_STAGED_RESULT".to_string(),
+                        );
+                    }
+                }
+            }
         }
     }
     Ok(AuditReport {

```