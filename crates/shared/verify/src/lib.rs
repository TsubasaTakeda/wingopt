//! wingopt-verify:解が IR モデルを満たすかを評価する検証器。
//!
//! [`check`] が変数の上下限・整数性・線形制約・線形以外の制約(大域制約・論理制約・スケジューリング)の違反を、
//! 無効グループを含む全グループについて評価し、検証にかかった時間とともに [`VerificationReport`] で返す。依存ルール:`wingopt-ir` だけに依存する。
//! ソルバーの内側では呼ばず、合成ルート(CLI・Python バインディング)から呼ぶ。
//!
//! ```
//! use wingopt_ir::{Model, Solution};
//! use wingopt_verify::{Tolerances, check};
//! let report = check(&Model::default(), &Solution::default(), &Tolerances::default()).unwrap();
//! assert!(report.violations.is_empty());
//! ```

mod check;
mod global;
mod report;
mod tolerance;

pub use check::{VerifyError, check};
pub use report::VerificationReport;
pub use tolerance::Tolerances;
pub use wingopt_ir::VerifyMode;
