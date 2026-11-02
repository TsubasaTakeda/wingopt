# LP:内点法の上限の扱い

主双対内点法で、両側に上下限のある変数の上限 $z_j \le u_j$ をどう扱うかを選びます。記号は [LP:内点法](ipm.md) と同じです。

```mermaid
flowchart LR
    var["両側に上下限のある変数<br/>z ≤ u"] --> choice{"lp.ipm.upper_bounds"}
    choice -- rows --> rows["行 z + w = u と列 w を足す<br/>m が増える"]
    choice -- implicit --> diag["w と双対 t を持ち<br/>D の対角に入れる"]
    rows --> normal["正規方程式 M D Mᵀ Δy = r"]
    diag --> normal
```

この図の読み方:どちらも同じ形の正規方程式を解きますが、`implicit` は行を足さないので、行列が小さくなります。

<!-- wingopt:param lp.ipm.upper_bounds -->

| `lp.ipm.upper_bounds` | 段 | 両側に上下限のある変数の上限 $z_j \le u_j$ |
| --- | --- | --- |
| `rows` | ベース | 上限の行 $z_j + w_j = u_j$ と列 $w_j \ge 0$ を足す(行の数 $m$ が変数の数だけ増える) |
| `implicit` | 発展形(`auto` の既定) | 行を足さず、上限までの余裕 $w_j$ とその双対 $t_j$ を正規方程式の対角の項に入れる |

アフィンスケーリング法は主問題だけを扱うので、常に `rows` です。

**考え方**:上限のある列の集合を $U$ と書きます。KKT 条件は、双対の式に $-t$ が入り、上限の相補性が加わります。

$$
M z = b,\quad z_U + w = u,\quad M^\top y + s - t = c,\quad z_j s_j = 0,\quad w_k t_k = 0,\quad (z, s, w, t) \ge 0
$$

Newton 方程式は、パス追跡法の 3 本に、$\Delta z_U + \Delta w = r_u$($r_u = u - z_U - w$)と $T \Delta w + W \Delta t = r_{cu}$ が加わります($r_d = c - M^\top y - s + t$)。$\Delta s = Z^{-1}(r_c - S \Delta z)$、$\Delta w = r_u - \Delta z_U$、$\Delta t = W^{-1}(r_{cu} - T \Delta w)$ を双対の式に代入すると、

$$
\Delta z = D\,(M^\top \Delta y + g),\qquad D_{jj} = \Bigl(\frac{s_j}{z_j} + \frac{t_j}{w_j}\Bigr)^{-1},\qquad
g_j = \frac{(r_c)_j}{z_j} - (r_d)_j - \frac{(r_{cu})_j - t_j (r_u)_j}{w_j}
$$

($U$ の外の列は $t_j / w_j$ と上限の項が無く、$D_{jj} = z_j / s_j$)。これを $M \Delta z = r_p$ に入れると、行の数が元のままの正規方程式になります。

$$
(M D M^\top)\,\Delta y = r_p - M D g
$$

**`rows` と同じ反復になる**:`rows` の形の Newton 方程式から、上限の行と列 $w$ を消去すると、ちょうど上の式になります(上限の行の双対を $-t$ と読む)。数式としては同じ方向を、小さい正規方程式で求めています。初期点 `ones` も、`rows` の $s_w = 1$ と `implicit` の $t = 1$ が一致するので、同じ反復をたどります(効果テストで反復回数の一致を確かめている)。Mehrotra の初期点は最小二乗解を求める行列が違うので、反復が変わることがあります。

歩幅は、主を $(z, w)$、双対を $(s, t)$ について境界までの距離で決め、停止条件には $\lVert r_u \rVert_\infty / (1 + \lVert u \rVert_\infty) \le \varepsilon$ と、双対の目的 $b^\top y - u^\top t$ でのギャップを使います。相補性の平均は $\mu = (z^\top s + w^\top t) / (n' + \lvert U \rvert)$ です。

**効果**:配合問題(原料の割合に上限がある。Mehrotra 法・疎な正規方程式の既定、リリースビルド、seed 0)。

| 大きさ | 行 $m$(`rows` / `implicit`) | `rows` | `implicit` | 参考:ベンチの HiGHS の内点法 |
| --- | --- | --- | --- | --- |
| 1000×200 | 1,401 / 401 | 1.68 s / 17 回 | **0.73 s / 16 回** | 0.30 s |
| 2000×400 | 2,801 / 801 | 11.5 s / 19 回 | **5.5 s / 20 回** | 1.4 s |
| 3000×600 | 4,201 / 1,201 | 39.7 s / 20 回 | **19.5 s / 21 回** | 3.6 s |

(反復回数が 1 回ずれるのは、Mehrotra の初期点が `rows` と `implicit` で違うため。)生産計画と輸送問題は両側に上下限のある変数が無いので、変わりません。

## 実装との対応

| 手順 | ファイル |
| --- | --- |
| 上限を行で足すか、列の上限として持つか | `ipm/form.rs`(`UpperBounds`) |
| 残差・停止・Newton 方向・歩幅(上限の項) | `ipm/primal_dual.rs` |
| 初期点($w$・$t$ を含む) | `ipm/start.rs` |
| Mehrotra 法・パス追跡法の相補性の目標 | `ipm/mehrotra.rs`・`ipm/path.rs` |
