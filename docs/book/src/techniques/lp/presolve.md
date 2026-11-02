# LP:presolve

presolve は、解き始める前に LP を**解が対応する小さな LP** に変換する前処理です。解く必要の無い変数や行を取り除くと、どのアルゴリズムでも 1 反復あたりの仕事と反復回数が減り、数値的にも安定します。縮小した LP を解いたあと、取り除いた変数の値を **postsolve** で元に戻します。`lp.presolve` で on / off を選べます(既定は on)。

<!-- wingopt:param lp.presolve -->

```mermaid
flowchart LR
    data["LP"] --> rules{"規則を順に適用"}
    rules -- 変化あり --> rules
    rules -- 変化なし --> reduced["縮小した LP"] --> solve["単体法 / 内点法"] --> post["postsolve<br/>固定した値を戻す"] --> x["元の LP の解"]
    rules -- 判定 --> verdict["実行不能 / 実行不能か非有界"]
```

この図の読み方:規則を、どれも当てはまらなくなるまで繰り返し適用します。途中で実行不能などが分かれば、解かずに答えを返します。

## 考え方:等価な変換

LP $P$ を変換して $P'$ を作るとき、次の 2 つが成り立てば、$P'$ を解けば $P$ が解けます。

1. $P'$ の任意の実行可能解 $x'$ から、$P$ の実行可能解 $x = \phi(x')$ を作れて、目的値が等しい。
2. $P$ が最適解を持てば、$P'$ も最適解を持つ(逆向きの対応がある)。

$\phi$ が postsolve です。現在の規則はどれも「変数を定数に固定する」か「上下限を締める」(平行な行は、行の上下限を締めて同じ意味の行を消す)だけなので、$\phi$ は「固定した変数に固定値を入れ、残りはそのまま写す」だけで済みます。

## 記号

LP は次の形です(`problem.rs` の `LpData`、最小化の向き)。

$$
\min_x\ c^\top x + c_0 \quad\text{s.t.}\quad l^{\mathrm{r}}_i \le \sum_j a_{ij} x_j \le u^{\mathrm{r}}_i\ (i = 1, \dots, m),\qquad l_j \le x_j \le u_j\ (j = 1, \dots, n)
$$

## 規則

### 1. 固定変数

$u_j - l_j \le \varepsilon$ なら $x_j = l_j$ に固定します。固定した変数は定数なので、行と目的の定数項へ移します。

$$
l^{\mathrm{r}}_i \leftarrow l^{\mathrm{r}}_i - a_{ij} l_j,\qquad u^{\mathrm{r}}_i \leftarrow u^{\mathrm{r}}_i - a_{ij} l_j\quad (a_{ij} \ne 0),\qquad c_0 \leftarrow c_0 + c_j l_j
$$

$x_j$ が取れる値はこの 1 つだけなので、変換の前後で実行可能解と目的値は 1 対 1 に対応します。

### 2. 空の行

行 $i$ に(固定されずに)残った項が無ければ、行は $l^{\mathrm{r}}_i \le 0 \le u^{\mathrm{r}}_i$ という定数の条件です。成り立てば削除し、成り立たなければ**実行不能**です。

### 3. 単一要素の行

残った項が $a_{ij} x_j$ の 1 つだけなら、行は変数 $x_j$ の上下限と同じ意味です。

$$
l^{\mathrm{r}}_i \le a_{ij} x_j \le u^{\mathrm{r}}_i
\iff
\begin{cases}
l^{\mathrm{r}}_i / a_{ij} \le x_j \le u^{\mathrm{r}}_i / a_{ij} & (a_{ij} > 0)\\
u^{\mathrm{r}}_i / a_{ij} \le x_j \le l^{\mathrm{r}}_i / a_{ij} & (a_{ij} < 0)
\end{cases}
$$

これを現在の上下限と交わらせて $l_j \leftarrow \max(l_j, \cdot)$, $u_j \leftarrow \min(u_j, \cdot)$ とし、行を削除します。交わりが空($l_j > u_j + \varepsilon$)なら**実行不能**です。締めた結果 $l_j = u_j$ になれば、次の周回で規則 1 が固定します。

### 4. 空の列

変数 $x_j$ がどの(残った)行にも現れなければ、$x_j$ は目的にしか影響しません。目的 $c_j x_j$ を最小にする値に固定できます。

$$
x_j^{\ast} =
\begin{cases}
l_j & (c_j > 0)\\
u_j & (c_j < 0)\\
l_j,\ u_j,\ 0\ \text{のうち有限な最初のもの} & (c_j = 0)
\end{cases}
$$

$x_j^{\ast}$ が無限($c_j > 0$ で $l_j = -\infty$ など)なら、残りの問題が実行可能である限り目的値はいくらでも下がります。残りの実行可能性はまだ分からないので、答えは**実行不能か非有界**(`infeasible_or_unbounded`)です。

### 5. 冗長な行(選べる規則)

<!-- wingopt:param lp.presolve.redundant_rows -->

行 $i$ に残った項を $\mathcal{T}_i$ とすると、変数の上下限の範囲で行の値 $a_i^\top x$ が取りうる最小 $L_i$ と最大 $U_i$ は、項ごとに独立に端を選んで求まります(**行の取りうる範囲**)。

$$
L_i = \sum_{j \in \mathcal{T}_i} \min(a_{ij} l_j,\ a_{ij} u_j),\qquad
U_i = \sum_{j \in \mathcal{T}_i} \max(a_{ij} l_j,\ a_{ij} u_j)
$$

$l^{\mathrm{r}}_i \le L_i$ かつ $U_i \le u^{\mathrm{r}}_i$ なら、上下限を満たすどの $x$ でも行は満たされます。行は解に影響しないので削除します(戻す情報は要らない)。

### 6. 強制される行(選べる規則)

<!-- wingopt:param lp.presolve.forcing_rows -->

$U_i < l^{\mathrm{r}}_i$ か $L_i > u^{\mathrm{r}}_i$ なら、行はどうやっても満たせないので**実行不能**です。$U_i = l^{\mathrm{r}}_i$ なら、行を満たすには全ての項が最大の端にある必要があります。

$$
U_i = l^{\mathrm{r}}_i \implies x_j = \begin{cases} u_j & (a_{ij} > 0)\\ l_j & (a_{ij} < 0)\end{cases}\quad (j \in \mathcal{T}_i)
$$

($L_i = u^{\mathrm{r}}_i$ なら逆の端。)理由:もしどれか 1 つでも端から $\delta > 0$ 離れると、行の値は $U_i - \lvert a_{ij} \rvert \delta < l^{\mathrm{r}}_i$ になる。全ての変数を規則 1 と同じように固定し、行を削除します。固定した変数は他の行にも現れうるので、それらの行の上下限も移ります。

### 7. 平行な行(選べる規則)

<!-- wingopt:param lp.presolve.parallel_rows -->

行 $k$ の項が行 $i$ の定数倍($a_{kj} = \lambda\, a_{ij}$ が全ての $j$ で成り立つ。$\lambda \ne 0$)なら、2 行は同じ式 $s = \sum_j a_{ij} x_j$ の範囲を決めているだけです。

$$
l^{\mathrm{r}}_k \le \lambda s \le u^{\mathrm{r}}_k
\iff
\begin{cases}
l^{\mathrm{r}}_k / \lambda \le s \le u^{\mathrm{r}}_k / \lambda & (\lambda > 0)\\
u^{\mathrm{r}}_k / \lambda \le s \le l^{\mathrm{r}}_k / \lambda & (\lambda < 0)
\end{cases}
$$

なので、行 $i$ の範囲をこの範囲との共通部分に締め、行 $k$ を消します。共通部分が空なら**実行不能**です。$x$ は変わらないので、postsolve で戻すものはありません。

同じ係数で下限の行と上限の行を別々に書いたモデル(配合の栄養素の下限 `contents @ x >= lower` と上限 `contents @ x <= upper` など)では、行が半分になります。行の数 $m$ が半分になると、内点法の正規方程式 $M D M^\top$ を作る手間は約 1/4、密な分解は約 1/8 になります。

**見つけ方**:生きている行(固定していない変数の項が 2 つ以上)を、変数の集合で組に分けます(集合をキーにした表を引く)。同じ組の中だけで、係数の比 $\lambda = a_{k j_1} / a_{i j_1}$ を最初の項から求め、全ての項で $\lvert a_{kj} - \lambda a_{ij} \rvert \le 10^{-9} \max(1, \lvert a_{kj} \rvert)$ かを確かめます(`PRESOLVE_TOLERANCE`)。先に現れた行を残すので、結果は行の順だけで決まります(表の並びには依らない)。

**効果**(wingopt-bench と同じ作り方の配合、seed 0、リリースビルド。同じマシンで続けて測った):

| 問題 | 方式 | off | on |
| --- | --- | --- | --- |
| 配合 3000×600(行 1,200 → 600) | 内点法(Mehrotra) | 30.0 s(21 反復) | **6.6 s**(22 反復) |
| 配合 3000×600 | 双対単体法(既定) | 6.6 s | **4.9 s** |
| 配合 2000×400 | 双対単体法(既定) | 1.58 s | **1.23 s** |

| 規則 | パラメータ | 既定 | 効果を確かめるテスト |
| --- | --- | --- | --- |
| 冗長な行 | `lp.presolve.redundant_rows` | on | 冗長な行だけの LP が、presolve だけで(反復 0 回で)解ける |
| 強制される行 | `lp.presolve.forcing_rows` | on | 強制される行の LP が反復 0 回で解け、満たせない行は実行不能と判定する |
| 平行な行 | `lp.presolve.parallel_rows` | on | 範囲の重ならない平行な 2 行が反復 0 回で実行不能と分かり、重なれば規則なしと同じ最適値になる |

どれも `lp.presolve` が off なら使いません。

## 繰り返しと終了

1 つの規則の適用が別の規則の条件を作ります。例えば、固定変数を移すと行が単一要素になり、その行を上下限に移すと列が空になります。そこで、どの規則も当てはまらなくなるまで順に繰り返します(平行な行は、行ごとの規則を一通り当てた後に探す)。どの規則も変数か行を 1 つ以上減らすので、繰り返しは高々 $n + m$ 周で終わります。

## postsolve

縮小した LP の解 $x'$ から、元の解を次のように作ります(`presolve/postsolve.rs`)。

$$
x_j =
\begin{cases}
\text{固定値} & (j\ \text{を固定した})\\
x'_{k(j)} & (j\ \text{を残した。}k(j)\ \text{は縮小した LP での添字})
\end{cases}
$$

締めた上下限は元の上下限の内側なので、$x$ は元の LP でも実行可能です。目的値は元の LP の式で計算し直します(`LpData::objective_value`)。

## ベースからの違いと今後

規則 1〜4 は、最も基本的な「行と列を 1 つずつ見る」規則(ベース)です。規則 5・6 は行の取りうる範囲を使う発展形、規則 7 は行どうしを比べる発展形で、規則ごとに on / off を選べます。次のような規則も、選べる形で足していく予定です。

| 規則 | 内容 |
| --- | --- |
| 行による上下限の締め付け | 行の範囲から、各変数の上下限を締める(強い締め付けは MIP で特に効く) |
| 双対による固定 | 被約費用の符号が確定する変数を、片側の上下限に固定する |
| 重複した列 | 比例する列をまとめる |

## 実装との対応

| 手順 | ファイル | 定数(`tolerance.rs`) |
| --- | --- | --- |
| LP の形 | `problem.rs` | — |
| 規則と繰り返し | `prepare/presolve.rs` | `PRESOLVE_TOLERANCE` = 1e-9 |
| 平行な行 | `prepare/parallel.rs` | `PRESOLVE_TOLERANCE` = 1e-9(係数の比の相対誤差) |
| postsolve | `prepare/postsolve.rs` | — |
| 呼び出し(on / off)と前処理の順序 | `prepare/mod.rs` | — |
