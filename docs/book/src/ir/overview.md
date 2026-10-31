# IR とファイル形式

IR(中間表現)はモデラーとソルバーの契約です。IR スキーマ版 2 は列指向で、同じ型の値を配列(列)で並べ、線形制約と目的項は CSR で持ちます。型は `wingopt-ir` クレートにあり、ファイル形式は `wingopt-formats` が扱います。決定の経緯は ADR 0009 にあります。

```mermaid
flowchart TB
    subgraph mem["メモリ上の Model"]
        meta["Meta"]
        vars["VarTable<br/>kind[]・lb[]・ub[]"]
        grp["GroupTable<br/>name[]・active[]"]
        lin["LinearBlock(CSR)<br/>start[]・var[]・coef[]<br/>lower[]・upper[]・group[]"]
        obj["Objective<br/>sense・TermTable(CSR)・levels"]
        names["NameTable(任意)<br/>var[]・linear[]"]
    end
    mem -- "表 1 つ = セクション 1 つ" --> file[".wopt"]
```

この図の読み方:各表がそのまま 1 つのセクションになります。名前の表だけは省けます。

## IR の要素

| 型 | 列 | 規則 |
| --- | --- | --- |
| `VarTable` | `kind[]`・`lb[]`・`ub[]` | 添字が `VarId`。±∞ 可、NaN 不可、0-1 変数は [0, 1] の中 |
| `GroupTable` | `name[]`・`active[]` | 添字が `GroupId`。名前は必須で一意。無効グループも IR に残し、ソルバーは無視し、検証器は評価する |
| `LinearBlock` | `rows`(`SparseRows`)・`lower[]`・`upper[]`・`group[]` | 行 `i` の項は `start[i]..start[i+1]`。定数項は持たない(組み立て時に上下限へ移す) |
| `TermTable` | `name[]`・`rows`・`constant[]` | 目的項を CSR で持つ。名前は必須で一意 |
| `Objective` | `sense`・`terms`・`levels` | レベルは目的項の重み付き和で、並びが辞書式順序(先頭が最優先) |
| `NameTable` | `var[]`・`linear[]` | 任意。各列は空(名前なし)か、対応する表と同じ長さ |
| `Meta` | `name`(任意)・`producer` | 時刻は入れない(同じモデルは同じバイト列になる) |

**正規形:** CSR の各行(目的項も同じ)は、変数 ID が狭義単調増加で、係数は有限かつ 0 でない。表への追加(`SparseRows::push_row` など)が、同じ変数の係数を足し、0 になった項を落として正規形にします。`Model::validate` は正規形かどうかも検査します。

**制約の参照:** 制約は種類ごとの表に入り、`ConstraintRef { kind, index }` で参照します。将来の制約の表もすべて `group[]` 列を持ちます。

## ファイル形式

| 形式 | 拡張子 | 用途 |
| --- | --- | --- |
| ネイティブ | `.wopt` | 通常の保存。表ごとのセクション、列指向の符号化、チェックサム([コンテナ構造](container.md)) |
| テキスト | `.wopt.json` | デバッグ・差分確認。メモリ上の `Model` をそのまま整形した JSON(列指向のまま) |

JSON は無限大を表せないため、上下限の +∞ は `"inf"`、-∞ は `"-inf"` と書きます。変換は `wingopt ir convert`、構造の確認は `wingopt ir info` で行います。旧版(IR スキーマ版 1)のファイルも読めます([互換性ポリシー](compatibility.md))。
