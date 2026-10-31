//! LP エンジンのパラメータの宣言([`PARAMS`])。パラメータの唯一の情報源。
//!
//! 追加の手順は skill: add-parameter。解説ページは `docs/book/src/techniques/lp/`。

use wingopt_solver_api::{ParamKind, ParamSpec, ParamValue, Stability};

/// LP エンジンのパラメータ。
pub static PARAMS: [ParamSpec; 1] = [ParamSpec {
    id: "lp.presolve",
    kind: ParamKind::Feature,
    default: ParamValue::Feature(true),
    summary: "求解の前に前処理(presolve)でモデルを縮小する",
    doc: "冗長な制約や固定できる変数を取り除いてから単体法を始める。計画中で、まだ効果はない。",
    since: "0.0.0",
    stability: Stability::Planned,
}];
