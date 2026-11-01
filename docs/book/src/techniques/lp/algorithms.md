# LP:アルゴリズムの選び方と比べ方

`wingopt.lp` は、単体法と内点法の各方式を同じ入力で切り替えて解けます。ベース(最も単純な形)から発展形へ、工夫を 1 つずつ足した段を用意し、同じ問題で比べられるようにしています。既定は `auto` で、エンジンが選んだ結果は実行情報に残ります。

```mermaid
flowchart LR
    auto["lp.algorithm = auto"] --> simplex["simplex<br/>(auto の既定)"]
    auto -. 指定 .-> ipm["ipm"]
    simplex --> pricing{"lp.simplex.pricing"}
    pricing --> bland["bland<br/>(ベース)"]
    pricing --> dantzig["dantzig<br/>(発展形、auto の既定)"]
    ipm --> method{"lp.ipm.method"}
    method --> affine["affine_scaling<br/>(ベース)"]
    method --> path["path_following<br/>(発展形)"]
    path -. 発展 .-> mehrotra["mehrotra<br/>(発展形、auto の既定)"]
```

<!-- wingopt:param lp.algorithm -->

この図の読み方:`lp.algorithm` でアルゴリズムを、`lp.simplex.pricing` で単体法の入る変数の選び方を、`lp.ipm.method` で内点法の方式を選びます。いずれも `auto` のときは「auto の既定」と書いたものが使われます。

| アルゴリズム | 段 | 解説 |
| --- | --- | --- |
| presolve(4 つの規則) | ベース | [LP:presolve](presolve.md) |
| 単体法:Bland の規則 | ベース | [LP:単体法](simplex.md) |
| 単体法:Dantzig の規則(退化が続くと Bland) | 発展形 | [LP:単体法](simplex.md) |
| 内点法:アフィンスケーリング法 | ベース | [LP:内点法](ipm.md) |
| 内点法:主双対パス追跡法 | 発展形 | [LP:内点法](ipm.md) |
| 内点法:Mehrotra の予測子・修正子法 | 発展形 | [LP:内点法](ipm.md) |

## 選び方

| 使い方 | 指定 |
| --- | --- |
| CLI | `wingopt solve model.wopt --param lp.algorithm=ipm --param lp.ipm.method=affine_scaling` |
| CLI(単体法の規則) | `wingopt solve model.wopt --param lp.simplex.pricing=bland` |
| Python | `wingopt.solve(f, data, config=Config(params={"lp.algorithm": "ipm"}))` |

実際に使った値は、CLI の JSON と Python の `Log.run_info.params` に入ります。`auto` は選ばれたもの(例:`lp.algorithm = simplex`、`lp.simplex.pricing = dantzig`)に置き換わります。

## 正しく動くかの確かめ方

| 確かめ方 | 場所 | 内容 |
| --- | --- | --- |
| 共通の問題集 | `crates/solver/engines/lp/tests/conformance.rs` | 手計算できる LP(最適・実行不能・非有界・退化・自由変数など)を全方式で解き、最適値と解を確かめる |
| 方式どうしの突き合わせ | `crates/solver/engines/lp/tests/random.rs` | シード付きで生成した実行可能・有界な LP 30 問を全方式で解き、目的値の一致(相対 1e-5)と実行可能性を確かめる |
| 比較表 | `just lp-compare` | 例題(輸送問題・生産計画・栄養計画。`bindings/python/examples/lp_problems.py` に数式つき)をシード付きで作って全方式で解き、状態・目的値・反復回数・時間・Bland の規則の単体法との差を表で出す(`--problems`・`--sizes`・`--seeds` で変えられる) |

テストは `just test` に含まれます。外部ソルバーとの比較は、完全ローカル方針とライセンスを守るため、別リポジトリ(wingopt-bench)で行います。
