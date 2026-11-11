//! アルゴリズムどうしの突き合わせ:シード付きで自動生成した実行可能・有界な LP を全方式で解き、目的値の一致と
//! 解の実行可能性を確かめる。正解を手で持てない大きめの問題で、方式間の食い違い(バグ)を見つけるためのテスト。
//!
//! 乱数生成器は依存を増やさないよう xorshift を自作する。関連:`conformance.rs`(手計算の問題集)、`variants/mod.rs`。

mod variants;

use variants::{VARIANTS, options, with_presolve};
use wingopt_ir::{GroupId, Model, ObjectiveLevel, Sense, Status, TermId, VarId, VarKind};
use wingopt_solver_api::{NullObserver, SolverFactory, StopToken};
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

/// 尺度のばらついた LP にする:行 i を `10^{k_i}` 倍、変数 j を `x_j = 10^{e_j} x'_j` と置き換える(k, e は −3〜3)。
/// 最適値は元の LP と同じ。
fn badly_scaled(mut m: Model, seed: u64) -> Model {
    let mut rng = Rng(seed.wrapping_mul(0xD1B5_4A32_D192_ED03) | 1);
    let mut power = || 10f64.powi(i32::try_from(rng.next() % 7).unwrap() - 3);
    let column: Vec<f64> = (0..m.vars.len()).map(|_| power()).collect();
    for i in 0..m.linear.len() {
        let r = power();
        let rows = &mut m.linear.rows;
        for k in rows.start[i]..rows.start[i + 1] {
            rows.coef[k] *= r * column[rows.var[k].index()];
        }
        m.linear.lower[i] *= r;
        m.linear.upper[i] *= r;
    }
    for (j, &c) in column.iter().enumerate() {
        m.vars.lb[j] /= c;
        m.vars.ub[j] /= c;
    }
    let terms = &mut m.objective.terms.rows;
    for k in 0..terms.coef.len() {
        terms.coef[k] *= column[terms.var[k].index()];
    }
    m
}

/// 名前の方式の、生成した LP 一式での (LP ごとの最適値, 反復回数の合計)。presolve は切る。
fn run_set(name: &str, models: &[Model]) -> (Vec<f64>, u64) {
    let variant = VARIANTS.iter().find(|v| v.name == name).unwrap();
    let params = with_presolve(variant.params, "off");
    let mut values = Vec::new();
    let mut work = 0;
    for (k, model) in models.iter().enumerate() {
        let mut solver = LpFactory.create(options(&params)).unwrap();
        let out = solver.solve(model, &mut NullObserver, &StopToken::default());
        assert_eq!(out.status, Status::Optimal, "{name}/#{k}: {out:?}");
        values.push(out.levels[0].value.unwrap());
        work += out.stats.work;
    }
    (values, work)
}

/// 解いて (目的値, 解) を返す。最適でなければ失敗させる。
fn optimum(model: &Model, params: &[(&str, &str)], label: &str) -> (f64, Vec<f64>) {
    let mut solver = LpFactory.create(options(params)).unwrap();
    let out = solver.solve(model, &mut NullObserver, &StopToken::default());
    assert_eq!(out.status, Status::Optimal, "{label}: {out:?}");
    (out.levels[0].value.unwrap(), out.solution.unwrap().values)
}

fn assert_feasible(model: &Model, x: &[f64], label: &str) {
    assert_feasible_within(model, x, label, |_| TOL);
}

/// 上下限と制約を、上下限 `b` ごとの許容 `tol(b)` で満たすことを確かめる。
fn assert_feasible_within(model: &Model, x: &[f64], label: &str, tol: impl Fn(f64) -> f64) {
    let inside = |v: f64, lo: f64, up: f64| v >= lo - tol(lo) && v <= up + tol(up);
    for (j, &v) in x.iter().enumerate() {
        assert!(
            inside(v, model.vars.lb[j], model.vars.ub[j]),
            "{label}: x{j}={v}"
        );
    }
    for i in 0..model.linear.len() {
        let row = model.linear.row(i);
        let ax = model.linear.rows.evaluate(i, x);
        assert!(inside(ax, row.lower, row.upper), "{label}: row {i} = {ax}");
    }
}

#[test]
fn all_algorithms_agree_on_random_feasible_lps() {
    for seed in 1..=30u64 {
        let rows = 1 + usize::try_from(seed % 12).unwrap();
        let cols = 2 + usize::try_from(seed % 9).unwrap();
        let model = random_lp(seed, rows, cols);
        let reference_params = with_presolve(VARIANTS[0].params, "off");
        let (reference, x) = optimum(&model, &reference_params, &format!("seed {seed}/bland"));
        assert_feasible(&model, &x, &format!("seed {seed}/bland"));
        // 基準(単体法・presolve なし)と、全方式 × presolve の有無を比べる
        for (variant, presolve) in VARIANTS.iter().flat_map(|v| [(v, "on"), (v, "off")]) {
            let label = format!(
                "seed {seed} ({rows}x{cols})/{}/presolve={presolve}",
                variant.name
            );
            let (value, x) = optimum(&model, &with_presolve(variant.params, presolve), &label);
            assert_feasible(&model, &x, &label);
            let scale = 1.0 + reference.abs();
            assert!(
                (value - reference).abs() <= 1e-5 * scale,
                "{label}: {value} != simplex {reference}"
            );
        }
    }
}

#[test]
fn scaling_solves_badly_scaled_lps() {
    let variants = ["dantzig+geometric", "dantzig+equilibration", "default"];
    for seed in 1..=15u64 {
        let rows = 1 + usize::try_from(seed % 8).unwrap();
        let cols = 2 + usize::try_from(seed % 6).unwrap();
        let original = random_lp(seed, rows, cols);
        let (reference, _) = optimum(&original, &with_presolve(VARIANTS[0].params, "off"), "base");
        let model = badly_scaled(original, seed);
        for name in variants {
            let label = format!("seed {seed} ({rows}x{cols})/{name}");
            let variant = VARIANTS.iter().find(|v| v.name == name).unwrap();
            let (value, x) = optimum(&model, &with_presolve(variant.params, "on"), &label);
            assert_feasible(&model, &x, &label);
            assert!(
                (value - reference).abs() <= 1e-5 * (1.0 + reference.abs()),
                "{label}: {value} != {reference}"
            );
        }
    }
}

/// 主単体法の Devex で、被約費用の更新(第 1 段階で費用が同じ間の更新と、段階の切り替えを含む)は同じ枢軸を選び、
/// 候補の一覧は最適値を変えない(LP-14。第 1 段階の値を第 2 段階で使うと、誤った最適値を返した)。
#[test]
fn devex_updates_keep_the_path_and_lists_keep_the_optimum() {
    let models: Vec<Model> = (1..=20u64)
        .map(|seed| random_lp(seed, 6 + usize::try_from(seed % 7).unwrap(), 8))
        .collect();
    let (devex, devex_work) = run_set("devex", &models);
    let (devex_updated, devex_update_work) = run_set("devex+update", &models);
    assert_eq!(
        devex_update_work, devex_work,
        "Devex の被約費用の更新で枢軸の選び方が変わった"
    );
    for (a, b) in devex_updated.iter().zip(&devex) {
        assert!(
            (a - b).abs() <= 1e-7 * (1.0 + b.abs()),
            "devex+update: {a} != {b}"
        );
    }
    let (listed, _) = run_set("devex+list", &models);
    for (a, b) in listed.iter().zip(&devex) {
        assert!(
            (a - b).abs() <= 1e-7 * (1.0 + b.abs()),
            "devex+list: {a} != {b}"
        );
    }
}

/// 効果テスト:各工夫で作業量(反復回数)が変わる。被約費用の更新だけは同じ枢軸を選ぶので、作業量も値も変わらない。
#[test]
fn every_speedup_changes_the_work_or_keeps_the_path() {
    let models: Vec<Model> = (1..=20u64)
        .map(|seed| random_lp(seed, 6 + usize::try_from(seed % 7).unwrap(), 8))
        .collect();
    let scaled: Vec<Model> = models
        .iter()
        .zip(1u64..)
        .map(|(m, seed)| badly_scaled(m.clone(), seed))
        .collect();
    let (base, base_work) = run_set("dantzig", &models);
    for (improved, set) in [
        ("partial", &models),
        ("devex", &models),
        ("devex+list", &models),
        ("dantzig+geometric", &scaled),
        ("dantzig+equilibration", &scaled),
    ] {
        let (_, reference_work) = run_set("dantzig", set);
        let (_, work) = run_set(improved, set);
        assert_ne!(work, reference_work, "{improved}: 作業量が変わらない");
    }
    let (updated, update_work) = run_set("dantzig+update", &models);
    assert_eq!(
        update_work, base_work,
        "被約費用の更新で枢軸の選び方が変わった"
    );
    for (a, b) in updated.iter().zip(&base) {
        assert!((a - b).abs() <= 1e-7 * (1.0 + b.abs()), "{a} != {b}");
    }
    let (dual, dual_work) = run_set("dual", &models);
    let (bland, bland_work) = run_set("bland", &models);
    assert_ne!(dual_work, bland_work, "双対単体法で作業量が変わらない");
    // 基底の持ち方(疎な LU)も、計算の手順だけが変わり、同じ枢軸を選ぶ
    for (factored, dense, dense_work) in [("lu", &bland, bland_work), ("dual+lu", &dual, dual_work)]
    {
        let (values, work) = run_set(factored, &models);
        assert_eq!(work, dense_work, "{factored}: LU で枢軸の選び方が変わった");
        for (a, b) in values.iter().zip(dense) {
            assert!(
                (a - b).abs() <= 1e-7 * (1.0 + b.abs()),
                "{factored}: {a} != {b}"
            );
        }
    }
    // 双対単体法でも、被約費用と基底変数の値の更新は同じ枢軸を選ぶ(計算の手順だけが変わる)
    let (dual_updated, dual_update_work) = run_set("dual+update", &models);
    assert_eq!(
        dual_update_work, dual_work,
        "双対単体法の更新で枢軸の選び方が変わった"
    );
    for (a, b) in dual_updated.iter().zip(&dual) {
        assert!((a - b).abs() <= 1e-7 * (1.0 + b.abs()), "{a} != {b}");
    }
    let (edge, edge_work) = run_set("dual+steepest_edge", &scaled);
    let (dual_scaled, dual_scaled_work) = run_set("dual", &scaled);
    assert_ne!(
        edge_work, dual_scaled_work,
        "双対の最急辺で作業量が変わらない"
    );
    for (a, b) in edge.iter().zip(&dual_scaled) {
        assert!((a - b).abs() <= 1e-6 * (1.0 + b.abs()), "{a} != {b}");
    }
    // 長い歩幅の比の検定:上下限を跨ぐので反復が減る(全ての変数に上下限がある)。最適値は同じ
    let (flipped, flipped_work) = run_set("dual+bound_flipping", &models);
    assert!(
        flipped_work < dual_work,
        "bound flipping で反復が減らない:{flipped_work} >= {dual_work}"
    );
    for (a, b) in flipped.iter().zip(&dual) {
        assert!((a - b).abs() <= 1e-6 * (1.0 + b.abs()), "{a} != {b}");
    }
    for (a, b) in dual.iter().zip(&bland) {
        assert!((a - b).abs() <= 1e-6 * (1.0 + b.abs()), "{a} != {b}");
    }
    // 疎な正規方程式も計算の手順だけが変わり、同じ反復をたどる
    let (dense_ipm, dense_ipm_work) = run_set("mehrotra", &models);
    let (sparse_ipm, sparse_ipm_work) = run_set("mehrotra+sparse", &models);
    assert_eq!(
        sparse_ipm_work, dense_ipm_work,
        "疎な正規方程式で反復回数が変わった"
    );
    for (a, b) in sparse_ipm.iter().zip(&dense_ipm) {
        assert!((a - b).abs() <= 1e-6 * (1.0 + b.abs()), "{a} != {b}");
    }
    // 上限を対角で扱う:上限の行を Newton 方程式から消した形と同じなので、行が減っても同じ反復をたどる
    // (初期点 ones でも t = s_w = 1 で一致する)
    let (implicit, implicit_work) = run_set("mehrotra+implicit", &models);
    assert_eq!(
        implicit_work, dense_ipm_work,
        "上限の扱いで反復回数が変わった"
    );
    for (a, b) in implicit.iter().zip(&dense_ipm) {
        assert!((a - b).abs() <= 1e-6 * (1.0 + b.abs()), "{a} != {b}");
    }
    let (_, ones) = run_set("mehrotra", &models);
    let (_, start) = run_set("mehrotra+start", &models);
    assert_ne!(ones, start, "初期点で作業量が変わらない");
}

/// 輸送問題(データは全て整数)。工場 `m` か所・店 `n` 店で、各工場の供給は需要の合計 × 1.2 ÷ m の 0.9〜1.5 倍(必ず運べる)。整数のデータの
/// 輸送問題は最適解が退化しやすく(0 の基底変数)、内点法が制約の端でずれを残しやすい(wingopt-bench の LP-3)。
fn integer_transport(seed: u64, m: usize, n: usize) -> Model {
    let mut rng = Rng(seed.wrapping_mul(0xA24B_AED4_963E_E407) | 1);
    let mut point = || (rng.range(0.0, 100.0), rng.range(0.0, 100.0));
    let plants: Vec<(f64, f64)> = (0..m).map(|_| point()).collect();
    let stores: Vec<(f64, f64)> = (0..n).map(|_| point()).collect();
    #[expect(
        clippy::cast_precision_loss,
        reason = "需要は 10〜100 の整数で f64 に正確に収まる"
    )]
    let demand: Vec<f64> = (0..n).map(|_| (10 + rng.next() % 91) as f64).collect();
    #[expect(
        clippy::cast_precision_loss,
        reason = "工場の数は小さく f64 に正確に収まる"
    )]
    let share = 1.2 * demand.iter().sum::<f64>() / m as f64;
    let mut model = Model::default();
    let x = |i: usize, j: usize| VarId(u32::try_from(i * n + j).unwrap());
    for _ in 0..m * n {
        model
            .vars
            .push(VarKind::Continuous, 0.0, f64::INFINITY)
            .unwrap();
    }
    let g = model.groups.push("rows").unwrap();
    for i in 0..m {
        let terms: Vec<_> = (0..n).map(|j| (x(i, j), 1.0)).collect();
        let supply = (share * rng.range(0.9, 1.5)).floor();
        model
            .linear
            .push(GroupId(g.0), terms, 0.0, f64::NEG_INFINITY, supply)
            .unwrap();
    }
    for (j, &d) in demand.iter().enumerate() {
        let terms: Vec<_> = (0..m).map(|i| (x(i, j), 1.0)).collect();
        model
            .linear
            .push(GroupId(g.0), terms, 0.0, d, f64::INFINITY)
            .unwrap();
    }
    let distance = |(a, b): (f64, f64), (c, d): (f64, f64)| (a - c).hypot(b - d).round();
    let cost: Vec<_> = (0..m)
        .flat_map(|i| (0..n).map(move |j| (i, j)))
        .map(|(i, j)| (x(i, j), distance(plants[i], stores[j])))
        .collect();
    model.objective.terms.push("cost", cost, 0.0).unwrap();
    model.objective.levels.push(ObjectiveLevel {
        weights: vec![(TermId(0), 1.0)],
    });
    model
}

/// 最適と申告した解は、どの方式でも上下限と制約を満たす(LP-3:アフィンスケーリング法が制約を 1e-4 破ったまま
/// 最適と申告していた)。ずれを直しきれないアフィンスケーリング法だけは、丸め誤差程度(相対 1e-6)の違反を
/// `OptimalInexact` と理由つきで申告してよい。
#[test]
fn optimal_claims_are_feasible_on_degenerate_transport() {
    for seed in 0..4u64 {
        let model = integer_transport(seed, 20, 20);
        for variant in &VARIANTS {
            let label = format!("seed {seed}/{}", variant.name);
            let mut solver = LpFactory.create(options(variant.params)).unwrap();
            let out = solver.solve(&model, &mut NullObserver, &StopToken::default());
            match out.status {
                Status::Optimal => assert_feasible(&model, &out.solution.unwrap().values, &label),
                Status::OptimalInexact if variant.name.starts_with("affine") => {
                    assert!(out.reason.is_some(), "{label}: 違反の量が理由に無い");
                    let x = out.solution.unwrap().values;
                    assert_feasible_within(&model, &x, &label, |b| 1e-6 * (1.0 + b.abs()));
                }
                _ => panic!("{label}: {out:?}"),
            }
        }
    }
}

/// 効果テスト:輸送問題(B⁻¹A の要素が 0・±1)でも Devex の重みが育ち、Dantzig より反復が少ない(LP-12:入る変数の
/// 重みを推定値のまま使っていたため、比 `α_rj / α_rq` が ±1 の問題では重みが 1 のまま動かず、Dantzig と同じだった)。
#[test]
fn devex_weights_grow_on_transport() {
    let models: Vec<Model> = (0..3u64)
        .map(|seed| integer_transport(seed, 15, 15))
        .collect();
    let (dantzig, dantzig_work) = run_set("dantzig", &models);
    let (devex, devex_work) = run_set("devex", &models);
    assert!(
        devex_work < dantzig_work,
        "Devex {devex_work} 回、Dantzig {dantzig_work} 回"
    );
    for (a, b) in devex.iter().zip(&dantzig) {
        assert!((a - b).abs() <= 1e-7 * (1.0 + b.abs()), "{a} != {b}");
    }
}
