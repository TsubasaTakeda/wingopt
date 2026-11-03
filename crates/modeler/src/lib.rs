//! wingopt-modeler:IR モデルを組み立てる API。
//!
//! [`ModelBuilder`] で変数・制約グループ・制約(線形と、大域制約・論理制約・スケジューリング)・目的項・辞書式レベルを登録し、
//! [`ModelBuilder::build`] で名前の整合性を検査して `wingopt_ir::Model`(列指向)を作る。
//! 依存ルール:`wingopt-ir` だけに依存する(ソルバーには依存しない)。
//!
//! ```
//! use wingopt_ir::VarKind;
//! use wingopt_modeler::{LinearExpr, ModelBuilder};
//! let mut b = ModelBuilder::new();
//! let x = b.add_var("x", VarKind::Continuous, 0.0, 1.0).unwrap();
//! b.add_term("cost", &LinearExpr::from_terms([(x, 1.0)], 0.0)).unwrap();
//! b.add_level([("cost", 1.0)]);
//! assert_eq!(b.build().unwrap().vars.len(), 1);
//! ```

mod builder;
mod error;
mod expr;
mod global;

pub use builder::ModelBuilder;
pub use error::BuildError;
pub use expr::LinearExpr;
pub use global::LiteralArg;
