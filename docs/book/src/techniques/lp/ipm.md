# LP:内点法

内点法は、単体法のように多面体の頂点を渡り歩くのではなく、**実行可能領域の内側を通って最適解へ近づく**アルゴリズムです。境界(変数 = 0)に触れないよう、境界に近い変数ほど動きを小さくする「尺度変換」や「対数障壁」を使います。反復回数は問題の大きさにあまり依存せず(数十回程度)、大きな問題で強みがあります。`wingopt.lp` では `lp.algorithm = ipm` で選び、方式を `lp.ipm.method` で切り替えます。

<!-- wingopt:param lp.ipm.method -->

| 方式 | 段 | 考え方 | 解くもの |
| --- | --- | --- | --- |
| `affine_scaling` | ベース | 主問題だけ。変数を現在の値で割って尺度をそろえ、その空間で最急降下 | 主問題 |
| `path_following` | 発展形 | 主・双対を同時に動かし、相補性を一斉に小さくする「中心パス」に沿う | 主問題と双対問題 |
| `mehrotra` | 発展形(`auto` の既定) | パス追跡法の中心化の強さ $\sigma$ を毎反復自動で決め、2 次の補正項を足す | 主問題と双対問題 |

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

- **最適:** 尺度変換した方向の長さ $\lVert X r \rVert_1 \le \varepsilon (1 + \lvert c^\top z \rvert)$ で、**かつ**等式のずれ $\lVert b - M z \rVert_\infty \le \varepsilon (1 + \lVert b \rVert_\infty)$。極限では $z_j r_j \to 0$(相補性)になる。方向が十分小さくてもずれが残るうちは、下の補正を続ける(5 回まで。`AFFINE_UNBALANCED_LIMIT`)。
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

1 回の補正では、ずれが残ることがあります。理由は 2 つです。

- 内点に留まるため $\beta < 1$ のとき、補正の後のずれは $(1 - \beta) r_p$ になる。
- 収束の近くでは $M X^2 M^\top$ の条件が悪く、丸めの誤差で $M\delta = r_p$ が成り立たない。

そこで、補正の後にずれ $r_p$ を測り直し、許容を超えていれば同じ分解で補正を繰り返します(反復改良。3 回まで、`AFFINE_CORRECTION_ROUNDS`)。

**退化した問題での限界**:最適解で値が 0 の基底変数がある(退化した)問題では、行の変数がそろって 0 に近づきます。すると分解のその向きが捨てられ(`CHOLESKY_TINY_PIVOT`)、補正では直せないずれが $10^{-7}$ 程度残ります。データが整数の輸送問題がその例です。補正を続けても残れば止め、最適と申告してよいかは [LP:アルゴリズムの選び方と比べ方](algorithms.md) の「最適と申告する条件」で決めます。主双対法(パス追跡法・Mehrotra 法)では、このずれは残りません。

| 輸送問題(データは整数、seed 0〜2) | 以前 | 今 |
| --- | --- | --- |
| ステータス | 9 問とも `optimal` | `optimal` が 8 問、`optimal_inexact` が 1 問 |
| `optimal` の解の違反の最大 | $1.5 \times 10^{-3}$(9 回中 6 回が検証に失敗) | $4.1 \times 10^{-7}$(全て検証を通る) |
| `optimal_inexact` の解の違反 | — | $9.7 \times 10^{-7}$(相対 $1.2 \times 10^{-8}$) |

(大きさ 50×50・100×100・200×200 で seed 0〜2、リリースビルド。wingopt-bench の LP-3)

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
M\, \Delta z = r_p,\qquad M^\top \Delta y + \Delta s = r_d,\qquad S\, \Delta z + Z\, \Delta s = r_c
$$

3 つ目の式から $\Delta z = S^{-1}(r_c - Z \Delta s)$、2 つ目の式から $\Delta s = r_d - M^\top \Delta y$。これを 1 つ目の式に代入し、$D = Z S^{-1}$ と置くと、**正規方程式**が得られます。

$$
(M D M^\top)\,\Delta y = r_p + M\,(D r_d - S^{-1} r_c)
$$

$\Delta y$ を Cholesky 分解で求め、$\Delta s$, $\Delta z$ を順に戻します(`ipm/primal_dual.rs`)。$r_c$ の選び方だけが方式ごとに違い、パス追跡法は $r_c = \sigma \mu e - Z S e$($\sigma$ 固定、`ipm/path.rs`)です。

### 歩幅と停止

主と双対で別々に、境界までの距離の $\eta = 0.99$ 倍(ただし 1 まで)進みます(`PATH_STEP_FRACTION`)。

$$
\alpha_p = \min\bigl(1,\ \eta \max\{\alpha : z + \alpha \Delta z \ge 0\}\bigr),\qquad
\alpha_d = \min\bigl(1,\ \eta \max\{\alpha : s + \alpha \Delta s \ge 0\}\bigr)
$$

$z \leftarrow z + \alpha_p \Delta z$、$(y, s) \leftarrow (y, s) + \alpha_d (\Delta y, \Delta s)$ と更新します。初期点はベースでは $z = e$, $s = e$, $y = 0$ で、等式を満たしていなくてかまいません(残差 $r_p$, $r_d$ は反復とともに縮む。より良い初期点は後の「初期点」の節)。停止条件は次の 3 つです。

$$
\frac{\lVert r_p \rVert_\infty}{1 + \lVert b \rVert_\infty} \le \varepsilon,\qquad
\frac{\lVert r_d \rVert_\infty}{1 + \lVert c \rVert_\infty} \le \varepsilon,\qquad
\frac{\lvert c^\top z - b^\top y \rvert}{1 + \lvert c^\top z \rvert} \le \varepsilon
\qquad (\varepsilon = 10^{-9})
$$

$\sigma$ は 0.1 に固定しています(`PATH_CENTERING`)。理論的な多項式時間の保証(近傍に留まることを確かめる short-step 法の $O(\sqrt{n'} \log(1/\varepsilon))$ 反復)は、近傍の検査を省いたこの単純な形には当てはまりません。ただし実用上は数十回で収束します。

### 実行不能・非有界

この形(と次の Mehrotra 法)は実行不能・非有界を判定しません。そのような問題では反復が発散するか(値が $10^{12}$ を超える)、反復の上限に達して止まり、`error` か `not_found` を返します。判定できるようにするのが、今後の同次自己双対法です。

## Mehrotra の予測子・修正子法(発展形)

### 考え方

パス追跡法には 2 つの弱点があります。

1. $\sigma$ が固定:最適解へまっすぐ進める局面でも中心へ引き戻し($\sigma$ が大きすぎ)、境界に近づきすぎた局面では中心化が足りない($\sigma$ が小さすぎ)。
2. Newton 方向は 1 次近似:相補性の式 $Z S e$ は $(z, s)$ について 2 次なので、1 次の方向では目標 $\sigma \mu e$ に届かない。

Mehrotra 法は、**1 回の分解を 2 回使って**この 2 つを補います。まず中心化なしの方向(予測子)で「どこまで進めるか」を測り、その結果で $\sigma$ を決め、2 次の項を見込んだ方向(修正子)で進みます。

### 2 次の補正項の導出

1 反復で目標の相補性にちょうど届く方向は、次を満たします。

$$
(Z + \Delta Z)(S + \Delta S) e = \sigma \mu e
\iff
S \Delta z + Z \Delta s = \sigma \mu e - Z S e - \Delta Z \Delta S e
$$

Newton 法(パス追跡法)は右辺の 2 次の項 $\Delta Z \Delta S e$ を捨てています。Mehrotra 法は、この項を予測子の方向で見積もります。

### 予測子(アフィン方向)

$\sigma = 0$($r_c^{\mathrm{aff}} = -Z S e$)で Newton 方程式を解き、方向 $(\Delta z^{\mathrm{aff}}, \Delta y^{\mathrm{aff}}, \Delta s^{\mathrm{aff}})$ を得ます。境界まで進んだ場合の歩幅と、そこでの相補性の平均を計算します。

$$
\alpha_p^{\mathrm{aff}} = \min\bigl(1,\ \max\{\alpha : z + \alpha \Delta z^{\mathrm{aff}} \ge 0\}\bigr),\qquad
\alpha_d^{\mathrm{aff}} = \min\bigl(1,\ \max\{\alpha : s + \alpha \Delta s^{\mathrm{aff}} \ge 0\}\bigr)
$$

$$
\mu_{\mathrm{aff}} = \frac{(z + \alpha_p^{\mathrm{aff}} \Delta z^{\mathrm{aff}})^\top (s + \alpha_d^{\mathrm{aff}} \Delta s^{\mathrm{aff}})}{n'}
$$

### 中心化の係数の決め方

$$
\sigma = \left( \frac{\mu_{\mathrm{aff}}}{\mu} \right)^{3}
$$

予測子で相補性を大きく減らせる($\mu_{\mathrm{aff}} \ll \mu$)ときは $\sigma \approx 0$ でまっすぐ最適解へ、ほとんど減らせない($\mu_{\mathrm{aff}} \approx \mu$、境界に阻まれている)ときは $\sigma \approx 1$ で中心へ戻ります。3 乗は経験的に選ばれた値です。

### 修正子

予測子の方向で 2 次の項を見積もり、目標を次のように置いて、**同じ分解** $M D M^\top = L L^\top$ でもう一度解きます。

$$
r_c = \sigma \mu e - Z S e - \Delta Z^{\mathrm{aff}} \Delta S^{\mathrm{aff}} e
$$

$r_p$, $r_d$ は予測子と同じです。得た方向で、パス追跡法と同じ歩幅($\eta = 0.99$)と停止条件で更新します。分解が 1 回、前進・後退代入が 2 回なので、1 反復の仕事はパス追跡法とほぼ同じで、反復回数が減ります。

### 注意

この形には、収束の理論的な保証がありません($\sigma$ と補正項はどちらも経験則)。実用の実装では、修正子の歩幅が極端に小さいときに補正を弱めるなどの安全策を足します。ここでは最も単純な形のまま実装し、`path_following` と比べられるようにしています。

## 初期点(主双対法の工夫)

<!-- wingopt:param lp.ipm.starting_point -->

主双対法(パス追跡法・Mehrotra 法)は任意の内点から始められますが、初期点が最適解や中心パスから遠いと、残差を縮めるだけで多くの反復を使います。

| `lp.ipm.starting_point` | 段 | 初期点 |
| --- | --- | --- |
| `ones` | ベース | $z = e$、$y = 0$、$s = e$ |
| `mehrotra` | 発展形(`auto` の既定) | 最小ノルムの解を正の側へずらした点(下記) |

**Mehrotra の初期点**:まず、等式を満たす点のうちノルムが最小のもの(主)と、双対の残差が最小二乗で最小のもの(双対)を求めます。

$$
\tilde z = \arg\min_z \{\, \lVert z \rVert_2 : M z = b \,\} = M^\top (M M^\top)^{-1} b,\qquad
y = (M M^\top)^{-1} M c,\qquad \tilde s = c - M^\top y
$$

$\tilde z$, $\tilde s$ は負の成分を持ちうるので、全成分を同じだけずらして正にします。

$$
\hat z = \tilde z + \delta_z e,\quad \delta_z = \max\!\left(-\tfrac{3}{2} \min_j \tilde z_j,\ 0\right),\qquad
\hat s = \tilde s + \delta_s e,\quad \delta_s = \max\!\left(-\tfrac{3}{2} \min_j \tilde s_j,\ 0\right)
$$

最後に、相補性 $\hat z_j \hat s_j$ が極端に小さい成分を作らないよう、もう一度ずらします。

$$
z^{0} = \hat z + \frac{\hat z^\top \hat s}{2 \sum_j \hat s_j} e,\qquad
s^{0} = \hat s + \frac{\hat z^\top \hat s}{2 \sum_j \hat z_j} e
$$

$M M^\top$ の分解は 1 回だけで、主と双対の両方に使います。$\hat z^\top \hat s = 0$ などで点が作れないときは `ones` の点を使います。アフィンスケーリング法は実行可能な内点から始める(第 1 段階が作る)ので、この設定は効きません。`just lp-compare` の例題では、Mehrotra 法の反復回数がほぼ半分になりました(40×60 の合計で 137 → 79 回、時間は 846 → 510 ms)。

## 正規方程式の解き方

どの方式も、各反復で $N = M D M^\top$ を作り、密な Cholesky 分解で解きます。作り方と工夫(下三角だけ・エンベロープ)は [LP:正規方程式の解き方](normal-equations.md) にあります。

## ベースと発展形の比較

| 観点 | アフィンスケーリング法 | パス追跡法 | Mehrotra 法 |
| --- | --- | --- | --- |
| 動かす変数 | 主だけ | 主と双対 | 主と双対 |
| 始点 | 実行可能な内点(第 1 段階が要る) | 任意の内点(実行不能でよい) | 任意の内点(実行不能でよい) |
| 1 反復の主な仕事 | $M X^2 M^\top$ の分解 1 回 | $M Z S^{-1} M^\top$ の分解 1 回、解く 1 回 | 同じ分解 1 回、解く 2 回 |
| 中心化の係数 $\sigma$ | — | 0.1 で固定 | $(\mu_{\mathrm{aff}}/\mu)^3$ |
| 反復回数(`just lp-compare` の例、初期点 `ones`) | 30 回前後 | 15〜18 回 | 14〜31 回(初期点 `mehrotra` で 8〜15 回) |
| 実行不能・非有界 | 判定できる(第 1 段階・方向の符号) | 判定しない | 判定しない |

`just lp-compare` で、同じ問題を全方式で解いた結果を表で比べられます([LP:アルゴリズムの選び方と比べ方](algorithms.md))。

## 今後の段(選べる形で追加する予定)

| 方式 | 足すもの |
| --- | --- |
| 同次自己双対法 | 問題を同次化して、最適・実行不能・非有界をすべて判定できるようにする |
| クロスオーバー | 内点法の解から最適な頂点(基底解)へ移る |

## 実装との対応

| 手順 | ファイル | 定数(`tolerance.rs`) |
| --- | --- | --- |
| 内点法の形への変換・戻し | `ipm/form.rs` | — |
| アフィンスケーリング法 | `ipm/affine.rs` | `AFFINE_STEP_FRACTION` = 0.9、`AFFINE_CORRECTION_ROUNDS` = 3、`AFFINE_UNBALANCED_LIMIT` = 5 |
| 主双対法の共通部品(残差・停止・Newton 方向・歩幅) | `ipm/primal_dual.rs` | `PATH_STEP_FRACTION` = 0.99 |
| パス追跡法 | `ipm/path.rs` | `PATH_CENTERING` = 0.1 |
| Mehrotra 法 | `ipm/mehrotra.rs` | 予測子の歩幅の割合 1(境界まで) |
| 初期点 | `ipm/start.rs` | ずらす割合 1.5 |
| Cholesky 分解 | `ipm/cholesky.rs` | `CHOLESKY_TINY_PIVOT` = 1e-30 |
| 収束・発散・上限 | 全方式 | `IPM_TOLERANCE` = 1e-9、`IPM_DIVERGENCE` = 1e12、`IPM_ITERATION_CAP` = 5000 |
| 最適と申告する前の検査 | `run.rs`(単体法も同じ) | `OPTIMAL_FEASIBILITY` = 5e-7、`INEXACT_FEASIBILITY` = 1e-6(相対) |
