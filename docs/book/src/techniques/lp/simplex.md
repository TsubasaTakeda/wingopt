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

つまり、$B^{-1}$ の第 $r$ 行を $\alpha_r$ で割り、他の各行 $i$ からその $\alpha_i$ 倍を引きます(`simplex/basis/dense_inverse.rs` の `replace`)。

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
| `dantzig` | 発展形 | $q = \arg\max_{j \in \mathcal{J}} \lvert d_j \rvert$(同点は添字の小さい方) | 1 単位動かしたときの改善が最大。反復が少ないが、巡回しうる |
| `partial` | 発展形 | 区間 $\mathcal{S}_k$ ごとに $\arg\max_{j \in \mathcal{J} \cap \mathcal{S}_k} \lvert d_j \rvert$ | 被約費用を一部の列でしか計算しないので、1 反復が速い |
| `devex` | 発展形(`auto` の既定) | $q = \arg\max_{j \in \mathcal{J}} d_j^2 / w_j$ | 辺の長さの近似で正規化する。反復が少ない。行の密な問題では候補の一覧(下)で 1 反復を軽くする |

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

### 部分 pricing(発展形)

Dantzig の規則は、毎反復で全ての非基底変数の被約費用 $d_j = c_j - y^\top a_j$ を計算します。その計算量は係数の非ゼロ要素の数 $\mathrm{nnz}(A)$ に比例し、列の数 $n$ が行の数 $m$ より大きいと、1 反復の大部分を占めます。

部分 pricing は、全変数の添字を $K$ 個の区間 $\mathcal{S}_0, \dots, \mathcal{S}_{K-1}$ に分けます($K$ = `PARTIAL_PRICING_SEGMENTS` = 8)。前回の続きの区間 $\mathcal{S}_k$ から調べ、改善する変数がある最初の区間の中で Dantzig の規則を使います。

$$
q = \arg\max_{j \in \mathcal{J} \cap \mathcal{S}_k} \lvert d_j \rvert,\qquad
k = \min\{\, k' \ge k_0 \ (\mathrm{mod}\ K) : \mathcal{J} \cap \mathcal{S}_{k'} \ne \emptyset \,\}
$$

次の反復は、区間 $\mathcal{S}_{k+1}$ から調べます。$\mathcal{J} = \emptyset$ と言えるのは全区間を調べたときだけなので、最適性の判定は変わりません。1 反復で計算する被約費用は平均でおよそ $1/K$ になります。選ぶ変数が Dantzig と違うので反復回数も変わりますが、`just lp-compare` の例題では、反復回数もかえって少なくなりました(下の比較)。

### Devex(発展形)

Dantzig の規則の弱点は、尺度に依存することでした(変数を $k$ 倍すると $d_j$ も $k$ 倍)。本来比べたいのは、非基底変数 $j$ を動かしたときの頂点の間の辺の向き $\eta_j = (-B^{-1} a_j,\ e_j)$ に沿った、**単位長さあたり**の改善 $\lvert d_j \rvert / \lVert \eta_j \rVert$ です(最急辺の規則)。$\lVert \eta_j \rVert$ を毎反復で正確に計算するのは重いので、Devex はこれを重み $w_j \approx \lVert \eta_j \rVert^2$ で近似します。

$$
q = \arg\max_{j \in \mathcal{J}} \frac{d_j^2}{w_j}
$$

重みは最初は全て 1 で(その時点の非基底変数を基準の枠組みとする)、枢軸のたびに、枢軸行 $\alpha_{r\cdot} = (B^{-1})_{r\cdot} \bar A$ を使って次のように更新します($q$ が入り、位置 $r$ の変数 $p$ が出る)。

$$
w_j \leftarrow \max\!\left(w_j,\ \left(\frac{\alpha_{rj}}{\alpha_{rq}}\right)^{\!2} w_q\right)\quad (j \in \mathcal{N},\ j \ne q),\qquad
w_p \leftarrow \max\!\left(\frac{w_q}{\alpha_{rq}^2},\ 1\right)
$$

これは、正確な辺の長さの更新式 $\lVert \eta_j' \rVert^2 = \lVert \eta_j \rVert^2 - 2 \frac{\alpha_{rj}}{\alpha_{rq}} \eta_j^\top \eta_q + \left(\frac{\alpha_{rj}}{\alpha_{rq}}\right)^2 \lVert \eta_q \rVert^2$ のうち、内積の項を捨てて大きい方を取る近似です。枢軸行の計算は $O(\mathrm{nnz}(A) + m)$ です。

**入る変数の重みは正確に求める**:基準の枠組み $\mathcal{R}$(張ったときの非基底変数)のもとでの辺の長さは、$\eta_q$ のうち $\mathcal{R}$ に属する成分の長さです。入る列 $\alpha_{\cdot q} = B^{-1} a_q$ は比の検定のために計算済みなので、枢軸の前に次の値で $w_q$ を置き換えてから上の更新に使います。

$$
w_q = [\,q \in \mathcal{R}\,] + \sum_{i:\ B_i \in \mathcal{R}} \alpha_{iq}^2
$$

これを使わず推定値の $w_q$ のまま更新すると、輸送問題のように $\alpha_{rj} / \alpha_{rq}$ が $0, \pm 1$ しか取らない問題では、重みが最初の 1 から動かず、Dantzig と同じ変数を選び続けます(wingopt-bench の LP-12。輸送 100×100 で、直す前は Dantzig と同じ 5,021 回、直した後は 871 回)。持っていた $w_q$ が正確な値の `DEVEX_RESET_RATIO` = 3 倍を超えたら、近似が崩れたとみなして、その時点の非基底変数で枠組みを張り直します(重みを全て 1 にする)。

### 候補の一覧(発展形)

<!-- wingopt:param lp.simplex.candidate_list -->

| `lp.simplex.candidate_list` | 段 | 動き |
| --- | --- | --- |
| `off` | ベース | Dantzig・Devex は毎反復で全ての列を調べる |
| `on` | 発展形 | 改善する変数を区間ごとに集めた上位 `CANDIDATES_KEPT` = 32 個を一覧に残し、次の反復からは一覧の中だけを比べ直す |
| `auto` | 既定 | 行の平均の非ゼロが `CANDIDATE_LIST_ROW_NONZEROS` = 32 以上なら `on` |

Dantzig・Devex は、全ての列の $d_j$ を比べるので、1 反復の手間が列の数(被約費用を計算し直すなら $\mathrm{nnz}(A)$)に比例します。候補の一覧は、この手間を部分 pricing と同じくらいにする工夫です。

1. **一覧を作る**:前回の続きの区間から、部分 pricing と同じ区間(列を `PARTIAL_PRICING_SEGMENTS` = 8 に分けたもの)を順に調べ、改善する変数が 32 個以上集まった区間で止めます。集まった中で点数($\lvert d_j \rvert$ か $d_j^2 / w_j$)の上位 32 個を一覧にし、最も良いものを選びます。
2. **一覧から選ぶ**:次の反復からは、一覧の変数だけを今の $d_j$ と $w_j$ で比べ直し、今も改善するものの中で最も良いものを選びます。一覧の中に改善する変数が無くなるか、`CANDIDATES_REFRESH` = 16 反復たったら、1 に戻って作り直します。
3. **被約費用**:一覧を使うときは、$d_j$ を一覧と区間の変数の分だけ単体乗数から計算し直します(`lp.simplex.reduced_costs` の `auto`)。一覧を使わない Dantzig・Devex は、全ての $d_j$ を枢軸行で更新します。
4. **Devex の重み**:枢軸行が安く作れる(枢軸行を作るときに触れる行の非ゼロの合計が、列の数の `1 / CHEAP_PIVOT_ROW` = 1/4 以下)ときは、全ての重みを枢軸行で更新します。高くつくときは $B^{-1}$ の行 $\rho_r$ だけを作り、一覧の変数の $\alpha_{rj} = \rho_r a_j$ を内積で求めて、その重みだけを更新します。一覧の外の重みは古いまま残ります(重みは増えるだけなので、古い重みは辺の長さを小さめに見積もる)。

**auto を行の密さで決める理由(LP-14)**:輸送問題では $\rho_r$ がほぼ密で、1 行に数百の非ゼロがあるので、枢軸行が 1 反復の手間の大半になりました(300 × 300 で 1 反復 1.5〜2.4 ms、部分 pricing は 0.16 ms)。一方、行の疎な生産計画(1 行に約 8 個)では、一覧から選ぶと反復回数が増えました(200 × 52 で 14,145 回 → 4 万回台)。一覧の外の重みが古いことではなく、一覧の中から選ぶこと自体が選ぶ質を落としていました(候補を 2,048 個に増やしても 4 万回台)。

## 被約費用の求め方

<!-- wingopt:param lp.simplex.reduced_costs -->

| `lp.simplex.reduced_costs` | 段 | 1 反復の主な仕事 |
| --- | --- | --- |
| `recompute` | ベース | 単体乗数 $y^\top = c_B^\top B^{-1}$($O(m^2)$)と、必要な $d_j = c_j - y^\top a_j$ |
| `update` | 発展形 | 枢軸行 $\alpha_{r\cdot}$(非ゼロの位置だけ。$O(\mathrm{nnz}(A) + m)$ 以下)と、$d$ の更新 |
| `auto` | 既定 | 双対単体法は `update`。主単体法は、部分 pricing・Bland と候補の一覧を使う Dantzig・Devex は `recompute`、一覧を使わない Dantzig・Devex は `update` |

**第 1 段階の更新**:主単体法の第 1 段階の費用(外れた基底変数に ±1)は、基底変数が上下限に入るたびに変わります。`update` では、費用が前の反復と同じ間だけ更新を続け、変わったら単体乗数から作り直します(段階が変わったときも作り直す)。

**更新の式**:枢軸の後の単体乗数は $y'^\top = y^\top + \theta\, (B^{-1})_{r\cdot}$($\theta = d_q / \alpha_{rq}$)なので、被約費用は次のように更新できます。

$$
d_j' = c_j - y'^\top a_j = d_j - \theta\, \alpha_{rj}\qquad (\text{全ての } j)
$$

入る変数は $d_q' = 0$ になり、出る変数 $p$ は $\alpha_{rp} = 1$ なので $d_p' = -\theta$ です。基底変数は $\alpha_{rj} = 0$ なので 0 のままです。

- 第 1 段階では費用(外れた向きの ±1)が反復ごとに変わるので、更新せず計算し直します。
- 更新を続けると丸め誤差が溜まるので、`REDUCED_COST_REFRESH` = 100 反復ごとに計算し直します。
- 更新しても選ぶ変数は(丸め誤差を除いて)同じなので、反復回数は変わらず、1 反復の時間だけが変わります(効果テストで確かめています)。
- 部分 pricing と組み合わせると、部分 pricing の「一部の列しか計算しない」利点が消えます(更新は全列について行う)。そのため主単体法の `auto` は `recompute` です。双対単体法は毎反復で枢軸行を全列について作るので、更新の追加の手間がほとんど無く、`auto` は `update` です([LP:双対単体法](dual-simplex.md) の「1 反復の手間を減らす工夫」)。

## 双対単体法

双対実行可能性を保ったまま主実行可能になるまで進む双対単体法(`lp.simplex.method = dual`、`auto` の既定)と、その出る変数の選び方(`lp.simplex.dual_pricing`)は [LP:双対単体法](dual-simplex.md) にあります。

## 工夫の比較

`just lp-compare --sizes 10x15,20x30,40x60 --seeds 2` の、大きさごとの合計(例題 3 種 × シード 2。各行はベース(Bland・`recompute`・尺度の調整なし)に工夫を 1 つ足したもの)。

| 方式 | 40×60 の反復回数 | 40×60 の時間 [ms] | 20×30 の時間 [ms] |
| --- | --- | --- | --- |
| Bland(ベース) | 12488 | 1648 | 192 |
| Dantzig | 1813 | **176** | 119 |
| 部分 pricing | 2199 | 212 | **36** |
| Devex | **1614** | 179 | 66 |
| Dantzig + 被約費用の更新 | 1813 | 207 | 89 |
| Dantzig + 尺度の調整(幾何平均) | 1866 | 190 | 111 |

(Dantzig・Devex は候補の一覧の `auto` を含む。輸送と配合の例題は行が密なので一覧を使う。)

- 部分 pricing は 1 反復の pricing の仕事が約 $1/8$ になり、小さな例題では最も速い規則です。
- Devex は反復回数が最も少なく、40×60 では部分 pricing と同じくらいの時間です。
- wingopt-bench の大きい問題(リリースビルド、seed 0、主単体法)では、Devex が全ての問題で部分 pricing と同じか速くなりました(LP-14 の直しのあと。秒は同じ時間帯の 1 回):

| 問題 | 部分 pricing | Devex(`auto`) |
| --- | --- | --- |
| 輸送 300 × 300 | 3.0 s(19,521 回) | 0.5〜0.7 s(3,649 回) |
| 輸送 500 × 500 | 61.6 s(50,486 回) | 3.7〜5.3 s(6,295 回) |
| 生産計画 200 × 52 | 14.9 s(31,810 回) | 9.2〜11.7 s(14,145 回) |
| 配合 2000 × 400 | 27.3 s(43,776 回) | 19.8〜26.9 s(23,109 回) |
| 配合 3000 × 600 | 120 秒で未完 | 85〜104 s(55,205 回) |
| 利益最大化の輸送 500 × 500 | 0.73 s(1,740 回) | 0.61 s(2,338 回) |

直す前の Devex は、輸送 300 × 300 で 8.2 s(1 反復 2.4 ms。部分 pricing は 0.16 ms)、利益最大化の輸送 500 × 500 で 7.9 s でした。1 反復の手間の大半は、主単体法が既定で被約費用を計算し直していたこと(Devex は全ての列の $d_j$ を使うので、毎反復で全ての列の内積を取っていた)と、密な $B^{-1}$ の行から作る枢軸行でした。そのため主単体法の `auto` を Devex にしました。

- 尺度の調整は、係数の大きさが揃った例題では効果がありません(尺度のばらついた問題での頑健さのための工夫。[LP:尺度の調整](scaling.md))。

## 終了と結果

| 終わり方 | 判定 | ステータス |
| --- | --- | --- |
| 第 2 段階で改善する変数が無い | 最適性条件が成り立つ | `optimal` |
| 第 1 段階で改善する変数が無く $w > 0$ | 実行可能な点が無い | `infeasible` |
| 比の検定で止まる上下限が無い | 目的値がいくらでも下がる | `unbounded` |
| 時間制限・中断・反復の上限 | — | `not_found` |

最後に、枢軸ごとの更新で溜まった誤差を減らすため、非基底変数の値から基底変数の値を計算し直して返します。

## 計算量

1 反復あたり、単体乗数($B^{-1}$ との積)と基底逆行列の更新が $O(m^2)$、被約費用の計算が非ゼロ要素の数 $\mathrm{nnz}(A)$ に比例します(部分 pricing ではその約 $1/K$、Devex と被約費用の更新では枢軸行の $O(\mathrm{nnz}(A) + m)$ が加わる)。反復回数は実用上は行の数の数倍程度ですが、最悪の場合は指数的になる例が知られています(Klee–Minty)。

## 実装との対応

| 手順 | ファイル | 許容誤差(`tolerance.rs`) |
| --- | --- | --- |
| 標準形 | `standard_form.rs` | — |
| 主単体法の反復と 2 段階 | `simplex/primal.rs` | 実行不能の判定 `PRIMAL_FEASIBILITY` = 1e-9 |
| 双対単体法の反復 | `simplex/dual.rs`(説明は [LP:双対単体法](dual-simplex.md)) | 枢軸の下限 `PIVOT` = 1e-9 |
| 開始の基底(スラック・渡された基底)と双対実行可能性の判定 | `simplex/mod.rs` | `DUAL_FEASIBILITY` = 1e-9 |
| 入る変数(Bland・Dantzig・部分・Devex) | `simplex/pricing.rs`(`Pricer::choose`・`before_pivot`・`after_pivot`) | 改善の判定 `DUAL_FEASIBILITY` = 1e-9、区間の数 `PARTIAL_PRICING_SEGMENTS` = 8、Devex の枠組みの張り直し `DEVEX_RESET_RATIO` = 3 |
| 候補の一覧・枢軸行の形 | `simplex/pricing.rs`(`Pricer::choose`・`after_pivot_listed`)、`simplex/primal.rs`(`pricing_tools`・`pivot_row`) | `CANDIDATES_KEPT` = 32、`CANDIDATES_REFRESH` = 16、`CANDIDATE_LIST_ROW_NONZEROS` = 32、`CHEAP_PIVOT_ROW` = 4 |
| 被約費用(計算し直す・更新する) | `simplex/reduced.rs` | 計算し直す間隔 `REDUCED_COST_REFRESH` = 100 |
| 退化が続いたときの Bland への切り替え | `simplex/mod.rs` | `DEGENERATE_BEFORE_BLAND` = 50 |
| 比の検定 | `simplex/ratio.rs` | 枢軸の下限 `PIVOT` = 1e-9 |
| 基底の持ち方(密な B⁻¹・疎な LU。[LP:基底の持ち方](basis-factorization.md))と枢軸行 | `simplex/basis/`・`simplex/mod.rs`・`standard_form.rs` | 特異の判定 `SINGULAR_PIVOT` = 1e-11 |

## 今後の工夫(選べる形で追加する予定)

| 予定のパラメータ | 選択肢 | 内容 |
| --- | --- | --- |
| `lp.simplex.pricing` に `steepest_edge` | — | Devex の近似をやめ、辺の長さ $\lVert \eta_j \rVert$ を正確に更新する(内積の項のために $B^{-1}$ との積がもう 1 回要る) |
| `lp.simplex.ratio_test` | `auto`・`textbook`・`harris` | 出る変数の選び方。許容誤差の範囲で枢軸の大きいものを選び、数値を安定させる |
| `lp.simplex.refactor_interval` | 整数 | 基底逆行列を作り直す間隔。積形式の更新で溜まる誤差を捨てる |
