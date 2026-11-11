//! 全列挙との突き合わせ:シード付きで生成した小さな整数計画(変数は 0〜3 の整数)を分枝限定法で解き、
//! すべての整数点を調べた最適値と一致することを確かめる(ノードの選び方の全段で)。正解を手で持てない問題で、
//! 枝刈りの誤りを見つけるためのテスト。あわせて、選び方を変えると作業量と最初の暫定解までのノード数が
//! 変わることを確かめる(効果テスト)。工夫(解き直し・分枝変数の選び方・丸め・目的値の整数性)ごとの効果テストも置く。
//!
//! 乱数生成器は依存を増やさないよう xorshift を自作する。関連:`conformance.rs`(手計算の問題集)。

use std::collections::BTreeMap;

use wingopt_ir::{EventKind, Model, ObjectiveLevel, Sense, Status, TermId, VarId, VarKind};
use wingopt_solver_api::{
    ParamRegistry, ParamValue, RecordingObserver, SolveOptions, SolverFactory, StopToken,
};
use wingopt_solver_mip::MipFactory;

const TOL: f64 = 1e-6;
/// 各変数の上限(0〜UPPER の整数)。
const UPPER: u32 = 3;

/// xorshift64(再現できる擬似乱数)。
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// [lo, hi] の整数。
    fn int(&mut self, lo: i32, hi: i32) -> f64 {
        let span = u64::try_from(hi - lo + 1).unwrap();
        f64::from(lo + i32::try_from(self.next() % span).unwrap())
    }
}

/// 整数計画:(係数の行, 右辺, 費用)。`Σ a_ij x_j ≤ b_i`、`0 ≤ x_j ≤ UPPER`、最小化。x = 0 は常に実行可能。
struct Problem {
    rows: Vec<Vec<f64>>,
    rhs: Vec<f64>,
    cost: Vec<f64>,
}

fn random_problem(seed: u64, rows: usize, cols: usize) -> Problem {
    let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    Problem {
        rows: (0..rows)
            .map(|_| (0..cols).map(|_| rng.int(-2, 5)).collect())
            .collect(),
        rhs: (0..rows).map(|_| rng.int(0, 12)).collect(),
        cost: (0..cols).map(|_| rng.int(-6, 3)).collect(),
    }
}

fn to_model(p: &Problem) -> Model {
    let mut m = Model::default();
    for _ in &p.cost {
        m.vars
            .push(VarKind::Integer, 0.0, f64::from(UPPER))
            .unwrap();
    }
    let g = m.groups.push("rows").unwrap();
    for (row, &b) in p.rows.iter().zip(&p.rhs) {
        let terms = (0u32..).zip(row).map(|(j, &a)| (VarId(j), a));
        m.linear.push(g, terms, 0.0, f64::NEG_INFINITY, b).unwrap();
    }
    let terms = (0u32..).zip(&p.cost).map(|(j, &c)| (VarId(j), c));
    m.objective.terms.push("obj", terms, 0.0).unwrap();
    m.objective.levels.push(ObjectiveLevel {
        weights: vec![(TermId(0), 1.0)],
    });
    m.objective.sense = Sense::Minimize;
    m
}

/// すべての整数点 {0..=UPPER}^n を調べた最適値。
fn enumerate(p: &Problem) -> f64 {
    let n = p.cost.len();
    let mut x = vec![0u32; n];
    let mut best = f64::INFINITY;
    loop {
        let xf: Vec<f64> = x.iter().map(|&v| f64::from(v)).collect();
        let dot = |a: &[f64]| a.iter().zip(&xf).map(|(a, v)| a * v).sum::<f64>();
        if p.rows.iter().zip(&p.rhs).all(|(row, &b)| dot(row) <= b) {
            best = best.min(dot(&p.cost));
        }
        // 次の点(繰り上がりのある数え上げ)
        let Some(j) = x.iter().position(|&v| v < UPPER) else {
            return best;
        };
        x[j] += 1;
        x[..j].fill(0);
    }
}

/// 設定:ノードの選び方 `rule`・解き直し `warm` に加え、`extra` の工夫(分枝変数の選び方・丸めなど)。工夫を
/// 指定しなければベース(first・丸めなし・目的値の整数性なし・伝播なし)。
fn options_with(rule: &str, warm: bool, extra: &[(&str, ParamValue)]) -> SolveOptions {
    let mut raw = BTreeMap::from([
        (
            "mip.node_selection".to_owned(),
            ParamValue::Enum(rule.to_owned().into()),
        ),
        ("mip.warm_start".to_owned(), ParamValue::Feature(warm)),
        (
            "mip.branching".to_owned(),
            ParamValue::Enum("first".to_owned().into()),
        ),
        ("mip.rounding".to_owned(), ParamValue::Feature(false)),
        ("mip.lock_rounding".to_owned(), ParamValue::Feature(false)),
        ("mip.fix_and_resolve".to_owned(), ParamValue::Feature(false)),
        ("mip.one_opt".to_owned(), ParamValue::Feature(false)),
        ("mip.diving".to_owned(), ParamValue::Feature(false)),
        ("mip.rins".to_owned(), ParamValue::Feature(false)),
        ("mip.fix_propagate".to_owned(), ParamValue::Feature(false)),
        // 混合整数丸めの auto は根で試して限界が上がれば残すので、小さな問題を根で閉じてしまう
        (
            "mip.mir_cuts".to_owned(),
            ParamValue::Enum("off".to_owned().into()),
        ),
        (
            "mip.dive_backtracking".to_owned(),
            ParamValue::Feature(false),
        ),
        ("mip.exactly_one".to_owned(), ParamValue::Feature(false)),
        (
            "mip.objective_integrality".to_owned(),
            ParamValue::Feature(false),
        ),
        ("mip.propagation".to_owned(), ParamValue::Feature(false)),
    ]);
    for (k, v) in extra {
        raw.insert((*k).to_owned(), v.clone());
    }
    let params = ParamRegistry::new(MipFactory.params())
        .unwrap()
        .validate(&raw)
        .unwrap();
    SolveOptions {
        params,
        ..SolveOptions::default()
    }
}

/// 設定 (`rule`, `warm`) で解き、(最適値, LP の反復回数の合計, 最初の暫定解までのノード数) を返す。
fn solve(model: &Model, rule: &str, warm: bool, label: &str) -> (f64, u64, u64) {
    solve_with(model, options_with(rule, warm, &[]), label)
}

/// 設定 `options` で解き、(最適値, LP の反復回数の合計, 最初の暫定解までのノード数) を返す。
fn solve_with(model: &Model, options: SolveOptions, label: &str) -> (f64, u64, u64) {
    let mut solver = MipFactory.create(options).unwrap();
    let mut observer = RecordingObserver::default();
    let out = solver.solve(model, &mut observer, &StopToken::default());
    assert_eq!(out.status, Status::Optimal, "{label}: {out:?}");
    let first = observer
        .events
        .iter()
        .find(|e| matches!(e.kind, EventKind::Incumbent { .. }))
        .and_then(|e| e.nodes)
        .unwrap();
    (out.levels[0].value.unwrap(), out.stats.work, first)
}

#[test]
fn every_node_selection_matches_enumeration() {
    let (mut work, mut first) = ([0u64; 3], [0u64; 3]);
    for seed in 1..=40u64 {
        let rows = 1 + usize::try_from(seed % 4).unwrap();
        let cols = 2 + usize::try_from(seed % 4).unwrap();
        let problem = random_problem(seed, rows, cols);
        let expected = enumerate(&problem);
        let model = to_model(&problem);
        for (k, rule) in ["depth_first", "best_first", "hybrid"]
            .into_iter()
            .enumerate()
        {
            let label = format!("seed {seed}/{rule}");
            let (got, iterations, nodes) = solve(&model, rule, false, &label);
            assert!(
                (got - expected).abs() <= TOL,
                "{label}: {got} != {expected}"
            );
            work[k] += iterations;
            first[k] += nodes;
        }
    }
    // 効果テスト:選び方で調べるノードの順序が変わり、LP の反復回数の合計が変わる
    assert_ne!(work[0], work[1], "{work:?}");
    // hybrid は暫定解が出るまで深さ優先なので、最良優先より早い(少ないノード数で)最初の暫定解を得る
    assert!(first[2] < first[1], "最初の暫定解までのノード数 {first:?}");
    assert_eq!(
        first[2], first[0],
        "暫定解が出るまでは深さ優先と同じ順に調べる"
    );
}

/// 効果テスト:子ノードを親の基底から解き直すと、同じ最適値で LP の反復回数の合計が減る。
#[test]
fn warm_start_matches_enumeration_with_fewer_lp_iterations() {
    let (mut from_scratch, mut from_parent) = (0u64, 0u64);
    for seed in 1..=40u64 {
        let rows = 1 + usize::try_from(seed % 4).unwrap();
        let cols = 2 + usize::try_from(seed % 4).unwrap();
        let problem = random_problem(seed, rows, cols);
        let expected = enumerate(&problem);
        let model = to_model(&problem);
        for rule in ["depth_first", "best_first", "hybrid"] {
            let label = format!("seed {seed}/{rule}/warm");
            let (got, iterations, _) = solve(&model, rule, true, &label);
            assert!(
                (got - expected).abs() <= TOL,
                "{label}: {got} != {expected}"
            );
            from_parent += iterations;
            from_scratch += solve(&model, rule, false, &label).1;
        }
    }
    assert!(
        from_parent < from_scratch,
        "解き直しで LP の反復が減らない: {from_parent} / {from_scratch}"
    );
}

/// 効果テスト:分枝変数の選び方(`most_fractional`)とヒューリスティック(`rounding`・`lock_rounding`・
/// `fix_and_resolve`)も全列挙と一致し、作業量が変わる。ヒューリスティックは最初の暫定解を早める(少ないノード数で見つける)。
#[test]
fn branching_and_rounding_match_enumeration_and_change_the_search() {
    let most = [(
        "mip.branching",
        ParamValue::Enum("most_fractional".to_owned().into()),
    )];
    let round = [("mip.rounding", ParamValue::Feature(true))];
    let locks = [("mip.lock_rounding", ParamValue::Feature(true))];
    let fix = [("mip.fix_and_resolve", ParamValue::Feature(true))];
    let dive = [("mip.diving", ParamValue::Feature(true))];
    // RINS は暫定解が要るので、丸めと一緒に試す(全列挙と一致することだけを確かめる。効果は rins.rs)
    let rins = [
        ("mip.rounding", ParamValue::Feature(true)),
        ("mip.rins", ParamValue::Feature(true)),
    ];
    let mut by_rins = (0u64, 0u64);
    let mut diving = (0u64, 0u64);
    let (mut base, mut fractional, mut rounding) = ((0u64, 0u64), (0u64, 0u64), (0u64, 0u64));
    let (mut by_locks, mut fixing) = ((0u64, 0u64), (0u64, 0u64));
    let pseudo = [(
        "mip.branching",
        ParamValue::Enum("pseudocost".to_owned().into()),
    )];
    let reliable = [(
        "mip.branching",
        ParamValue::Enum("reliability".to_owned().into()),
    )];
    let (mut by_pseudo, mut by_reliability) = ((0u64, 0u64), (0u64, 0u64));
    for seed in 1..=40u64 {
        let rows = 1 + usize::try_from(seed % 4).unwrap();
        let cols = 2 + usize::try_from(seed % 4).unwrap();
        let problem = random_problem(seed, rows, cols);
        let expected = enumerate(&problem);
        let model = to_model(&problem);
        for (extra, total) in [
            (&[][..], &mut base),
            (&most[..], &mut fractional),
            (&round[..], &mut rounding),
            (&locks[..], &mut by_locks),
            (&fix[..], &mut fixing),
            (&dive[..], &mut diving),
            (&rins[..], &mut by_rins),
            (&pseudo[..], &mut by_pseudo),
            (&reliable[..], &mut by_reliability),
        ] {
            let label = format!("seed {seed}/{extra:?}");
            let options = options_with("depth_first", false, extra);
            let (got, iterations, first) = solve_with(&model, options, &label);
            assert!(
                (got - expected).abs() <= TOL,
                "{label}: {got} != {expected}"
            );
            total.0 += iterations;
            total.1 += first;
        }
    }
    assert_ne!(fractional.0, base.0, "分枝変数の選び方で作業量が変わらない");
    assert_ne!(by_pseudo.0, base.0, "擬似費用で作業量が変わらない");
    assert_ne!(
        by_reliability.0, by_pseudo.0,
        "強い分枝で作業量が変わらない"
    );
    assert!(
        rounding.1 < base.1,
        "丸めで最初の暫定解が早くならない: {} / {}",
        rounding.1,
        base.1
    );
    // ロックの丸めと、固定して解き直すヒューリスティックも、最初の暫定解を早める
    assert!(diving.1 < base.1, "飛び込み: {} / {}", diving.1, base.1);
    assert!(
        by_locks.1 < base.1,
        "ロックの丸め: {} / {}",
        by_locks.1,
        base.1
    );
    assert!(
        fixing.1 < base.1,
        "固定して解き直す: {} / {}",
        fixing.1,
        base.1
    );
}

/// 効果テスト:目的値の整数性(費用が整数なので有効)で限界を切り上げても全列挙と一致し、LP を解くノードが減る。
#[test]
fn objective_integrality_matches_enumeration_with_fewer_nodes() {
    let on = [("mip.objective_integrality", ParamValue::Feature(true))];
    let (mut plain, mut rounded_up) = (0u64, 0u64);
    for seed in 1..=40u64 {
        let rows = 1 + usize::try_from(seed % 4).unwrap();
        let cols = 2 + usize::try_from(seed % 4).unwrap();
        let problem = random_problem(seed, rows, cols);
        let expected = enumerate(&problem);
        let model = to_model(&problem);
        for (extra, total) in [(&[][..], &mut plain), (&on[..], &mut rounded_up)] {
            let label = format!("seed {seed}/{extra:?}");
            let mut solver = MipFactory
                .create(options_with("best_first", false, extra))
                .unwrap();
            let out = solver.solve(
                &model,
                &mut RecordingObserver::default(),
                &StopToken::default(),
            );
            assert_eq!(out.status, Status::Optimal, "{label}: {out:?}");
            let got = out.levels[0].value.unwrap();
            assert!(
                (got - expected).abs() <= TOL,
                "{label}: {got} != {expected}"
            );
            *total += out.stats.nodes.unwrap();
        }
    }
    assert!(
        rounded_up < plain,
        "目的値の整数性でノードが減らない: {rounded_up} / {plain}"
    );
}

/// 箱詰め(品物 `sizes` を箱 `bins` 個に 1 つずつ入れ、最大の積載量 L を最小化)。L は連続変数で、
/// `L − Σ_i s_i x[i,b] ≥ 0` からしか下限を受けないので暗黙の整数(MIP-3)。
fn max_load_model(sizes: &[f64], bins: u32) -> Model {
    let mut m = Model::default();
    let n = u32::try_from(sizes.len()).unwrap();
    for _ in 0..n * bins {
        m.vars.push(VarKind::Binary, 0.0, 1.0).unwrap();
    }
    let load = VarId(n * bins);
    m.vars
        .push(VarKind::Continuous, 0.0, f64::INFINITY)
        .unwrap();
    let g = m.groups.push("rows").unwrap();
    for i in 0..n {
        let terms = (0..bins).map(|b| (VarId(i * bins + b), 1.0));
        m.linear.push(g, terms, 0.0, 1.0, 1.0).unwrap();
    }
    for b in 0..bins {
        let items = (0..n).map(|i| (VarId(i * bins + b), -sizes[i as usize]));
        let terms = std::iter::once((load, 1.0)).chain(items);
        m.linear.push(g, terms, 0.0, 0.0, f64::INFINITY).unwrap();
    }
    m.objective.terms.push("load", [(load, 1.0)], 0.0).unwrap();
    m.objective.levels.push(ObjectiveLevel {
        weights: vec![(TermId(0), 1.0)],
    });
    m.objective.sense = Sense::Minimize;
    m
}

/// 全ての割り当てを調べた、最大の積載量の最小値。
fn min_max_load(sizes: &[f64], bins: usize) -> f64 {
    let mut assign = vec![0usize; sizes.len()];
    let mut best = f64::INFINITY;
    loop {
        let mut loads = vec![0.0; bins];
        for (&b, &s) in assign.iter().zip(sizes) {
            loads[b] += s;
        }
        best = best.min(loads.iter().copied().fold(0.0, f64::max));
        let Some(i) = assign.iter().position(|&b| b + 1 < bins) else {
            return best;
        };
        assign[i] += 1;
        assign[..i].fill(0);
    }
}

/// 効果テスト:連続変数の最大の積載量も暗黙の整数として目的値の整数性に数えるので、限界を切り上げてノードが減り、
/// 全列挙と一致する。
#[test]
fn implied_integer_max_load_rounds_the_bound() {
    let on = [("mip.objective_integrality", ParamValue::Feature(true))];
    let (mut plain, mut rounded_up) = (0u64, 0u64);
    for seed in 1..=10u64 {
        let mut rng = Rng(seed.wrapping_mul(0xD1B5_4A32_D192_ED03) | 1);
        let sizes: Vec<f64> = (0..7).map(|_| rng.int(3, 12)).collect();
        let expected = min_max_load(&sizes, 3);
        let model = max_load_model(&sizes, 3);
        for (extra, total) in [(&[][..], &mut plain), (&on[..], &mut rounded_up)] {
            let label = format!("seed {seed}/{extra:?}");
            let options = options_with("best_first", false, extra);
            let mut solver = MipFactory.create(options).unwrap();
            let out = solver.solve(
                &model,
                &mut RecordingObserver::default(),
                &StopToken::default(),
            );
            assert_eq!(out.status, Status::Optimal, "{label}: {out:?}");
            let got = out.levels[0].value.unwrap();
            assert!(
                (got - expected).abs() <= TOL,
                "{label}: {got} != {expected}"
            );
            *total += out.stats.nodes.unwrap();
        }
    }
    assert!(
        rounded_up < plain,
        "暗黙の整数で限界を切り上げてもノードが減らない: {rounded_up} / {plain}"
    );
}

/// 効果テスト:ノードの上下限の伝播を使っても全列挙と一致し、LP を解くノードが減る(生成した整数計画と、
/// 目的の行から最大の積載量の上限が伝わる箱詰め)。
#[test]
fn propagation_matches_enumeration_with_fewer_nodes() {
    let on = [("mip.propagation", ParamValue::Feature(true))];
    let integrality = [("mip.objective_integrality", ParamValue::Feature(true))];
    let both = [integrality[0].clone(), on[0].clone()];
    let mut cases: Vec<(String, Model, f64)> = (1..=40u64)
        .map(|seed| {
            let rows = 1 + usize::try_from(seed % 4).unwrap();
            let cols = 2 + usize::try_from(seed % 4).unwrap();
            let problem = random_problem(seed, rows, cols);
            (
                format!("seed {seed}"),
                to_model(&problem),
                enumerate(&problem),
            )
        })
        .collect();
    for seed in 1..=6u64 {
        let mut rng = Rng(seed.wrapping_mul(0xD1B5_4A32_D192_ED03) | 1);
        let sizes: Vec<f64> = (0..7).map(|_| rng.int(3, 12)).collect();
        let label = format!("max load {seed}");
        cases.push((label, max_load_model(&sizes, 3), min_max_load(&sizes, 3)));
    }
    let (mut plain, mut propagated) = (0u64, 0u64);
    for (label, model, expected) in &cases {
        // 箱詰めは目的値の整数性も使う(暫定値 − 1 の上限が、目的の行から積載量の行へ伝わる)
        let max_load = label.starts_with("max load");
        let runs: [(&[(&str, ParamValue)], &mut u64); 2] = if max_load {
            [(&integrality, &mut plain), (&both, &mut propagated)]
        } else {
            [(&[], &mut plain), (&on, &mut propagated)]
        };
        for (extra, total) in runs {
            let options = options_with("best_first", true, extra);
            let mut solver = MipFactory.create(options).unwrap();
            let out = solver.solve(
                model,
                &mut RecordingObserver::default(),
                &StopToken::default(),
            );
            assert_eq!(out.status, Status::Optimal, "{label}/{extra:?}: {out:?}");
            let got = out.levels[0].value.unwrap();
            assert!(
                (got - expected).abs() <= TOL,
                "{label}/{extra:?}: {got} != {expected}"
            );
            *total += out.stats.nodes.unwrap();
        }
    }
    assert!(
        propagated < plain,
        "上下限の伝播でノードが減らない: {propagated} / {plain}"
    );
}
