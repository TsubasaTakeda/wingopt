//! アルゴリズムどうしの突き合わせ:シード付きで自動生成した実行可能・有界な LP を全方式で解き、目的値の一致と
//! 解の実行可能性を確かめる。正解を手で持てない大きめの問題で、方式間の食い違い(バグ)を見つけるためのテスト。
//!
//! 乱数生成器は依存を増やさないよう xorshift を自作する。関連:`conformance.rs`(手計算の問題集)。

use std::collections::BTreeMap;

use wingopt_ir::{GroupId, Model, ObjectiveLevel, Sense, Status, TermId, VarId, VarKind};
use wingopt_solver_api::{
    NullObserver, ParamRegistry, ParamValue, SolveOptions, SolverFactory, StopToken,
};
use wingopt_solver_lp::LpFactory;

const TOL: f64 = 1e-6;

/// xorshift64(再現できる擬似乱数)。
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// [0, 1) の一様乱数。
    #[expect(
        clippy::cast_precision_loss,
        reason = "上位 53 ビットだけを使うので f64 に正確に収まる"
    )]
    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// [lo, hi) の一様乱数。
    fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.unit()
    }
}

/// 実行可能で有界な LP を作る:全変数に有限の上下限を付け、点 x0 が満たすように各行の上下限を決める。
/// 行の種類(<=・>=・=・範囲)と向き(最小化・最大化)も乱数で選ぶ。
fn random_lp(seed: u64, rows: usize, cols: usize) -> Model {
    let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut m = Model::default();
    let mut x0 = Vec::with_capacity(cols);
    for _ in 0..cols {
        let lb = rng.range(-5.0, 0.0);
        let ub = rng.range(1.0, 10.0);
        m.vars.push(VarKind::Continuous, lb, ub).unwrap();
        x0.push(rng.range(lb, ub));
    }
    let g = m.groups.push("rows").unwrap();
    for _ in 0..rows {
        let mut terms: Vec<(VarId, f64)> = Vec::new();
        for j in 0..cols {
            if rng.unit() < 0.5 {
                terms.push((VarId(u32::try_from(j).unwrap()), rng.range(-3.0, 3.0)));
            }
        }
        let activity: f64 = terms.iter().map(|(v, a)| a * x0[v.index()]).sum();
        let slack = rng.range(0.0, 2.0);
        let (lo, up) = match rng.next() % 4 {
            0 => (f64::NEG_INFINITY, activity + slack),
            1 => (activity - slack, f64::INFINITY),
            2 => (activity, activity),
            _ => (activity - slack, activity + slack),
        };
        m.linear.push(GroupId(g.0), terms, 0.0, lo, up).unwrap();
    }
    let objective: Vec<_> = (0..cols)
        .map(|j| (VarId(u32::try_from(j).unwrap()), rng.range(-2.0, 2.0)))
        .collect();
    m.objective.terms.push("obj", objective, 0.0).unwrap();
    m.objective.levels.push(ObjectiveLevel {
        weights: vec![(TermId(0), 1.0)],
    });
    m.objective.sense = if rng.next().is_multiple_of(2) {
        Sense::Minimize
    } else {
        Sense::Maximize
    };
    m
}

fn options(params: &[(&str, &str)]) -> SolveOptions {
    let raw: BTreeMap<String, ParamValue> = params
        .iter()
        .map(|&(k, v)| (k.to_owned(), param_value(v)))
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

/// 解いて (目的値, 解) を返す。最適でなければ失敗させる。
fn optimum(model: &Model, params: &[(&str, &str)], label: &str) -> (f64, Vec<f64>) {
    let mut solver = LpFactory.create(options(params)).unwrap();
    let out = solver.solve(model, &mut NullObserver, &StopToken::default());
    assert_eq!(out.status, Status::Optimal, "{label}: {out:?}");
    (out.levels[0].value.unwrap(), out.solution.unwrap().values)
}

fn assert_feasible(model: &Model, x: &[f64], label: &str) {
    for (j, &v) in x.iter().enumerate() {
        assert!(
            v >= model.vars.lb[j] - TOL && v <= model.vars.ub[j] + TOL,
            "{label}: x{j}={v}"
        );
    }
    for i in 0..model.linear.len() {
        let row = model.linear.row(i);
        let ax = model.linear.rows.evaluate(i, x);
        assert!(
            ax >= row.lower - TOL && ax <= row.upper + TOL,
            "{label}: row {i} = {ax}"
        );
    }
}

#[test]
fn all_algorithms_agree_on_random_feasible_lps() {
    let variants: [(&str, &[(&str, &str)]); 5] = [
        (
            "bland",
            &[("lp.algorithm", "simplex"), ("lp.simplex.pricing", "bland")],
        ),
        (
            "dantzig",
            &[
                ("lp.algorithm", "simplex"),
                ("lp.simplex.pricing", "dantzig"),
            ],
        ),
        (
            "affine_scaling",
            &[("lp.algorithm", "ipm"), ("lp.ipm.method", "affine_scaling")],
        ),
        (
            "path_following",
            &[("lp.algorithm", "ipm"), ("lp.ipm.method", "path_following")],
        ),
        (
            "mehrotra",
            &[("lp.algorithm", "ipm"), ("lp.ipm.method", "mehrotra")],
        ),
    ];
    for seed in 1..=30u64 {
        let rows = 1 + usize::try_from(seed % 12).unwrap();
        let cols = 2 + usize::try_from(seed % 9).unwrap();
        let model = random_lp(seed, rows, cols);
        let reference_params = with_presolve(variants[0].1, "off");
        let (reference, x) = optimum(&model, &reference_params, &format!("seed {seed}/bland"));
        assert_feasible(&model, &x, &format!("seed {seed}/bland"));
        // 基準(単体法・presolve なし)と、全方式 × presolve の有無を比べる
        for ((variant, params), presolve) in variants.iter().flat_map(|v| [(v, "on"), (v, "off")]) {
            let label = format!("seed {seed} ({rows}x{cols})/{variant}/presolve={presolve}");
            let (value, x) = optimum(&model, &with_presolve(params, presolve), &label);
            assert_feasible(&model, &x, &label);
            let scale = 1.0 + reference.abs();
            assert!(
                (value - reference).abs() <= 1e-5 * scale,
                "{label}: {value} != simplex {reference}"
            );
        }
    }
}

/// 文字列のパラメータ値を型付きの値にする(`on` / `off` は Feature、他は Enum)。
fn param_value(text: &str) -> ParamValue {
    match text {
        "on" => ParamValue::Feature(true),
        "off" => ParamValue::Feature(false),
        _ => ParamValue::Enum(text.to_owned().into()),
    }
}

/// `params` に `lp.presolve` を足した組。
fn with_presolve<'a>(params: &[(&'a str, &'a str)], presolve: &'a str) -> Vec<(&'a str, &'a str)> {
    let mut all = params.to_vec();
    all.push(("lp.presolve", presolve));
    all
}
