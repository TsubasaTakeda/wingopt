# IR とファイル形式

IR(中間表現)はモデラーとソルバーの契約です。モデラーが作り、ソルバーと検証器が読みます。型は `wingopt-ir` クレートにあり、ファイル形式は `wingopt-formats` が扱います。

```mermaid
flowchart LR
    Model --> Variable
    Model --> ConstraintGroup
    Model --> Constraint
    Model --> Objective
    Constraint --> LinearConstraint --> LinearExpr
    LinearConstraint -. 所属 .-> ConstraintGroup
    Objective --> ObjectiveTerm --> LinearExpr
    Objective --> ObjectiveLevel -. 重み付きで参照 .-> ObjectiveTerm
```

この図の読み方:実線は「持つ」、点線は ID による参照です。

## IR の要素

| 要素 | 内容 |
| --- | --- |
| 変数 | 名前・種別(連続 / 整数 / 0-1)・上下限(±∞ 可) |
| 線形式 | 疎な係数列と定数項 |
| 制約 | 今回は線形の範囲制約 `lower <= expr <= upper` のみ |
| 制約グループ | 制約のまとまり。無効化しても IR に残り、ソルバーは無視し、検証器は評価する |
| 目的項 | 名前の付いた線形式 |
| レベル | 目的項の重み付き和。レベルの並びが辞書式順序(先頭が最優先) |

## ファイル形式

| 形式 | 拡張子 | 用途 |
| --- | --- | --- |
| ネイティブ | `.wopt` | 通常の保存。チェックサムで破損を検出する([コンテナ構造](container.md)) |
| テキスト | `.wopt.json` | デバッグ・差分確認。モデル全体の整形済み JSON |

JSON は無限大を表せないため、上下限の +∞ は `"inf"`、-∞ は `"-inf"` と書きます。変換は `wingopt ir convert`、構造の確認は `wingopt ir info` で行います。
