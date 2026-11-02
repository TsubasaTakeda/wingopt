# LP:アルゴリズムの選び方と比べ方

`wingopt.lp` は、単体法と内点法の各方式を同じ入力で切り替えて解けます。ベース(最も単純な形)から発展形へ、工夫を 1 つずつ足した段を用意し、同じ問題で比べられるようにしています。既定は `auto` で、エンジンが選んだ結果は実行情報に残ります。

```mermaid
flowchart LR
    data["LP"] --> pre["presolve<br/>lp.presolve・.redundant_rows・.forcing_rows"]
    pre --> scale["尺度の調整<br/>lp.scaling"]
    scale --> alg{"lp.algorithm"}
    alg -- "simplex(auto)" --> sx["単体法<br/>lp.simplex.method<br/>lp.simplex.pricing<br/>lp.simplex.dual_pricing<br/>lp.simplex.dual_ratio<br/>lp.simplex.factorization<br/>lp.simplex.reduced_costs"]
    alg -- ipm --> ipm["内点法<br/>lp.ipm.method<br/>lp.ipm.starting_point"]
    sx --> back["尺度を戻す → postsolve"]
    ipm --> back
```

<!-- wingopt:param lp.algorithm -->

この図の読み方:LP は「presolve → 尺度の調整 → アルゴリズム → 戻し」の順に流れます。箱の中のパラメータが、その段の工夫の選択です。どの工夫も、ベース(工夫なし)と発展形を 1 つずつ切り替えられます。`auto` のときは下の表の「auto の既定」が使われます。

| 段 | パラメータ | ベース | 発展形(太字が auto の既定) | 解説 |
| --- | --- | --- | --- | --- |
| presolve | `lp.presolve` | off | **on**(4 つの基本の規則) | [LP:presolve](presolve.md) |
| presolve | `lp.presolve.redundant_rows` | off | **on**(冗長な行を消す) | [LP:presolve](presolve.md) |
| presolve | `lp.presolve.forcing_rows` | off | **on**(強制される行の変数を固定) | [LP:presolve](presolve.md) |
| 尺度の調整 | `lp.scaling` | `off` | **`geometric`**・`equilibration` | [LP:尺度の調整](scaling.md) |
| アルゴリズム | `lp.algorithm` | — | **`simplex`**・`ipm` | 下の各ページ |
| 単体法 | `lp.simplex.method` | `primal` | **`dual`**(始められなければ primal) | [LP:双対単体法](dual-simplex.md) |
| 単体法 | `lp.simplex.dual_pricing` | `largest_infeasibility` | **`steepest_edge`**(双対単体法の出る変数) | [LP:双対単体法](dual-simplex.md) |
| 単体法 | `lp.simplex.dual_ratio` | **`textbook`** | `bound_flipping`(双対単体法の長い歩幅) | [LP:双対単体法](dual-simplex.md) |
| 単体法 | `lp.simplex.pricing` | `bland` | `dantzig`・**`partial`**・`devex`(主単体法の入る変数) | [LP:単体法](simplex.md) |
| 単体法 | `lp.simplex.factorization` | `dense_inverse` | **`lu`**(疎な LU 分解と積形式の更新) | [LP:基底の持ち方](basis-factorization.md) |
| 単体法 | `lp.simplex.reduced_costs` | `recompute`(主単体法の既定) | `update`(双対単体法の既定) | [LP:単体法](simplex.md) |
| 内点法 | `lp.ipm.method` | `affine_scaling` | `path_following`・**`mehrotra`** | [LP:内点法](ipm.md) |
| 内点法 | `lp.ipm.starting_point` | `ones` | **`mehrotra`** | [LP:内点法の初期点](ipm-starting-point.md) |
| 内点法 | `lp.ipm.linear_solver` | `dense` | **`sparse`**(最小次数で並べ替えた疎な Cholesky 分解) | [LP:正規方程式の解き方](normal-equations.md) |
| 内点法 | `lp.ipm.upper_bounds` | `rows` | **`implicit`**(上限を正規方程式の対角の項で扱う。主双対法だけ) | [LP:内点法の上限の扱い](ipm-upper-bounds.md) |

`auto` の既定は `just lp-compare` の実測で決めています。被約費用の更新(`update`)は、主単体法では既定の部分 pricing と組み合わせると遅くなるので `recompute`、双対単体法では `update` が既定です(理由は [LP:単体法](simplex.md) の「被約費用の求め方」)。

## 選び方

| 使い方 | 指定 |
| --- | --- |
| CLI | `wingopt solve model.wopt --param lp.algorithm=ipm --param lp.ipm.method=affine_scaling` |
| CLI(単体法の規則) | `wingopt solve model.wopt --param lp.simplex.pricing=bland` |
| CLI(工夫を切る) | `wingopt solve model.wopt --param lp.scaling=off --param lp.presolve.forcing_rows=off` |
| Python | `wingopt.solve(f, data, config=Config(params={"lp.algorithm": "ipm"}))` |

実際に使った値は、CLI の JSON と Python の `Log.run_info.params` に入ります。`auto` は選ばれたもの(例:`lp.algorithm = simplex`、`lp.simplex.pricing = partial`)に置き換わります。

## 最適と申告する条件

どのアルゴリズムでも、最適と申告する前に、尺度と presolve を戻した**元の問題で**上下限と制約の違反を測ります(`run.rs`)。上下限 $b$(変数の上下限か制約の右辺のうち、破った側)ごとの違反の量 $v$ について、絶対値の最大と相対値 $v / (1 + \lvert b \rvert)$ の最大を求め、ステータスを次のように決めます。

| 違反 | ステータス | 解と目的値 | 理由(`reason`) |
| --- | --- | --- | --- |
| 絶対値の最大 $\le 5 \times 10^{-7}$(`OPTIMAL_FEASIBILITY`。検証器の既定 $10^{-6}$ の半分) | `optimal` | 返す | なし |
| それを超え、相対値の最大 $\le 10^{-6}$(`INEXACT_FEASIBILITY`) | `optimal_inexact`(最適だが微小な違反あり) | 返す | 違反の最大(絶対値・相対値) |
| 相対値の最大 $> 10^{-6}$ | `error` | 返さない | 違反の最大 |

```mermaid
flowchart LR
    run["アルゴリズムが最適で止まった"] --> measure["元の問題で違反を測る"]
    measure -- "絶対 ≤ 5e-7" --> opt["optimal"]
    measure -- "相対 ≤ 1e-6" --> inexact["optimal_inexact<br/>(理由に違反の量)"]
    measure -- "それ以上" --> err["error"]
```

アルゴリズムの中の停止の判定は、尺度を調整した空間で、相対的な許容誤差で行います。そのため、それだけでは元の問題での違反を抑えられません。この検査で「`optimal` と申告した解は必ず検証を通る」を、方式によらない約束にしています(ADR 0016)。

`optimal_inexact` は、丸め誤差程度の違反(右辺 60 なら $6 \times 10^{-5}$ まで)を、実用上は最適として使える解として返すためのものです(ADR 0017)。例えばアフィンスケーリング法では、退化した問題でずれを直しきれないことがあります。検証器の許容(絶対 $10^{-6}$)を超える違反は `Log.violations` にも載るので、厳密さが要るときはステータスで見分けてください。

## 正しく動くかの確かめ方

| 確かめ方 | 場所 | 内容 |
| --- | --- | --- |
| 共通の問題集 | `crates/solver/engines/lp/tests/conformance.rs` | 手計算できる LP(最適・実行不能・非有界・退化・自由変数など)を全方式(ベース + 工夫 1 つの 17 方式 × presolve の有無)で解き、最適値と解を確かめる |
| 方式どうしの突き合わせ | `crates/solver/engines/lp/tests/random.rs` | シード付きで生成した LP 30 問を全方式で解き、目的値の一致(相対 1e-5)と実行可能性を確かめる。尺度のばらついた LP も解く |
| 最適と申告した解の検査 | `crates/solver/engines/lp/tests/random.rs` | データが整数で最適解が退化する輸送問題を全方式で解き、`optimal` の解が実行可能なことを確かめる(アフィンスケーリング法だけは、理由つきで相対 1e-6 以内の `optimal_inexact` も許す) |
| 効果テスト | `crates/solver/engines/lp/tests/random.rs`・`conformance.rs` | 工夫を入れると作業量(反復回数)が変わること、被約費用の更新だけは同じ枢軸を選ぶこと、presolve の規則で反復が 0 回になることを確かめる |
| 比較表 | `just lp-compare` | 例題(輸送問題・生産計画・栄養計画。`bindings/python/examples/lp_problems.py` に数式つき)をシード付きで作って全方式で解き、状態・目的値・反復回数・時間・基準(Bland の単体法)との差を表で出す(`--variants`・`--problems`・`--sizes`・`--seeds` で変えられる) |

テストは `just test` に含まれます。外部ソルバーとの比較は、完全ローカル方針とライセンスを守るため、別リポジトリ(wingopt-bench)で行います。
