# MIP:暫定解を探すヒューリスティック

分枝限定法は、良い暫定解が早くあるほど多くのノードを刈れます。暫定解が無い間は、どれほど限界が締まっても探索は終わりません。wingopt の MIP は、ノードの LP 緩和の解から実行可能解を作る工夫を 4 つ持ちます。最も近い整数への丸め(`mip.rounding`、[分枝変数の選び方と丸め](branching-and-rounding.md))に加え、このページの 3 つです。

- ロックの無い向きへの丸め(`mip.lock_rounding`)
- 整数変数を固定して連続変数の LP を解き直す(`mip.fix_and_resolve`)
- 見つけた点を 1 変数ずつ改善する 1-opt(`mip.one_opt`)

```mermaid
flowchart LR
    lp["ノードの LP 緩和の解 x"] --> near["最も近い整数に丸める<br/>mip.rounding"]
    lp --> lock["ロックの無い向きに丸める<br/>mip.lock_rounding"]
    lp -- "根と 100 ノードごと" --> fix["整数変数を固定して<br/>連続変数の LP を解く<br/>mip.fix_and_resolve"]
    near --> check["元の問題で実行可能か"]
    lock --> check
    fix --> check
    check -- "実行可能" --> opt["1-opt で改善<br/>mip.one_opt"]
    opt --> inc["暫定値より良ければ暫定解"]
```

この図の読み方:LP 緩和の解から候補の点を作り、元の問題で実行可能なものだけを 1-opt で改善して、最も良い点を暫定解の候補にします。丸めの 2 つは毎ノード、LP を解く固定は根と一定のノードごとに試します。

<!-- wingopt:param mip.lock_rounding -->

<!-- wingopt:param mip.fix_and_resolve -->

<!-- wingopt:param mip.one_opt -->

## 記号

| 記号 | 意味 |
| --- | --- |
| $\ell_i \le a_i^\top x \le u_i$ | 行 $i$(片側は $\pm\infty$ でもよい) |
| $l_j \le x_j \le u_j$ | 変数 $j$ の上下限 |
| $\mathcal{I}$ | 整数変数(0-1 を含む)の添字 |
| $x^*$ | ノードの LP 緩和の解 |
| $c$ | 費用(最小化の向き) |
| $D_j$・$U_j$ | 変数 $j$ の下げる向き・上げる向きのロックの数 |

## ロックの無い向きへの丸め

**考え方**:変数 $x_j$ を下げても(上げても)どの行も新たに破れないなら、その向きに丸めるのは安全です。行 $i$ で $a_{ij} > 0$ なら、$x_j$ を下げると $a_i^\top x$ が減るので、下限 $\ell_i$ が有限な行だけが破れえます。そこで

$$
D_j = \#\{ i : a_{ij} > 0,\ \ell_i > -\infty \} + \#\{ i : a_{ij} < 0,\ u_i < \infty \},\qquad
U_j = \#\{ i : a_{ij} > 0,\ u_i < \infty \} + \#\{ i : a_{ij} < 0,\ \ell_i > -\infty \}
$$

を数え(根で 1 回、O(非ゼロの数))、整数でない整数変数 $x^*_j$ を

$$
\tilde x_j = \begin{cases}
\lfloor x^*_j \rfloor & (D_j = 0,\ U_j > 0) \\
\lceil x^*_j \rceil & (U_j = 0,\ D_j > 0) \\
\mathrm{round}(x^*_j) & (\text{それ以外})
\end{cases}
$$

と丸めます。**性質**:$x^*$ が全ての行を満たし、丸めた変数が全てロックの無い向きに動いたなら、$\tilde x$ も全ての行を満たします(各行の値は、破れない向きにしか動かない)。両方にロックのある変数を最も近い整数に丸めたときは、行を破りうるので、元の問題で確かめます。

**効く問題**:集合被覆 $\sum_{j \in S_e} x_j \ge 1$ の変数は $U_j = 0$ なので、全て切り上げれば必ず実行可能です。最も近い整数への丸めでは、0.3 のような値が 0 になって被覆が崩れます(MIP-6)。

## 固定して解き直す

**考え方**:整数変数を固定すれば、残りは連続変数だけの LP です。LP が解ければ、その点は整数変数が整数で全ての行を満たします。ロットサイジングのように、0-1 の段取り $y$ と連続の生産量・在庫 $x, I$ を持つ問題では、$y$ を丸めるだけでは $x \le M y$ や在庫の釣り合いが崩れますが、$y$ を固定して $x, I$ を LP で決め直せば実行可能になります(MIP-4)。

**手順**:整数変数の固定の仕方を 2 通り作ります。ロックの無い向きの丸め $\tilde x$ と、全て切り上げ $\lceil x^* \rceil$(固定費の 0-1 変数を 1 にすれば、連続変数が動ける)です。同じなら 1 つにします。それぞれで $l_j = u_j = \tilde x_j$($j \in \mathcal{I}$)とした LP を、presolve ありの既定の設定で最初から解きます。最適なら、整数変数を固定した値そのものに戻して元の問題で確かめ、目的値の良い方を候補にします。連続変数が無い問題では LP を解かず、固定した点を確かめるだけです。

**頻度**:LP を最大 2 回解くので、根と `FIX_AND_RESOLVE_INTERVAL` = 100 ノードごとに試します。

## 1-opt

**考え方**:見つけた実行可能な点 $\hat x$ から、整数変数を 1 つずつ、目的が良くなる向きへ、実行可能なまま動かせるだけ動かします。集合被覆で全て切り上げた点は余分な列を多く含むので、費用の大きい列から外していけば目的が下がります。

**1 変数の更新**:費用 $c_j > 0$ なら下げ($d = -1$)、$c_j < 0$ なら上げます($d = +1$)。行の今の値 $r_i = a_i^\top \hat x$ を持っておくと、動かせる幅は

$$
t_j = \min\Bigl( \lvert b_j - \hat x_j \rvert,\ \min_{i:\ a_{ij} d > 0} \frac{u_i - r_i}{a_{ij} d},\ \min_{i:\ a_{ij} d < 0} \frac{r_i - \ell_i}{-a_{ij} d} \Bigr)
$$

です($b_j$ は向きの先の上下限)。$\lfloor t_j \rfloor \ge 1$ なら $\hat x_j \leftarrow \hat x_j + d \lfloor t_j \rfloor$ とし、$r_i \leftarrow r_i + a_{ij} d \lfloor t_j \rfloor$ と更新します。目的は $\lvert c_j \rvert \lfloor t_j \rfloor$ だけ減り、実行可能性は保たれます。変数は $\lvert c_j \rvert$ の大きい順に 1 回ずつ見るので、手間は O(非ゼロの数 + 整数変数の数 log 整数変数の数) です。改善した点も元の問題で確かめ、通らなければ改善前の点を使います。

## 効果

wingopt-bench と同じ作り方の問題(リリースビルド、既定の設定。60 秒・1 スレッド)。

| 問題 | 工夫なし(`c6f2cca`) | ロックの丸め + 固定 + 1-opt |
| --- | --- | --- |
| ロットサイジング 6×15 seed 0・1 | 暫定解なし | 暫定 38,927・55,200(最適 28,227・42,435) |
| ロットサイジング 10×20 seed 0・1 | 暫定解なし・ERROR | 暫定 69,766・88,153(最適 51,874・61,161) |
| 集合被覆 500×5000 seed 0 | 最初の暫定解 1.2 秒 | 0.12 秒、41 秒で最適 194 |
| 集合被覆 500×5000 seed 1 | 暫定解なし | 0.16 秒、60 秒で暫定 216・限界 204(1-opt なしは 434) |

暫定解は早く見つかるようになりましたが、限界(LP 緩和)が弱いので、どちらも最適性の証明には時間がかかります。限界を上げるのは切除平面の段です。

効果テストは `crates/solver/engines/mip/tests/random.rs` の `branching_and_rounding_match_enumeration_and_change_the_search` です。生成した 40 問の全列挙と一致し、最初の暫定解までのノードの合計がベースより減る(75 → ロックの丸め 46・固定して解き直す 49)ことを確かめます。

## 実装との対応

| 手順 | ファイル | 定数(`tolerance.rs`) |
| --- | --- | --- |
| 候補の点を作り、確かめ、最良を選ぶ | `crates/solver/engines/mip/src/heuristic.rs`(`Heuristics::run`・`feasible`) | `ROUNDING_FEASIBILITY` = 1e-9 |
| ロックの数と丸める向き | `locks.rs`(`Locks`) | — |
| 固定して解き直す | `fix_resolve.rs`(`fix_and_resolve`) | `FIX_AND_RESOLVE_INTERVAL` = 100 |
| 1-opt | `one_opt.rs`(`Columns::improve`) | `ROUNDING_FEASIBILITY` = 1e-9 |
| 分枝限定法から呼ぶ | `branch.rs`(`search`) | — |
