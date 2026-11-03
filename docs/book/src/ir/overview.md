# IR とファイル形式

IR(中間表現)はモデラーとソルバーの契約です。IR スキーマ版 3 は列指向で、同じ型の値を配列(列)で並べ、線形制約と目的項は CSR で持ちます。版 3 で、線形以外の制約(大域制約・論理制約・スケジューリング)と区間が入りました。型は `wingopt-ir` クレートにあり、ファイル形式は `wingopt-formats` が扱います。決定の経緯は ADR 0009(列指向)と ADR 0024(版 3)にあります。

```mermaid
flowchart TB
    subgraph mem["メモリ上の Model"]
        meta["Meta"]
        vars["VarTable<br/>kind[]・lb[]・ub[]"]
        grp["GroupTable<br/>name[]・active[]"]
        lin["LinearBlock(CSR)<br/>start[]・var[]・coef[]<br/>lower[]・upper[]・group[]"]
        obj["Objective<br/>sense・TermTable(CSR)・levels"]
        names["NameTable(任意)<br/>var[]・linear[]"]
        iv["IntervalTable<br/>start[]・size[]・presence[]"]
        glob["GlobalConstraints<br/>種類ごとの表 + group[]"]
    end
    mem -- "表 1 つ = セクション 1 つ" --> file[".wopt"]
```

この図の読み方:各表がそのまま 1 つのセクションになります(区間と線形以外の制約は 3 つのセクションに分けて入れる)。名前の表だけは省けます。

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

## 線形以外の制約と区間(版 3)

大域制約と区間の変数は整数(`integer` か `binary`)、リテラルの変数は `binary` だけです。並び(`Lists`)は CSR ですが、`SparseRows` と違って並べ替えず、重複も許します(順序に意味があるため)。

| 表 | 列 | 意味 | 検証器の違反量 |
| --- | --- | --- | --- |
| `AllDifferentTable` | `vars`(並び)・`group[]` | 並びの変数が全て異なる値 | 重複した値の個数(変数の数 − 異なる値の数) |
| `ElementTable` | `index[]`・`result[]`・`array`(並び)・`group[]` | `result = array[index]`(添字は 0 始まり) | 結果と選んだ要素の差の絶対値。添字が範囲外なら 1 |
| `TupleTable` | `vars`(並び)・`tuples`(行優先で平らに並べた整数値)・`group[]` | 値の組が、許す組のどれかに一致 | 一致しなければ 1 |
| `ClauseTable` | `literals`(並び)・`group[]` | リテラルのどれか 1 つ以上が真(空の節は満たせない) | どれも偽なら 1 |
| `IndicatorBlock` | `literal[]`・`rows`(CSR)・`lower[]`・`upper[]`・`group[]` | リテラルが真なら線形の 1 行が成り立つ | リテラルが真のときの行の違反量 |
| `IntervalTable` | `start[]`(変数)・`size[]`(0 以上の整数)・`presence[]`(任意のリテラル) | 区間 $[s, s + \ell)$。存在のリテラルが偽なら制約から外れる | — |
| `NoOverlapTable` | `intervals`(並び)・`group[]` | 存在する区間どうしが重ならない(長さ 0 の区間はどれとも重ならない) | 重なりの長さの和 |
| `CumulativeTable` | `intervals`(並び)・`demand`(区間ごと)・`capacity[]`・`group[]` | 各時刻で、存在する区間の需要の和が容量以下 | 需要の和の最大 − 容量 |

**リテラル:** `Literal { var, negated }`。`negated` なら `var = 0` のとき真です。b ⇔ 制約は、指示制約 2 本(b ⇒ 制約、¬b ⇒ 否定)で書きます。

**モデラーでの書き換え:** 定数の配列の element は table に、区間の終了の変数は線形制約(`end = start + size`)に直します。

**正規形:** CSR の各行(目的項も同じ)は、変数 ID が狭義単調増加で、係数は有限かつ 0 でない。表への追加(`SparseRows::push_row` など)が、同じ変数の係数を足し、0 になった項を落として正規形にします。`Model::validate` は正規形かどうかも検査します。

**制約の参照:** 制約は種類ごとの表に入り、`ConstraintRef { kind, index }` で参照します。将来の制約の表もすべて `group[]` 列を持ちます。

## ファイル形式

| 形式 | 拡張子 | 用途 |
| --- | --- | --- |
| ネイティブ | `.wopt` | 通常の保存。表ごとのセクション、列指向の符号化、チェックサム([コンテナ構造](container.md)) |
| テキスト | `.wopt.json` | デバッグ・差分確認。メモリ上の `Model` をそのまま整形した JSON(列指向のまま) |

JSON は無限大を表せないため、上下限の +∞ は `"inf"`、-∞ は `"-inf"` と書きます。変換は `wingopt ir convert`、構造の確認は `wingopt ir info` で行います。旧版(IR スキーマ版 1)のファイルも読めます([互換性ポリシー](compatibility.md))。
