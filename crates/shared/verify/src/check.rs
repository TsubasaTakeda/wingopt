//! 検証の本体 [`check`]。変数の上下限・整数性・線形制約を 1 回ずつ走査する。
//!
//! 関連:`tolerance.rs`(許容誤差)、`report.rs`(結果)。

use std::fmt;
use std::time::Instant;

use wingopt_ir::{
    Constraint, ConstraintId, Model, Solution, VarId, VarKind, Violation, ViolationKind,
};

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
    if solution.values.len() != model.variables.len() {
        return Err(VerifyError::LengthMismatch {
            variables: model.variables.len(),
            values: solution.values.len(),
        });
    }
    let mut violations = Vec::new();
    check_variables(model, solution, tol, &mut violations);
    check_constraints(model, solution, tol, &mut violations);
    Ok(VerificationReport {
        violations,
        elapsed_secs: start.elapsed().as_secs_f64(),
    })
}

fn check_variables(model: &Model, solution: &Solution, tol: &Tolerances, out: &mut Vec<Violation>) {
    let ids = (0..).map(VarId);
    for ((var, &x), id) in model.variables.iter().zip(&solution.values).zip(ids) {
        let mut push = |kind, amount| {
            out.push(Violation {
                kind,
                group: None,
                group_active: true,
                amount,
            });
        };
        if var.lb() - x > tol.feasibility {
            push(ViolationKind::LowerBound { var: id }, var.lb() - x);
        }
        if x - var.ub() > tol.feasibility {
            push(ViolationKind::UpperBound { var: id }, x - var.ub());
        }
        let fractional = (x - x.round()).abs();
        if var.kind() != VarKind::Continuous && fractional > tol.integrality {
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
    let ids = (0..).map(ConstraintId);
    for (constraint, id) in model.constraints.iter().zip(ids) {
        // Constraint は non_exhaustive。将来の制約種別は検証の実装を追加するまで評価しない
        let Constraint::Linear(c) = constraint else {
            continue;
        };
        let value = c.expr().evaluate(&solution.values);
        let amount = (c.lower() - value).max(value - c.upper());
        if amount > tol.feasibility {
            let group = c.group();
            out.push(Violation {
                kind: ViolationKind::Constraint { constraint: id },
                group: Some(group),
                group_active: model.groups[group.index()].active,
                amount,
            });
        }
    }
}
