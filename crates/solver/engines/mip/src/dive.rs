//! 飛び込み(`mip.diving`):ノードの LP 緩和の解から、分数の整数変数を 1 つずつ切り上げて固定し、上下限を伝播して
//! LP を前の基底から解き直すことを、解が整数になるまで繰り返す。実行不能になったら、その歩で固定した変数を
//! 切り下げに変えて続ける。切り下げも駄目なら、切り下げを試していない前の歩まで戻ってそちらを試す
//! (`mip.dive_backtracking`。戻る回数に上限を置く)。実行可能解を探すだけの 0-1 の問題(n クイーン・時刻添字型の
//! RCPSP)で、丸めでは届かない解を見つける(MIP-11・LP-15)。説明は `docs/book/src/techniques/mip/heuristics.md`。
//! 関連:`heuristic.rs`(呼ぶ側)。

use std::time::Instant;

use wingopt_solver_api::StopToken;
use wingopt_solver_lp::{LpBasis, LpConfig, LpData, LpStatus, solve_lp_from};

use crate::node::Solved;
use crate::propagate::Propagator;
use crate::tolerance::{DIVE_DEPTH, INTEGRALITY};

/// 飛び込みの結果:見つけた点と、LP の反復回数の合計。
pub(crate) struct Dived {
    pub(crate) point: Option<Vec<f64>>,
    pub(crate) iterations: u64,
}

/// 飛び込みの状態:固定した上下限、LP 緩和の解と基底。
#[derive(Clone)]
struct State {
    lower: Vec<f64>,
    upper: Vec<f64>,
    x: Vec<f64>,
    basis: Option<LpBasis>,
}

/// 戻れる歩:固定した変数、切り下げを試したか、固定する前の状態。
struct Step {
    var: usize,
    down: bool,
    before: State,
}

/// `start` から飛び込む。LP は `config`(基底を受け渡せるよう presolve を切ったもの)で解く。行き詰まったら
/// 前の歩へ合わせて `backtracks` 回まで戻る(0 なら戻らない)。
pub(crate) fn dive(
    data: &LpData,
    integer: &[bool],
    propagator: &Propagator,
    start: &Solved<'_>,
    config: &LpConfig,
    backtracks: usize,
    (stop, deadline): (&StopToken, Option<Instant>),
) -> Dived {
    let mut lp_data = data.clone();
    let mut now = State {
        lower: start.lower.to_vec(),
        upper: start.upper.to_vec(),
        x: start.x.to_vec(),
        basis: start.basis.cloned(),
    };
    let mut result = Dived {
        point: None,
        iterations: 0,
    };
    let mut steps: Vec<Step> = Vec::new();
    let mut left = backtracks;
    let mut descend = |state: &State, j: usize, up: bool, result: &mut Dived| -> Option<State> {
        lp_data.lower.clone_from(&state.lower);
        lp_data.upper.clone_from(&state.upper);
        let value = if up {
            state.x[j].ceil()
        } else {
            state.x[j].floor()
        };
        if !fix(&mut lp_data, propagator, data, j, value, up) {
            return None;
        }
        let (x, basis) = resolve(
            &lp_data,
            config,
            state.basis.as_ref(),
            stop,
            deadline,
            result,
        )?;
        Some(State {
            lower: lp_data.lower.clone(),
            upper: lp_data.upper.clone(),
            x,
            basis,
        })
    };
    for _ in 0..DIVE_DEPTH {
        // 切り上げまでの距離が最も小さい分数の整数変数(0-1 なら 1 に最も近いもの)
        let Some(j) = (0..now.x.len())
            .filter(|&j| integer[j] && (now.x[j] - now.x[j].round()).abs() > INTEGRALITY)
            .min_by(|&a, &b| {
                (now.x[a].ceil() - now.x[a])
                    .total_cmp(&(now.x[b].ceil() - now.x[b]))
                    .then(a.cmp(&b))
            })
        else {
            // 全て整数:この点が実行可能解(整数変数は丸めた値)
            let mut point = now.x;
            for (v, _) in point.iter_mut().zip(integer).filter(|(_, i)| **i) {
                *v = v.round();
            }
            result.point = Some(point);
            return result;
        };
        // 切り上げ、駄目なら切り下げ
        let next = descend(&now, j, true, &mut result)
            .map(|s| (s, false))
            .or_else(|| descend(&now, j, false, &mut result).map(|s| (s, true)));
        if let Some((next, down)) = next {
            if backtracks > 0 {
                steps.push(Step {
                    var: j,
                    down,
                    before: now,
                });
            }
            now = next;
            continue;
        }
        // 行き詰まった:切り下げを試していない歩まで戻り、そちらを試す
        loop {
            let Some(back) = steps.pop() else {
                return result;
            };
            if back.down {
                continue;
            }
            if left == 0 {
                return result;
            }
            left -= 1;
            if let Some(next) = descend(&back.before, back.var, false, &mut result) {
                steps.push(Step { down: true, ..back });
                now = next;
                break;
            }
        }
    }
    result
}

/// 変数 `j` を `value` に寄せて固定し(`up` なら下限、そうでなければ上限)、上下限を伝播する。空になれば false。
fn fix(
    lp: &mut LpData,
    propagator: &Propagator,
    data: &LpData,
    j: usize,
    value: f64,
    up: bool,
) -> bool {
    if up {
        lp.lower[j] = value;
    } else {
        lp.upper[j] = value;
    }
    if lp.lower[j] > lp.upper[j] {
        return false;
    }
    propagator.propagate(data, &mut lp.lower, &mut lp.upper, Some(&[j]), None)
}

/// LP を `basis` から解き直す。最適なら (解, 基底)。
fn resolve(
    lp: &LpData,
    config: &LpConfig,
    basis: Option<&LpBasis>,
    stop: &StopToken,
    deadline: Option<Instant>,
    result: &mut Dived,
) -> Option<(Vec<f64>, Option<LpBasis>)> {
    let solved = solve_lp_from(lp, config, basis, stop, deadline, |_, _| {});
    result.iterations += solved.iterations;
    matches!(solved.status, LpStatus::Optimal | LpStatus::OptimalInexact)
        .then_some((solved.x, solved.basis))
}

#[cfg(test)]
mod tests {
    use super::dive;
    use crate::node::Solved;
    use crate::propagate::Propagator;
    use wingopt_ir::{Model, ObjectiveLevel, TermId, VarId, VarKind};
    use wingopt_solver_api::StopToken;
    use wingopt_solver_lp::{LpConfig, LpData, LpStatus, solve_lp_from};

    /// 0-1 変数 a(pick)・b(other)・c(left)・d(right)・g(gate):a + b = 1、c + d = a、c = d、a − 0.1 g ≤ 0.9。目的 −a + 0.5 g の LP 緩和は a = 0.9。
    /// 飛び込みは a(1 に最も近い)を 1 に固定し(g = 1)、次の c は 1 でも 0 でも c + d = 1・c = d を満たせない。
    /// a を 0 に戻せば b = 1、c = d = 0 で整数になる。
    fn model() -> LpData {
        let mut m = Model::default();
        let v: Vec<VarId> = (0..5)
            .map(|_| m.vars.push(VarKind::Binary, 0.0, 1.0).unwrap())
            .collect();
        let (pick, other, left, right, gate) = (v[0], v[1], v[2], v[3], v[4]);
        let rows = m.groups.push("rows").unwrap();
        m.linear
            .push(rows, [(pick, 1.0), (other, 1.0)], 0.0, 1.0, 1.0)
            .unwrap();
        m.linear
            .push(
                rows,
                [(left, 1.0), (right, 1.0), (pick, -1.0)],
                0.0,
                0.0,
                0.0,
            )
            .unwrap();
        m.linear
            .push(rows, [(left, 1.0), (right, -1.0)], 0.0, 0.0, 0.0)
            .unwrap();
        m.linear
            .push(
                rows,
                [(pick, 1.0), (gate, -0.1)],
                0.0,
                f64::NEG_INFINITY,
                0.9,
            )
            .unwrap();
        m.objective
            .terms
            .push("obj", [(pick, -1.0), (gate, 0.5)], 0.0)
            .unwrap();
        m.objective.levels.push(ObjectiveLevel {
            weights: vec![(TermId(0), 1.0)],
        });
        LpData::from_model(&m).unwrap()
    }

    #[test]
    fn backtracking_recovers_from_a_dead_end() {
        let data = model();
        let integer = vec![true; 5];
        let mut config = LpConfig::default();
        config.presolve.enabled = false;
        let stop = StopToken::default();
        let root = solve_lp_from(&data, &config, None, &stop, None, |_, _| {});
        assert_eq!(root.status, LpStatus::Optimal);
        assert!((root.x[0] - 0.9).abs() < 1e-6, "{:?}", root.x);
        let start = Solved {
            lower: &data.lower,
            upper: &data.upper,
            x: &root.x,
            value: 0.0,
            basis: root.basis.as_ref(),
        };
        let propagator = Propagator::new(&data, &integer, true);
        let run = |backtracks| {
            dive(
                &data,
                &integer,
                &propagator,
                &start,
                &config,
                backtracks,
                (&stop, None),
            )
            .point
        };
        assert!(run(0).is_none());
        let point = run(1).expect("前の歩へ戻れば整数の点が見つかる");
        assert_eq!(point, vec![0.0, 1.0, 0.0, 0.0, 0.0]);
    }
}
