# wingopt-ir

モデラーとソルバーの契約となる中間表現(IR)の型です。外部依存は任意の `serde`(feature `serde`)だけです。

- 依存してよい先:なし。
- 依存してはいけない先:他のすべての wingopt クレート。

```mermaid
flowchart LR
    Model --> Variable
    Model --> ConstraintGroup
    Model --> Constraint
    Model --> Objective
    Constraint --> LinearConstraint --> LinearExpr
    LinearConstraint -. 所属 .-> ConstraintGroup
    Objective --> ObjectiveTerm --> LinearExpr
    Objective --> ObjectiveLevel -. 重み付きで参照 .-> ObjectiveTerm
```

この図の読み方:実線は「持つ」、点線は ID による参照です。制約は必ずどれかの制約グループに属します。

| ファイル | 役割 |
| --- | --- |
| `Cargo.toml` | クレート定義(feature `serde`) |
| `src/lib.rs` | クレートの説明と公開項目の再エクスポート |
| `src/id.rs` | ID 型(VarId・ConstraintId・GroupId・TermId) |
| `src/variable.rs` | 変数と変数種別 |
| `src/expr.rs` | 線形式 |
| `src/constraint.rs` | 制約と制約グループ |
| `src/objective.rs` | 目的項・レベル・辞書式目的 |
| `src/model.rs` | モデル全体と IR スキーマ版、整合性の検査と不変条件違反のエラー |
| `src/result.rs` | 解・ステータス・終了理由・レベルの結果・違反・Gap |
| `src/run.rs` | イベント・実行情報・検証モード |
| `src/serde_float.rs` | ±∞ を JSON で往復させる serde 補助 |
| `tests/invariants.rs` | 不変条件と Gap のテスト |
| `tests/serde_roundtrip.rs` | serde 往復のテスト |
