//! ノードの LP 緩和を解く([`solve_node`])。数値の失敗(枢軸が小さすぎる・反復の上限)なら、親の基底を捨てて
//! 最初から双対単体法で、それでも駄目なら主単体法で解き直す(MIP-5)。それでも解けなければ失敗を返し、
//! 探索はそのノードを「未解決」として残す(`branch.rs`)。関連:`branch.rs`、wingopt-solver-lp の `solve_lp_from`。

use std::time::Instant;

use wingopt_solver_api::StopToken;
use wingopt_solver_lp::{
    LpAlgorithm, LpBasis, LpConfig, LpData, LpSolution, LpStatus, SimplexMethod, SimplexOptions,
    solve_lp_from,
};

/// ノードの緩和を解いた結果と、使った反復回数の合計(解き直した分も含む)。
pub(crate) struct NodeLp {
    pub(crate) lp: LpSolution,
    pub(crate) iterations: u64,
}

/// 緩和 `relaxation` を `warm` から解く。数値で失敗したら、開始の基底と単体法の種類を変えて解き直す。
pub(crate) fn solve_node(
    relaxation: &LpData,
    config: &LpConfig,
    warm: Option<&LpBasis>,
    stop: &StopToken,
    deadline: Option<Instant>,
) -> NodeLp {
    let mut lp = solve_lp_from(relaxation, config, warm, stop, deadline, |_, _| {});
    let mut iterations = lp.iterations;
    for retry in fallbacks(config, warm.is_some()) {
        if !failed(&lp.status) {
            break;
        }
        lp = solve_lp_from(relaxation, &retry, None, stop, deadline, |_, _| {});
        iterations += lp.iterations;
    }
    NodeLp { lp, iterations }
}

/// 数値の失敗(解き直す価値がある結末)か。
fn failed(status: &LpStatus) -> bool {
    matches!(status, LpStatus::IterationLimit(_) | LpStatus::Failed(_))
}

/// 解き直しの設定の列:基底から始めていたなら同じ設定で最初から、単体法なら主単体法でも最初から。
fn fallbacks(config: &LpConfig, warm: bool) -> impl Iterator<Item = LpConfig> {
    let cold = warm.then_some(*config);
    let primal = match config.algorithm {
        LpAlgorithm::Simplex(options) if options.method != SimplexMethod::Primal => {
            let mut primal = *config;
            primal.algorithm = LpAlgorithm::Simplex(SimplexOptions {
                method: SimplexMethod::Primal,
                ..options
            });
            Some(primal)
        }
        _ => None,
    };
    cold.into_iter().chain(primal)
}
