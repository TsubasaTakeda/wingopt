//! 検証の本体 [`check`]。変数の上下限・整数性・線形制約を 1 回ずつ走査し、線形以外の制約は `global.rs` で評価する。
//!
//! 関連:`tolerance.rs`(許容誤差)、`report.rs`(結果)。

use std::fmt;
use std::time::Instant;

use wingopt_ir::{ConstraintRef, Model, Solution, VarId, VarKind, Violation, ViolationKind};

use crate::global::check_global;
use crate::{Tolerances, VerificationReport};

/// 検証を始められないときのエラー。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VerifyError {
    /// 解の値の数が変数の数と一致しない。
    LengthMismatch {
        /// モデルの変数の数。
        variables: usize,
        /// 解の値の数。
        values: usize,
    },
}

impl fmt::Display for VerifyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::LengthMismatch { variables, values } => {
                write!(
                    f,
                    "解の値の数 {values} が変数の数 {variables} と一致しません"
                )
            }
        }
    }
}

impl std::error::Error for VerifyError {}

/// 解 `solution` がモデル `model` を満たすかを、無効グループを含む全グループについて評価する。
///
/// 変数の違反は常に `group_active = true`(解の誤り)として扱う。
///
/// # Errors
///
/// 解の値の数が変数の数と一致しない場合。
pub fn check(
    model: &Model,
    solution: &Solution,
    tol: &Tolerances,
) -> Result<VerificationReport, VerifyError> {
    let start = Instant::now();
    if solution.values.len() != model.vars.len() {
        return Err(VerifyError::LengthMismatch {
            variables: model.vars.len(),
            values: solution.values.len(),
        });
    }
    let mut violations = Vec::new();
    check_variables(model, solution, tol, &mut violations);
    check_constraints(model, solution, tol, &mut violations);
    check_global(model, &solution.values, tol, &mut violations);
    Ok(VerificationReport {
        violations,
        elapsed_secs: start.elapsed().as_secs_f64(),
    })
}

fn check_variables(model: &Model, solution: &Solution, tol: &Tolerances, out: &mut Vec<Violation>) {
    let vars = &model.vars;
    let ids = (0..).map(VarId);
    for ((i, &x), id) in solution.values.iter().enumerate().zip(ids) {
        let (lb, ub) = (vars.lb[i], vars.ub[i]);
        let mut push = |kind, amount| {
            out.push(Violation {
                kind,
                group: None,
                group_active: true,
                amount,
            });
        };
        if lb - x > tol.feasibility {
            push(ViolationKind::LowerBound { var: id }, lb - x);
        }
        if x - ub > tol.feasibility {
            push(ViolationKind::UpperBound { var: id }, x - ub);
        }
        let fractional = (x - x.round()).abs();
        if vars.kind[i] != VarKind::Continuous && fractional > tol.integrality {
            push(ViolationKind::Integrality { var: id }, fractional);
        }
    }
}

fn check_constraints(
    model: &Model,
    solution: &Solution,
    tol: &Tolerances,
    out: &mut Vec<Violation>,
) {
    let linear = &model.linear;
    for (i, index) in (0..linear.len()).zip(0u32..) {
        let row = linear.row(i);
        let value = linear.rows.evaluate(i, &solution.values);
        let amount = (row.lower - value).max(value - row.upper);
        if amount > tol.feasibility {
            out.push(Violation {
                kind: ViolationKind::Constraint {
                    constraint: ConstraintRef::linear(index),
                },
                group: Some(row.group),
                group_active: model.groups.active[row.group.index()],
                amount,
            });
        }
    }
}
