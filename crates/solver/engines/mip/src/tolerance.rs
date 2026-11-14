//! MIP エンジンの許容誤差。リテラルを散らさず、ここに集める。
//!
//! 関連:`branch.rs`(整数性の判定と枝刈り)。

/// 整数性の許容誤差:`|x − round(x)|` がこれ以下なら整数とみなす(検証器の既定 1e-6 に合わせる)。
pub(crate) const INTEGRALITY: f64 = 1e-6;

/// 枝刈りの許容誤差(相対):緩和の値が `暫定値 − PRUNE · (1 + |暫定値|)` 以上なら、その先に改善は無いとみなす。
pub(crate) const PRUNE: f64 = 1e-9;

/// 目的関数の係数が整数かの許容誤差(絶対):`|c − round(c)|` がこれ以下なら整数とみなす。
pub(crate) const OBJECTIVE_INTEGRALITY: f64 = 1e-9;

/// 限界を切り上げる前に引く量:LP 緩和の丸めの誤差(例:5.0000001)で、整数の限界を 1 つ上げてしまわないため。
pub(crate) const BOUND_ROUNDING: f64 = 1e-6;

/// 上下限の伝播の許容誤差(相対):行の取りうる範囲が上下限からこれだけ外れたら実行不能とみなし、連続変数の詰めた上下限もこれだけ
/// 緩める(丸めの誤差で LP 緩和が解けなくならないため)。
pub(crate) const PROPAGATION_FEASIBILITY: f64 = 1e-7;

/// 上下限の伝播で、連続変数の上下限を詰める最小の幅(相対)。これより小さな変化は捨てる(少しずつ詰まり続けるのを防ぐ)。
pub(crate) const PROPAGATION_MIN_CHANGE: f64 = 1e-3;

/// 丸めた点が上下限と制約を満たすかの許容誤差(相対):`v ≥ l − ε (1 + |l|)` など。
pub(crate) const ROUNDING_FEASIBILITY: f64 = 1e-9;

/// 固定して解き直すヒューリスティック(`mip.fix_and_resolve`)を、根のほかに試すノードの間隔。
pub(crate) const FIX_AND_RESOLVE_INTERVAL: u64 = 100;

/// 分枝変数の点数(増え幅の積)で、増え幅を下から抑える値(片方の子の増え幅が 0 でも比べられるように)。
pub(crate) const SCORE_EPSILON: f64 = 1e-6;
/// 強い分枝で子が実行不能だったときの増え幅(その変数で分枝すれば、片方の子がすぐに捨てられる)。
pub(crate) const INFEASIBLE_GAIN: f64 = 1e30;
/// 信頼度分枝:擬似費用が両方の向きでこの回数以上記録されていれば、強い分枝をしない。
pub(crate) const RELIABILITY: u32 = 8;
/// 信頼度分枝:1 ノードで強い分枝を試す変数の数の上限(擬似費用の点数の上位から)。
pub(crate) const STRONG_CANDIDATES: usize = 8;
/// 信頼度分枝:強い分枝の反復回数の予算(ほかの LP の反復回数に対する百分率)。超えるほど信頼できる回数を減らす。
pub(crate) const STRONG_ITERATION_PERCENT: u64 = 50;
/// 信頼度分枝:強い分枝の反復回数の予算に足す回数(探索の初めの、ほかの反復がまだ少ないときの分)。
pub(crate) const STRONG_ITERATION_OFFSET: u64 = 1000;

/// 飛び込み(`mip.diving`)を、根のほかに試すノードの間隔。
pub(crate) const DIVE_INTERVAL: u64 = 200;
/// 飛び込みで固定する変数の数の上限(1 回の飛び込みで解く LP の数の上限)。
pub(crate) const DIVE_DEPTH: usize = 1000;

/// RINS を試すノードの間隔(暫定解が変わったノードでも試す)。
pub(crate) const RINS_INTERVAL: u64 = 200;

/// RINS の部分問題の分枝限定法のノードの上限。
pub(crate) const RINS_NODES: u64 = 500;

/// RINS で初めに固定する整数変数の割合の下限。LP 緩和の解と暫定解で値が同じ変数がこれより少なければ、違う変数からも
/// 無作為に選んで固定する。
pub(crate) const RINS_FIXED: f64 = 0.5;

/// RINS の部分問題ごとに、固定する割合を増やす・減らす量。
pub(crate) const RINS_FIXED_STEP: f64 = 0.1;

/// RINS で固定する割合の範囲。
pub(crate) const RINS_FIXED_RANGE: (f64, f64) = (0.3, 0.95);

/// RINS で良い解が見つからなかったときに、試す間隔を 2 倍にする回数の上限(最大で `RINS_INTERVAL` の 4 倍)。
pub(crate) const RINS_MAX_BACKOFF: u32 = 2;

/// 飛び込みが行き詰まったときに前の歩へ戻る回数の上限(1 回の飛び込みあたり)。
pub(crate) const DIVE_BACKTRACKS: usize = 50;

/// 「ちょうど 1 つが 1」の組を行の中で組として扱うときに、行に無くてよい組の変数の数(係数 0 の項は行に現れない)。
pub(crate) const GROUP_MISSING: usize = 2;

/// 暫定解が無い間に飛び込みを試すノードの間隔(暫定解が見つかってからは `DIVE_INTERVAL`)。
pub(crate) const DIVE_INTERVAL_FIRST: u64 = 10;

/// 切除平面とみなす破れの量(係数が ±1 の行なので絶対値)。
pub(crate) const CUT_VIOLATION: f64 = 1e-4;

/// 根で切除平面を足しては解き直す回数の上限(在庫の経路の切除平面は、ロットサイジング 10 × 20 で 18 回ほど伸び続けた)。
pub(crate) const CUT_ROUNDS: usize = 30;

/// 1 回に足す切除平面の数の上限。
pub(crate) const CUTS_PER_ROUND: usize = 200;

/// 根の切除平面を続ける、1 回あたりの緩和の値の伸びの下限(`1 + |値|` に掛ける)。
pub(crate) const CUT_MIN_GAIN: f64 = 1e-6;
/// 根の切除平面:緩和の値が続けてこの回数伸びなければ止める。
pub(crate) const CUT_STALL_ROUNDS: usize = 3;

/// クリークの切除平面の衝突グラフに、全ての組を結ぶ「高々 1 つが 1」の行の変数の数の上限(組の数は 2 乗で増える)。
pub(crate) const CLIQUE_ROW_LIMIT: usize = 128;

/// 被覆の切除平面の持ち上げで、重みが部分和 `μ_h` 以上かを比べる相対の許容(係数を大きくする側なので小さく取る)。
pub(crate) const LIFT_TOLERANCE: f64 = 1e-9;

/// 混合整数丸めの切除平面で、破られる切除平面が出ないときに足し合わせる行の数の上限。
pub(crate) const MIR_AGGREGATIONS: usize = 6;

/// 混合整数丸めの切除平面の基にする行・足し合わせる行の長さの上限。
pub(crate) const MIR_ROW_LIMIT: usize = 500;

/// 混合整数丸めの切除平面で試す δ の数の上限(良かったものを 2・4・8 で割ったものは別に試す)。
pub(crate) const MIR_DELTAS: usize = 8;

/// 混合整数丸めで使う、右辺を δ で割った端数の範囲(0 か 1 に近いと切除平面が弱く、数値も危うい)。
pub(crate) const MIR_MIN_FRAC: f64 = 0.05;
/// 同上の上限。
pub(crate) const MIR_MAX_FRAC: f64 = 0.999;

/// 混合整数丸めの切除平面の係数の幅(最大 / 最小)の上限。これより小さい係数は上下限で外す。
pub(crate) const MIR_MAX_DYNAMISM: f64 = 1e6;

/// 混合整数丸めの切除平面とみなす効率(破れの量 / 係数の長さ)の下限。
pub(crate) const MIR_MIN_EFFICACY: f64 = 1e-4;

/// 混合整数丸めの小さな量の判定と、右辺を緩める幅(`1 + |右辺|` に掛ける)。
pub(crate) const MIR_SAFETY: f64 = 1e-9;

/// 在庫の経路の切除平面とみなす破れの量(`1 + 1〜l 期の需要の和` に掛ける)。
pub(crate) const PATH_VIOLATION: f64 = 1e-6;

/// 割り当て型の対称性を確かめる手間(列の数 × 制約の非零の数)の上限。
pub(crate) const SYMMETRY_WORK_LIMIT: usize = 50_000_000;

/// 固定と伝播で良い解が見つからなかったときに倍にする、試す間隔の上限(ノード)。
pub(crate) const FIX_PROPAGATE_MAX_INTERVAL: u64 = 640;

/// 根の切除平面を最後に残す、左辺と右辺の差の上限(これより余裕のある切除平面は捨てる)。
pub(crate) const CUT_TIGHT: f64 = 1e-6;

/// RINS の部分問題で使ってよい LP の反復回数の合計(元の探索の反復回数に対する百分率)。(良い解が見つからなかった
/// 部分問題の分, 全ての分)。良い解を見つける間は多く使う(ジョブショップ)が、見つけても小さな改善だけの問題
/// (施設配置)で手間が膨らまないように全体も抑える。
pub(crate) const RINS_ITERATION_PERCENT: (u64, u64) = (10, 30);

/// `mip.mir_cuts = auto`:根で試した混合整数丸めの切除平面を残す、根の LP 緩和の値の上がり幅の下限(足す前の値の
/// 絶対値に対する割合)。ベンチの問題では、一般化割当が 0.9〜3.3%(残すと速い)、施設配置が 0.6% 以下(残すと遅い)。
pub(crate) const MIR_AUTO_MIN_GAIN: f64 = 0.0075;

/// `mip.restart`:暫定解が出発時の値からこの割合(× (1 + |値|))以上良くなったら、締め直して探索をやり直す。
pub(crate) const RESTART_GAIN: f64 = 0.1;
/// `mip.restart`:やり直す回数の上限(暫定解が少しずつ良くなる問題で、木を捨て続けないように)。
pub(crate) const RESTART_LIMIT: u32 = 8;
/// 係数を締める余裕の下限(係数の大きさ + 1 に対する割合)。これより小さな余裕では締めない。
pub(crate) const COEFFICIENT_MIN_ROOM: f64 = 1e-6;

/// `mip.reduced_cost_fixing`:これより絶対値の小さな被約費用では詰めない(0 とみなす。双対の許容誤差程度)。
pub(crate) const REDUCED_COST_MIN: f64 = 1e-7;
