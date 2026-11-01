# LP:アルゴリズムの選び方と比べ方

`wingopt.lp` は、単体法と内点法の各方式を同じ入力で切り替えて解けます。ベース(最も単純な形)から発展形へ、工夫を 1 つずつ足した段を用意し、同じ問題で比べられるようにしています。既定は `auto` で、エンジンが選んだ結果は実行情報に残ります。

```mermaid
flowchart LR
    data["LP"] --> pre["presolve<br/>lp.presolve・.redundant_rows・.forcing_rows"]
    pre --> scale["尺度の調整<br/>lp.scaling"]
    scale --> alg{"lp.algorithm"}
    alg -- "simplex(auto)" --> sx["単体法<br/>lp.simplex.method<br/>lp.simplex.pricing<br/>lp.simplex.reduced_costs"]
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
| 単体法 | `lp.simplex.method` | `primal` | **`dual`**(始められなければ primal) | [LP:単体法](simplex.md) |
| 単体法 | `lp.simplex.pricing` | `bland` | `dantzig`・**`partial`**・`devex`(主単体法の入る変数) | [LP:単体法](simplex.md) |
| 単体法 | `lp.simplex.reduced_costs` | **`recompute`** | `update` | [LP:単体法](simplex.md) |
| 内点法 | `lp.ipm.method` | `affine_scaling` | `path_following`・**`mehrotra`** | [LP:内点法](ipm.md) |
| 内点法 | `lp.ipm.starting_point` | `ones` | **`mehrotra`** | [LP:内点法](ipm.md) |

`auto` の既定は `just lp-compare` の実測で決めています。被約費用の更新(`update`)は単独では少し速くなりますが、既定の部分 pricing と組み合わせると遅くなるので、既定は `recompute` です(理由は [LP:単体法](simplex.md) の「被約費用の求め方」)。

## 選び方

| 使い方 | 指定 |
| --- | --- |
| CLI | `wingopt solve model.wopt --param lp.algorithm=ipm --param lp.ipm.method=affine_scaling` |
| CLI(単体法の規則) | `wingopt solve model.wopt --param lp.simplex.pricing=bland` |
| CLI(工夫を切る) | `wingopt solve model.wopt --param lp.scaling=off --param lp.presolve.forcing_rows=off` |
| Python | `wingopt.solve(f, data, config=Config(params={"lp.algorithm": "ipm"}))` |

実際に使った値は、CLI の JSON と Python の `Log.run_info.params` に入ります。`auto` は選ばれたもの(例:`lp.algorithm = simplex`、`lp.simplex.pricing = partial`)に置き換わります。

## 最適と申告する条件

どのアルゴリズムでも、最適と申告する前に、尺度と presolve を戻した**元の問題で**上下限と制約の違反を測ります(`run.rs`)。違反の最大が $5 \times 10^{-7}$(`OPTIMAL_FEASIBILITY`。検証器の既定の許容 $10^{-6}$ の半分)を超えたら、最適とは申告せず、理由を添えて `error` を返します。

$$
\max\Bigl(\max_j \operatorname{dist}(x_j, [l_j, u_j]),\ \max_i \operatorname{dist}\bigl((Ax)_i, [r^{\mathrm{lo}}_i, r^{\mathrm{up}}_i]\bigr)\Bigr) \le 5 \times 10^{-7}
$$

アルゴリズムの中の停止の判定は、尺度を調整した空間で、相対的な許容誤差で行います。そのため、それだけでは元の問題での違反を抑えられません。この検査で「最適と申告した解は必ず検証を通る」を、方式によらない約束にしています(ADR 0016)。ずれを直しきれない方式(アフィンスケーリング法の退化した問題など)は、誤った最適の代わりに `error` を返します。

## 正しく動くかの確かめ方

| 確かめ方 | 場所 | 内容 |
| --- | --- | --- |
| 共通の問題集 | `crates/solver/engines/lp/tests/conformance.rs` | 手計算できる LP(最適・実行不能・非有界・退化・自由変数など)を全方式(ベース + 工夫 1 つの 13 方式 × presolve の有無)で解き、最適値と解を確かめる |
| 方式どうしの突き合わせ | `crates/solver/engines/lp/tests/random.rs` | シード付きで生成した LP 30 問を全方式で解き、目的値の一致(相対 1e-5)と実行可能性を確かめる。尺度のばらついた LP も解く |
| 最適と申告した解の検査 | `crates/solver/engines/lp/tests/random.rs` | データが整数で最適解が退化する輸送問題を全方式で解き、最適と申告した解が実行可能なことを確かめる(アフィンスケーリング法だけは `error` も許す) |
| 効果テスト | `crates/solver/engines/lp/tests/random.rs`・`conformance.rs` | 工夫を入れると作業量(反復回数)が変わること、被約費用の更新だけは同じ枢軸を選ぶこと、presolve の規則で反復が 0 回になることを確かめる |
| 比較表 | `just lp-compare` | 例題(輸送問題・生産計画・栄養計画。`bindings/python/examples/lp_problems.py` に数式つき)をシード付きで作って全方式で解き、状態・目的値・反復回数・時間・基準(Bland の単体法)との差を表で出す(`--variants`・`--problems`・`--sizes`・`--seeds` で変えられる) |

テストは `just test` に含まれます。外部ソルバーとの比較は、完全ローカル方針とライセンスを守るため、別リポジトリ(wingopt-bench)で行います。
