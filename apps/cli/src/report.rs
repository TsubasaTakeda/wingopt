//! 求解結果一式([`RunResult`])を JSON に変換する。`wingopt solve` の出力形式はここで決まる。
//!
//! 関連:`run.rs`。形式の説明は `docs/book/src/reference/cli.md`。

use serde_json::{Value, json};

use crate::run::RunResult;

/// 結果を JSON に変換する。
pub fn to_json(result: &RunResult) -> Value {
    let o = &result.outcome;
    json!({
        "status": o.status,
        "termination": o.termination,
        "reason": o.reason,
        "solution": o.solution,
        "levels": o.levels,
        "work": o.stats.work,
        "nodes": o.stats.nodes,
        "violations": result.violations,
        "events": result.events,
        "run_info": result.info,
    })
}
