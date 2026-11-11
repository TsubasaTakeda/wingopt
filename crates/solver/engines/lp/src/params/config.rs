//! パラメータを解釈した設定 [`LpConfig`]。`auto` の解決(エンジンが選んだ値)もここで行う。
//!
//! 設定は工夫ごとの小さな型(単体法・内点法・presolve・scaling)に分ける。`Default` はエンジンの既定(`auto` を
//! 解決したもの)と同じで、MIP の LP 緩和もこれを使う。関連:`mod.rs`(宣言)、`../run.rs`(使う側)。

use std::borrow::Cow;

use wingopt_solver_api::{ParamKind, ParamValue, ParamValues};

use super::{
    ALGORITHM, IPM_LINEAR_SOLVER, IPM_METHOD, IPM_STARTING_POINT, IPM_UPPER_BOUNDS, PARAMS,
    PRESOLVE, PRESOLVE_FORCING_ROWS, PRESOLVE_PARALLEL_ROWS, PRESOLVE_REDUNDANT_ROWS, SCALING,
    SIMPLEX_CANDIDATE_LIST, SIMPLEX_DUAL_PERTURBATION, SIMPLEX_DUAL_PRICING, SIMPLEX_DUAL_RATIO,
    SIMPLEX_FACTORIZATION, SIMPLEX_METHOD, SIMPLEX_PRICING, SIMPLEX_REDUCED_COSTS,
};
use crate::ipm::{LinearSolver, Method as IpmMethod, StartingPoint, UpperBounds};
use crate::prepare::Scaling;
use crate::simplex::{DualPricing, DualRatio, Factorization, Pricing, ReducedCosts, SimplexMethod};

/// 単体法の設定。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SimplexOptions {
    /// 主単体法か双対単体法か。
    pub method: SimplexMethod,
    /// 費用が全て 0 の LP では、双対単体法の代わりに主単体法で解くか(`lp.simplex.method = auto` のとき)。
    pub primal_if_zero_cost: bool,
    /// 入る変数の選び方(主単体法)。
    pub pricing: Pricing,
    /// 入る変数の候補の一覧を持つか(主単体法の dantzig・devex。`None` なら行の密さで決める)。
    pub candidate_list: Option<bool>,
    /// 出る変数の選び方(双対単体法)。
    pub dual_pricing: DualPricing,
    /// 比の検定(双対単体法)。
    pub dual_ratio: DualRatio,
    /// 退化した枢軸が続いたら費用を摂動するか(双対単体法。false なら Bland の規則に切り替える)。
    pub dual_perturbation: bool,
    /// 被約費用の求め方。
    pub reduced_costs: ReducedCosts,
    /// 基底の持ち方。
    pub factorization: Factorization,
}

/// 内点法の設定。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IpmOptions {
    /// 方式。
    pub method: IpmMethod,
    /// 主双対法の初期点。
    pub starting_point: StartingPoint,
    /// 正規方程式の解き方。
    pub linear_solver: LinearSolver,
    /// 両側の上限の扱い(主双対法)。
    pub upper_bounds: UpperBounds,
}

/// LP のアルゴリズム。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LpAlgorithm {
    /// 上下限付き変数の改訂単体法。
    Simplex(SimplexOptions),
    /// 内点法。
    Ipm(IpmOptions),
}

/// presolve の設定。`enabled` が false なら、どの規則も使わない。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PresolveOptions {
    /// presolve を使うか(基本の 4 つの規則)。
    pub enabled: bool,
    /// 選べる規則。
    pub rules: PresolveRules,
}

/// presolve の選べる規則(基本の 4 つの規則に足すもの)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PresolveRules {
    /// 冗長な行を消すか。
    pub redundant_rows: bool,
    /// 強制される行の変数を固定するか。
    pub forcing_rows: bool,
    /// 平行な行を 1 行にまとめるか。
    pub parallel_rows: bool,
}

/// LP の解き方の設定(パラメータを解釈したもの)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LpConfig {
    /// アルゴリズム。
    pub algorithm: LpAlgorithm,
    /// presolve。
    pub presolve: PresolveOptions,
    /// 係数の尺度の調整。
    pub scaling: Scaling,
}

impl Default for LpConfig {
    fn default() -> Self {
        Self::from_params(&ParamValues::default()).0
    }
}

/// 被約費用の求め方。双対単体法は毎反復で枢軸行を作るので更新が安い。主単体法の部分 pricing・bland は一部の列しか
/// 調べないので計算し直す。dantzig・devex の auto は、候補の一覧を使うかで解くときに決める(LP-14)。
fn reduced_costs(
    params: &ParamValues,
    (method, pricing): (SimplexMethod, Pricing),
    resolve: &mut impl FnMut(&'static str, &'static str) -> &'static str,
) -> ReducedCosts {
    let auto = matches!(params.choice(SIMPLEX_REDUCED_COSTS), Some("auto") | None);
    if auto
        && method == SimplexMethod::Primal
        && matches!(pricing, Pricing::Dantzig | Pricing::Devex)
    {
        return ReducedCosts::Auto;
    }
    let default = if method == SimplexMethod::Dual {
        "update"
    } else {
        "recompute"
    };
    match resolve(SIMPLEX_REDUCED_COSTS, default) {
        "update" => ReducedCosts::Update,
        _ => ReducedCosts::Recompute,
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
                Some(other) => declared_choice(id, other).unwrap_or(auto),
            }
        };
        let algorithm = if resolve(ALGORITHM, "simplex") == "ipm" {
            LpAlgorithm::Ipm(IpmOptions {
                method: match resolve(IPM_METHOD, "mehrotra") {
                    "affine_scaling" => IpmMethod::AffineScaling,
                    "path_following" => IpmMethod::PathFollowing,
                    _ => IpmMethod::Mehrotra,
                },
                starting_point: match resolve(IPM_STARTING_POINT, "mehrotra") {
                    "ones" => StartingPoint::Ones,
                    _ => StartingPoint::Mehrotra,
                },
                linear_solver: match resolve(IPM_LINEAR_SOLVER, "sparse") {
                    "dense" => LinearSolver::Dense,
                    _ => LinearSolver::Sparse,
                },
                upper_bounds: match resolve(IPM_UPPER_BOUNDS, "implicit") {
                    "rows" => UpperBounds::Rows,
                    _ => UpperBounds::Implicit,
                },
            })
        } else {
            let method_auto = matches!(params.choice(SIMPLEX_METHOD), Some("auto") | None);
            let method = match resolve(SIMPLEX_METHOD, "dual") {
                "primal" => SimplexMethod::Primal,
                _ => SimplexMethod::Dual,
            };
            // auto は just lp-compare の実測で決める(docs/book/src/techniques/lp/simplex.md の比較表)
            let pricing = match resolve(SIMPLEX_PRICING, "devex") {
                "bland" => Pricing::Bland,
                "dantzig" => Pricing::Dantzig,
                "devex" => Pricing::Devex,
                _ => Pricing::Partial,
            };
            LpAlgorithm::Simplex(SimplexOptions {
                method,
                // auto の双対単体法は、費用が全て 0 の LP では主単体法にする(双対の目的が動かず、進めない)
                primal_if_zero_cost: method_auto,
                pricing,
                candidate_list: match params.choice(SIMPLEX_CANDIDATE_LIST) {
                    Some("on") => Some(true),
                    Some("off") => Some(false),
                    _ => None,
                },
                dual_pricing: match resolve(SIMPLEX_DUAL_PRICING, "steepest_edge") {
                    "largest_infeasibility" => DualPricing::LargestInfeasibility,
                    _ => DualPricing::SteepestEdge,
                },
                // 長い歩幅は反復の増減が問題によって分かれた(dual-simplex.md の表)ので、auto は教科書どおり
                dual_ratio: match resolve(SIMPLEX_DUAL_RATIO, "textbook") {
                    "bound_flipping" => DualRatio::BoundFlipping,
                    "harris" => DualRatio::Harris,
                    _ => DualRatio::Textbook,
                },
                dual_perturbation: params.feature(SIMPLEX_DUAL_PERTURBATION).unwrap_or(true),
                factorization: match resolve(SIMPLEX_FACTORIZATION, "lu") {
                    "dense_inverse" => Factorization::DenseInverse,
                    _ => Factorization::Lu,
                },
                reduced_costs: reduced_costs(params, (method, pricing), &mut resolve),
            })
        };
        let scaling = match resolve(SCALING, "geometric") {
            "off" => Scaling::Off,
            "equilibration" => Scaling::Equilibration,
            _ => Scaling::Geometric,
        };
        let presolve = PresolveOptions {
            enabled: params.feature(PRESOLVE).unwrap_or(true),
            rules: PresolveRules {
                redundant_rows: params.feature(PRESOLVE_REDUNDANT_ROWS).unwrap_or(true),
                forcing_rows: params.feature(PRESOLVE_FORCING_ROWS).unwrap_or(true),
                parallel_rows: params.feature(PRESOLVE_PARALLEL_ROWS).unwrap_or(true),
            },
        };
        (
            Self {
                algorithm,
                presolve,
                scaling,
            },
            resolved,
        )
    }
}

/// 宣言された選択肢のうち `value` に一致するもの(`&'static str` として返す)。
fn declared_choice(id: &str, value: &str) -> Option<&'static str> {
    PARAMS
        .iter()
        .find(|p| p.id == id)
        .and_then(|p| match p.kind {
            ParamKind::Enum { choices } => choices.iter().copied().find(|c| *c == value),
            _ => None,
        })
}
