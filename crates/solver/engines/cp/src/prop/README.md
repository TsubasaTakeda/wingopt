# prop

CP エンジンの伝播子です。制約 1 本ぶんの、取りうる値を狭める規則を種類ごとに置きます。伝播子は状態を持たず、`mod.rs` の `Propagator` が `match` で呼び分けます(ホットループで `dyn` を使わない)。数式は [docs/book/src/techniques/cp/propagation.md](../../../../../../docs/book/src/techniques/cp/propagation.md) にあります。

| ファイル | 役割 |
| --- | --- |
| `mod.rs` | 伝播子の種類(`Propagator`)・見張る変数・呼び分け |
| `linear.rs` | 線形制約(上下限の整合)。目的の上限にも使う |
| `budget.rs` | 費用の上限の行(目的の上限を含む)の、被覆の行を使う下限と固定(`cp.cost_bound`) |
| `all_different.rs` | all_different(決まった値の除去と Hall 区間) |
| `element.rs` | element(添字と結果の範囲を互いに詰める) |
| `table.rs` | table(全ての取りうる値に支えがあるようにする) |
| `clause.rs` | 節(単位伝播)とリテラル |
| `indicator.rs` | 指示制約(リテラルが真なら行を伝播、行が成り立ちえなければリテラルを偽に) |
| `no_overlap.rs` | no_overlap(2 つずつの順序)と区間 |
| `edge_finding.rs` | no_overlap の edge finding(区間の集まりと 1 つの区間の順序。後回しで呼ぶ) |
| `precedence.rs` | 区間の組の順序の変数と開始を結ぶ伝播子(`cp.precedence_branching`) |
| `cumulative.rs` | cumulative(必ず使う部分の山) |
