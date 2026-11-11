//! テストで共有する方式の一覧と設定の作り方。各方式は「ベース + 工夫 1 つ」で、工夫ごとに確かめられるようにする。
//!
//! ベースは単体法なら主単体法・Bland・候補の一覧なし・被約費用の計算し直し・出る変数は実行不能量の最大・教科書どおりの比の検定・費用の摂動なし・密な B⁻¹・尺度の調整なし、内点法なら初期点 ones・密な正規方程式・上限は行で足す・尺度の調整なし。
//! 関連:`../conformance.rs`、`../random.rs`。

use std::collections::BTreeMap;

use wingopt_solver_api::{ParamKind, ParamRegistry, ParamValue, SolveOptions, SolverFactory};
use wingopt_solver_lp::LpFactory;

/// 方式:名前とパラメータ。
pub struct Variant {
    pub name: &'static str,
    pub params: &'static [(&'static str, &'static str)],
}

/// 単体法のベースの設定に、工夫 `extra` を足したパラメータ(後に書いたものが優先)。
macro_rules! simplex {
    ($($k:literal => $v:literal),*) => {
        &[
            ("lp.algorithm", "simplex"),
            ("lp.simplex.method", "primal"),
            ("lp.simplex.pricing", "bland"),
            ("lp.simplex.candidate_list", "off"),
            ("lp.simplex.reduced_costs", "recompute"),
            ("lp.simplex.dual_pricing", "largest_infeasibility"),
            ("lp.simplex.dual_ratio", "textbook"),
            ("lp.simplex.dual_perturbation", "off"),
            ("lp.simplex.factorization", "dense_inverse"),
            ("lp.scaling", "off"),
            $(($k, $v)),*
        ]
    };
}

/// 内点法のベースの設定に、方式と工夫を足したパラメータ。
macro_rules! ipm {
    ($($k:literal => $v:literal),*) => {
        &[
            ("lp.algorithm", "ipm"),
            ("lp.ipm.starting_point", "ones"),
            ("lp.ipm.linear_solver", "dense"),
            ("lp.ipm.upper_bounds", "rows"),
            ("lp.scaling", "off"),
            $(($k, $v)),*
        ]
    };
}

/// 全方式(ベース → 工夫を 1 つ足したもの → 既定の組み合わせ)。
pub const VARIANTS: [Variant; 23] = [
    Variant {
        name: "bland",
        params: simplex!(),
    },
    Variant {
        name: "dantzig",
        params: simplex!("lp.simplex.pricing" => "dantzig"),
    },
    Variant {
        name: "partial",
        params: simplex!("lp.simplex.pricing" => "partial"),
    },
    Variant {
        name: "devex",
        params: simplex!("lp.simplex.pricing" => "devex"),
    },
    Variant {
        name: "devex+list",
        params: simplex!("lp.simplex.pricing" => "devex", "lp.simplex.candidate_list" => "on"),
    },
    Variant {
        name: "devex+update",
        params: simplex!("lp.simplex.pricing" => "devex", "lp.simplex.reduced_costs" => "update"),
    },
    Variant {
        name: "dantzig+update",
        params: simplex!("lp.simplex.pricing" => "dantzig", "lp.simplex.reduced_costs" => "update"),
    },
    Variant {
        name: "dantzig+geometric",
        params: simplex!("lp.simplex.pricing" => "dantzig", "lp.scaling" => "geometric"),
    },
    Variant {
        name: "dantzig+equilibration",
        params: simplex!("lp.simplex.pricing" => "dantzig", "lp.scaling" => "equilibration"),
    },
    Variant {
        name: "dual",
        params: simplex!("lp.simplex.method" => "dual"),
    },
    Variant {
        name: "lu",
        params: simplex!("lp.simplex.factorization" => "lu"),
    },
    Variant {
        name: "dual+lu",
        params: simplex!("lp.simplex.method" => "dual", "lp.simplex.factorization" => "lu"),
    },
    Variant {
        name: "dual+update",
        params: simplex!("lp.simplex.method" => "dual", "lp.simplex.reduced_costs" => "update"),
    },
    Variant {
        name: "dual+steepest_edge",
        params: simplex!("lp.simplex.method" => "dual", "lp.simplex.dual_pricing" => "steepest_edge"),
    },
    Variant {
        name: "dual+bound_flipping",
        params: simplex!("lp.simplex.method" => "dual", "lp.simplex.dual_ratio" => "bound_flipping"),
    },
    Variant {
        name: "dual+perturbation",
        params: simplex!("lp.simplex.method" => "dual", "lp.simplex.dual_perturbation" => "on"),
    },
    Variant {
        name: "affine_scaling",
        params: ipm!("lp.ipm.method" => "affine_scaling"),
    },
    Variant {
        name: "path_following",
        params: ipm!("lp.ipm.method" => "path_following"),
    },
    Variant {
        name: "mehrotra",
        params: ipm!("lp.ipm.method" => "mehrotra"),
    },
    Variant {
        name: "mehrotra+start",
        params: ipm!("lp.ipm.method" => "mehrotra", "lp.ipm.starting_point" => "mehrotra"),
    },
    Variant {
        name: "mehrotra+sparse",
        params: ipm!("lp.ipm.method" => "mehrotra", "lp.ipm.linear_solver" => "sparse"),
    },
    Variant {
        name: "mehrotra+implicit",
        params: ipm!("lp.ipm.method" => "mehrotra", "lp.ipm.upper_bounds" => "implicit"),
    },
    Variant {
        name: "default",
        params: &[],
    },
];

/// パラメータの組から設定を作る(同じ ID は後のものが優先)。
pub fn options(params: &[(&str, &str)]) -> SolveOptions {
    let raw: BTreeMap<String, ParamValue> = params
        .iter()
        .map(|&(k, v)| (k.to_owned(), param_value(k, v)))
        .collect();
    let params = ParamRegistry::new(LpFactory.params())
        .unwrap()
        .validate(&raw)
        .unwrap();
    SolveOptions {
        params,
        ..SolveOptions::default()
    }
}

/// 文字列のパラメータ値を、宣言の種類に合わせて型付きの値にする(on / off の種類なら `on` / `off` を真偽値に)。
pub fn param_value(id: &str, text: &str) -> ParamValue {
    let feature = LpFactory
        .params()
        .iter()
        .any(|p| p.id == id && matches!(p.kind, ParamKind::Feature));
    if feature {
        ParamValue::Feature(text == "on")
    } else {
        ParamValue::Enum(text.to_owned().into())
    }
}

/// `params` に `lp.presolve` を足した組。
pub fn with_presolve<'a>(
    params: &[(&'a str, &'a str)],
    presolve: &'a str,
) -> Vec<(&'a str, &'a str)> {
    let mut all = params.to_vec();
    all.push(("lp.presolve", presolve));
    all
}
