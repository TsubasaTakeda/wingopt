//! LP エンジンのパラメータの宣言([`PARAMS`])。パラメータの唯一の情報源。
//!
//! アルゴリズムの段は `auto`(エンジンが選ぶ)を既定にし、ベースと発展形を切り替えて比べられるようにする。
//! 追加の手順は skill: add-parameter。解説ページは `docs/book/src/techniques/lp/`。

use std::borrow::Cow;

use wingopt_solver_api::{ParamKind, ParamSpec, ParamValue, Stability};

/// アルゴリズムの選択(`auto` は単体法)。
pub(crate) const ALGORITHM: &str = "lp.algorithm";
/// 内点法の方式の選択(`auto` はパス追跡法)。
pub(crate) const IPM_METHOD: &str = "lp.ipm.method";

/// LP エンジンのパラメータ。
pub static PARAMS: [ParamSpec; 3] = [
    ParamSpec {
        id: ALGORITHM,
        kind: ParamKind::Enum {
            choices: &["auto", "simplex", "ipm"],
        },
        default: ParamValue::Enum(Cow::Borrowed("auto")),
        summary: "LP のアルゴリズム(auto は simplex)",
        doc: "simplex は上下限付き変数の改訂単体法、ipm は内点法(方式は lp.ipm.method)。",
        since: "0.0.0",
        stability: Stability::Experimental,
    },
    ParamSpec {
        id: IPM_METHOD,
        kind: ParamKind::Enum {
            choices: &["auto", "affine_scaling", "path_following"],
        },
        default: ParamValue::Enum(Cow::Borrowed("auto")),
        summary: "内点法の方式(auto は path_following)",
        doc: "affine_scaling は主問題だけのアフィンスケーリング法(ベース)、path_following は主双対パス追跡法。",
        since: "0.0.0",
        stability: Stability::Experimental,
    },
    ParamSpec {
        id: "lp.presolve",
        kind: ParamKind::Feature,
        default: ParamValue::Feature(true),
        summary: "求解の前に前処理(presolve)でモデルを縮小する",
        doc: "冗長な制約や固定できる変数を取り除いてから解き始める。計画中で、まだ効果はない。",
        since: "0.0.0",
        stability: Stability::Planned,
    },
];
