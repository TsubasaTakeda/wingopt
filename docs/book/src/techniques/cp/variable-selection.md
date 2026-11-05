# CP:変数と値の選び方

探索で分ける変数の選び方は、探索木の大きさを大きく変えます(`cp.variable_selection`、既定は `auto` = `dom_wdeg`)。どの選び方でも 2 つの枝が取りうる値を重ならずに覆うので、探し尽くしたときの答え(最適値・実行不能)は変わりません。変わるのは調べるノードの数だけです。

```mermaid
flowchart LR
    open["値が決まっていない変数"] --> io["input_order<br/>番号が最小"]
    open --> ff["first_fail<br/>取りうる値が最少"]
    open --> dw["dom_wdeg<br/>値の数 ÷ 失敗の重み が最小"]
```

この図の読み方:3 つの選び方は、値が決まっていない変数のうちどれを先に分けるかだけが違います。同点はどれも番号の小さい方です。

<!-- wingopt:param cp.variable_selection -->

## 考え方:失敗するなら早く失敗する

解の無い枝は、早く失敗するほど小さな木で済みます。取りうる値が少ない変数は、どの値でも失敗しやすく、また枝の数も少ないので、先に決めると無駄な探索が減ります(first-fail の原理)。さらに、よく失敗する制約に入っている変数は難所なので、先に決める価値があります。

## 規則

値が決まっていない変数 $x$ について、次の値が最小のものを選びます(同点は番号が小さい方)。

| 値 | 規則 |
| --- | --- |
| `input_order`(ベース) | 番号 |
| `first_fail` | $\lvert D(x) \rvert$ |
| `dom_wdeg`(発展形) | $\lvert D(x) \rvert \,/\, w(x)$、$w(x) = \sum_{p \ni x} w_p$ |

$w_p$ は伝播子 $p$ の重みで、初めは 1、$p$ が失敗するたびに 1 増えます(`engine.rs` の `weight`)。$w(x)$ は $x$ を見張る伝播子の重みの和です。比べるときは割り算をせず、$\lvert D(a) \rvert \, w(b) < \lvert D(b) \rvert \, w(a)$ を整数で比べます(誤差なく決まる)。

重みは探索の間ずっと残るので、`dom_wdeg` は探索が進むほど難所の変数を先に選ぶようになります。[再出発](restarts.md)と組み合わせると、学んだ重みで根から選び直せます。

## 値の選び方

<!-- wingopt:param cp.value_selection -->

| `cp.value_selection` | 段 | 左の枝で試す値 $v$ |
| --- | --- | --- |
| `lower` | ベース(`auto` の既定) | 下限 $\underline{x}$ |
| `middle` | 発展形 | 取りうる値のうち $\underline{x} + \lfloor (\overline{x} - \underline{x}) / 2 \rfloor$ に最も近いもの(同点は小さい方) |
| `objective` | 発展形(`auto` の既定) | 費用の上限の伝播子([費用の上限と被覆の行](cost-bound.md))が下限で選ぶ 0-1 変数は 1、それ以外は下限 |

左の枝 $x = v$ と右の枝 $x \ne v$ で分けます。右の枝は $v$ を外すので、端でない $v$ は値ごとの印を持つ変数(幅 `BITSET_WIDTH` = 4096 以下)だけで選び、印を持たない広い変数は下限にします。

**考え方**:解を 1 つ見つける問題では、左の枝で解に早く当たるほど速く終わります。n クイーンでは、盤の端の列ほど他の列と斜めで衝突しやすく、真ん中の列から置く方が後の行に置ける列が多く残ります。一方、色の数や終了時刻を最小にする問題では、小さい値(小さい色・早い開始)から置く方が良い解に早く当たります。

**効果**(リリースビルド、`cp.all_different = forward_checking`):

| 問題 | `lower` | `middle` |
| --- | --- | --- |
| n クイーン 50・100・200(費用 0) | 0.14 s・2.2 s・13.4 s | 0.04 s・0.17 s・1.6 s |
| グラフ彩色 頂点 40 seed 0・1 | 14.3 s・6.4 s | 14.7 s・13.3 s |
| ジョブショップ 8×8 seed 0(順序で分ける) | 0.18 s | 0.53 s |

問題によって逆向きに効くので、`middle` は既定にしていません。n クイーンのように、真ん中から置くと衝突が少ない問題では `middle` を選べます。`auto` の既定の `objective` は、費用の上限の伝播子が無い問題(上の 3 つ)では `lower` と同じで、シフト計画のような 0-1 の割当で最初の解を下限に近づけます(効果は [費用の上限と被覆の行](cost-bound.md))。

## ベースからの違い

| 選び方 | 1 ノードの手間 | 向いている問題 |
| --- | --- | --- |
| `input_order` | $O(n)$ | 番号の順に意味がある問題(モデラーが良い順に並べた場合) |
| `first_fail` | $O(n)$ | 取りうる値の数がばらつく問題(割当・パズル) |
| `dom_wdeg` | $O(n + \text{見張りの数})$ | 一部の制約が難所になる問題(スケジューリング・制約の多い問題) |

## 実装との対応

| 手順 | ファイル |
| --- | --- |
| 変数の選び方 | `crates/solver/engines/cp/src/search.rs` の `State::choose` |
| 値の選び方 | `search.rs` の `State::value`(右の枝は `Domains::remove`) |
| 失敗の重み | `engine.rs` の `Engine::propagate`(失敗した伝播子の重みを 1 増やす)・`Engine::var_weight` |
| パラメータの解釈 | `params.rs` の `CpConfig::from_params` |

効果テストは `crates/solver/engines/cp/tests/random.rs` の `variable_selection_changes_the_search_and_keeps_the_optimum`(どの選び方でも最適値が同じで、ノードの数が変わる)、値の選び方は `tests/queens.rs`(20 クイーンで、どの値の選び方・all_different の伝播でも置き方が見つかり、作業量が変わる)です。
