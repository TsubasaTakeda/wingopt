# global

IR スキーマ版 3 で足した、線形以外の制約(大域制約・論理制約・スケジューリング)と区間の表です(ADR 0024)。制約の種類ごとに列指向の表を持ち、どの表にも `group[]` 列があります。意味と検証器の違反量は [docs/book/src/ir/overview.md](../../../../../docs/book/src/ir/overview.md) にあります。

| ファイル | 役割 |
| --- | --- |
| `mod.rs` | 表をまとめた GlobalConstraints(使われている制約の種類を返す) |
| `lists.rs` | 順序に意味がある並びの並び(CSR、並べ替えない) |
| `discrete.rs` | all_different・element・table の表 |
| `logic.rs` | リテラル・節・指示制約の表 |
| `scheduling.rs` | 区間・no_overlap・cumulative の表 |
| `validate.rs` | 線形以外の制約と区間の検査(`Model::validate` から呼ぶ) |
