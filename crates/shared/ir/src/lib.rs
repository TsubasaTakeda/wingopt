//! wingopt-ir:モデラーとソルバーの契約となる中間表現(IR)の型。IR スキーマ版 3(列指向)。
//!
//! [`Model`] は変数・制約グループ・線形制約(CSR)・目的項(CSR)・辞書式レベルを、同じ型の値の
//! 配列(列)で持つ。線形以外の制約(大域制約・論理制約・区間)は [`GlobalConstraints`] と [`IntervalTable`] に置く。
//! 求解結果([`Solution`]、[`Status`]、[`Event`] など)もここで定義する。
//! 依存ルール:ワークスペース内の他クレートに依存しない。I/O と標準出力は行わない。
//!
//! ```
//! use wingopt_ir::{Model, VarKind};
//! let mut model = Model::default();
//! let x = model.vars.push(VarKind::Continuous, 0.0, 10.0).unwrap();
//! assert_eq!(model.vars.ub[x.index()], 10.0);
//! ```

mod discrete;
mod global;
mod id;
mod linear;
mod lists;
mod logic;
mod model;
mod objective;
mod result;
mod run;
mod scheduling;
#[cfg(feature = "serde")]
mod serde_float;
mod validate;
mod validate_global;
mod variable;

pub use discrete::{AllDifferentTable, ElementTable, TupleTable};
pub use global::GlobalConstraints;
pub use id::{ConstraintKind, ConstraintRef, GroupId, IntervalId, TermId, VarId};
pub use linear::{LinearBlock, LinearRow, SparseRows};
pub use lists::Lists;
pub use logic::{ClauseTable, IndicatorBlock, Literal};
pub use model::{GroupTable, Meta, Model, NameTable, SCHEMA_VERSION};
pub use objective::{Objective, ObjectiveLevel, Sense, TermTable};
pub use result::{LevelResult, Solution, Status, Termination, Violation, ViolationKind, gap};
pub use run::{Event, EventKind, RunInfo, VerifyMode};
pub use scheduling::{CumulativeTable, IntervalTable, NoOverlapTable};
pub use validate::IrError;
pub use variable::{VarKind, VarTable};
