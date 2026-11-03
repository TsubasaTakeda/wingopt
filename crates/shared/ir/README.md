# wingopt-ir

モデラーとソルバーの契約となる中間表現(IR)の型です(IR スキーマ版 3、列指向)。外部依存は任意の `serde`(feature `serde`)だけです。

- 依存してよい先:なし。
- 依存してはいけない先:他のすべての wingopt クレート。

```mermaid
flowchart LR
    Model --> VarTable
    Model --> GroupTable
    Model --> LinearBlock --> SparseRows
    Model --> Objective --> TermTable --> SparseRows
    Model --> NameTable
    Model --> IntervalTable
    Model --> GlobalConstraints --> Lists
    GlobalConstraints -. 区間の並び .-> IntervalTable
    LinearBlock -. group 列 .-> GroupTable
    Objective -. levels が重み付きで参照 .-> TermTable
```

この図の読み方:実線は「持つ」、点線は ID による参照です。線形以外の制約は種類ごとの表を GlobalConstraints にまとめ、変数や区間の並びは Lists で持ちます。表はすべて列指向で、線形制約と目的項は CSR(`SparseRows`)で持ちます。

| ファイル | 役割 |
| --- | --- |
| `Cargo.toml` | クレート定義(feature `serde`) |
| `src/lib.rs` | クレートの説明と公開項目の再エクスポート |
| `src/id.rs` | ID 型(VarId・GroupId・TermId・IntervalId)と制約の参照 ConstraintRef |
| `src/variable.rs` | 変数の表と変数種別 |
| `src/linear.rs` | 疎な行の並び(CSR)と線形制約の表 |
| `src/lists.rs` | 順序に意味がある並びの並び(CSR、並べ替えない) |
| `src/discrete.rs` | all_different・element・table の表 |
| `src/logic.rs` | リテラル・節・指示制約の表 |
| `src/scheduling.rs` | 区間・no_overlap・cumulative の表 |
| `src/global.rs` | 線形以外の制約の表をまとめた GlobalConstraints |
| `src/objective.rs` | 目的項の表(CSR)・レベル・辞書式目的 |
| `src/model.rs` | モデル全体・IR スキーマ版・グループと名前とメタ情報の表 |
| `src/validate.rs` | 不変条件違反のエラーと整合性の検査 |
| `src/validate_global.rs` | 線形以外の制約と区間の検査 |
| `src/result.rs` | 解・ステータス・終了理由・レベルの結果・違反・Gap |
| `src/run.rs` | イベント・実行情報・検証モード |
| `src/serde_float.rs` | ±∞ を含む上下限の列を JSON で往復させる serde 補助 |
| `tests/invariants.rs` | 表への追加・正規化・不変条件と Gap のテスト |
| `tests/global.rs` | 線形以外の制約と区間の追加と検査のテスト |
| `tests/serde_roundtrip.rs` | serde 往復のテスト |
