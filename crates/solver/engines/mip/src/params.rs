//! MIP エンジンのパラメータの宣言([`PARAMS`])。パラメータの唯一の情報源。
//!
//! 工夫の段は `auto`(エンジンが選ぶ)を既定にし、ベースと発展形を切り替えて比べられるようにする。
//! パラメータの値は [`MipConfig::from_params`] で解釈する(`auto` の解決もここ)。
//! 追加の手順は skill: add-parameter。解説ページは `docs/book/src/techniques/mip/`。

use std::borrow::Cow;

use wingopt_solver_api::{ParamKind, ParamSpec, ParamValue, ParamValues, Stability};

/// ノードの選び方の選択(`auto` は hybrid)。
pub(crate) const NODE_SELECTION: &str = "mip.node_selection";
/// 子ノードを親の最適基底から解き直すか。
pub(crate) const WARM_START: &str = "mip.warm_start";

/// MIP エンジンのパラメータ。
pub static PARAMS: [ParamSpec; 2] = [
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

/// 解釈済みの設定。
#[derive(Debug, Clone, Copy)]
pub(crate) struct MipConfig {
    pub(crate) node_selection: NodeSelection,
    pub(crate) warm_start: bool,
}

impl MipConfig {
    /// 検証済みのパラメータから設定を作り、`auto` をエンジンが選んだ値に置き換えた組を返す。
    pub(crate) fn from_params(params: &ParamValues) -> (Self, Vec<(&'static str, ParamValue)>) {
        let mut resolved = Vec::new();
        let node_selection = match params.choice(NODE_SELECTION) {
            Some("depth_first") => NodeSelection::DepthFirst,
            Some("best_first") => NodeSelection::BestFirst,
            Some("hybrid") => NodeSelection::Hybrid,
            _ => {
                resolved.push((NODE_SELECTION, ParamValue::Enum(Cow::Borrowed("hybrid"))));
                NodeSelection::Hybrid
            }
        };
        let warm_start = params.feature(WARM_START).unwrap_or(true);
        (
            Self {
                node_selection,
                warm_start,
            },
            resolved,
        )
    }
}
