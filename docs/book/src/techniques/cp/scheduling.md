# CP:スケジューリングの伝播と探索(edge finding・順序で分ける探索)

no_overlap の 2 つずつの規則([CP:伝播と探索](propagation.md))は、区間の組ごとに「どちらを前に置けるか」だけを見ます。3 つ以上の区間が同じ時間窓を取り合うときの矛盾は、どの 2 つを見ても分かりません。**edge finding** は、区間の集まり Ω と 1 つの区間 i を比べ、「i は Ω の全ての後(前)に置くしかない」ことを見つけて開始を詰めます(`cp.no_overlap = edge_finding`、ADR 0031)。

```mermaid
flowchart LR
    win["区間の時間窓<br/>est・lct・長さ p"] --> omega["締め切り lct_j ごとに<br/>Ω = {k : lct_k ≤ lct_j}"]
    omega --> ect["ECT(Ω):Ω を最も早く<br/>終えられる時刻の下界"]
    ect -- "ECT(Ω) > lct_j" --> fail["失敗(Ω だけで収まらない)"]
    ect --> add["Ω の外の i を加えた<br/>ECT(Ω ∪ {i})"]
    add -- "> lct_j" --> raise["i は Ω の後:<br/>s_i ≥ ECT(Ω)"]
    raise --> mirror["時間を反転して<br/>上限も同じ計算で詰める"]
```

この図の読み方:締め切りごとに区間の集まりを作り、その集まりと区間 i が締め切りまでに収まらなければ、i の開始の下限を集まりの最早の終了まで上げます。

<!-- wingopt:param cp.no_overlap -->

| `cp.no_overlap` | 段 | 推論 |
| --- | --- | --- |
| `pairwise` | ベース | 2 つずつの順序 |
| `edge_finding` | 発展形(`auto` の既定) | 2 つずつの順序と edge finding |

## 記号

| 記号 | 意味 |
| --- | --- |
| $s_i$・$p_i$ | 区間 $i$ の開始と長さ(存在が確定した区間だけを扱う) |
| $\mathrm{est}_i$・$\mathrm{lct}_i$ | 開始の下限・終了の上限($\mathrm{lct}_i = \mathrm{lst}_i + p_i$) |
| $\Omega$ | 区間の集まり。$\mathrm{est}(\Omega) = \min_{k \in \Omega} \mathrm{est}_k$、$\mathrm{lct}(\Omega) = \max_{k \in \Omega} \mathrm{lct}_k$、$p(\Omega) = \sum_{k \in \Omega} p_k$ |

## 考え方

1 台の機械に Ω の区間を全て置くには、$\mathrm{est}(\Omega)$ から $\mathrm{lct}(\Omega)$ までの長さが $p(\Omega)$ 以上要ります。Ω の部分集合 Ω′ ごとに同じことが言えるので、Ω を最も早く終えられる時刻は少なくとも

$$
\mathrm{ECT}(\Omega) = \max_{\Omega' \subseteq \Omega} \bigl( \mathrm{est}(\Omega') + p(\Omega') \bigr)
= \max_{k \in \Omega} \Bigl( \mathrm{est}_k + \sum_{l \in \Omega,\ \mathrm{est}_l \ge \mathrm{est}_k} p_l \Bigr)
$$

です(右の式は、開始の下限が $\mathrm{est}_k$ 以上の区間を集めた Ω′ だけを調べれば十分なことによる)。

**失敗**:$\mathrm{ECT}(\Omega) > \mathrm{lct}(\Omega)$ なら Ω は収まらず、解はありません。

**edge finding の規則**:Ω の外の区間 $i$ について $\mathrm{ECT}(\Omega \cup \{i\}) > \mathrm{lct}(\Omega)$ なら、$i$ が Ω のどれかより前(または間)にあると Ω の全てが $\mathrm{lct}(\Omega)$ までに終わりません。したがって $i$ は Ω の全ての後にあり、Ω が全て終わってから始まります。

$$
\mathrm{ECT}(\Omega \cup \{i\}) > \mathrm{lct}(\Omega) \ \Longrightarrow\ s_i \ge \mathrm{ECT}(\Omega)
$$

**終了の上限**:時間を反転して $\mathrm{est}'_i = -\mathrm{lct}_i$、$\mathrm{lct}'_i = -\mathrm{est}_i$ とすると、「$i$ は Ω の全ての前」が同じ形の規則になります。反転した世界で得た $s'_i \ge e$ は $-(s_i + p_i) \ge e$、つまり $s_i \le -e - p_i$ です。

## 1 回の計算

Ω は全ての部分集合ではなく、締め切りの値 $L$ ごとの $\Omega_L = \{k : \mathrm{lct}_k \le L\}$ だけを調べます(edge finding で使う Ω はこの形で十分)。区間を $\mathrm{est}$ の順に並べておき、$L$ ごとに $\Omega_L$ を並べた順に $k_1, \dots, k_m$ とします。

まず、後ろからの和 $S_q = \sum_{r \ge q} p_{k_r}$ と包絡 $E_q = \mathrm{est}_{k_q} + S_q$、その前後の最大 $\overline{E}_{<q} = \max_{r < q} E_r$・$\overline{E}_{\ge q} = \max_{r \ge q} E_r$ を作ります。$\mathrm{ECT}(\Omega_L) = \overline{E}_{\ge 1}$ です。

次に、Ω の外の $i$ について、$\mathrm{est}_{k_r} \le \mathrm{est}_i$ となる $r$ の個数を $q - 1$ とすると、$i$ を加えた包絡は次のとおりです。

$$
\mathrm{ECT}(\Omega_L \cup \{i\}) = \max\bigl( \overline{E}_{<q} + p_i,\ \ \mathrm{est}_i + p_i + S_q,\ \ \overline{E}_{\ge q} \bigr)
$$

i より前に始まりうる区間の包絡には $p_i$ が足され、i から始まる包絡が 1 つ加わり、i より後に始まる区間の包絡は変わりません。

締め切りの値は高々 $n$ 個なので、1 回の手間は $O(n^2)$(並べ替えを除く)です。作業用の列は 1 回の呼び出しで 1 度だけ確保します。

**呼ぶ順**:edge finding は 2 つずつの規則より手間が大きいので、別の伝播子にし、後回しの待ち行列に入れます。安い伝播子が不動点に達してから呼ぶので、不動点は同じで、呼ぶ回数が減ります(同じ伝播子にして毎回呼ぶと、1 ノードの時間が約 10 倍でした)。

## 効果

wingopt-bench と同じ作り方のジョブショップ(Taillard 型、作業の時間 1〜99。リリースビルド、既定の探索、30 秒)。

| 問題 | `pairwise` | `edge_finding` | 最適値 |
| --- | --- | --- | ---: |
| 6×6 seed 0 | 最適(0.29 s、85,313 ノード) | 最適(0.00 s、267 ノード) | 476 |
| 6×6 seed 1 | 最適(0.18 s、35,698 ノード) | 最適(0.02 s、1,907 ノード) | 594 |
| 8×8 seed 0 | 暫定 721 | 暫定 670 | 613 |
| 8×8 seed 1 | 暫定 717 | 最適(2.58 s) | 703 |
| 10×10 seed 0 | 暫定 857 | 暫定 819 | 808 |

探索は開始時刻の値で分ける(`x = 下限` か `x ≥ 下限 + 1`)ので、伝播子の数や失敗の重みが変わると、dom/wdeg の選ぶ変数が大きく変わります。再出発を切った設定では、edge finding でノードが増える問題もありました。この差は次の「順序で分ける探索」で解消しました。

効果テストは `crates/solver/engines/cp/tests/scheduling.rs`(4×4 のジョブショップ 3 つで、同じ最適値を少ないノードで出す)、規則の単体テストは `src/prop/edge_finding.rs` の中です。全てのパラメータの組を全列挙と比べるテスト(`tests/random.rs`)にも、区間 3 つの no_overlap と `cp.no_overlap` の 2 通りが入っています。

## 順序で分ける探索

<!-- wingopt:param cp.precedence_branching -->

| `cp.precedence_branching` | 段 | 分ける変数 |
| --- | --- | --- |
| off | ベース | 開始時刻(`x = 下限` か `x ≥ 下限 + 1`) |
| on | 発展形(既定) | 区間の組の順序の変数を先に、全て決まってから開始時刻 |

**考え方**:no_overlap の解は「機械ごとに区間をどの順に並べるか」でほぼ決まります。順序が決まれば、各区間を前の区間の直後(下限)に置くのが最も早く、目的(全ての終了の最大など)を悪くしません。開始時刻の値で分けると、同じ順序の中で開始を 1 ずつずらすだけの枝が多く、木の大部分がそれに費やされます。順序で分ければ、1 つの分岐で区間の組の前後が決まり、伝播が開始を大きく詰めます。wingopt-bench で、同じジョブショップを選言型(順序の 0-1 変数と大きな M)で書くと、同じ CP エンジンが 8×8 を 0.12 秒で最適と示したことが、この形にした理由です(CP-2)。

**作り方**:no_overlap の、常に存在する長さ正の区間の組 $(a, b)$ ごとに、エンジンの中だけの 0-1 変数 $o_{ab}$ を足し、伝播子で結びます。

$$
o_{ab} = 0 \ \Rightarrow\ s_b \ge s_a + \ell_a,\ s_a \le \mathrm{lst}_b - \ell_a, \qquad
o_{ab} = 1 \ \Rightarrow\ s_a \ge s_b + \ell_b,\ s_b \le \mathrm{lst}_a - \ell_b
$$

$o_{ab}$ が決まっていなくても、時間窓から $a$ を先に置けない($\mathrm{est}_a + \ell_a > \mathrm{lst}_b$)なら $o_{ab} = 1$、$b$ を先に置けないなら $o_{ab} = 0$ と決め、どちらも置けなければ失敗です。足した変数は返す解に含めません。区間の数 $n$ の no_overlap 1 本で $n(n-1)/2$ 個の変数と伝播子が増えます(10×10 で機械ごとに 45 個)。存在の決まっていない区間は組に入れません(2 つずつの規則が扱う)。

**探索**:値の決まっていない順序の変数があれば、`cp.variable_selection` の規則でその中から選び、`o = 0`(下限)から試します。順序の変数が全て決まってから、開始時刻を選びます。全ての組の順序が決まれば、順序の伝播で開始は前の区間の直後まで詰まるので、開始を下限に置く枝はふつう失敗しません。

**正しさ**:どの解でも、存在する 2 つの区間はどちらかが先にあるので、$o_{ab}$ の 2 つの値で全ての解が分けられます(探索は完全なまま)。

**効果**:同じジョブショップ(既定の edge finding・dom/wdeg・再出発あり、30 秒)。

| 問題 | off(開始時刻で分ける) | on(順序で分ける) | 最適値 |
| --- | --- | --- | ---: |
| 6×6 seed 0・1 | 最適(0.00・0.02 s、267・1,907 ノード) | 最適(0.02・0.02 s、2,540・4,496 ノード) | 476・594 |
| 8×8 seed 0 | 暫定 656 | 最適(0.19 s、19,897 ノード) | 613 |
| 8×8 seed 1 | 最適(3.13 s、117,799 ノード) | 最適(0.22 s、13,009 ノード) | 703 |
| 10×10 seed 0 | 暫定 819 | 最適(2.05 s、59,410 ノード) | 808 |
| 10×10 seed 1 | 暫定 863 | 最適(1.45 s、66,629 ノード) | 794 |

小さな問題(6×6)では、順序の変数の分だけノードが増えます(時間はどちらも 0.02 秒以下)。8×8 から上では、開始時刻で分けると 30 秒で示せない問題を、1〜2 秒で示します。

## 実装との対応

| 手順 | ファイル |
| --- | --- |
| 時間窓を作り、下限と(反転して)上限を詰める | `crates/solver/engines/cp/src/prop/edge_finding.rs`(`edge_finding`・`raised_starts`) |
| 2 つずつの順序 | `prop/no_overlap.rs` |
| 後回しの待ち行列 | `engine.rs`(`Engine::propagate`)、`prop/mod.rs`(`Propagator::deferred`) |
| `cp.no_overlap`・`cp.precedence_branching` で伝播子と順序の変数を作る | `compile.rs`(`precedences`) |
| 順序の変数の伝播子 | `prop/precedence.rs`(`Precedence`) |
| 順序の変数を先に選ぶ・解から外す | `search.rs`(`State::choose`・`choose_among`・`solution`) |
