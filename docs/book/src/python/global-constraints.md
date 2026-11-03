# 大域制約・論理制約・スケジューリング

`Model` には、線形の比較(`add_constraint`)のほかに、線形以外の制約を足すメソッドがあります。これらの制約を含むモデルは CP エンジン(`wingopt.cp`)で解きます。LP・MIP のエンジンは、対応していない制約として断ります(`UnsupportedError`)。

```mermaid
flowchart LR
    py["Model.add_all_different など"] --> rust["Rust の ModelBuilder<br/>式 → 変数(補助の変数)"]
    rust --> ir["IR スキーマ版 3<br/>種類ごとの表"]
    ir --> cp["wingopt.cp"]
```

この図の読み方:Python で渡した式は Rust 側で変数にし、IR の制約の表に入れます。1 つの変数でない式(`q[i] + i` など)には、補助の整数変数を作って線形の等式で結びます。

## メソッド

どのメソッドも `group=` で制約グループを指定します(`@constraint` のメソッドの中なら省略できる)。式は整数の変数で書きます。

| メソッド | 意味 | 返す値 |
| --- | --- | --- |
| `add_all_different(exprs)` | 式の値が全て異なる | 制約の添字 |
| `add_element(index, array)` | `array[index]`(添字は 0 始まり)を値に取る変数を作る。配列が全て数なら table に直す | その変数の式 |
| `add_table(exprs, tuples)` | 値の組が `tuples` のどれかに一致する | 制約の添字 |
| `add_clause(literals)` | リテラルのどれか 1 つ以上が真 | 制約の添字 |
| `add_indicator(literal, constraint)` | リテラルが真なら線形の比較 `constraint` が成り立つ | 行の添字の列 |
| `add_interval(start, size, presence=None)` | 区間 $[s, s + \ell)$ を作る。`presence` が偽なら制約から外れる | `Interval`(`.end` は終了の式) |
| `add_no_overlap(intervals)` | 区間どうしが重ならない | 制約の添字 |
| `add_cumulative(intervals, demands, capacity)` | 各時刻で、区間の需要の和が容量以下 | 制約の添字 |

**リテラル**は 0-1 変数か、その否定 `~x`(`wingopt.Not`)です。b ⇔ 制約は、`add_indicator(b, …)` と `add_indicator(~b, 否定)` の 2 本で書きます。

## 例:機械の選択つきのスケジューリング

仕事を機械 A(長さ 4)か機械 B(長さ 2、時刻 3 から)のどちらかで行い、別の仕事(長さ 3)と重ねずに、終了 $e$ を最小にします。

```python
from wingopt import Config, Model, NativeBackend

m = Model()
on_a = m.add_var("on_a", kind="binary", ub=1)
on_b = m.add_var("on_b", kind="binary", ub=1)
sa = m.add_var("sa", kind="integer", ub=20)
sb = m.add_var("sb", kind="integer", lb=3, ub=20)
so = m.add_var("so", kind="integer", ub=20)
end = m.add_var("end", kind="integer", ub=40)
task_a = m.add_interval(sa, 4, presence=on_a, group="machine")
task_b = m.add_interval(sb, 2, presence=on_b, group="machine")
other = m.add_interval(so, 3, group="machine")
m.add_no_overlap([task_a, task_b, other], group="machine")
m.add_clause([on_a, on_b], group="choose")      # どちらか 1 つ以上
m.add_clause([~on_a, ~on_b], group="choose")    # 両方ではない
m.add_indicator(on_a, end >= task_a.end, group="end")
m.add_indicator(on_b, end >= task_b.end, group="end")
m.add_constraint(end >= other.end, group="end")
m.add_term("end", end)
m.add_level({"end": 1.0})
raw = NativeBackend("wingopt.cp").solve(m.build(), Config(verify="final"))
assert raw["status"] == "optimal"  # 別の仕事を [0, 3)、機械 B で [3, 5) → 終了 5
```

検証モード `final` では、返った解が全ての制約(線形以外も含む)を満たすかを検証器が確かめます。違反量の意味は [IR とファイル形式](../ir/overview.md) の表にあります。CP エンジンの解き方は [CP:伝播と探索](../techniques/cp/propagation.md) にあります。
