//! 局所探索エンジンのパラメータの宣言([`PARAMS`])。パラメータの唯一の情報源。
//!
//! 値は [`LsConfig::from_params`] で解釈する。追加の手順は skill: add-parameter。
//! 解説ページは `docs/book/src/techniques/ls/`。

use wingopt_solver_api::{ParamKind, ParamSpec, ParamValue, ParamValues, Stability};

/// 反復回数の上限。
pub(crate) const ITERATIONS: &str = "ls.iterations";
/// 局所最小で制約の重みを増やすか。
pub(crate) const WEIGHTING: &str = "ls.weighting";

/// 反復回数の上限の既定値。
const DEFAULT_ITERATIONS: i64 = 100_000;

/// 局所探索エンジンのパラメータ。
pub static PARAMS: [ParamSpec; 2] = [
    ParamSpec {
        id: ITERATIONS,
        kind: ParamKind::Int {
            min: 1,
            max: i64::MAX,
        },
        default: ParamValue::Int(DEFAULT_ITERATIONS),
        summary: "反復回数の上限(1 反復で変数を 1 つ動かすか、制約の重みを変える)",
        doc: "局所探索は最適性を証明しないので、この上限か時間制限で止まる。止まったときの終了理由は iteration_limit。",
        since: "0.0.0",
        stability: Stability::Experimental,
    },
    ParamSpec {
        id: WEIGHTING,
        kind: ParamKind::Feature,
        default: ParamValue::Feature(true),
        summary: "局所最小で、違反している制約の重みを 1 増やす(breakout)",
        doc: "off なら局所最小で乱数の手を 1 つ打つ(ベース)。on なら違反している制約の重みを増やし、\
          重み付きの違反量の和の形を変えて局所最小から抜ける。",
        since: "0.0.0",
        stability: Stability::Experimental,
    },
];

/// 解釈済みの設定。
#[derive(Debug, Clone, Copy)]
pub(crate) struct LsConfig {
    pub(crate) iterations: u64,
    pub(crate) weighting: bool,
}

impl LsConfig {
    /// 検証済みのパラメータから設定を作る。
    pub(crate) fn from_params(params: &ParamValues) -> Self {
        let iterations = match params.get(ITERATIONS) {
            Some(ParamValue::Int(n)) => *n,
            _ => DEFAULT_ITERATIONS,
        };
        Self {
            iterations: u64::try_from(iterations).unwrap_or(1),
            weighting: params.feature(WEIGHTING).unwrap_or(true),
        }
    }
}
