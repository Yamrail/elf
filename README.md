# ELF (Edge / Legacy Fail-closed) — Pre-Release Research Artifact (R003P)

> **Publication Classification**: `PRE_RELEASE_RESEARCH_ARTIFACT`
> **Release Gate Status**: `public_release: HOLD` | `safety_certification: NOT_GRANTED` | `production_readiness: NOT_ESTABLISHED` | `legal_license_compliance: HUMAN_LEGAL_REVIEW_REQUIRED`

## 1. プロジェクトの目的 (Project Purpose)
ELF (**Edge / Legacy Fail-closed**) は、Warp互換APIを受け付け、共有インデックス配管・数値境界検証・MemoryBudget・Circuit Breaker・3相原子的コミットを提供する CPU 向け単一 Rust クレート外殻の研究実装です。本アーカイブ（R003P）は、R003H から R003O までの実装、敵対的反証、限定的数値・契約是正、独立オラクル検証、および Ingridge Generation OS 統治監査の証跡を再現可能な形で保存するものです。

## 2. ELF と Fairy の責務分離 (ELF vs. Fairy Responsibility Boundary)
- **ELF**: Warp互換API受付、インデックス検証、数値述語（正規化空間）、MemoryBudget、Circuit Breaker、原子的状態更新を担う外殻。
- **Fairy (`Yamrail/atg-physics-core`)**: 決定論的な物理演算コア。
- 本アーカイブには Fairy 本体のソースコードは含まれておらず、ELF から Fairy への統合は **未実装（`NOT_IMPLEMENTED`）** です。

## 3. Warp 互換性の範囲 (Scope of Warp Compatibility)
- 参照ベースライン: NVIDIA Warp commit `39433fae3470d30b0de570652ebedbf2595583b2`（Apache-2.0、上流コード改変なし・上流コード転載なし）。
- CPU 専用（x86_64 開発環境検証済み、Arm64 実機未検証）の限定的な FEM・数値・インデックス安全外殻であり、**NVIDIA Warp の完全互換や公式提携を主張するものではありません**。

## 4. Rust 単一クレート構造 (Single Rust Crate Architecture)
- クレート名: `elf` (`Cargo.toml`, `Cargo.lock`, `src/`, `tests/`)
- 外部レジストリ依存: **0**（完全オフラインビルド可能）
- 安全規約: `#![forbid(unsafe_code)]`
- 正本候補ソース世代: `gen-004-r003n-remediated`（R003N、読取り専用保全）

## 5. ビルド方法 (Build Instructions)
```bash
cargo build --offline --release
```

## 6. テスト方法 (Test & Lint Instructions)
```bash
cargo test --offline --all-targets
cargo clippy --offline --all-targets -- -D warnings
```

## 7. 敬意条項 (Respect and Acknowledgement)
本プロジェクトは、数学、幾何学、数値解析、物理シミュレーション、ソフトウェア工学の分野で積み重ねられてきた先人の研究と実装、ならびにオープンソースコミュニティの成果に深い敬意を表します。

私たちの実装は、これらの基礎的成果を自らの独創として主張するものではありません。

先行研究、既存実装、第三者の権利、ライセンス条件を尊重し、可能な限り正確な帰属と謝辞を維持します。

This project expresses deep respect for the researchers, engineers, and open-source contributors whose foundational work in mathematics, geometry, numerical analysis, physics simulation, and software engineering made this work possible.

We do not claim these foundational achievements as our own inventions.

We are committed to respecting prior work, third-party rights, applicable licenses, and accurate attribution.

詳細は `ACKNOWLEDGEMENTS.md` および `NOTICE` を参照してください。

## 8. ライセンス (License — Apache-2.0, Standalone Shell Decision)
- **採用ライセンス**: `Apache-2.0`（Human Gate 判断 G1 により、ELF 単体独立外殻として `Apache-2.0` を選択。参照ベースラインである NVIDIA Warp の `Apache-2.0` と整合し、Fairy (`AGPL-3.0-or-later`) および Ingridge コア (`AGPL-3.0-only`) とはクリーンルーム境界を維持しています）。
- 法的適合性の最終責任は公開主体にあります（`legal_license_compliance: HUMAN_LEGAL_REVIEW_REQUIRED`）。

## 9. 既知制約 (Known Limitations)
未解決反例・統治GAP・実機性能未確定・安全性認証未了の全一覧は `KNOWN_LIMITATIONS.md` を参照してください。本アーカイブは本番利用適格性、実機性能保証、安全性認証のいずれも主張しません。
