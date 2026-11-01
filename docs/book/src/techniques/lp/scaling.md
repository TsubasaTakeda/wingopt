# LP:尺度の調整

尺度の調整(scaling)は、係数の大きさをそろえる前処理です。係数に $10^{-3}$ と $10^{3}$ が混ざるような LP では、許容誤差(`1e-9` など)の意味が行や列ごとに変わってしまい、単体法の枢軸の選び方や内点法の正規方程式が不安定になります。行と列に正の倍率を掛けて係数を 1 の近くに集めると、同じ許容誤差で安定して解けます。`lp.scaling` で方式を選べます(既定は `geometric`)。

<!-- wingopt:param lp.scaling -->

```mermaid
flowchart LR
    data["LP<br/>(presolve の後)"] --> scale["行に r_i、列に c_j を掛ける<br/>Ã = R A C"]
    scale --> solve["単体法 / 内点法"]
    solve --> unscale["x = C x̃ に戻す"] --> post["postsolve"]
```

この図の読み方:presolve で縮小した LP の尺度を調整して解き、解の尺度を戻してから postsolve で元の変数へ戻します。

## 記号

| 記号 | 意味 |
| --- | --- |
| $r_i > 0$, $R = \mathrm{diag}(r)$ | 行 $i$ の倍率 |
| $c_j > 0$, $C = \mathrm{diag}(c)$ | 列(変数)$j$ の倍率 |
| $\tilde a_{ij} = r_i a_{ij} c_j$ | 調整後の係数 |
| $\tilde x$ | 調整後の変数($x = C \tilde x$) |

## 変換が等価であること

元の LP $\min\{ c^\top x + c_0 : l^{\mathrm{r}} \le A x \le u^{\mathrm{r}},\ l \le x \le u \}$ に $x = C \tilde x$ を代入し、行 $i$ に $r_i > 0$ を掛けると次の LP になります。

$$
\min\ (C c)^\top \tilde x + c_0
\quad\text{s.t.}\quad
R\, l^{\mathrm{r}} \le (R A C)\, \tilde x \le R\, u^{\mathrm{r}},\qquad
C^{-1} l \le \tilde x \le C^{-1} u
$$

正の数を掛けても不等号の向きは変わらず、$x \leftrightarrow \tilde x$ は 1 対 1 なので、実行可能解と目的値はそのまま対応します。解いた後に $x = C \tilde x$ で戻します。

## 方式

| `lp.scaling` | 段 | 倍率 |
| --- | --- | --- |
| `off` | ベース | $r = c = e$ |
| `geometric` | 発展形(`auto` の既定) | 行・列の順に、係数の絶対値の最大と最小の幾何平均で割る(4 回繰り返す) |
| `equilibration` | 発展形 | 行を最大の係数で割り、続けて列を最大の係数で割る |

**幾何平均による調整**:行 $i$ の非ゼロの係数の絶対値の最大と最小の積を 1 にするよう $r_i \leftarrow r_i / \sqrt{\max_j \lvert \tilde a_{ij} \rvert \cdot \min_j \lvert \tilde a_{ij} \rvert}$ とし、続けて列も同じようにします。これは、$\log$ をとると最大と最小の真ん中を 0 に寄せる操作で、繰り返すと $\sum_{ij} (\log \lvert \tilde a_{ij} \rvert)^2$ が小さくなっていきます。回数は `GEOMETRIC_SCALING_PASSES` = 4。

**最大値による調整**:$r_i = 1 / \max_j \lvert a_{ij} \rvert$ とし、続けて $c_j = 1 / \max_i \lvert r_i a_{ij} \rvert$ とします。調整後は、各行・各列の係数の絶対値の最大が 1 以下になります(各列の最大はちょうど 1)。

**2 のべきに丸める**:倍率は最も近い 2 のべき $2^{\mathrm{round}(\log_2 v)}$ に丸めます。浮動小数点数に 2 のべきを掛けても仮数部は変わらないので、調整そのものでは丸め誤差が入りません。

## 効果

| 問題 | 効果 |
| --- | --- |
| 係数の大きさがそろった問題(`just lp-compare` の例題) | ほぼ変わらない(調整の手間の分だけ数 % 遅い) |
| 係数の大きさがばらついた問題 | 安定して解ける(`tests/random.rs` の `scaling_solves_badly_scaled_lps` は、行と列を $10^{-3}$〜$10^{3}$ 倍した LP を全方式で解き、元の最適値と一致することを確かめる) |

実行可能性と最適性の判定は、調整後の LP の上で行います。元の尺度に戻すと誤差の大きさも倍率の分だけ変わりますが、検証器の許容誤差(1e-6)は十分に大きいので、通常は問題になりません。

## 実装との対応

| 手順 | ファイル | 定数(`tolerance.rs`) |
| --- | --- | --- |
| 倍率の計算・係数の変換・解の戻し | `prepare/scaling.rs` | `GEOMETRIC_SCALING_PASSES` = 4 |
| 前処理の順序(presolve → 尺度の調整)と戻しの順序 | `prepare/mod.rs` | — |
