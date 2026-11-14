# wingopt-solver-mip

MIP エンジンです。整数・0-1 変数を含む線形の問題を、分枝限定法で解きます。次に調べるノードは `mip.node_selection` で深さ優先(ベース)・最良優先・hybrid(発展形、既定)から選べます。各ノードの LP 緩和は wingopt-solver-lp を IR を経由せずに呼んで解きます(ADR 0011)。`mip.warm_start`(既定は on)なら、親の最適基底から双対単体法で解き直します(`solve_lp_from`、ADR 0015)。分枝変数の選び方(`mip.branching`)・丸め(`mip.rounding`)・目的値の整数性による限定(`mip.objective_integrality`)・ノードの上下限の伝播(`mip.propagation`)も選べます。ID は `wingopt.mip`。

- 依存してよい先:wingopt-ir、wingopt-solver-api、wingopt-solver-lp(LP 緩和のため)。
- 依存してはいけない先:他のエンジン・modeler・formats・verify・apps・bindings。

```mermaid
flowchart LR
    model["Model"] --> data["LpData::from_model<br/>(根で 1 回)"]
    data --> search["branch.rs<br/>深さ優先 / 最良優先 / hybrid"]
    search -- "ノードの上下限・親の基底" --> lp["wingopt-solver-lp<br/>solve_lp_from"]
    lp -- "緩和の解・値・最適基底" --> search
    search --> solver["solver.rs<br/>SolveOutcome・イベント"]
```

この図の読み方:IR は根で 1 回だけ `LpData` にし、探索は上下限だけを書き換えて LP を解き直します。結果は `solver.rs` が `SolveOutcome` にします。アルゴリズムの説明は [docs/book/src/techniques/mip/branch-and-bound.md](../../../../docs/book/src/techniques/mip/branch-and-bound.md) にあります。

| ファイル | 役割 |
| --- | --- |
| `Cargo.toml` | クレート定義 |
| `src/lib.rs` | クレートの説明と公開項目 |
| `src/params.rs` | パラメータの宣言(`PARAMS`。受け付けるのは LP のパラメータも足した `ACCEPTED`。ADR 0021) |
| `src/config.rs` | パラメータの解釈(`MipConfig`。auto の解決もここ) |
| `src/solver.rs` | ファクトリ(ID `wingopt.mip`)と Solver の実装(IR → 探索 → 結果とイベント) |
| `src/branch.rs` | 分枝限定法の探索(枝刈り・暫定解・未解決のノード) |
| `src/node_steps.rs` | ノードごとの手続き(LP 緩和を解く・伝播・ヒューリスティックと RINS・暫定解の受け入れ・枝刈りと停止・根の切除平面) |
| `src/orbitope.rs` | 割り当て型の対称性を崩す固定(表を見つけ、行を並べ、行 v の列 c > v を 0 に固定) |
| `src/col_swap.rs` | 列の入れ替えが問題の対称性かの確かめ |
| `src/sym_compat.rs` | 対称性と両立する、もとからある崩しの行(列の変数の順・先頭の変数の固定)の見分け |
| `src/cuts.rs` | 根の切除平面(破られる切除平面を行として足し、前の基底から解き直す) |
| `src/cover_cut.rs` | 被覆の切除平面(0-1 変数だけの行から被覆を選び、被覆の外の変数を持ち上げる) |
| `src/clique_cut.rs` | クリークの切除平面(両方を 1 にできないリテラルの衝突グラフから、値の和が 1 を超えるクリークを選ぶ) |
| `src/mir_cut.rs` | 混合整数丸めの切除平面の基の不等式(行と、連続変数を消すように足し合わせた行) |
| `src/path_cut.rs` | 在庫の経路の切除平面(在庫の行の経路を見つけ、期ごとに最も破られる (l, S) 不等式を選ぶ) |
| `src/var_bound.rs` | 変数の上下限 `x ≤ d + e y` の読み取り(混合整数丸めと在庫の経路で使う) |
| `src/mir_round.rs` | 混合整数丸め(変数を 0 以上に測り直し、δ で割って丸め、元の変数に戻す) |
| `src/select.rs` | 分枝する変数の選び方(添字最小・最も分数的・擬似費用・信頼度分枝と強い分枝) |
| `src/pseudocost.rs` | 擬似費用の記録と分枝の候補の点数 |
| `src/node.rs` | 探索木のノード(根の作り方・2 つの子への分け方・次に調べるノードの選び方・残ったノードの下界) |
| `src/relax.rs` | ノードの LP 緩和を解く(数値で失敗したら基底を捨てて・主単体法で解き直す。MIP-5)と、結末から次の動きを決める |
| `src/heuristic.rs` | 暫定解を探すヒューリスティック(最も近い整数・ロックの向きへの丸め、固定して解き直す、1-opt の呼び分けと実行可能性の確認) |
| `src/locks.rs` | 変数のロック(下げる・上げると破れうる行の数)と丸める向き |
| `src/fix_resolve.rs` | 整数変数を丸めて固定し、連続変数の LP を解き直すヒューリスティック |
| `src/one_opt.rs` | 1-opt(整数変数を 1 つずつ目的が良くなる向きへ動かす) |
| `src/fix_propagate.rs` | 固定と伝播(LP を解き直さずに、組ごと・値の順に整数変数を固定して伝播する) |
| `src/dive.rs` | 飛び込み(分数の整数変数を 1 つずつ固定して伝播し、LP を解き直す。行き詰まったら前の歩へ戻る) |
| `src/rins.rs` | RINS(暫定解と LP 緩和の解で値が同じ整数変数を固定した部分問題を、ノードの上限つきの分枝限定法で解く) |
| `src/reduced_fix.rs` | 暫定解があれば、ノードの LP 緩和の被約費用で整数変数の上下限を詰める(`mip.reduced_cost_fixing`) |
| `src/restart.rs` | 暫定解が十分良くなったら、暫定値で上下限と 0-1 変数の係数を締め、暫定解を引き継いで根から解き直す(`mip.restart`) |
| `src/rng.rs` | 再現できる擬似乱数(xorshift64。RINS の無作為な固定に使う) |
| `src/bound.rs` | 目的値の整数性による限界の切り上げ(`mip.objective_integrality`) |
| `src/probing.rs` | 根の探り:0-1 変数を 1 に固定して伝播し、0 に決まった変数との衝突をクリークの衝突グラフに足す(`mip.clique_probing`) |
| `src/propagate.rs` | ノードの上下限の伝播(行の取りうる範囲から上下限を詰める。暫定値より良い解の条件も目的の行として使う)。「ちょうど 1 つが 1」の組の寄与を 1 つの係数として数える |
| `src/exactly_one.rs` | 「ちょうど 1 つが 1」の 0-1 変数の組と、行ごとの組の位置(上下限の伝播で使う) |
| `src/implied.rs` | 暗黙の整数変数の検出(目的値の整数性の判定に数える) |
| `src/tolerance.rs` | 整数性・枝刈り・丸めの許容誤差と、ヒューリスティックの間隔・上限 |
| `tests/conformance.rs` | 手計算できる問題集・イベント・中断・Capability のテスト |
| `tests/random.rs` | 生成した小さな整数計画を全列挙と突き合わせるテスト(ノードの選び方・解き直し・分枝変数・丸め・目的値の整数性・伝播の効果テストを含む) |
| `tests/rins.rs` | ロットサイジングで、RINS が最適値の暫定解に届くまでのノードを減らすことを確かめる効果テスト |
| `tests/reduced_cost_fixing.rs` | 多次元ナップサックで、被約費用による固定が最適値を変えずに探索を小さくすることを確かめる効果テスト |
| `tests/restart.rs` | 選言型のジョブショップで、締め直して解き直す再出発が最適値を変えずに探索を小さくすることを確かめる効果テスト |
| `tests/cuts.rs` | 根の切除平面で、小さなナップサックが根で閉じ、グラフ彩色・ロットサイジングのノードが減ることを確かめる効果テスト |
| `tests/symmetry.rs` | 割り当て型の対称性の固定で、グラフ彩色のノードが減り、最適値が変わらず、対称でなければ何もしないことを確かめる効果テスト |
| `tests/time_indexed.rs` | 時刻添字型のスケジューリングで、組を使う伝播が最適値を変えずにノードを減らすことを確かめる効果テスト |
