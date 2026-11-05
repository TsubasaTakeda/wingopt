# ソルバー技術解説

各エンジンのアルゴリズムとパラメータの解説です。パラメータを解説するページには `<!-- wingopt:param ID -->` の形の印を書き、ビルド時にその位置へパラメータの表が差し込まれます。安定性が `planned` 以外のパラメータは解説ページが必須です(`just docs-check` が検査)。

| ページ | 内容 |
| --- | --- |
| [LP:アルゴリズムの選び方と比べ方](lp/algorithms.md) | 単体法・内点法の切り替え、確かめ方と比べ方 |
| [LP:単体法](lp/simplex.md) | 上下限付き変数の改訂単体法(2 段階)。pricing(Bland・Dantzig・部分・Devex)と被約費用の更新 |
| [LP:基底の持ち方(疎な LU 分解)](lp/basis-factorization.md) | 単体法の基底を密な B⁻¹ か疎な LU 分解(Markowitz・積形式の更新)で持つ |
| [LP:双対単体法](lp/dual-simplex.md) | 双対実行可能性を保つ単体法。出る変数の選び方(実行不能量の最大・双対の最急辺)と基底からの解き直し |
| [LP:内点法](lp/ipm.md) | アフィンスケーリング法(ベース)・主双対パス追跡法・Mehrotra の予測子・修正子法 |
| [LP:内点法の初期点](lp/ipm-starting-point.md) | 主双対法の初期点(`ones`・Mehrotra の初期点) |
| [LP:内点法の上限の扱い](lp/ipm-upper-bounds.md) | 主双対法の上限を行で足すか、正規方程式の対角の項で扱うか |
| [LP:正規方程式の解き方](lp/normal-equations.md) | 内点法の正規方程式の解き方(密な Cholesky 分解・最小次数で並べ替えた疎な Cholesky 分解) |
| [LP:presolve](lp/presolve.md) | 前処理(固定変数・空の行・単一要素の行・空の列・冗長な行・強制される行)と postsolve |
| [LP:尺度の調整](lp/scaling.md) | 行と列の倍率で係数の大きさをそろえる(幾何平均・最大値) |
| [MIP:分枝変数の選び方と丸め](mip/branching-and-rounding.md) | 分枝変数の選び方(添字最小・最も分数的)・丸めのヒューリスティックと、全ての工夫の比較 |
| [MIP:上下限の伝播](mip/propagation.md) | ノードの上下限の伝播(行の取りうる範囲から上下限を詰める・暫定値より良い解の条件を目的の行として使う) |
| [MIP:暫定解を探すヒューリスティック](mip/heuristics.md) | ロックの無い向きへの丸め・整数変数を固定して連続変数の LP を解き直す・1-opt |
| [MIP:分枝限定法](mip/branch-and-bound.md) | 分枝限定法(LP 緩和・分枝・限定・正しさと有限性)とノードの選び方(深さ優先・最良優先) |
| [CP:伝播と探索](cp/propagation.md) | 取りうる値の集合の伝播(線形・all_different・element・table・節・指示制約・no_overlap・cumulative)と深さ優先の探索・最適化 |
| [CP:変数と値の選び方](cp/variable-selection.md) | 探索で分ける変数の選び方(番号の順・取りうる値が最少・dom/wdeg)と、最初に試す値(下限・真ん中・費用の下限が選ぶ値) |
| [CP:再出発](cp/restarts.md) | 失敗の数が Luby 列に達したら根に戻る |
| [CP:費用の上限と被覆の行](cp/cost-bound.md) | 目的の上限と費用の上限の行の下限を、k 個以上を 1 にする行ごとに安い組から足して強め、0-1 変数を固定する。下限が選ぶ変数から試す値の選び方 |
| [CP:大近傍探索](cp/lns.md) | 再出発のたびに、暫定解の変数の大半を固定して残りを小さな失敗の上限で探し、暫定解を早く良くする |
| [CP:スケジューリングの伝播と探索](cp/scheduling.md) | no_overlap の edge finding(区間の集まりと 1 つの区間の順序)・後回しの待ち行列・区間の組の順序で分ける探索 |
| [局所探索:制約の違反量を減らす](ls/local-search.md) | 違反量の重み付きの和を減らす局所探索(値の変更と入れ替え・breakout の重み・タブー・決まる変数) |
