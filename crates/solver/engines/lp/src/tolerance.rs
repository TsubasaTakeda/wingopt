//! LP エンジンの許容誤差と反復の上限。数値のリテラルはここにだけ置く(`crates/solver/CLAUDE.md`)。
//!
//! 値はすべて絶対誤差。検証器の既定(1e-6)より十分小さくし、最適解が検証を通るようにする。
//! 関連:`simplex.rs`、`ratio.rs`、`pricing.rs`。

/// 基底変数が上下限をこれ以上外れたら実行不能とみなす量。
pub(crate) const PRIMAL_FEASIBILITY: f64 = 1e-9;
/// 被約費用がこれより小さければ改善しないとみなす量。
pub(crate) const DUAL_FEASIBILITY: f64 = 1e-9;
/// 枢軸の成分がこれより小さければ枢軸に選ばない。
pub(crate) const PIVOT: f64 = 1e-9;

/// 反復回数の安全上限(数値的な問題で止まらない場合の歯止め)。
pub(crate) fn iteration_cap(rows: usize, vars: usize) -> u64 {
    100 * (rows + vars) as u64 + 10_000
}

/// 内点法の収束判定に使う相対誤差(主・双対の残差と双対ギャップ)。
pub(crate) const IPM_TOLERANCE: f64 = 1e-9;
/// アフィンスケーリング法の歩幅:境界までの距離に掛ける割合(1 未満で内点に留まる)。
pub(crate) const AFFINE_STEP_FRACTION: f64 = 0.9;
/// アフィンスケーリング法で、等式のずれを直す補正を同じ分解で繰り返す回数の上限(反復改良)。
pub(crate) const AFFINE_CORRECTION_ROUNDS: usize = 3;
/// アフィンスケーリング法で、目的は収束したのに等式のずれが残るとき、ずれがこれまでの最小のこの割合より小さく
/// なれば「減っている」とみなす(減り続ける間は補正を続ける)。
pub(crate) const AFFINE_PROGRESS: f64 = 0.5;
/// アフィンスケーリング法で、ずれが減らない反復がこれを超えて続いたら、ずれを直すのを諦めて止める。
pub(crate) const AFFINE_UNBALANCED_LIMIT: u32 = 5;
/// パス追跡法の歩幅:境界までの距離に掛ける割合。
pub(crate) const PATH_STEP_FRACTION: f64 = 0.99;
/// パス追跡法の中心化の係数 σ(固定)。0 に近いほど目的へ、1 に近いほど中心パスへ向かう。
pub(crate) const PATH_CENTERING: f64 = 0.1;
/// 内点法の反復回数の上限。
pub(crate) const IPM_ITERATION_CAP: u64 = 5_000;
/// 値がこれを超えたら発散とみなす(実行不能か非有界の可能性)。
pub(crate) const IPM_DIVERGENCE: f64 = 1e12;
/// Cholesky 分解の対角がこれ以下なら、その向きを捨てる(とても大きな値に置き換える)。
pub(crate) const CHOLESKY_TINY_PIVOT: f64 = 1e-30;
/// 小さな対角を置き換える大きな値。
pub(crate) const CHOLESKY_HUGE_PIVOT: f64 = 1e64;
/// 疎な Cholesky 分解の密な塊を更新するとき、溜めておく密なベクトルの束の大きさ(バイト。L2 キャッシュに載る大きさ)。
pub(crate) const OUTER_BATCH_BYTES: usize = 256 * 1024;

/// 最適と申告してよい、元の問題での上下限と制約の違反の最大(絶対値)。検証器の既定 1e-6 の半分にし、
/// 最適と申告した解が必ず検証を通るようにする(`run.rs` の最後の検査)。
pub(crate) const OPTIMAL_FEASIBILITY: f64 = 5e-7;
/// `OPTIMAL_FEASIBILITY` を超えても、違反 ÷ (1 + |破った側の上下限|) がこれ以下なら丸め誤差程度とみなし、
/// 「最適だが微小な違反がある」(`OptimalInexact`)と申告する。超えたらエラー。
pub(crate) const INEXACT_FEASIBILITY: f64 = 1e-6;

/// presolve で「等しい」「範囲が空でない」とみなす誤差。
pub(crate) const PRESOLVE_TOLERANCE: f64 = 1e-9;

/// LU 分解の閾値つき部分ピボット:枢軸は、その列の最大の絶対値のこの割合以上のものから選ぶ(小さいほど疎さを優先)。
pub(crate) const LU_PIVOT_THRESHOLD: f64 = 0.1;
/// LU 分解の後の積形式の更新(eta)がこの数たまったら、eta の非ゼロが少なくても基底を分解し直す(丸めの誤差を捨てる。
/// ふだんは eta の非ゼロの合計が LU の非ゼロを超えたときに分解し直す。ADR 0022)。
pub(crate) const REFACTOR_INTERVAL: usize = 300;

/// 渡された基底の B⁻¹ を作るとき(LU 分解の枢軸を選ぶときも)、枢軸がこれより小さければ特異とみなす。
pub(crate) const SINGULAR_PIVOT: f64 = 1e-11;
/// LU 分解で解くとき、右辺の非ゼロが行の数の 1 / これ 以下なら、非ゼロになりうる枢軸だけをたどって解く(超疎)。
pub(crate) const HYPERSPARSE_DIVISOR: usize = 10;
/// LU 分解の核で、残りの行列の非ゼロの割合がこれ % を超えたら、密な消去(部分ピボット)に切り替える。
pub(crate) const LU_DENSE_PERCENT: usize = 30;

/// Dantzig の規則で、進まない(退化した)枢軸がこれだけ続いたら Bland の規則に切り替える。
pub(crate) const DEGENERATE_BEFORE_BLAND: u32 = 50;

/// 双対単体法の費用の摂動の大きさ(`(1 + |c_j|)` に掛ける)。`DUAL_FEASIBILITY` より十分大きく、目的値への影響は
/// 小さくする(摂動を外したあとの主単体法の仕上げは、ふつう数反復で済む)。
pub(crate) const DUAL_PERTURBATION: f64 = 5e-7;

/// 双対の最急辺の重み `‖(B⁻¹)_r‖²` の下限(更新の丸め誤差で 0 や負にならないようにする)。
pub(crate) const STEEPEST_EDGE_MIN_WEIGHT: f64 = 1e-12;

/// Devex で、入る変数の持っていた重みが正確な重みのこれ倍を超えたら、基準の枠組みを張り直す(重みを 1 に戻す)。
pub(crate) const DEVEX_RESET_RATIO: f64 = 3.0;

/// 主単体法の候補の一覧(`lp.simplex.candidate_list`):全ての列を調べたときに残す候補の数。
pub(crate) const CANDIDATES_KEPT: usize = 32;
/// 候補の一覧から選び続ける反復の上限(これを超えるか一覧が空になれば、全ての列を調べ直す)。
pub(crate) const CANDIDATES_REFRESH: u32 = 16;

/// 候補の一覧(`lp.simplex.candidate_list = auto`)を使う、行の平均の非ゼロの数の下限。
pub(crate) const CANDIDATE_LIST_ROW_NONZEROS: usize = 32;
/// 候補の一覧の Devex で、枢軸行を作る手間(触れる行の非ゼロの合計)が列の数のこれ分の 1 以下なら、枢軸行で全ての
/// 重みを更新する(より重ければ一覧の変数だけ)。
pub(crate) const CHEAP_PIVOT_ROW: usize = 4;

/// 部分 pricing で列を分ける区間の数。
pub(crate) const PARTIAL_PRICING_SEGMENTS: usize = 8;
/// 被約費用を更新する方式で、単体乗数から計算し直す間隔(反復回数)。
pub(crate) const REDUCED_COST_REFRESH: u64 = 100;
/// 幾何平均による尺度の調整を繰り返す回数。
pub(crate) const GEOMETRIC_SCALING_PASSES: usize = 4;
