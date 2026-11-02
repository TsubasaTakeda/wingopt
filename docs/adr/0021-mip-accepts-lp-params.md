# 0021: MIP エンジンは LP のパラメータを同じ ID のまま受け付け、LP 緩和に渡す

- 状態:採用
- 日付:2026-11-03

## 背景

`wingopt.mip` の LP 緩和は、LP の既定の設定(`LpConfig::default()`)で解いていた。そのため、LP の工夫(`lp.simplex.dual_ratio` など)を MIP の LP 緩和で試せなかった。`wingopt.mip` に `lp.*` を渡すと、設定の検証で「未知のパラメータ」になっていた(wingopt-bench の LP-13)。

LP-5 の長い歩幅のように、「上下限の幅の小さい変数が多い問題」(MIP の LP 緩和など)で効くかを見たい工夫がある。

## 決定

| 項目 | 決定 |
| --- | --- |
| 受け付けるパラメータ | `wingopt.mip` は、MIP のパラメータ(`mip.*`)に続けて LP のパラメータ(`wingopt_solver_lp::PARAMS`)を同じ ID のまま受け付ける |
| 効き方 | `lp.*` は全てのノードの LP 緩和に効く。ただし解き直し(`mip.warm_start`)を使うときは、基底を受け渡すため presolve を切る(ADR 0015。`lp.presolve` を on にしても効かない) |
| `auto` の解決 | MIP の解決に続けて、LP の解決も返す(`resolved`) |
| 宣言の場所 | LP の宣言をそのまま使う(写しを作らない)。パラメータ一覧のページでは `wingopt.mip` の節にも LP のパラメータが並ぶ |

| 案 | 採否 | 理由 |
| --- | --- | --- |
| `lp.*` を同じ ID で受け付ける | 採用 | 同じ工夫に名前が 1 つだけで済み、LP と MIP で同じ設定を書ける。宣言の写しも要らない |
| `mip.lp.*` のような別の名前で受ける(ベンチの提案の 1 つ) | 不採用 | 同じ工夫に 2 つの名前ができる。ID を組み立てるために、静的な文字列の写しを作る必要がある |
| 一部の `lp.*` だけを受け付ける | 不採用 | どれが LP 緩和に効くかを選ぶ基準が無い。内点法も含めて全て解ける(解き直しの基底が無くなるだけ) |

## 結果

`crates/solver/engines/mip/src/params.rs` に、受け付ける全てのパラメータ `ACCEPTED`(MIP の `PARAMS` と LP の `PARAMS` をつないだもの)を置いた。`MipConfig` は LP 緩和の設定 `lp: LpConfig` を持つ。

`lp.simplex.dual_ratio` を変えると MIP の LP の反復回数が変わることを、効果テストで確かめる。説明は `docs/book/src/techniques/mip/branch-and-bound.md` の「LP 緩和の解き方」。
