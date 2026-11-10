//! 根の切除平面の効果テスト:被覆の切除平面(`mip.cover_cuts`)でナップサックが、クリークの切除平面(`mip.clique_cuts`)
//! でグラフ彩色が、最適値を変えずに少ないノードで解けることを確かめる。関連:`src/cuts.rs`、`src/cover_cut.rs`・
//! `src/clique_cut.rs`(選び方の単体テスト)。

use std::collections::BTreeMap;

use wingopt_ir::{Model, ObjectiveLevel, Sense, Status, TermId, VarId, VarKind};
use wingopt_solver_api::{
    NullObserver, ParamRegistry, ParamValue, SolveOptions, SolverFactory, StopToken,
};
use wingopt_solver_mip::MipFactory;

/// 0-1 のナップサック:重み `weights`、価値 `values`、容量 `capacity` で、価値の和を最大にする。
fn knapsack(weights: &[f64], values: &[f64], capacity: f64) -> Model {
    let mut m = Model::default();
    let g = m.groups.push("g").unwrap();
    let x: Vec<VarId> = weights
        .iter()
        .map(|_| m.vars.push(VarKind::Binary, 0.0, 1.0).unwrap())
        .collect();
    let row: Vec<_> = x.iter().copied().zip(weights.iter().copied()).collect();
    m.linear
        .push(g, row, 0.0, f64::NEG_INFINITY, capacity)
        .unwrap();
    let obj: Vec<_> = x.iter().copied().zip(values.iter().copied()).collect();
    m.objective.terms.push("value", obj, 0.0).unwrap();
    m.objective.levels.push(ObjectiveLevel {
        weights: vec![(TermId(0), 1.0)],
    });
    m.objective.sense = Sense::Maximize;
    m
}

/// グラフ彩色の割り当て型:頂点 `n`、辺 `edges`、色 `colors`。`x_vc`(頂点 v が色 c)、`y_c`(色 c を使う)、
/// 隣は違う色、`x_vc ≤ y_c`、各頂点はちょうど 1 色。使う色の数を最小にする。
fn coloring(n: usize, edges: &[(usize, usize)], colors: usize) -> Model {
    let mut m = Model::default();
    let rows = m.groups.push("g").unwrap();
    let assign: Vec<Vec<VarId>> = (0..n)
        .map(|_| {
            (0..colors)
                .map(|_| m.vars.push(VarKind::Binary, 0.0, 1.0).unwrap())
                .collect()
        })
        .collect();
    let used: Vec<VarId> = (0..colors)
        .map(|_| m.vars.push(VarKind::Binary, 0.0, 1.0).unwrap())
        .collect();
    for row in &assign {
        let once: Vec<_> = row.iter().map(|&v| (v, 1.0)).collect();
        m.linear.push(rows, once, 0.0, 1.0, 1.0).unwrap();
        for (c, &v) in row.iter().enumerate() {
            m.linear
                .push(
                    rows,
                    [(v, 1.0), (used[c], -1.0)],
                    0.0,
                    f64::NEG_INFINITY,
                    0.0,
                )
                .unwrap();
        }
    }
    for &(u, v) in edges {
        for (&a, &b) in assign[u].iter().zip(&assign[v]) {
            m.linear
                .push(rows, [(a, 1.0), (b, 1.0)], 0.0, f64::NEG_INFINITY, 1.0)
                .unwrap();
        }
    }
    let obj: Vec<_> = used.iter().map(|&v| (v, 1.0)).collect();
    m.objective.terms.push("colors", obj, 0.0).unwrap();
    m.objective.levels.push(ObjectiveLevel {
        weights: vec![(TermId(0), 1.0)],
    });
    m
}

/// 切除平面の種類 `kind` を `cuts` にして(分枝変数は添字最小、ヒューリスティックなしで分枝だけを比べる)解き、
/// (最適値, ノード数) を返す。
fn solve(m: &Model, kind: &str, cuts: bool) -> (f64, u64) {
    let raw: BTreeMap<String, ParamValue> = [
        (kind, ParamValue::Feature(cuts)),
        ("mip.branching", ParamValue::Enum("first".to_owned().into())),
        ("mip.rounding", ParamValue::Feature(false)),
        ("mip.lock_rounding", ParamValue::Feature(false)),
        ("mip.fix_and_resolve", ParamValue::Feature(false)),
        ("mip.diving", ParamValue::Feature(false)),
        ("mip.rins", ParamValue::Feature(false)),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v))
    .collect();
    let params = ParamRegistry::new(MipFactory.params())
        .unwrap()
        .validate(&raw)
        .unwrap();
    let options = SolveOptions {
        params,
        ..SolveOptions::default()
    };
    let out =
        MipFactory
            .create(options)
            .unwrap()
            .solve(m, &mut NullObserver, &StopToken::default());
    assert_eq!(out.status, Status::Optimal, "cuts={cuts}");
    (out.levels[0].value.unwrap(), out.stats.nodes.unwrap())
}

#[test]
fn cover_cuts_close_small_knapsacks_at_the_root() {
    // 被覆の切除平面で根の LP 緩和が整数になる(ノードは off 6・21、on 1・1)
    let cases: [(&[f64], &[f64], f64); 2] = [
        (&[3.0, 5.0, 4.0, 6.0], &[4.0, 6.0, 5.0, 7.0], 10.0),
        (
            &[5.0, 5.0, 5.0, 5.0, 5.0, 5.0, 5.0],
            &[6.0, 7.0, 8.0, 6.0, 7.0, 8.0, 9.0],
            17.0,
        ),
    ];
    for (w, v, c) in cases {
        let m = knapsack(w, v, c);
        let (off, on) = (
            solve(&m, "mip.cover_cuts", false),
            solve(&m, "mip.cover_cuts", true),
        );
        assert!((off.0 - on.0).abs() < 1e-9, "{off:?} {on:?}");
        assert_eq!(on.1, 1, "{off:?} {on:?}");
        assert!(off.1 > 1, "{off:?} {on:?}");
    }
}

#[test]
fn clique_cuts_raise_the_coloring_bound_to_the_clique_size() {
    // 5 頂点の完全グラフ K5 と、それにつながる 3 頂点:最適は 5 色。LP 緩和は 2 色程度だが、クリークの切除平面
    // Σ_{v∈K5} x_vc ≤ y_c で根の限界が 5 になる
    let mut edges: Vec<(usize, usize)> = Vec::new();
    for u in 0..5 {
        for v in u + 1..5 {
            edges.push((u, v));
        }
    }
    edges.extend([(4, 5), (5, 6), (6, 7), (7, 0)]);
    let m = coloring(8, &edges, 6);
    let off = solve(&m, "mip.clique_cuts", false);
    let on = solve(&m, "mip.clique_cuts", true);
    assert!(
        (off.0 - 5.0).abs() < 1e-9 && (on.0 - 5.0).abs() < 1e-9,
        "{off:?} {on:?}"
    );
    assert!(on.1 < off.1, "{off:?} {on:?}");
}
