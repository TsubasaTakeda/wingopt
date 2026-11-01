//! MIP エンジンのパラメータの宣言([`PARAMS`])。パラメータの唯一の情報源。
//!
//! 工夫の段は `auto`(エンジンが選ぶ)を既定にし、ベースと発展形を切り替えて比べられるようにする。
//! パラメータの値は [`MipConfig::from_params`] で解釈する(`auto` の解決もここ)。
//! 追加の手順は skill: add-parameter。解説ページは `docs/book/src/techniques/mip/`。

use std::borrow::Cow;

use wingopt_solver_api::{ParamKind, ParamSpec, ParamValue, ParamValues, Stability};

/// ノードの選び方の選択(`auto` は最良優先)。
pub(crate) const NODE_SELECTION: &str = "mip.node_selection";

/// MIP エンジンのパラメータ。
pub static PARAMS: [ParamSpec; 1] = [ParamSpec {
    id: NODE_SELECTION,
    kind: ParamKind::Enum {
        choices: &["auto", "depth_first", "best_first"],
    },
    default: ParamValue::Enum(Cow::Borrowed("auto")),
    summary: "分枝限定法で次に調べるノードの選び方(auto は best_first)",
    doc: "depth_first は最後に作ったノード(ベース)、best_first は LP 緩和の下界が最小のノード(発展形)。",
    since: "0.0.0",
    stability: Stability::Experimental,
}];

/// 次に調べるノードの選び方。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NodeSelection {
    /// 最後に作ったノード(深さ優先)。
    DepthFirst,
    /// 下界が最小のノード(最良優先)。同点は後に作った方。
    BestFirst,
}

/// 解釈済みの設定。
#[derive(Debug, Clone, Copy)]
pub(crate) struct MipConfig {
    pub(crate) node_selection: NodeSelection,
}

impl MipConfig {
    /// 検証済みのパラメータから設定を作り、`auto` をエンジンが選んだ値に置き換えた組を返す。
    pub(crate) fn from_params(params: &ParamValues) -> (Self, Vec<(&'static str, ParamValue)>) {
        let mut resolved = Vec::new();
        let node_selection = match params.choice(NODE_SELECTION) {
            Some("depth_first") => NodeSelection::DepthFirst,
            Some("best_first") => NodeSelection::BestFirst,
            _ => {
                resolved.push((
                    NODE_SELECTION,
                    ParamValue::Enum(Cow::Borrowed("best_first")),
                ));
                NodeSelection::BestFirst
            }
        };
        (Self { node_selection }, resolved)
    }
}
