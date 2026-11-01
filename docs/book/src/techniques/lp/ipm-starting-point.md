# LP:内点法の初期点

主双対法(パス追跡法・Mehrotra 法)の初期点の選び方です。記号は [LP:内点法](ipm.md) と同じです($M z = b$、$z \ge 0$ の形、双対変数 $y$、双対スラック $s$)。

```mermaid
flowchart LR
    choice{"lp.ipm.starting_point"} -- ones --> ones["z = e, y = 0, s = e"]
    choice -- mehrotra --> least["最小ノルムの解<br/>(M Mᵀ の分解 1 回)"]
    least --> shift["正の側へずらす"]
    shift --> balance["相補性をそろえる"]
```

この図の読み方:`ones` はすべて 1 の点から始めます。`mehrotra` は等式に近い点を求めてから、内点になるようにずらします。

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
