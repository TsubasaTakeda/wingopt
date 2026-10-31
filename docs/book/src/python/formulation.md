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
| 変数 | `set_variables`(抽象) | `model.add_var` / `add_vars` で追加し、ID を `self` に保存する |
| 制約グループ | `@constraint("名前")` | `model.add_linear(model.linear(ids, coefs), lower=, upper=)` |
| 目的項 | `@objective_term("名前")` | 線形式を返す |
| 出力 | `get_sol`(抽象) | 解の値(変数 ID の添字順)から `Out` を作る |
| Log の後処理 | `refine_log`(任意) | Log 変換の 2 段目 |

式は `model.linear(変数 ID の列, 係数の列)` でまとめて Rust 側に渡します。項ごとの Python オブジェクトは作りません。

## 既定の目的

`Config.objectives` を指定しないときは、全目的項を重み 1 で足した 1 レベルになります。目的項が無ければ実行可能解を求めるだけの問題です。
