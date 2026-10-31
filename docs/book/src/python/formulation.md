# Formulation

定式化は `Formulation[In, Out]` を継承して書きます。`In` は入力データ、`Out` は出力の型です。`build` は Template Method で、サブクラスでは上書きしません。

```mermaid
flowchart TB
    build["build(データ, Config)"] --> vars["set_variables<br/>(抽象メソッド)"]
    vars --> cons["@constraint のメソッド<br/>(1 つ = 1 制約グループ)"]
    cons --> terms["@objective_term のメソッド<br/>(線形式を返す)"]
    terms --> levels["辞書式レベル<br/>(Config.objectives か既定)"]
    levels --> active["制約グループの有効・無効<br/>(Config.constraints)"]
```

この図の読み方:上から順に Model を組み立てます。制約と目的項は定義順に登録されます。

| 書くもの | 方法 | 内容 |
| --- | --- | --- |
| 変数 | `set_variables`(抽象) | `model.add_vars("x", (m, n))` で形付きの変数(式)を作り、`self` に保存する |
| 制約グループ | `@constraint("名前")` | `model.add_constraint(A.T @ X <= B)` のように演算子で書く |
| 目的項 | `@objective_term("名前")` | スカラーの式を返す(例:`(C * X).sum()`) |
| 出力 | `get_sol`(抽象) | `X.value(values)` で解の値を形どおりに取り出し、`Out` を作る |
| Log の後処理 | `refine_log`(任意) | Log 変換の 2 段目 |

式の計算は Rust 側(`ExprArray`)が行い、項ごとの Python オブジェクトは作りません(詳しくは次の節)。

## 既定の目的

`Config.objectives` を指定しないときは、全目的項を重み 1 で足した 1 レベルになります。目的項が無ければ実行可能解を求めるだけの問題です。

## 式と制約の書き方

変数は形を持つ式(`Expr`)で、numpy と同じ規則で演算できます。定数には数・入れ子のリスト・numpy の配列(`tolist()` を持つもの)を使えます。wingopt 自体は numpy に依存しません。

```python
X = model.add_vars("x", (m, n), lb=0.0)            # m × n の変数
model.add_constraint(X @ np.ones(n) <= supply)     # 行ごとの和(供給)
model.add_constraint(A.T @ X <= B, group="cap")    # 行列の制約。group は @constraint の外で使う
model.add_constraint(1 <= X[0, :] <= 5)            # 範囲制約(連鎖比較。X[0, :].between(1, 5) と同じ)
model.add_constraint(0 <= x <= y <= z <= 10)       # 変数どうしを何個でも並べられる(比較ごとの制約になる)
model.add_constraint(x[:-1] <= x[1:], y.sum() == 1) # 隣どうしの比較。複数の制約を一度に渡せる
cost = (C * X).sum()                               # 要素ごとの積の総和(目的項に返す)
```

| 書き方 | 意味 | 結果の形 |
| --- | --- | --- |
| `X + Y`、`X - 1`、`2 * X`、`X / 4` | 要素ごとの和・定数倍(スカラーは全要素に広げる) | X と同じ |
| `C * X` | 要素ごとの定数倍(`C` は X と同じ形) | X と同じ |
| `A @ X`、`X @ A` | 定数行列との行列積(ベクトルは numpy と同じく軸を落とす) | 行列積の形 |
| `X.T`、`X.sum()` | 転置・全要素の和 | 転置の形・スカラー |
| `X[i]`、`X[:, j]`、`X[0:2, 1:3]` | 取り出し | 取り出した形 |
| `X <= B`、`X >= B`、`X == B` | 要素ごとの制約 | — |
| `L <= X <= U`、`X.between(L, U)` | 要素ごとの範囲制約(1 行に上下限の両方を持つ) | — |
| `X <= Y <= Z`、`0 <= X <= Y` | 連鎖比較:隣り合う比較のすべて(`X <= Y` と `Y <= Z`) | — |

変数どうしの積(`X * Y`、`X @ Y`)は線形ではないのでエラーになります。

連鎖比較 `a <= x <= b` は、Python では `(a <= x) and (x <= b)` と評価されます。wingopt は `and` の途中で制約を預かり、次の比較が真ん中の項(`x`)を共有していればつないで 1 つの制約にします。同じ式を定数で挟んだ形(`lo <= e <= hi`)は、範囲制約 1 本になります。真ん中を共有しない使い方(`if x <= 1:`、`(x <= 1) and (y <= 2)` など)はエラーになります。複数の制約を並べたいときは、`add_constraint` に複数渡してください。
