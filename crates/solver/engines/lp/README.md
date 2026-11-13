# wingopt-solver-lp

LP エンジンです。単体法(上下限付き変数の改訂単体法)と内点法(アフィンスケーリング法・主双対パス追跡法・Mehrotra の予測子・修正子法)を、パラメータ `lp.algorithm` で切り替えて解きます。高速化の工夫(pricing・被約費用の更新・初期点・尺度の調整・presolve の規則)も 1 つずつパラメータで選べます。どれも工夫を入れない最も単純な形から始め、ベースと発展形を比べられるようにしています。ID は `wingopt.lp`。

- 依存してよい先:wingopt-ir、wingopt-solver-api。
- 依存してはいけない先:他のエンジン・modeler・formats・verify・apps・bindings。

```mermaid
flowchart LR
    data["LpData"] --> prep["prepare/<br/>presolve → 尺度の調整"]
    prep --> sf["standard_form.rs<br/>A x − s = 0"]
    sf --> select{"lp.algorithm"}
    select -- simplex --> simplex["simplex/<br/>主・双対・pricing"]
    select -- ipm --> ipm["ipm/<br/>方式・初期点"]
    simplex --> run["run.rs<br/>Run"]
    ipm --> run
    run --> back["prepare/<br/>尺度を戻す → postsolve"]
```

この図の読み方:前処理と戻しは `prepare/`、アルゴリズムは `simplex/`・`ipm/` にあり、`run.rs` の `solve_lp` がこの順に呼びます。各段の工夫は `params/` のパラメータで 1 つずつ選べます。アルゴリズムの説明は [docs/book/src/techniques/lp/](../../../../docs/book/src/techniques/lp/) にあります。

| ファイル | 役割 |
| --- | --- |
| `Cargo.toml` | クレート定義 |
| `src/lib.rs` | クレートの説明と公開項目 |
| `src/params/mod.rs` | パラメータの宣言(`PARAMS`) |
| `src/params/config.rs` | パラメータの解釈(`LpConfig`。auto の解決もここ) |
| `src/solver.rs` | ファクトリ(ID `wingopt.lp`)と Solver の実装(IR → `LpData` → `solve_lp` → 結果とイベント) |
| `src/standard_form.rs` | `LpData` から標準形(スラック付き・全変数に上下限)を作る |
| `src/problem.rs` | LP のメモリ上の形 `LpData`(IR から作る。MIP からも直接使う) |
| `src/run.rs` | LP を解く入口 `solve_lp`(presolve → 標準形 → アルゴリズム → postsolve)と共通の結末・止める条件 |
| `src/prepare/mod.rs` | 前処理の順序(presolve → 尺度の調整)と、解の戻し |
| `src/prepare/parallel.rs` | presolve の規則:平行な行を 1 行にまとめる |
| `src/prepare/presolve.rs` | presolve の規則(基本の 4 つ・冗長な行・強制される行)と繰り返し |
| `src/prepare/postsolve.rs` | 縮小した LP の解を元の変数へ戻す |
| `src/prepare/scaling.rs` | 尺度の調整(幾何平均・最大値)と解の戻し |
| `src/tolerance.rs` | 許容誤差と反復の上限 |
| `src/simplex/mod.rs` | 単体法の入口:開始の基底(スラック・渡された基底)・行を足したときの基底の広げ方と、主・双対の切り替え |
| `src/simplex/primal.rs` | 主単体法の反復(2 段階) |
| `src/simplex/dual.rs` | 双対単体法の反復(出る変数 → 枢軸行 → 比の検定 → 上下限を移す → 入れ替え) |
| `src/simplex/pricing.rs` | 入る変数の選択(Bland・Dantzig・部分 pricing・Devex) |
| `src/simplex/infeasible_rows.rs` | 双対単体法の主実行不能な行の集まり(点数の大きい順のヒープ。変わった行だけを入れ直す) |
| `src/simplex/dual_pricing.rs` | 双対単体法の出る変数の選び方(実行不能量の最大・双対の最急辺の重み) |
| `src/simplex/dual_ratio.rs` | 双対単体法の比の検定(教科書どおり・Harris の 2 段の規則・上下限を跨ぐ長い歩幅) |
| `src/simplex/perturbation.rs` | 双対単体法の費用の摂動(退化が続いたとき、非基底変数の費用を少しずつずらして同点を崩す) |
| `src/simplex/reduced.rs` | 被約費用の求め方(計算し直す・更新する)と、最後の基底での被約費用(MIP の被約費用による固定に返す) |
| `src/simplex/ratio.rs` | 比の検定(出る変数と歩幅) |
| `src/simplex/basis/mod.rs` | 基底(基底変数の並びと持ち方の切り替え。FTRAN・BTRAN・B⁻¹ の行・入れ替え) |
| `src/simplex/basis/dense_inverse.rs` | 基底の持ち方のベース:密な B⁻¹ |
| `src/simplex/pivot_row.rs` | 枢軸行の作業領域(値と非ゼロの位置の一覧) |
| `src/simplex/basis/factored.rs` | 基底の持ち方の発展形:疎な LU 分解と積形式の更新(eta)・分解し直し |
| `src/sparse/mod.rs` | 疎な行列の部品(LP クレートの中だけで使う。ADR 0018) |
| `src/sparse/cholesky.rs` | 正規方程式の疎な Cholesky 分解(left-looking・最後の密な塊)と解法 |
| `src/sparse/ordering.rs` | 最小次数の並べ替えと記号分解 |
| `src/sparse/neighbor_set.rs` | 並べ替えの隣の集合(小さいうちは一覧、大きくなったらビットの集合) |
| `src/sparse/outer_batch.rs` | 疎な分解の密な塊の更新を、密なベクトルの束でまとめて引く |
| `src/sparse/dense_cholesky.rs` | 密な Cholesky 分解(エンベロープの外を飛ばす)と前進・後退代入 |
| `src/sparse/lu.rs` | 疎な LU 分解の手順と L・U の持ち方 |
| `src/sparse/lu_triangular.rs` | LU 分解の三角の部分(列・行の 1 要素)を数え上げで取る |
| `src/sparse/lu_markowitz.rs` | LU 分解の核の消去(Markowitz の枢軸選択。密になったら `lu_dense.rs` へ) |
| `src/sparse/lu_dense.rs` | LU 分解の密な残りの消去(部分ピボット) |
| `src/sparse/lu_solve.rs` | LU 分解を使う FTRAN・BTRAN(散布の形、超疎) |
| `src/sparse/vector.rs` | 疎なベクトルの作業領域(値と非ゼロの位置の一覧) |
| `src/ipm/mod.rs` | 内点法の入口と共通の小さな計算 |
| `src/ipm/form.rs` | 内点法の形 `Mz = b, z ≥ 0` への変換と戻し(上限を行で足すか、列の上限として持つか) |
| `src/ipm/affine.rs` | アフィンスケーリング法(2 段階、丸め誤差の補正) |
| `src/ipm/primal_dual.rs` | 主双対法の共通部品(残差・停止・Newton 方向・歩幅・上限の対角の項) |
| `src/ipm/path.rs` | 主双対パス追跡法(σ 固定) |
| `src/ipm/mehrotra.rs` | Mehrotra の予測子・修正子法 |
| `src/ipm/start.rs` | 主双対法の初期点(ones・Mehrotra) |
| `src/ipm/normal.rs` | 正規方程式の解き方の切り替え(密・疎な Cholesky 分解) |
| `tests/variants/mod.rs` | テストで共有する方式の一覧(ベース + 工夫 1 つ)と設定の作り方 |
| `tests/conformance.rs` | 共通の問題集を全方式で解くテスト(presolve の規則の効果テストを含む) |
| `tests/random.rs` | 生成した LP で全方式の結果を突き合わせるテスト(尺度のばらつき・最適と申告した解の検査・工夫の効果テストを含む) |
| `tests/warm_start.rs` | 基底からの解き直し(`solve_lp_from`)のテスト |
| `tests/degenerate.rs` | 双対の退化のテスト(費用 0 の LP で、費用の摂動の効果テスト) |
| `tests/factory.rs` | ファクトリ・パラメータ・Capability のテスト |
