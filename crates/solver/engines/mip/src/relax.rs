//! ノードの LP 緩和を解く([`solve_node`])。数値の失敗(枢軸が小さすぎる・反復の上限)なら、親の基底を捨てて
//! 最初から双対単体法で、それでも駄目なら主単体法で解き直す(MIP-5)。それでも解けなければ失敗を返し、
//! 探索はそのノードを「未解決」として残す(`branch.rs`)。LP の結末から探索の次の動きを決める([`after_lp`])のもここ。関連:`branch.rs`、wingopt-solver-lp の `solve_lp_from`。

use std::time::Instant;

use wingopt_solver_api::StopToken;
use wingopt_solver_lp::{
    LpAlgorithm, LpBasis, LpConfig, LpData, LpSolution, LpStatus, SimplexMethod, SimplexOptions,
    solve_lp_from,
};

use crate::branch::End;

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

/// LP 緩和を解いたあとの探索の動き。
pub(crate) enum Next {
    /// 緩和の解で枝刈り・暫定解・分枝を行う。
    Branch,
    /// このノードは実行不能なので捨てる。
    Skip,
    /// 解き直しても解けなかった(未解決として残す)。
    Unresolved,
    /// 探索を終える。
    Finish(End),
}

/// LP 緩和の結末 `status` から、次の動きを決める。`is_root` は根のノードか。
pub(crate) fn after_lp(status: LpStatus, is_root: bool) -> Next {
    match status {
        // 丸め誤差程度の違反は緩和の値と分枝には効かないので、最適と同じに扱う
        LpStatus::Optimal | LpStatus::OptimalInexact => Next::Branch,
        LpStatus::InfeasibleOrUnbounded | LpStatus::Unbounded if is_root => {
            Next::Finish(End::InfeasibleOrUnbounded)
        }
        // 部分問題の実行可能領域は根の部分集合なので、根が有界なら「実行不能か非有界」は実行不能を意味する
        LpStatus::Infeasible | LpStatus::InfeasibleOrUnbounded => Next::Skip,
        LpStatus::Unbounded => Next::Finish(End::Failed(
            "根が有界なのに部分問題が非有界になりました".to_owned(),
        )),
        LpStatus::Stopped(termination) => Next::Finish(End::Stopped(termination)),
        LpStatus::IterationLimit(reason) | LpStatus::Failed(reason) if is_root => {
            Next::Finish(End::Failed(format!("LP 緩和を解けませんでした:{reason}")))
        }
        LpStatus::IterationLimit(_) | LpStatus::Failed(_) => Next::Unresolved,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_relaxations_are_unresolved_except_at_the_root() {
        let failed = || LpStatus::Failed("枢軸が小さすぎます".to_owned());
        assert!(matches!(after_lp(failed(), false), Next::Unresolved));
        assert!(matches!(
            after_lp(LpStatus::IterationLimit(String::new()), false),
            Next::Unresolved
        ));
        assert!(matches!(
            after_lp(failed(), true),
            Next::Finish(End::Failed(_))
        ));
        assert!(matches!(after_lp(LpStatus::Infeasible, false), Next::Skip));
    }
}
