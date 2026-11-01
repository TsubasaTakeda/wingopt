//! LP エンジンのパラメータの宣言([`PARAMS`])。パラメータの唯一の情報源。
//!
//! アルゴリズムの段は `auto`(エンジンが選ぶ)を既定にし、ベースと発展形を切り替えて比べられるようにする。
//! パラメータの値は [`LpConfig::from_params`] で解釈する(`auto` の解決もここ)。
//! 追加の手順は skill: add-parameter。解説ページは `docs/book/src/techniques/lp/`。

use std::borrow::Cow;

use wingopt_solver_api::{ParamKind, ParamSpec, ParamValue, ParamValues, Stability};

pub use crate::ipm::Method as IpmMethod;
pub use crate::simplex::Pricing;

/// アルゴリズムの選択(`auto` は単体法)。
pub(crate) const ALGORITHM: &str = "lp.algorithm";
/// 単体法の pricing の選択(`auto` は dantzig)。
pub(crate) const SIMPLEX_PRICING: &str = "lp.simplex.pricing";
/// presolve の on / off。
pub(crate) const PRESOLVE: &str = "lp.presolve";
/// 内点法の方式の選択(`auto` は Mehrotra 法)。
pub(crate) const IPM_METHOD: &str = "lp.ipm.method";

/// LP エンジンのパラメータ。
pub static PARAMS: [ParamSpec; 4] = [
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
            choices: &["auto", "affine_scaling", "path_following", "mehrotra"],
        },
        default: ParamValue::Enum(Cow::Borrowed("auto")),
        summary: "内点法の方式(auto は mehrotra)",
        doc: "affine_scaling は主問題だけのアフィンスケーリング法(ベース)、path_following は σ 固定の主双対パス追跡法、\
              mehrotra は Mehrotra の予測子・修正子法。",
        since: "0.0.0",
        stability: Stability::Experimental,
    },
    ParamSpec {
        id: SIMPLEX_PRICING,
        kind: ParamKind::Enum {
            choices: &["auto", "bland", "dantzig"],
        },
        default: ParamValue::Enum(Cow::Borrowed("auto")),
        summary: "単体法の入る変数の選び方(auto は dantzig)",
        doc: "bland は添字最小の改善変数(ベース、巡回しない)、dantzig は被約費用が最大の変数(退化が続くと一時的に bland)。",
        since: "0.0.0",
        stability: Stability::Experimental,
    },
    ParamSpec {
        id: PRESOLVE,
        kind: ParamKind::Feature,
        default: ParamValue::Feature(true),
        summary: "求解の前に presolve でモデルを縮小する(固定変数・空の行・単一要素の行・空の列)",
        doc: "等価な変換で変数と行を減らしてから解き、解を元の変数へ戻す。on / off は手動で選ぶ。",
        since: "0.0.0",
        stability: Stability::Experimental,
    },
];

/// LP のアルゴリズム。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LpAlgorithm {
    /// 上下限付き変数の改訂単体法(入る変数の選び方つき)。
    Simplex(Pricing),
    /// 内点法(方式つき)。
    Ipm(IpmMethod),
}

/// LP の解き方の設定(パラメータを解釈したもの)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LpConfig {
    /// アルゴリズム。
    pub algorithm: LpAlgorithm,
    /// presolve を使うか。
    pub presolve: bool,
}

impl Default for LpConfig {
    fn default() -> Self {
        Self {
            algorithm: LpAlgorithm::Simplex(Pricing::Dantzig),
            presolve: true,
        }
    }
}

impl LpConfig {
    /// 検証済みのパラメータから設定を作り、`auto` をエンジンが選んだ値に置き換えた組を返す。
    #[must_use]
    pub fn from_params(params: &ParamValues) -> (Self, Vec<(&'static str, ParamValue)>) {
        let mut resolved = Vec::new();
        let mut resolve = |id: &'static str, auto: &'static str| -> &'static str {
            match params.choice(id) {
                Some("auto") | None => {
                    resolved.push((id, ParamValue::Enum(Cow::Borrowed(auto))));
                    auto
                }
                Some(other) => PARAMS
                    .iter()
                    .find(|p| p.id == id)
                    .and_then(|p| match p.kind {
                        ParamKind::Enum { choices } => {
                            choices.iter().copied().find(|c| *c == other)
                        }
                        _ => None,
                    })
                    .unwrap_or(auto),
            }
        };
        let algorithm = match resolve(ALGORITHM, "simplex") {
            "ipm" => LpAlgorithm::Ipm(match resolve(IPM_METHOD, "mehrotra") {
                "affine_scaling" => IpmMethod::AffineScaling,
                "path_following" => IpmMethod::PathFollowing,
                _ => IpmMethod::Mehrotra,
            }),
            _ => LpAlgorithm::Simplex(match resolve(SIMPLEX_PRICING, "dantzig") {
                "bland" => Pricing::Bland,
                _ => Pricing::Dantzig,
            }),
        };
        let presolve = params.feature(PRESOLVE).unwrap_or(true);
        (
            Self {
                algorithm,
                presolve,
            },
            resolved,
        )
    }
}
