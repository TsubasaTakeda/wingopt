//! MIP エンジンのパラメータの宣言([`PARAMS`])。パラメータの唯一の情報源。
//!
//! 工夫の段は `auto`(エンジンが選ぶ)を既定にし、ベースと発展形を切り替えて比べられるようにする。
//! エンジンが受け付けるのは、これに LP のパラメータ(`lp.*`。LP 緩和に効く)を同じ ID のまま足したもの([`ACCEPTED`])。
//! パラメータの値は [`MipConfig::from_params`] で解釈する(`auto` の解決もここ)。
//! 追加の手順は skill: add-parameter。解説ページは `docs/book/src/techniques/mip/`。

use std::borrow::Cow;
use std::sync::LazyLock;

use wingopt_solver_api::{ParamKind, ParamSpec, ParamValue, ParamValues, Stability};
use wingopt_solver_lp::LpConfig;

/// ノードの選び方の選択(`auto` は hybrid)。
pub(crate) const NODE_SELECTION: &str = "mip.node_selection";
/// 子ノードを親の最適基底から解き直すか。
pub(crate) const WARM_START: &str = "mip.warm_start";
/// 分枝する変数の選び方。
pub(crate) const BRANCHING: &str = "mip.branching";
/// 丸めのヒューリスティックを使うか。
pub(crate) const ROUNDING: &str = "mip.rounding";
/// 目的値の整数性で限界を切り上げるか。
pub(crate) const OBJECTIVE_INTEGRALITY: &str = "mip.objective_integrality";

/// MIP エンジンが受け付ける全てのパラメータ:MIP の [`PARAMS`] と、LP 緩和に渡す LP のパラメータ(ADR 0021)。
pub(crate) static ACCEPTED: LazyLock<Vec<ParamSpec>> = LazyLock::new(|| {
    PARAMS
        .iter()
        .chain(wingopt_solver_lp::PARAMS.iter())
        .cloned()
        .collect()
});

/// MIP エンジンのパラメータ。
pub static PARAMS: [ParamSpec; 5] = [
    ParamSpec {
        id: NODE_SELECTION,
        kind: ParamKind::Enum {
            choices: &["auto", "depth_first", "best_first", "hybrid"],
        },
        default: ParamValue::Enum(Cow::Borrowed("auto")),
        summary: "分枝限定法で次に調べるノードの選び方(auto は hybrid)",
        doc: "depth_first は最後に作ったノード(ベース)、best_first は LP 緩和の下界が最小のノード、hybrid は暫定解が\
          見つかるまで depth_first、見つかった後は best_first(発展形)。",
        since: "0.0.0",
        stability: Stability::Experimental,
    },
    ParamSpec {
        id: WARM_START,
        kind: ParamKind::Feature,
        default: ParamValue::Feature(true),
        summary: "子ノードの LP 緩和を、親の最適基底から双対単体法で解き直す",
        doc: "off なら毎回最初から解く(ベース)。on なら LP 緩和の presolve を切り、親の基底を受け渡す(ADR 0015)。",
        since: "0.0.0",
        stability: Stability::Experimental,
    },
    ParamSpec {
        id: BRANCHING,
        kind: ParamKind::Enum {
            choices: &["auto", "first", "most_fractional"],
        },
        default: ParamValue::Enum(Cow::Borrowed("auto")),
        summary: "分枝する変数の選び方(auto は most_fractional)",
        doc: "first は整数でない変数のうち添字が最小のもの(ベース)、most_fractional は分数部分が 0.5 に最も近いもの。",
        since: "0.0.0",
        stability: Stability::Experimental,
    },
    ParamSpec {
        id: ROUNDING,
        kind: ParamKind::Feature,
        default: ParamValue::Feature(true),
        summary: "丸めのヒューリスティック:各ノードの LP 解を丸め、実行可能なら暫定解にする",
        doc: "off なら暫定解は整数の LP 解だけ(ベース)。on なら整数変数を最も近い整数に丸めた点を試す(O(非ゼロの数))。",
        since: "0.0.0",
        stability: Stability::Experimental,
    },
    ParamSpec {
        id: OBJECTIVE_INTEGRALITY,
        kind: ParamKind::Feature,
        default: ParamValue::Feature(true),
        summary: "目的値が整数の刻みになる問題で、LP 緩和の限界を切り上げて枝刈りする",
        doc: "off なら限界は LP 緩和の値のまま(ベース)。on なら、整数変数の費用が全て整数で連続変数の費用が全て 0 のとき、\
          限界 z を c0 + ⌈z − c0⌉ に強める(c0 は目的の定数項)。",
        since: "0.0.0",
        stability: Stability::Experimental,
    },
];

/// 次に調べるノードの選び方。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NodeSelection {
    /// 最後に作ったノード(深さ優先)。
    DepthFirst,
    /// 下界が最小のノード(最良優先)。同点は後に作った方。
    BestFirst,
    /// 暫定解が見つかるまで深さ優先、見つかった後は最良優先。
    Hybrid,
}

/// 分枝する変数の選び方。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Branching {
    /// 整数でない変数のうち添字が最小のもの。
    First,
    /// 分数部分が 0.5 に最も近いもの。
    MostFractional,
}

/// 解釈済みの設定。
#[derive(Debug, Clone, Copy)]
pub(crate) struct MipConfig {
    pub(crate) node_selection: NodeSelection,
    pub(crate) warm_start: bool,
    pub(crate) branching: Branching,
    pub(crate) rounding: bool,
    pub(crate) objective_integrality: bool,
    /// LP 緩和の解き方(`lp.*` のパラメータ。解き直しでは presolve を切る)。
    pub(crate) lp: LpConfig,
}

impl MipConfig {
    /// 検証済みのパラメータから設定を作り、`auto` をエンジンが選んだ値に置き換えた組を返す(LP のものも含む)。
    pub(crate) fn from_params(params: &ParamValues) -> (Self, Vec<(&'static str, ParamValue)>) {
        let mut resolved = Vec::new();
        let (lp, lp_resolved) = LpConfig::from_params(params);
        let node_selection = match params.choice(NODE_SELECTION) {
            Some("depth_first") => NodeSelection::DepthFirst,
            Some("best_first") => NodeSelection::BestFirst,
            Some("hybrid") => NodeSelection::Hybrid,
            _ => {
                resolved.push((NODE_SELECTION, ParamValue::Enum(Cow::Borrowed("hybrid"))));
                NodeSelection::Hybrid
            }
        };
        let branching = match params.choice(BRANCHING) {
            Some("first") => Branching::First,
            Some("most_fractional") => Branching::MostFractional,
            _ => {
                resolved.push((
                    BRANCHING,
                    ParamValue::Enum(Cow::Borrowed("most_fractional")),
                ));
                Branching::MostFractional
            }
        };
        (
            Self {
                node_selection,
                warm_start: params.feature(WARM_START).unwrap_or(true),
                branching,
                rounding: params.feature(ROUNDING).unwrap_or(true),
                objective_integrality: params.feature(OBJECTIVE_INTEGRALITY).unwrap_or(true),
                lp,
            },
            resolved.into_iter().chain(lp_resolved).collect(),
        )
    }
}
