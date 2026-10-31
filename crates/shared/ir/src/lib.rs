//! wingopt-ir:モデラーとソルバーの契約となる中間表現(IR)の型。
//!
//! 変数・線形式・制約グループ・辞書式目的からなる [`Model`] と、求解結果([`Solution`]、
//! [`Status`]、[`Event`] など)を定義する。依存ルール:ワークスペース内の他クレートに依存しない。
//! I/O と標準出力は行わない(`crates/shared/clippy.toml` で禁止)。外部依存は任意の `serde` のみ。
//!
//! ```
//! use wingopt_ir::{Variable, VarKind};
//! let x = Variable::new("x", VarKind::Continuous, 0.0, 10.0).unwrap();
//! assert_eq!(x.ub(), 10.0);
//! ```

mod constraint;
mod error;
mod expr;
mod id;
mod model;
mod objective;
mod result;
mod run;
#[cfg(feature = "serde")]
mod serde_float;
mod variable;

pub use constraint::{Constraint, ConstraintGroup, LinearConstraint};
pub use error::IrError;
pub use expr::LinearExpr;
pub use id::{ConstraintId, GroupId, TermId, VarId};
pub use model::{Model, SCHEMA_VERSION};
pub use objective::{Objective, ObjectiveLevel, ObjectiveTerm, Sense};
pub use result::{LevelResult, Solution, Status, Termination, Violation, ViolationKind, gap};
pub use run::{Event, EventKind, RunInfo, VerifyMode};
pub use variable::{VarKind, Variable};
