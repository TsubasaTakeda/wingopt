//! CLI が使えるエンジンの一覧。エンジンを追加したらここに登録する。
//!
//! 関連:`run.rs`(ID でエンジンを選ぶ)、`params_cmd.rs`(全エンジンのパラメータを表示する)。

use wingopt_solver_api::SolverFactory;
use wingopt_solver_lp::LpFactory;

/// 既定のエンジン ID。
pub const DEFAULT_ENGINE: &str = "wingopt.lp";

/// 登録済みのエンジン。
pub fn all() -> [&'static dyn SolverFactory; 1] {
    [&LpFactory]
}

/// ID でエンジンを探す。
pub fn find(id: &str) -> Result<&'static dyn SolverFactory, String> {
    all().into_iter().find(|f| f.id() == id).ok_or_else(|| {
        let known: Vec<_> = all().iter().map(|f| f.id()).collect();
        format!("未知のエンジン {id}(登録済み: {})", known.join(", "))
    })
}
