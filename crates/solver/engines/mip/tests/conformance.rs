//! 手計算できる MIP の問題集:0-1 ナップサック・緩和が分数になる整数計画・混合整数・実行不能・非有界を解いて確かめる。
//!
//! あわせて、暫定解のイベント(目的値が単調に良くなる)・中断・時間制限・Capability を確かめる。
//! MIP は IR の表へ直接追加して作る。関連:`src/branch.rs`、`random.rs`(全列挙との突き合わせ)。

use std::collections::BTreeMap;
use std::time::Duration;

use wingopt_ir::{
    EventKind, Model, ObjectiveLevel, Sense, Status, TermId, Termination, VarId, VarKind,
};
use wingopt_solver_api::{
    NullObserver, ParamRegistry, ParamValue, RecordingObserver, SolveOptions, SolveOutcome,
    SolverFactory, StopToken,
};
use wingopt_solver_mip::MipFactory;

const INF: f64 = f64::INFINITY;
const TOL: f64 = 1e-6;

/// 変数 1 つ:(種別, 下限, 上限)。
type Var = (VarKind, f64, f64);
/// 制約 1 行:(項, 下限, 上限)。
type Row<'a> = (&'a [(u32, f64)], f64, f64);

/// 変数・制約・目的の項と向きから MIP を作る。
fn mip(vars: &[Var], rows: &[Row<'_>], objective: &[(u32, f64)], sense: Sense) -> Model {
    let mut m = Model::default();
    for &(kind, lb, ub) in vars {
        m.vars.push(kind, lb, ub).unwrap();
    }
    let g = m.groups.push("rows").unwrap();
    for &(terms, lo, up) in rows {
        let terms = terms.iter().map(|&(v, a)| (VarId(v), a));
        m.linear.push(g, terms, 0.0, lo, up).unwrap();
    }
    let terms = objective.iter().map(|&(v, a)| (VarId(v), a));
    m.objective.terms.push("obj", terms, 0.0).unwrap();
    m.objective.levels.push(ObjectiveLevel {
        weights: vec![(TermId(0), 1.0)],
    });
    m.objective.sense = sense;
    m
}

/// 方式:(名前, パラメータ)。
type Variant = (&'static str, &'static [(&'static str, &'static str)]);

/// ベース(深さ優先・最初から解く・添字最小で分枝・ヒューリスティックなし)のパラメータに、工夫を足した組(後のものが優先)。
macro_rules! base {
    ($($k:literal => $v:literal),*) => {
        &[
            ("mip.node_selection", "depth_first"),
            ("mip.warm_start", "off"),
            ("mip.branching", "first"),
            ("mip.rounding", "off"),
            ("mip.lock_rounding", "off"),
            ("mip.fix_and_resolve", "off"),
            ("mip.one_opt", "off"),
            ("mip.diving", "off"),
            ("mip.rins", "off"),
            ("mip.dive_backtracking", "off"),
            ("mip.exactly_one", "off"),
            $(($k, $v)),*
        ]
    };
}

/// 全方式:ベース → 工夫を 1 つ足したもの → 既定の組み合わせ。
const RULES: [Variant; 16] = [
    ("base", base!()),
    ("best_first", base!("mip.node_selection" => "best_first")),
    ("hybrid", base!("mip.node_selection" => "hybrid")),
    ("warm_start", base!("mip.warm_start" => "on")),
    (
        "most_fractional",
        base!("mip.branching" => "most_fractional"),
    ),
    ("pseudocost", base!("mip.branching" => "pseudocost")),
    ("reliability", base!("mip.branching" => "reliability")),
    ("rounding", base!("mip.rounding" => "on")),
    ("lock_rounding", base!("mip.lock_rounding" => "on")),
    ("fix_and_resolve", base!("mip.fix_and_resolve" => "on")),
    (
        "one_opt",
        base!("mip.rounding" => "on", "mip.one_opt" => "on"),
    ),
    ("diving", base!("mip.diving" => "on")),
    ("rins", base!("mip.rounding" => "on", "mip.rins" => "on")),
    (
        "dive_backtracking",
        base!("mip.diving" => "on", "mip.dive_backtracking" => "on"),
    ),
    ("exactly_one", base!("mip.exactly_one" => "on")),
    ("default", &[]),
];

/// パラメータの組の設定(`on` / `off` は真偽値、他は列挙型の値)。
fn options((_, params): Variant) -> SolveOptions {
    let raw: BTreeMap<String, ParamValue> = params
        .iter()
        .map(|&(k, v)| {
            // 選択型(`mip.mir_cuts` の off など)は名前のまま、on・off 型は真偽にする
            let choice = MipFactory
                .params()
                .iter()
                .any(|p| p.id == k && matches!(p.default, ParamValue::Enum(_)));
            let value = match v {
                "on" if !choice => ParamValue::Feature(true),
                "off" if !choice => ParamValue::Feature(false),
                _ => ParamValue::Enum(v.to_owned().into()),
            };
            (k.to_owned(), value)
        })
        .collect();
    let params = ParamRegistry::new(MipFactory.params())
        .unwrap()
        .validate(&raw)
        .unwrap();
    SolveOptions {
        params,
        ..SolveOptions::default()
    }
}

fn solve(model: &Model, options: SolveOptions, stop: &StopToken) -> SolveOutcome {
    let mut solver = MipFactory.create(options).unwrap();
    solver.capabilities().check(model).unwrap();
    solver.solve(model, &mut NullObserver, stop)
}

fn assert_optimal(model: &Model, value: f64, x: Option<&[f64]>, label: &str) {
    for rule in RULES {
        let name = format!("{label}/{}", rule.0);
        assert_optimal_with(model, value, x, &name, options(rule));
    }
}

fn assert_optimal_with(
    model: &Model,
    value: f64,
    x: Option<&[f64]>,
    label: &str,
    options: SolveOptions,
) {
    let out = solve(model, options, &StopToken::default());
    assert_eq!(out.status, Status::Optimal, "{label}: {out:?}");
    let level = out.levels[0];
    assert!(
        (level.value.unwrap() - value).abs() <= TOL,
        "{label}: {level:?}"
    );
    assert_eq!(level.bound, level.value, "{label}");
    let values = out.solution.unwrap().values;
    for (j, &kind) in model.vars.kind.iter().enumerate() {
        if kind != VarKind::Continuous {
            assert_eq!(
                values[j],
                values[j].round(),
                "{label}: x{j} = {}",
                values[j]
            );
        }
    }
    if let Some(x) = x {
        let close = values.iter().zip(x).all(|(a, b)| (a - b).abs() <= TOL);
        assert!(close, "{label}: {values:?} != {x:?}");
    }
}

const BIN: Var = (VarKind::Binary, 0.0, 1.0);
const INT: Var = (VarKind::Integer, 0.0, INF);

#[test]
fn knapsack_with_binaries() {
    // max 5a + 4b + 3c、3 本の容量制約。a = b = 1 で 9(a = c = 1 は 8、b = c = 1 は 7)
    let rows: &[Row<'_>] = &[
        (&[(0, 2.0), (1, 3.0), (2, 1.0)], -INF, 5.0),
        (&[(0, 4.0), (1, 1.0), (2, 2.0)], -INF, 11.0),
        (&[(0, 3.0), (1, 4.0), (2, 2.0)], -INF, 8.0),
    ];
    let m = mip(
        &[BIN; 3],
        rows,
        &[(0, 5.0), (1, 4.0), (2, 3.0)],
        Sense::Maximize,
    );
    assert_optimal(&m, 9.0, Some(&[1.0, 1.0, 0.0]), "knapsack");
}

#[test]
fn integer_program_with_fractional_relaxation() {
    // max x + y、-x + y ≤ 1、3x + 2y ≤ 12、2x + 3y ≤ 12。緩和は (2.4, 2.4) で 4.8、整数では 4((2, 2) など複数)
    let rows: &[Row<'_>] = &[
        (&[(0, -1.0), (1, 1.0)], -INF, 1.0),
        (&[(0, 3.0), (1, 2.0)], -INF, 12.0),
        (&[(0, 2.0), (1, 3.0)], -INF, 12.0),
    ];
    let m = mip(&[INT; 2], rows, &[(0, 1.0), (1, 1.0)], Sense::Maximize);
    assert_optimal(&m, 4.0, None, "fractional relaxation");
}

#[test]
fn mixed_integer_and_negative_bounds() {
    // min x + y、x + y ≥ 1.5、x は整数、0 ≤ y ≤ 0.3 → x ≥ 1.2 なので x = 2、y = 0
    let vars = [INT, (VarKind::Continuous, 0.0, 0.3)];
    let m = mip(
        &vars,
        &[(&[(0, 1.0), (1, 1.0)], 1.5, INF)],
        &[(0, 1.0), (1, 1.0)],
        Sense::Minimize,
    );
    assert_optimal(&m, 2.0, Some(&[2.0, 0.0]), "mixed");

    // min x、x ≥ -2.5、x は自由な整数 → -2
    let vars = [(VarKind::Integer, -INF, INF)];
    let m = mip(
        &vars,
        &[(&[(0, 1.0)], -2.5, INF)],
        &[(0, 1.0)],
        Sense::Minimize,
    );
    assert_optimal(&m, -2.0, Some(&[-2.0]), "negative");

    // 連続変数だけなら LP と同じ
    let vars = [(VarKind::Continuous, 0.0, INF); 2];
    let m = mip(
        &vars,
        &[(&[(0, 1.0), (1, 1.0)], -INF, 1.5)],
        &[(0, 1.0), (1, 2.0)],
        Sense::Maximize,
    );
    assert_optimal(&m, 3.0, Some(&[0.0, 1.5]), "continuous only");
}

#[test]
fn infeasible_and_unbounded_are_detected() {
    for rule in RULES {
        // 2x = 1 を満たす整数は無い(緩和は実行可能)
        let m = mip(
            &[(VarKind::Integer, 0.0, 10.0)],
            &[(&[(0, 2.0)], 1.0, 1.0)],
            &[(0, 1.0)],
            Sense::Minimize,
        );
        let out = solve(&m, options(rule), &StopToken::default());
        assert_eq!((out.status, out.solution), (Status::Infeasible, None));

        // 上下限の間に整数が無い
        let m = mip(
            &[(VarKind::Integer, 0.2, 0.8)],
            &[],
            &[(0, 1.0)],
            Sense::Minimize,
        );
        let out = solve(&m, options(rule), &StopToken::default());
        assert_eq!(out.status, Status::Infeasible);

        // 緩和が非有界
        let m = mip(&[INT], &[], &[(0, 1.0)], Sense::Maximize);
        let out = solve(&m, options(rule), &StopToken::default());
        assert_eq!(out.status, Status::InfeasibleOrUnbounded);
    }
}

#[test]
fn incumbents_improve_and_the_last_is_the_answer() {
    let rows: &[Row<'_>] = &[(&[(0, 3.0), (1, 5.0), (2, 4.0), (3, 6.0)], -INF, 10.0)];
    let m = mip(
        &[BIN; 4],
        rows,
        &[(0, 4.0), (1, 6.0), (2, 5.0), (3, 7.0)],
        Sense::Maximize,
    );
    // 被覆・混合整数丸めの切除平面を足すと根で閉じるので、分枝の途中のイベントを見るために切る
    let no_cuts: Variant = (
        "no_cuts",
        &[("mip.cover_cuts", "off"), ("mip.mir_cuts", "off")],
    );
    let mut solver = MipFactory.create(options(no_cuts)).unwrap();
    let mut observer = RecordingObserver::default();
    let out = solver.solve(&m, &mut observer, &StopToken::default());
    assert_eq!(out.status, Status::Optimal);
    assert!(
        matches!(&observer.events[0].kind, EventKind::Phase { name } if name == "mip.branch_and_bound")
    );
    let values: Vec<f64> = observer
        .events
        .iter()
        .filter_map(|e| match &e.kind {
            EventKind::Incumbent { levels, .. } => levels[0].value,
            _ => None,
        })
        .collect();
    assert_ne!(values.len(), 0);
    // 最大化なので暫定値は増え続け、最後が最適値(c = d = 1 で 4 + 6 = 10 ≤ 10、5 + 7 = 12。他の組は 11 以下か容量超え)
    assert!(values.windows(2).all(|w| w[1] > w[0]), "{values:?}");
    assert_eq!(values.last().copied(), out.levels[0].value);
    assert!(
        (out.levels[0].value.unwrap() - 12.0).abs() <= TOL,
        "{out:?}"
    );
    // ノード数:イベントでは単調に増え、最終値は統計と一致する(分枝が要る問題なので根より多い)
    let nodes: Vec<u64> = observer.events.iter().filter_map(|e| e.nodes).collect();
    assert!(nodes.windows(2).all(|w| w[1] >= w[0]), "{nodes:?}");
    let total = out.stats.nodes.unwrap();
    assert!(
        total > 1 && nodes.iter().all(|&n| n <= total),
        "{total} {nodes:?}"
    );
}

#[test]
fn stop_token_and_time_limit_stop_the_search() {
    let m = mip(
        &[INT; 2],
        &[(&[(0, 2.0), (1, 2.0)], -INF, 3.0)],
        &[(0, 1.0), (1, 1.0)],
        Sense::Maximize,
    );
    let stop = StopToken::default();
    stop.stop();
    let out = solve(&m, SolveOptions::default(), &stop);
    assert_eq!(
        (out.status, out.termination),
        (Status::NotFound, Termination::Interrupted)
    );
    let timed = SolveOptions {
        time_limit: Some(Duration::ZERO),
        ..SolveOptions::default()
    };
    let out = solve(&m, timed, &StopToken::default());
    assert_eq!(out.termination, Termination::TimeLimit);
}

#[test]
fn factory_declares_integer_capabilities_and_node_selection() {
    assert_eq!(MipFactory.id(), "wingopt.mip");
    // MIP のパラメータに続いて、LP 緩和に効く LP のパラメータを同じ ID のまま受け付ける(LP-13、ADR 0021)
    let ids: Vec<_> = MipFactory.params().iter().map(|p| p.id).collect();
    let lp_ids = wingopt_solver_lp::PARAMS.iter().map(|p| p.id);
    let expected: Vec<_> = [
        "mip.node_selection",
        "mip.warm_start",
        "mip.branching",
        "mip.rounding",
        "mip.lock_rounding",
        "mip.fix_and_resolve",
        "mip.one_opt",
        "mip.fix_propagate",
        "mip.diving",
        "mip.dive_backtracking",
        "mip.rins",
        "mip.objective_integrality",
        "mip.propagation",
        "mip.cover_cuts",
        "mip.clique_probing",
        "mip.cover_lifting",
        "mip.clique_cuts",
        "mip.mir_cuts",
        "mip.path_cuts",
        "mip.symmetry",
        "mip.symmetry_rows",
        "mip.restart",
        "mip.reduced_cost_fixing",
        "mip.exactly_one",
    ]
    .into_iter()
    .chain(lp_ids)
    .collect();
    assert_eq!(ids, expected);
    // 既定(auto)は hybrid を選び、その選択を resolved で返す(LP 緩和の auto の解決も続けて返す)
    let m = mip(&[BIN], &[], &[(0, 1.0)], Sense::Maximize);
    let out = solve(&m, SolveOptions::default(), &StopToken::default());
    let resolved: Vec<_> = out
        .resolved
        .iter()
        .map(|(k, v)| (*k, v.to_string()))
        .collect();
    assert_eq!(
        resolved[..2],
        [
            ("mip.node_selection", "hybrid".to_owned()),
            ("mip.branching", "reliability".to_owned())
        ]
    );
    assert!(resolved.contains(&("lp.simplex.dual_ratio", "textbook".to_owned())));
    let caps = MipFactory
        .create(SolveOptions::default())
        .unwrap()
        .capabilities();
    assert!(caps.continuous && caps.integer && caps.binary && caps.linear_constraints);
    assert!(!caps.native_lexicographic);
}

/// 効果テスト:`lp.*` のパラメータが LP 緩和に届く(LP-13)。単体法の比の検定を変えると、最適値は同じまま LP の
/// 反復回数(作業量)が変わる。
#[test]
fn lp_params_reach_the_relaxation() {
    // 上下限の幅の小さい 0-1 変数が多い問題(長い歩幅が効きうる):Σ a_j x_j ≤ b を満たして Σ c_j x_j を最大化
    let weights = [3.0, 5.0, 4.0, 2.0, 6.0, 7.0, 3.0, 4.0];
    let values = [4.0, 6.0, 5.0, 3.0, 8.0, 9.0, 4.0, 6.0];
    let row: Vec<(u32, f64)> = (0u32..).zip(weights).collect();
    let objective: Vec<(u32, f64)> = (0u32..).zip(values).collect();
    let m = mip(
        &[BIN; 8],
        &[(&row, f64::NEG_INFINITY, 15.0)],
        &objective,
        Sense::Maximize,
    );
    let run = |ratio: &str| {
        let raw = BTreeMap::from([(
            "lp.simplex.dual_ratio".to_owned(),
            ParamValue::Enum(ratio.to_owned().into()),
        )]);
        let params = ParamRegistry::new(MipFactory.params())
            .unwrap()
            .validate(&raw)
            .unwrap();
        let options = SolveOptions {
            params,
            ..SolveOptions::default()
        };
        solve(&m, options, &StopToken::default())
    };
    let (textbook, flipping) = (run("textbook"), run("bound_flipping"));
    for out in [&textbook, &flipping] {
        assert_eq!(out.status, Status::Optimal);
        assert!((out.levels[0].value.unwrap() - 21.0).abs() <= 1e-6);
    }
    assert_ne!(
        textbook.stats.work, flipping.stats.work,
        "lp.simplex.dual_ratio が LP 緩和に届いていない"
    );
}

#[test]
fn auto_resolves_to_the_value_named_in_the_summary() {
    // パラメータの説明の「auto は X」と、エンジンが解決して返す値が一致する(説明と実装の食い違いを防ぐ。CP-1 では
    // 説明が forward_checking なのに hall_intervals を選んでいた)
    let mut m = Model::default();
    m.vars.push(VarKind::Integer, 0.0, 1.0).unwrap();
    let mut solver = MipFactory.create(SolveOptions::default()).unwrap();
    let out = solver.solve(&m, &mut NullObserver, &StopToken::default());
    let resolved: Vec<(&str, String)> = out
        .resolved
        .iter()
        .map(|(k, v)| (*k, v.to_string()))
        .collect();
    let mut named = 0;
    // LP のパラメータ(`lp.*`)は、そのアルゴリズムを使ったときだけ解決するので、MIP のパラメータだけを確かめる
    for spec in MipFactory
        .params()
        .iter()
        .filter(|p| p.id.starts_with("mip."))
    {
        let Some(rest) = spec.summary.split("auto は ").nth(1) else {
            continue;
        };
        let value: String = rest
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect();
        assert!(
            resolved.contains(&(spec.id, value.clone())),
            "{}: 説明は {value}、解決は {resolved:?}",
            spec.id
        );
        named += 1;
    }
    assert!(named > 0);
}
