# LP:内点法

内点法は、単体法のように多面体の頂点を渡り歩くのではなく、**実行可能領域の内側を通って最適解へ近づく**アルゴリズムです。境界(変数 = 0)に触れないよう、境界に近い変数ほど動きを小さくする「尺度変換」や「対数障壁」を使います。反復回数は問題の大きさにあまり依存せず(数十回程度)、大きな問題で強みがあります。`wingopt.lp` では `lp.algorithm = ipm` で選び、方式を `lp.ipm.method` で切り替えます。

<!-- wingopt:param lp.ipm.method -->

| 方式 | 段 | 考え方 | 解くもの |
| --- | --- | --- | --- |
| `affine_scaling` | ベース | 主問題だけ。変数を現在の値で割って尺度をそろえ、その空間で最急降下 | 主問題 |
| `path_following` | 発展形 | 主・双対を同時に動かし、相補性を一斉に小さくする「中心パス」に沿う | 主問題と双対問題 |

## 記号と問題の形

内点法は、すべての変数が非負で、制約が等式だけの形を扱います。

$$
\text{(P)}\quad \min_{z}\ c^\top z \quad \text{s.t.}\quad M z = b,\quad z \ge 0
\qquad\qquad
\text{(D)}\quad \max_{y,\,s}\ b^\top y \quad \text{s.t.}\quad M^\top y + s = c,\quad s \ge 0
$$

| 記号 | 意味 |
| --- | --- |
| $M \in \mathbb{R}^{m' \times n'}$, $b$, $c$ | 内点法の形の係数行列・右辺・費用 |
| $z$ | 主変数、$y$:双対変数、$s$:双対スラック(被約費用) |
| $Z = \mathrm{diag}(z)$, $S = \mathrm{diag}(s)$, $e = (1, \dots, 1)$ | 対角行列と全 1 ベクトル |
| $\mu = z^\top s / n'$ | 相補性の平均(双対ギャップの目安) |

### 単体法の標準形からの変換

単体法の標準形(全変数 $v$ に上下限 $[l, u]$、$A x - s = 0$)の各変数を、非負の変数に置き換えます(`ipm/form.rs`)。

| 上下限 | 置き換え | 追加するもの |
| --- | --- | --- |
| $l = u$ | 定数 $v = l$ | 右辺へ移す |
| $l$ だけ有限 | $v = l + z$ | — |
| $u$ だけ有限 | $v = u - z$ | — |
| 両側が有限 | $v = l + z$ | 上限の行 $z + w = u - l$($w \ge 0$) |
| どちらも無限 | $v = z^+ - z^-$ | — |

定数の部分は右辺に移します:$a_j$ を $v_j$ の列とすると、$v_j = l + z$ なら $b \leftarrow b - a_j l$ です。

### 最適性条件(KKT 条件)

(P) と (D) の解 $(z, y, s)$ が最適であることは、次と同値です。

$$
M z = b,\qquad M^\top y + s = c,\qquad z_j s_j = 0\ (j = 1, \dots, n'),\qquad z \ge 0,\ s \ge 0
$$

3 つ目が**相補性**で、双対ギャップ $c^\top z - b^\top y = z^\top s$ が 0 になることと同じです。内点法は、$z > 0$, $s > 0$ を保ったまま、この 3 本を満たす点に近づきます。

## アフィンスケーリング法(ベース)

### 考え方

内点 $z > 0$ で、$X = \mathrm{diag}(z)$ により変数を $z = X \tilde z$ と尺度変換すると、現在の点は $\tilde z = e$(全成分が境界から距離 1)になります。この空間では、どの向きにも同じだけ余裕があるので、費用の最急降下方向へ素直に進めます。ただし等式 $M z = b$ を保つため、方向は $M X \tilde d = 0$ の部分空間へ射影します。

### 方向の導出

変換後の費用は $(Xc)^\top \tilde z$、制約は $(MX)\tilde z = b$ です。最急降下方向 $-Xc$ を $\{\tilde d : MX \tilde d = 0\}$ へ直交射影すると、

$$
\tilde d = -\bigl(I - X M^\top (M X^2 M^\top)^{-1} M X\bigr) X c
$$

元の空間へ戻すと $\Delta z = X \tilde d$ で、次の式になります。

$$
w = (M X^2 M^\top)^{-1} M X^2 c,\qquad r = c - M^\top w,\qquad \Delta z = -X^2 r
$$

$w$ は双対変数 $y$ の推定、$r$ は双対スラック $s$ の推定です。この方向は次の性質を持ちます。

- $M \Delta z = -M X^2 c + (M X^2 M^\top) w = 0$:等式を崩さない。
- $c^\top \Delta z = -\lVert X r \rVert_2^2 \le 0$:目的値を悪くしない。

### 歩幅・停止・判定

境界に達する最大の歩幅 $\alpha_{\max} = \min_{j:\, \Delta z_j < 0} z_j / (-\Delta z_j)$ に、定数 $\gamma = 0.9$ を掛けて進みます(`AFFINE_STEP_FRACTION`)。

$$
z \leftarrow z + \gamma\,\alpha_{\max}\,\Delta z
$$

- **最適:** 尺度変換した方向の長さ $\lVert X r \rVert_1 \le \varepsilon (1 + \lvert c^\top z \rvert)$。極限では $z_j r_j \to 0$(相補性)になる。
- **非有界:** $\Delta z \ge 0$ かつ $\Delta z \ne 0$ なら、$z + t\Delta z$ はすべての $t \ge 0$ で実行可能で、目的値は $-\lVert Xr\rVert^2 t$ だけ下がり続ける。

### 第 1 段階(実行可能な内点を作る)

アフィンスケーリング法は実行可能な内点から始める必要があります。$z^0 = e$ とし、その残差 $\rho = b - M e$ を列に持つ人工変数 $a$ を足した問題を、$a$ を目的として解きます。

$$
\min\ a \quad \text{s.t.}\quad M z + \rho\, a = b,\quad z \ge 0,\ a \ge 0 \qquad (z = e,\ a = 1\ \text{が内点})
$$

$a$ が許容誤差まで 0 に近づけば、$z$ は元の問題の(ほぼ)実行可能な内点です。$a$ を 0 にできないまま収束すれば実行不能です。

### 丸め誤差の補正

終盤に $z$ の一部が 0 に近づくと $M X^2 M^\top$ の条件が悪くなり、丸め誤差で $M z = b$ が少しずつ崩れます。ずれ $r_p = b - M z$ が許容誤差を超えたときだけ、同じ分解を使って次の補正を加えます。

$$
\delta = X^2 M^\top (M X^2 M^\top)^{-1} r_p \quad\Longrightarrow\quad M \delta = r_p
$$

$\delta$ は、尺度変換した空間でずれを最短で戻す向きです。内点に留まる範囲で $z \leftarrow z + \beta \delta$($\beta \le 1$)とします。

## 主双対パス追跡法(発展形)

### 考え方:中心パス

相補性 $z_j s_j = 0$ を一気に満たそうとすると境界に張り付いてしまいます。そこで、すべての $j$ で $z_j s_j = \mu$ とした緩い条件を考えます。

$$
M z = b,\qquad M^\top y + s = c,\qquad Z S e = \mu e,\qquad z > 0,\ s > 0
$$

$\mu > 0$ ごとにこの解はただ 1 つで、その軌跡を**中心パス**と呼びます。これは対数障壁問題 $\min\ c^\top z - \mu \sum_j \ln z_j$ s.t. $Mz = b$ の最適性条件と同じです。$\mu \to 0$ で中心パスは最適解に収束します。パス追跡法は、$\mu$ を少しずつ小さくしながら中心パスの近くを追いかけます。

### Newton 方向の導出

現在の点 $(z, y, s)$ の残差と、目標の相補性 $\sigma \mu$($0 < \sigma < 1$ は中心化の係数)を次のように置きます。

$$
r_p = b - M z,\qquad r_d = c - M^\top y - s,\qquad r_c = \sigma \mu e - Z S e
$$

上の方程式系を 1 次近似すると、Newton 方程式になります。

$$
\begin{pmatrix} M & 0 & 0 \\ 0 & M^\top & I \\ S & 0 & Z \end{pmatrix}
\begin{pmatrix} \Delta z \\ \Delta y \\ \Delta s \end{pmatrix}
=
\begin{pmatrix} r_p \\ r_d \\ r_c \end{pmatrix}
$$

3 行目から $\Delta z = S^{-1}(r_c - Z \Delta s)$、2 行目から $\Delta s = r_d - M^\top \Delta y$。これを 1 行目に代入し、$D = Z S^{-1}$ と置くと、**正規方程式**が得られます。

$$
(M D M^\top)\,\Delta y = r_p + M\,(D r_d - S^{-1} r_c)
$$

$\Delta y$ を Cholesky 分解で求め、$\Delta s$, $\Delta z$ を順に戻します(`ipm/path.rs`)。

### 歩幅と停止

主と双対で別々に、境界までの距離の $\eta = 0.99$ 倍(ただし 1 まで)進みます(`PATH_STEP_FRACTION`)。

$$
\alpha_p = \min\bigl(1,\ \eta \max\{\alpha : z + \alpha \Delta z \ge 0\}\bigr),\qquad
\alpha_d = \min\bigl(1,\ \eta \max\{\alpha : s + \alpha \Delta s \ge 0\}\bigr)
$$

$z \leftarrow z + \alpha_p \Delta z$、$(y, s) \leftarrow (y, s) + \alpha_d (\Delta y, \Delta s)$ と更新します。初期点は $z = e$, $s = e$, $y = 0$ で、等式を満たしていなくてかまいません(残差 $r_p$, $r_d$ は反復とともに縮む)。停止条件は次の 3 つです。

$$
\frac{\lVert r_p \rVert_\infty}{1 + \lVert b \rVert_\infty} \le \varepsilon,\qquad
\frac{\lVert r_d \rVert_\infty}{1 + \lVert c \rVert_\infty} \le \varepsilon,\qquad
\frac{\lvert c^\top z - b^\top y \rvert}{1 + \lvert c^\top z \rvert} \le \varepsilon
\qquad (\varepsilon = 10^{-9})
$$

$\sigma$ は 0.1 に固定しています(`PATH_CENTERING`)。理論的な多項式時間の保証(近傍に留まることを確かめる short-step 法の $O(\sqrt{n'} \log(1/\varepsilon))$ 反復)は、近傍の検査を省いたこの単純な形には当てはまりません。ただし実用上は数十回で収束します。

### 実行不能・非有界

この形は実行不能・非有界を判定しません。そのような問題では反復が発散するか(値が $10^{12}$ を超える)、反復の上限に達して止まり、`error` か `not_found` を返します。判定できるようにするのが、今後の同次自己双対法です。

## 正規方程式の解き方

どちらの方式も、各反復で $N = M D M^\top$($D$ は $X^2$ または $Z S^{-1}$)を作り、密な Cholesky 分解 $N = L L^\top$ で解きます(`ipm/cholesky.rs`)。終盤には $D$ の成分が極端(0 や ∞ に近い)になり、$N$ がほぼ特異になります。分解中の対角が $10^{-30}$ 以下になったら $10^{64}$ に置き換えて、その向きの成分をほぼ 0 にします(`CHOLESKY_TINY_PIVOT`)。

## ベースと発展形の比較

| 観点 | アフィンスケーリング法 | パス追跡法 |
| --- | --- | --- |
| 動かす変数 | 主だけ | 主と双対 |
| 始点 | 実行可能な内点(第 1 段階が要る) | 任意の内点(実行不能でよい) |
| 1 反復の主な仕事 | $M X^2 M^\top$ の分解 1 回 | $M Z S^{-1} M^\top$ の分解 1 回 |
| 反復回数(`just lp-compare` の例) | 30 回前後 | 15 回前後 |
| 実行不能・非有界 | 判定できる(第 1 段階・方向の符号) | 判定しない |

`just lp-compare` で、同じ問題を全方式で解いた結果を表で比べられます([LP:アルゴリズムの選び方と比べ方](algorithms.md))。

## 今後の段(選べる形で追加する予定)

| 方式 | 足すもの |
| --- | --- |
| Mehrotra の予測子・修正子法 | 予測の向き($\sigma = 0$)で $\sigma$ を自動で決め、2 次の補正項 $\Delta Z \Delta S e$ を加える |
| 同次自己双対法 | 問題を同次化して、最適・実行不能・非有界をすべて判定できるようにする |
| 疎な Cholesky 分解 | 正規方程式を疎なまま分解する(将来の `solver/linalg`) |
| クロスオーバー | 内点法の解から最適な頂点(基底解)へ移る |

## 実装との対応

| 手順 | ファイル | 定数(`tolerance.rs`) |
| --- | --- | --- |
| 内点法の形への変換・戻し | `ipm/form.rs` | — |
| アフィンスケーリング法 | `ipm/affine.rs` | `AFFINE_STEP_FRACTION` = 0.9 |
| パス追跡法 | `ipm/path.rs` | `PATH_STEP_FRACTION` = 0.99、`PATH_CENTERING` = 0.1 |
| Cholesky 分解 | `ipm/cholesky.rs` | `CHOLESKY_TINY_PIVOT` = 1e-30 |
| 収束・発散・上限 | 両方式 | `IPM_TOLERANCE` = 1e-9、`IPM_DIVERGENCE` = 1e12、`IPM_ITERATION_CAP` = 5000 |
