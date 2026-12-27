# Known Limitations, Unresolved Findings & Mandatory Holds (R003P)

本プロジェクトは研究用プレリリース成果物（`PRE_RELEASE_RESEARCH_ARTIFACT`）であり、以下の未解決事項・制約・保留を明示します。

1. **`CE-R003M-002`（LOW / `CONTRACT_UNDEFINED` / HOLD）**: `fem_integrate_scatter` は `phys_vol >= F64_MIN_NORMAL` を検証するが、`q = phys_vol * 0.25` に対する正規数限定ガードを持たないため、狭帯域 `phys_vol ∈ [F64_MIN_NORMAL, 4 * F64_MIN_NORMAL)` で有限 subnormal の `q` がコミットされる。`STRICT_NORMAL_ONLY` と `FINITE_SUBNORMAL_ALLOWED` の選択は Human Gate 待ち（未承認の閾値追加なし）。
2. **`CE-R003O-001`（MEDIUM / `EVALUATOR_OR_TRACER` / 記録済み）**: R003N の評価器ラベルおよび差分解説文書において、`M03_VOL_NORMAL_BUT_Q_SUBNORMAL`（`q = 5.858667e-309`）の逆質量 `1/q = 1.706873e+308 < f64::MAX` を誤ってオーバーフローと表記していた欠陥。R003O の `Decimal(120)` 監査で真のオーバーフロー境界が `q <= 2^-1024`（`phys_vol == F64_MIN_NORMAL` の 1 ULP）であることを確定済み。
3. **`OBS-R003M-SIBLING-001`（INFO / 非FEM / 別監査へ保留）**: 非FEMモジュール（`src/intersect.rs:69`, `src/sparse.rs:57,169`）に旧来の `inv_s = 1.0 / s` 正規化パターンが残存（意図的に未変更・別監査対象）。
4. **`FAIRY_DOWNSTREAM_REACHABILITY_UNKNOWN`（HOLD）**: Fairy 本体（`Yamrail/atg-physics-core`）の実コードがサンドボックス内に存在しないため、Fairy 内部における `out_nodal_mass` の逆質量演算（`1.0 / M`）到達可能性は **`UNKNOWN`**。ELF クレート自体は `1.0 / M` を行わず、ELF→Fairy 連携は `NOT_IMPLEMENTED`。
5. **`LIC-R003P-001`（Human Gate G1 にて `Apache-2.0` 決定済み / 記録保全）**: 単体独立外殻として `Apache-2.0` を採用（NVIDIA Warp の `Apache-2.0` と整合、Fairy/Ingridge とはクリーンルーム分離）。なお、`LICENSE` ファイル内のドラフト注記の最終整理および法的適合性確認は公開主体の法務判断（`HUMAN_LEGAL_REVIEW_REQUIRED`）に委ねられる。
6. **`GAP-R003H-001`, `GAP-R003H-002`, `GAP-R003H-003`（未解決統治GAP）**: Ingridge Generation OS の `canonical_pin: HUMAN_DECISION_PENDING` を含む R003H 由来3件の統治GAPを自動解消せず保持。
7. **`OQ-002_MEASURED_PENDING` & `VM_CONTENDED_REF`**: 性能計測は競合VM上の参考値（`VM_CONTENDED_REF`）のみであり、実機 Arm64 / 非競合環境での OQ-002 閾値確定は未了（`junk02_execution: HOLD`, `github_actions_arm64_execution: HOLD`）。
8. **`SAFETY_CERTIFICATION_NOT_GRANTED`**: 本アーカイブはいかなる安全性認証も付与されておらず、本番利用適格性（`production_readiness: NOT_ESTABLISHED`）も成立していません。
