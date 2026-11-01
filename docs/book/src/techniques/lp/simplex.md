# LP:単体法

単体法は、実行可能領域(多面体)の**頂点から頂点へ、目的値を悪くしない辺に沿って移る**アルゴリズムです。LP の最適解は(存在すれば)必ずどこかの頂点にあり、頂点は「基底」という変数の組で表せるので、基底を 1 つずつ入れ替えれば最適な頂点にたどり着きます。`wingopt.lp` の単体法(`lp.algorithm = simplex`)は、上下限付き変数の改訂単体法を、工夫を入れない最も単純な形(ベース)から実装し、工夫を選べる形で足しています。

## 記号

| 記号 | 意味 |
| --- | --- |
| $n$, $m$ | 構造変数の数、(有効な)行の数 |
| $x \in \mathbb{R}^n$, $s \in \mathbb{R}^m$ | 構造変数と、各行のスラック |
| $A \in \mathbb{R}^{m \times n}$, $c \in \mathbb{R}^n$ | 制約の係数行列と費用(最小化の向き) |
| $l$, $u$ | 全変数(構造変数とスラック)の下限・上限($\pm\infty$ を許す) |
| $\bar A = [A \;\; -I]$, $\bar x = (x, s)$ | スラックを含めた係数行列と全変数 |
| $\mathcal{B}$, $\mathcal{N}$ | 基底変数・非基底変数の添字の集合($\lvert\mathcal{B}\rvert = m$) |
| $B$, $N$ | $\bar A$ の基底変数・非基底変数の列からなる行列 |
| $a_j$ | $\bar A$ の第 $j$ 列 |

## 問題の形(標準形)

IR の LP は、行ごとの範囲制約と変数の上下限を持ちます。

$$
\min_{x}\ c^\top x \quad \text{s.t.}\quad l^{\mathrm{row}} \le A x \le u^{\mathrm{row}},\qquad l^{x} \le x \le u^{x}
$$

各行にスラック $s_i = a_i^\top x$ を足すと、範囲制約はスラックの上下限になり、制約は等式だけになります。

$$
\min_{\bar x}\ c^\top x \quad \text{s.t.}\quad \bar A \bar x = A x - s = 0,\qquad l \le \bar x \le u
$$

最大化は費用の符号を反転して最小化として解きます(`standard_form.rs`)。無効グループの行と、上下限が両方 $\pm\infty$ の行は使いません。

## 基底解

$\bar A$ は $-I$ を含むので行の階数は $m$ です。$m$ 本の列を選んで正則な $B$ を作り、残りの非基底変数をどちらかの上下限に固定すると(自由変数は 0)、等式から基底変数の値が一意に決まります。

$$
B \bar x_{\mathcal{B}} + N \bar x_{\mathcal{N}} = 0 \quad\Longrightarrow\quad \bar x_{\mathcal{B}} = -B^{-1} N \bar x_{\mathcal{N}}
$$

これを**基底解**といい、基底変数も上下限を満たせば**実行可能基底解**(多面体の頂点)です。初期基底はスラック全部で、$B = -I$、$B^{-1} = -I$ です。

## 1 反復:どの向きに、どれだけ進むか

### 単体乗数と被約費用

非基底変数 $\bar x_q$ を向き $\mathrm{dir} \in \{+1, -1\}$ に $t \ge 0$ だけ動かすと、等式を保つために基底変数は次のように動きます。

$$
\bar x_{\mathcal{B}}(t) = \bar x_{\mathcal{B}} - t \cdot \mathrm{dir} \cdot \alpha,\qquad \alpha = B^{-1} a_q
$$

このときの目的値の変化は、**単体乗数** $y$($B^\top y = c_{\mathcal{B}}$)を使って次のように書けます。

$$
\frac{d}{dt} c^\top \bar x(t) = \mathrm{dir}\,\bigl(c_q - c_{\mathcal{B}}^\top B^{-1} a_q\bigr) = \mathrm{dir}\cdot d_q,\qquad d_q = c_q - y^\top a_q
$$

$d_q$ を**被約費用**と呼びます。下限にある変数は $d_q < 0$ なら増やすと、上限にある変数は $d_q > 0$ なら減らすと、目的値が下がります。

### 最適性条件

**定理(最適性).** 実行可能基底解で、すべての非基底変数 $j$ について次が成り立てば、その解は最適です。

$$
\bar x_j = l_j \Rightarrow d_j \ge 0,\qquad \bar x_j = u_j \Rightarrow d_j \le 0,\qquad \bar x_j\ \text{自由} \Rightarrow d_j = 0
$$

*証明の概略.* 任意の実行可能解 $\bar x'$ について、$\bar A(\bar x' - \bar x) = 0$ から $c^\top(\bar x' - \bar x) = \sum_{j \in \mathcal{N}} d_j(\bar x'_j - \bar x_j)$ が成り立ちます。上の符号条件と $l \le \bar x' \le u$ から、右辺の各項は 0 以上です。$\square$

この条件は、$y$ と $d$ を双対変数とみたときの LP 双対の実行可能性と相補性そのものです。

### 比の検定(どこまで進めるか)

$t$ を大きくすると、いずれかの基底変数が上下限にぶつかるか、入る変数自身が反対側の上下限に着きます。その最小の $t$ が歩幅です。

$$
t^{\ast} = \min\Bigl\{\, u_q - l_q,\ \min_{i:\ \mathrm{dir}\,\alpha_i > 0} \frac{\bar x_{B_i} - l_{B_i}}{\mathrm{dir}\,\alpha_i},\ \min_{i:\ \mathrm{dir}\,\alpha_i < 0} \frac{u_{B_i} - \bar x_{B_i}}{-\mathrm{dir}\,\alpha_i} \,\Bigr\}
$$

- 最小が $u_q - l_q$ なら、入る変数を反対側の上下限へ移すだけで、基底は変わりません(上下限の入れ替え)。
- 最小が基底変数 $B_r$ なら、$B_r$ が基底から出て、$\bar x_q$ が入ります(**枢軸**)。
- 候補が 1 つも無ければ $t \to \infty$ で目的値がいくらでも下がるので、**非有界**です。

### 基底逆行列の更新

$B$ の第 $r$ 列を $a_q$ に置き換えた新しい基底 $B'$ の逆行列は、行演算 1 回で求まります(積形式)。

$$
(B')^{-1} = E\,B^{-1},\qquad E = I - \frac{(\alpha - e_r)\, e_r^\top}{\alpha_r}
$$

つまり、$B^{-1}$ の第 $r$ 行を $\alpha_r$ で割り、他の各行 $i$ からその $\alpha_i$ 倍を引きます(`simplex/basis.rs` の `replace`)。

## 第 1 段階:実行可能な頂点を探す

初期基底(スラック全部)では、スラックが行の上下限を外れることがあります。そこでまず、基底変数の**実行不能量の和**を最小化します。

$$
w(\bar x) = \sum_{i \in \mathcal{B}} \Bigl( \max(0,\ l_i - \bar x_i) + \max(0,\ \bar x_i - u_i) \Bigr)
$$

$w$ は区分線形なので、現在の点での傾きを費用にします:下限を下回る基底変数は $-1$、上限を上回る基底変数は $+1$、それ以外は 0。比の検定では、実行不能な基底変数は「実行可能側の上下限に届いた所」(最初の折れ点)で止めます。こうすると $w$ は増えません。

- $w = 0$ になったら実行可能な頂点が得られたので、第 2 段階(本来の費用 $c$)に移ります。
- $w > 0$ のまま改善する変数が無くなったら、$w$ の最小値が正なので**実行不能**です。

## 入る変数・出る変数の選び方(pricing)

<!-- wingopt:param lp.simplex.pricing -->

改善する非基底変数が複数あるとき、どれを選ぶかを **pricing** と呼びます。改善する変数の集合を次のように置きます。

$$
\mathcal{J} = \{\, j \in \mathcal{N} : (\bar x_j = l_j,\ d_j < -\delta) \ \text{または}\ (\bar x_j = u_j,\ d_j > \delta) \ \text{または}\ (\bar x_j \text{ が自由},\ \lvert d_j \rvert > \delta) \,\}
$$

($\delta$ = `DUAL_FEASIBILITY` = $10^{-9}$。固定変数 $l_j = u_j$ は除く。)$\mathcal{J} = \emptyset$ なら最適です。`lp.simplex.pricing` で、$\mathcal{J}$ からの選び方を切り替えます。

| `lp.simplex.pricing` | 段 | 入る変数 $q$ | 性質 |
| --- | --- | --- | --- |
| `bland` | ベース | $q = \min \mathcal{J}$ | 巡回しない。改善の大きさを見ないので反復が多い |
| `dantzig` | 発展形(`auto` の既定) | $q = \arg\max_{j \in \mathcal{J}} \lvert d_j \rvert$(同点は添字の小さい方) | 1 単位動かしたときの改善が最大。反復が少ないが、巡回しうる |

出る変数はどちらも同じで、比の検定で最小の比が同点なら添字が最小のもの(入る変数の上下限の入れ替えとも同点なら、入れ替えを優先)です。

### Bland の規則(ベース)

退化($t^{\ast} = 0$ の枢軸)が続くと、規則によっては同じ基底を巡回して止まらなくなります。**Bland の規則は巡回しない**ことが証明されているので、単体法は有限回で終わります。テストでは、Dantzig の規則で巡回することで知られる Beale の例が止まることを確かめています。

### Dantzig の規則(発展形)

被約費用 $d_j$ は、$\bar x_j$ を 1 単位動かしたときの目的値の変化率でした($\frac{d}{dt} c^\top \bar x(t) = \mathrm{dir} \cdot d_j$)。Dantzig の規則は、この変化率の絶対値が最大の変数を選びます。

$$
q = \arg\max_{j \in \mathcal{J}} \lvert d_j \rvert
$$

1 反復での目的値の改善は $\lvert d_q \rvert \cdot t^{\ast}$ なので、$\lvert d_q \rvert$ が大きいほど改善が大きくなりやすく、Bland の規則より反復が大幅に少なくなります(`just lp-compare` の例では約半分)。ただし次の 2 点に注意します。

- **尺度に依存する**:変数 $x_j$ を $x_j = k x'_j$ と置き換えると $d_j$ も $k$ 倍になり、選ばれる変数が変わります。実際の改善量 $\lvert d_q \rvert t^{\ast}$ が最大とも限りません(これを補うのが今後の steepest edge です)。
- **巡回しうる**:退化した枢軸では目的値が変わらないので、同じ基底の列に戻ることがあります(Beale の例)。

そこで巡回を防ぐため、**退化した枢軸が $K = 50$ 回続いたら、退化しない枢軸が出るまで一時的に Bland の規則に切り替えます**(`DEGENERATE_BEFORE_BLAND`)。退化の判定は $t^{\ast} \le$ `PRIMAL_FEASIBILITY` です。

**有限回で終わることの説明**:切り替えた後の退化した枢軸の列は Bland の規則だけで作られるので、巡回しません。基底の数は有限なので、この列はいずれ「退化しない枢軸」か「終了」で終わります。退化しない枢軸では目的値(第 1 段階では $w$)が真に下がるので、それより前の基底には戻りません。基底の数は有限なので、全体も有限回で終わります。

## 終了と結果

| 終わり方 | 判定 | ステータス |
| --- | --- | --- |
| 第 2 段階で改善する変数が無い | 最適性条件が成り立つ | `optimal` |
| 第 1 段階で改善する変数が無く $w > 0$ | 実行可能な点が無い | `infeasible` |
| 比の検定で止まる上下限が無い | 目的値がいくらでも下がる | `unbounded` |
| 時間制限・中断・反復の上限 | — | `not_found` |

最後に、枢軸ごとの更新で溜まった誤差を減らすため、非基底変数の値から基底変数の値を計算し直して返します。

## 計算量

1 反復あたり、単体乗数($B^{-1}$ との積)と基底逆行列の更新が $O(m^2)$、被約費用の計算が非ゼロ要素の数に比例します。反復回数は実用上は行の数の数倍程度ですが、最悪の場合は指数的になる例が知られています(Klee–Minty)。

## 実装との対応

| 手順 | ファイル | 許容誤差(`tolerance.rs`) |
| --- | --- | --- |
| 標準形 | `standard_form.rs` | — |
| 反復と 2 段階 | `simplex/mod.rs` | 実行不能の判定 `PRIMAL_FEASIBILITY` = 1e-9 |
| 被約費用と入る変数 | `simplex/pricing.rs` | 改善の判定 `DUAL_FEASIBILITY` = 1e-9 |
| 退化が続いたときの Bland への切り替え | `simplex/mod.rs` | `DEGENERATE_BEFORE_BLAND` = 50 |
| 比の検定 | `simplex/ratio.rs` | 枢軸の下限 `PIVOT` = 1e-9 |
| 基底逆行列 | `simplex/basis.rs` | — |

## 今後の工夫(選べる形で追加する予定)

| 予定のパラメータ | 選択肢 | 内容 |
| --- | --- | --- |
| `lp.simplex.pricing` に `steepest_edge` | — | 辺の長さで正規化した $\lvert d_j \rvert / \lVert (B^{-1} a_j, e_j) \rVert$ で選び、尺度に依存しなくする |
| `lp.simplex.ratio_test` | `auto`・`textbook`・`harris` | 出る変数の選び方。許容誤差の範囲で枢軸の大きいものを選び、数値を安定させる |
| `lp.simplex.refactor_interval` | 整数 | 基底逆行列を作り直す間隔。積形式の更新で溜まる誤差を捨てる |
| `lp.simplex.method` | `auto`・`primal`・`dual` | 主単体法か双対単体法か |
