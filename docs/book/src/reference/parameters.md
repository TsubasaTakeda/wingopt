# パラメータ一覧

<!-- このファイルは `just gen-docs` が `wingopt params --format md` から生成する。手で編集しない。 -->

全エンジンの登録パラメータです。安定性が `planned` のものは宣言だけで、まだ効果はありません。

## wingopt.lp

| ID | 型 | 既定値 | 範囲 | 安定性 | 追加版 | 説明 |
| --- | --- | --- | --- | --- | --- | --- |
| `lp.algorithm` | enum | `auto` | `auto \| simplex \| ipm` | experimental | 0.0.0 | LP のアルゴリズム(auto は simplex) |
| `lp.ipm.method` | enum | `auto` | `auto \| affine_scaling \| path_following \| mehrotra` | experimental | 0.0.0 | 内点法の方式(auto は mehrotra) |
| `lp.ipm.starting_point` | enum | `auto` | `auto \| ones \| mehrotra` | experimental | 0.0.0 | 主双対内点法の初期点(auto は mehrotra) |
| `lp.ipm.linear_solver` | enum | `auto` | `auto \| dense \| sparse` | experimental | 0.0.0 | 内点法の正規方程式の解き方(auto は sparse) |
| `lp.ipm.upper_bounds` | enum | `auto` | `auto \| rows \| implicit` | experimental | 0.0.0 | 主双対内点法の、両側に上下限のある変数の上限の扱い(auto は implicit) |
| `lp.simplex.method` | enum | `auto` | `auto \| primal \| dual` | experimental | 0.0.0 | 単体法の種類(auto は dual。費用が全て 0 の LP では primal) |
| `lp.simplex.pricing` | enum | `auto` | `auto \| bland \| dantzig \| partial \| devex` | experimental | 0.0.0 | 単体法の入る変数の選び方(auto は devex) |
| `lp.simplex.dual_pricing` | enum | `auto` | `auto \| largest_infeasibility \| steepest_edge` | experimental | 0.0.0 | 双対単体法の出る変数の選び方(auto は steepest_edge) |
| `lp.simplex.dual_ratio` | enum | `auto` | `auto \| textbook \| harris \| bound_flipping` | experimental | 0.0.0 | 双対単体法の比の検定(auto は textbook) |
| `lp.simplex.candidate_list` | enum | `auto` | `auto \| off \| on` | experimental | 0.0.0 | 主単体法の dantzig・devex で、改善する変数を区間ごとに集めた上位の候補を一覧に残し、次の数反復は一覧の中から選ぶ(auto は行の平均の非ゼロが 32 以上なら on) |
| `lp.simplex.dual_perturbation` | feature | `on` | `on \| off` | experimental | 0.0.0 | 双対単体法で退化した枢軸が続いたら、費用を摂動して同点を崩す(off は Bland の規則に切り替える) |
| `lp.simplex.factorization` | enum | `auto` | `auto \| dense_inverse \| lu` | experimental | 0.0.0 | 単体法の基底の持ち方(auto は lu) |
| `lp.simplex.reduced_costs` | enum | `auto` | `auto \| recompute \| update` | experimental | 0.0.0 | 単体法の被約費用の求め方(auto は主単体法なら recompute、双対単体法なら update) |
| `lp.scaling` | enum | `auto` | `auto \| off \| geometric \| equilibration` | experimental | 0.0.0 | 係数の尺度の調整(auto は geometric) |
| `lp.presolve` | feature | `on` | `on \| off` | experimental | 0.0.0 | 求解の前に presolve でモデルを縮小する(固定変数・空の行・単一要素の行・空の列) |
| `lp.presolve.redundant_rows` | feature | `on` | `on \| off` | experimental | 0.0.0 | presolve で冗長な行(変数の上下限から常に満たされる行)を消す |
| `lp.presolve.forcing_rows` | feature | `on` | `on \| off` | experimental | 0.0.0 | presolve で強制される行(上下限ぎりぎりでしか満たせない行)の変数を固定する |
| `lp.presolve.parallel_rows` | feature | `on` | `on \| off` | experimental | 0.0.0 | presolve で平行な行(項が定数倍の 2 行)を 1 行にまとめる |

## wingopt.mip

| ID | 型 | 既定値 | 範囲 | 安定性 | 追加版 | 説明 |
| --- | --- | --- | --- | --- | --- | --- |
| `mip.node_selection` | enum | `auto` | `auto \| depth_first \| best_first \| hybrid` | experimental | 0.0.0 | 分枝限定法で次に調べるノードの選び方(auto は hybrid) |
| `mip.warm_start` | feature | `on` | `on \| off` | experimental | 0.0.0 | 子ノードの LP 緩和を、親の最適基底から双対単体法で解き直す |
| `mip.branching` | enum | `auto` | `auto \| first \| most_fractional \| pseudocost \| reliability` | experimental | 0.0.0 | 分枝する変数の選び方(auto は reliability) |
| `mip.rounding` | feature | `on` | `on \| off` | experimental | 0.0.0 | 丸めのヒューリスティック:各ノードの LP 解を丸め、実行可能なら暫定解にする |
| `mip.lock_rounding` | feature | `on` | `on \| off` | experimental | 0.0.0 | ロックの丸め:各ノードの LP 解の整数変数を、行を新たに破らない向きに丸め、実行可能なら暫定解にする |
| `mip.fix_and_resolve` | feature | `on` | `on \| off` | experimental | 0.0.0 | 固定して解き直す:根と一定のノードごとに、整数変数を丸めて固定し、連続変数の LP を解いて暫定解を探す |
| `mip.one_opt` | feature | `on` | `on \| off` | experimental | 0.0.0 | 1-opt:ヒューリスティックで見つけた点の整数変数を 1 つずつ、行を破らない限り目的が良くなる向きへ動かす |
| `mip.fix_propagate` | feature | `on` | `on \| off` | experimental | 0.0.0 | LP を解き直さずに、LP 緩和の値の大きい整数変数から順に固定して上下限を伝播し、実行可能解を探す |
| `mip.diving` | feature | `on` | `on \| off` | experimental | 0.0.0 | 飛び込み:根と一定のノードごとに、分数の整数変数を 1 つずつ切り上げて固定し、伝播して LP を解き直す |
| `mip.dive_backtracking` | feature | `on` | `on \| off` | experimental | 0.0.0 | 飛び込みで切り上げも切り下げも駄目なら前の歩へ戻り、暫定解が無い間は飛び込みを 10 ノードごとに試す |
| `mip.rins` | feature | `on` | `on \| off` | experimental | 0.0.0 | RINS:暫定解があるとき、LP 緩和の解と暫定解で値が同じ整数変数を固定し、残りを小さな分枝限定法で解く |
| `mip.objective_integrality` | feature | `on` | `on \| off` | experimental | 0.0.0 | 目的値が整数の刻みになる問題で、LP 緩和の限界を切り上げて枝刈りする |
| `mip.propagation` | feature | `on` | `on \| off` | experimental | 0.0.0 | ノードの上下限の伝播:行の取りうる範囲から変数の上下限を詰め、LP を解く前に実行不能なノードを捨てる |
| `mip.cover_cuts` | feature | `off` | `on \| off` | experimental | 0.0.0 | 根で、0-1 変数だけの行から被覆の切除平面(被覆 C の全ては 1 にできない)を足して LP 緩和を締める |
| `mip.clique_probing` | feature | `on` | `on \| off` | experimental | 0.0.0 | クリークの衝突グラフに、根で 0-1 変数を 1 つずつ 1 に固定して伝播し、0 に決まった変数との衝突を足す |
| `mip.cover_lifting` | feature | `on` | `on \| off` | experimental | 0.0.0 | 被覆の切除平面で、被覆の外の変数に、重みが被覆の重い方から h 個の和以上なら係数 h を付ける(持ち上げ) |
| `mip.clique_cuts` | enum | `auto` | `auto \| off \| on` | experimental | 0.0.0 | 根で、両方を 1 にできない 0-1 のリテラルの組(衝突グラフ)からクリークの切除平面を足して LP 緩和を締める(auto では、「ちょうど 1 つが 1」の組を 2 つ丸ごと含む行があれば足す) |
| `mip.mir_cuts` | enum | `auto` | `auto \| off \| on` | experimental | 0.0.0 | 根で、行(か連続変数を消すように足し合わせた数本の行)から混合整数丸めの切除平面を足して LP 緩和を締める(auto では、在庫の経路が無ければ根で試し、根の限界が 0.75% 以上上がれば残す) |
| `mip.path_cuts` | feature | `on` | `on \| off` | experimental | 0.0.0 | 根で、在庫の行の経路(ロットサイジングなど)から (l, S) 不等式を足して LP 緩和を締める(経路が無い問題では何もしない) |
| `mip.symmetry` | feature | `on` | `on \| off` | experimental | 0.0.0 | 列(色・箱)を入れ替えても変わらない割り当て型の表を見つけ、行 v の列 v より後ろの変数を 0 に固定して対称性を崩す |
| `mip.symmetry_rows` | feature | `on` | `on \| off` | experimental | 0.0.0 | 割り当て型の対称性を崩すとき、列の並びの行(列 c を使う行より前に列 c − 1 が使われる)も足す |
| `mip.restart` | feature | `on` | `on \| off` | experimental | 0.0.0 | 暫定解が出発時より 10% 以上良くなったら、暫定値で上下限と 0-1 変数の係数を締めた問題を根から解き直す |
| `mip.reduced_cost_fixing` | feature | `on` | `on \| off` | experimental | 0.0.0 | 暫定解があれば、ノードの LP 緩和の被約費用で、整数変数を動かせる幅を詰める |
| `mip.exactly_one` | feature | `on` | `on \| off` | experimental | 0.0.0 | 上下限の伝播で、「ちょうど 1 つが 1」の 0-1 変数の組の寄与を、1 になる 1 つの変数の係数として扱う |
| `lp.algorithm` | enum | `auto` | `auto \| simplex \| ipm` | experimental | 0.0.0 | LP のアルゴリズム(auto は simplex) |
| `lp.ipm.method` | enum | `auto` | `auto \| affine_scaling \| path_following \| mehrotra` | experimental | 0.0.0 | 内点法の方式(auto は mehrotra) |
| `lp.ipm.starting_point` | enum | `auto` | `auto \| ones \| mehrotra` | experimental | 0.0.0 | 主双対内点法の初期点(auto は mehrotra) |
| `lp.ipm.linear_solver` | enum | `auto` | `auto \| dense \| sparse` | experimental | 0.0.0 | 内点法の正規方程式の解き方(auto は sparse) |
| `lp.ipm.upper_bounds` | enum | `auto` | `auto \| rows \| implicit` | experimental | 0.0.0 | 主双対内点法の、両側に上下限のある変数の上限の扱い(auto は implicit) |
| `lp.simplex.method` | enum | `auto` | `auto \| primal \| dual` | experimental | 0.0.0 | 単体法の種類(auto は dual。費用が全て 0 の LP では primal) |
| `lp.simplex.pricing` | enum | `auto` | `auto \| bland \| dantzig \| partial \| devex` | experimental | 0.0.0 | 単体法の入る変数の選び方(auto は devex) |
| `lp.simplex.dual_pricing` | enum | `auto` | `auto \| largest_infeasibility \| steepest_edge` | experimental | 0.0.0 | 双対単体法の出る変数の選び方(auto は steepest_edge) |
| `lp.simplex.dual_ratio` | enum | `auto` | `auto \| textbook \| harris \| bound_flipping` | experimental | 0.0.0 | 双対単体法の比の検定(auto は textbook) |
| `lp.simplex.candidate_list` | enum | `auto` | `auto \| off \| on` | experimental | 0.0.0 | 主単体法の dantzig・devex で、改善する変数を区間ごとに集めた上位の候補を一覧に残し、次の数反復は一覧の中から選ぶ(auto は行の平均の非ゼロが 32 以上なら on) |
| `lp.simplex.dual_perturbation` | feature | `on` | `on \| off` | experimental | 0.0.0 | 双対単体法で退化した枢軸が続いたら、費用を摂動して同点を崩す(off は Bland の規則に切り替える) |
| `lp.simplex.factorization` | enum | `auto` | `auto \| dense_inverse \| lu` | experimental | 0.0.0 | 単体法の基底の持ち方(auto は lu) |
| `lp.simplex.reduced_costs` | enum | `auto` | `auto \| recompute \| update` | experimental | 0.0.0 | 単体法の被約費用の求め方(auto は主単体法なら recompute、双対単体法なら update) |
| `lp.scaling` | enum | `auto` | `auto \| off \| geometric \| equilibration` | experimental | 0.0.0 | 係数の尺度の調整(auto は geometric) |
| `lp.presolve` | feature | `on` | `on \| off` | experimental | 0.0.0 | 求解の前に presolve でモデルを縮小する(固定変数・空の行・単一要素の行・空の列) |
| `lp.presolve.redundant_rows` | feature | `on` | `on \| off` | experimental | 0.0.0 | presolve で冗長な行(変数の上下限から常に満たされる行)を消す |
| `lp.presolve.forcing_rows` | feature | `on` | `on \| off` | experimental | 0.0.0 | presolve で強制される行(上下限ぎりぎりでしか満たせない行)の変数を固定する |
| `lp.presolve.parallel_rows` | feature | `on` | `on \| off` | experimental | 0.0.0 | presolve で平行な行(項が定数倍の 2 行)を 1 行にまとめる |

## wingopt.cp

| ID | 型 | 既定値 | 範囲 | 安定性 | 追加版 | 説明 |
| --- | --- | --- | --- | --- | --- | --- |
| `cp.cost_bound` | enum | `auto` | `auto \| linear \| cardinality \| shared` | experimental | 0.0.0 | 目的の上限と、係数が 0 以上の費用の上限の行の、左辺の下限の求め方(auto は shared) |
| `cp.lns` | enum | `auto` | `auto \| off \| random \| graph \| mixed` | experimental | 0.0.0 | 再出発のたびに、暫定解の変数の大半を固定して残りを探す(大近傍探索。auto は mixed) |
| `cp.shift_costs` | feature | `on` | `on \| off` | experimental | 0.0.0 | 費用の上限の行の下限(cardinality・shared)で、割当の等式ごとに費用を最小の費用だけずらす |
| `cp.value_selection` | enum | `auto` | `auto \| lower \| middle \| objective` | experimental | 0.0.0 | 分けた変数で最初に試す値(auto は objective) |
| `cp.all_different` | enum | `auto` | `auto \| forward_checking \| hall_intervals` | experimental | 0.0.0 | all_different の伝播の強さ(auto は forward_checking) |
| `cp.variable_selection` | enum | `auto` | `auto \| input_order \| first_fail \| dom_wdeg` | experimental | 0.0.0 | 探索で分ける変数の選び方(auto は dom_wdeg) |
| `cp.restart_interval` | enum | `auto` | `auto \| luby \| geometric \| hybrid` | experimental | 0.0.0 | 再出発までの失敗の数の伸ばし方(auto は hybrid) |
| `cp.restart_stall` | feature | `on` | `on \| off` | experimental | 0.0.0 | 暫定解が見つかったあと、続けて 8 回の再出発(大近傍探索を含む)で良くならなければ、以後は再出発しない |
| `cp.restarts` | feature | `on` | `on \| off` | experimental | 0.0.0 | 失敗の数が上限(`cp.restart_interval` で伸ばす)に達したら根に戻って探し直す |
| `cp.no_overlap` | enum | `auto` | `auto \| pairwise \| edge_finding` | experimental | 0.0.0 | no_overlap の伝播の強さ(auto は edge_finding) |
| `cp.precedence_branching` | feature | `on` | `on \| off` | experimental | 0.0.0 | no_overlap の常に存在する区間の組ごとに順序の 0-1 変数を足し、開始時刻より先に順序で分ける |

## wingopt.ls

| ID | 型 | 既定値 | 範囲 | 安定性 | 追加版 | 説明 |
| --- | --- | --- | --- | --- | --- | --- |
| `ls.iterations` | int | `100000` | `1..=9223372036854775807` | experimental | 0.0.0 | 反復回数の上限(1 反復で変数を 1 つ動かすか、制約の重みを変える) |
| `ls.weighting` | feature | `on` | `on \| off` | experimental | 0.0.0 | 局所最小で、違反している制約の重みを 1 増やす(breakout) |
