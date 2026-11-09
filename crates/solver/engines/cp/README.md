# wingopt-solver-cp

CP エンジンです。整数・0-1 変数と、線形制約・大域制約(all_different・element・table)・論理制約(節・指示制約)・スケジューリング(no_overlap・cumulative)を、取りうる値の集合の伝播と深さ優先の探索で解きます(ADR 0025)。解が見つかるたびに「目的 ≤ 暫定値 − 刻み」を足して探し続け、探し尽くせば最適です。分ける変数の選び方(`cp.variable_selection`)と再出発(`cp.restarts`)、目的の下限の求め方(`cp.cost_bound`)、再出発のたびに暫定解の近くを探す大近傍探索(`cp.lns`)などを選べます。ID は `wingopt.cp`。

- 依存してよい先:wingopt-ir、wingopt-solver-api(テストだけ wingopt-verify。全列挙の正解の判定に使う)。
- 依存してはいけない先:他のエンジン・modeler・formats・apps・bindings。

```mermaid
flowchart LR
    model["Model"] --> compile["compile.rs<br/>上下限・伝播子・目的"]
    compile --> search["search.rs<br/>変数を選んで 2 つに分ける"]
    search -- "決めた値" --> engine["engine.rs<br/>伝播の待ち行列"]
    engine -- "変わった変数" --> prop["prop/<br/>伝播子"]
    prop -- "狭めた値" --> domain["domain.rs<br/>取りうる値・戻し用の記録"]
    engine -- "失敗・不動点" --> search
    search --> solver["solver.rs<br/>SolveOutcome・イベント"]
```

この図の読み方:探索が値を 1 つ決めるたびに、伝播の待ち行列が変わった変数を見張る伝播子を不動点まで呼びます。失敗したら探索は戻し用の記録で状態を戻し、別の枝を試します。アルゴリズムの説明は [docs/book/src/techniques/cp/propagation.md](../../../../docs/book/src/techniques/cp/propagation.md) にあります。

| ファイル | 役割 |
| --- | --- |
| `Cargo.toml` | クレート定義 |
| `src/lib.rs` | クレートの説明と公開項目 |
| `src/params.rs` | パラメータの宣言と解釈(`CpConfig`。auto の解決もここ) |
| `src/solver.rs` | ファクトリ(ID `wingopt.cp`)と Solver の実装(IR → 探索 → 結果とイベント) |
| `src/compile.rs` | IR を上下限・伝播子・最小化の向きの目的にする(無効グループは無視) |
| `src/cover.rs` | 費用の上限の伝播子に使う被覆の行・詰め込みの行を選び、組にまとめる |
| `src/domain.rs` | 取りうる値の集合(下限・上限・値ごとの印)と戻し用の記録 |
| `src/engine.rs` | 伝播の待ち行列(見張りの表・不動点・失敗の重み・目的の上限) |
| `src/search.rs` | 深さ優先の探索(変数の選び方・2 つに分ける・暫定解・再出発・再出発ごとの大近傍探索) |
| `src/restart.rs` | 再出発の間隔(Luby 列・1.5 倍ずつ伸ばす等比の間隔・暫定解が見つかってから等比にする hybrid) |
| `src/lns.rs` | 大近傍探索の近傍の選び方(無作為・制約でたどる)と、緩める割合の調整 |
| `src/rng.rs` | 再現できる擬似乱数(xorshift64。大近傍探索の近傍に使う) |
| `src/num.rs` | 整数の値と `f64` の変換 |
| `src/tolerance.rs` | 値ごとの印の幅・無限の上下限の切り方・丸めと改善の刻み・再出発の単位・大近傍探索の割合と失敗の数 |
| `src/prop/` | 伝播子(制約の種類ごとに 1 ファイル) |
| `tests/conformance.rs` | 手計算できる問題集(8 クイーン・割当・スケジューリング・任意の区間など)と Capability・中断 |
| `tests/random.rs` | 全列挙との突き合わせと、パラメータの効果テスト |
| `tests/scheduling.rs` | ジョブショップで edge finding と順序で分ける探索の効果を確かめるテスト |
| `tests/queens.rs` | n クイーンで all_different の伝播と値の選び方の効果を確かめるテスト |
| `tests/cost_bound.rs` | 被覆の行を使う費用の上限の伝播を全列挙と突き合わせ、シフト計画の形でノードが減ることを確かめるテスト |
| `tests/lns.rs` | 大近傍探索で最適値が変わらないことと、集合被覆で最適を示すまでのノードが減ることを確かめるテスト |
