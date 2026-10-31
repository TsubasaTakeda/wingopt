//! wingopt-solver-api:ソルバーのポート(エンジンと合成ルートの間の約束)。
//!
//! エンジンは [`SolverFactory`] と [`Solver`] を実装し、パラメータを [`ParamSpec`] で宣言する。
//! 合成ルートは [`ParamRegistry`] で設定を検証し、[`Capabilities`] を照合してから求解する。
//! 依存ルール:`wingopt-ir` だけに依存する。Log への変換は上位層の責務でここでは行わない。
//!
//! ```
//! use wingopt_solver_api::{NullObserver, StopToken};
//! let stop = StopToken::default();
//! assert!(!stop.is_stopped());
//! let _observer = NullObserver;
//! ```

mod capability;
mod error;
mod observer;
mod options;
mod param;
mod registry;
mod solver;

pub use capability::Capabilities;
pub use error::{ConfigError, Unsupported};
pub use observer::{NullObserver, Observer, RecordingObserver, StopToken};
pub use options::SolveOptions;
pub use param::{ParamKind, ParamSpec, ParamValue, Stability};
pub use registry::{ParamRegistry, ParamValues};
pub use solver::{SolveOutcome, SolveStats, Solver, SolverFactory};
