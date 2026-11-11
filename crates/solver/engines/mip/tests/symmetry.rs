//! 割り当て型の対称性を崩す固定(`mip.symmetry`)と列の並びの行(`mip.symmetry_rows`)の効果テスト:グラフ彩色で、
//! 固定すると最適値を変えずにノードが減ること、もとからある両立する崩しの行(色の順・先頭の頂点の色)があっても
//! 固定が効くこと、色ごとに費用が違う(対称でない)問題では何もしないこと、最大の積載量を最小にする箱詰めで、列の
//! 並びの行を足すと最適値を変えずにノードが減ることを確かめる。関連:`src/orbitope.rs`、`src/col_swap.rs`、
//! `src/sym_compat.rs`。

use std::collections::BTreeMap;

use wingopt_ir::{Model, ObjectiveLevel, Status, TermId, VarId, VarKind};
use wingopt_solver_api::{
    NullObserver, ParamRegistry, ParamValue, SolveOptions, SolverFactory, StopToken,
};
use wingopt_solver_mip::MipFactory;

/// グラフ彩色の割り当て型:頂点 `n`、辺 `edges`、色 `colors`、色 c を使う費用 `cost[c]`。`ordered` なら色の順
/// `y_c ≥ y_{c+1}` と `x_{00} = 1` の行も足す(ベンチの定式化と同じ崩し)。
fn coloring(vertices: usize, edges: &[(usize, usize)], cost: &[f64], ordered: bool) -> Model {
    let colors = cost.len();
    let mut m = Model::default();
    let g = m.groups.push("g").unwrap();
    let assign: Vec<Vec<VarId>> = (0..vertices)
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
        m.linear.push(g, once, 0.0, 1.0, 1.0).unwrap();
        for (c, &v) in row.iter().enumerate() {
            m.linear
                .push(g, [(v, 1.0), (used[c], -1.0)], 0.0, f64::NEG_INFINITY, 0.0)
                .unwrap();
        }
    }
    for &(u, v) in edges {
        for (&a, &b) in assign[u].iter().zip(&assign[v]) {
            m.linear
                .push(g, [(a, 1.0), (b, 1.0)], 0.0, f64::NEG_INFINITY, 1.0)
                .unwrap();
        }
    }
    if ordered {
        for c in 0..colors - 1 {
            m.linear
                .push(
                    g,
                    [(used[c], 1.0), (used[c + 1], -1.0)],
                    0.0,
                    0.0,
                    f64::INFINITY,
                )
                .unwrap();
        }
        m.linear
            .push(g, [(assign[0][0], 1.0)], 0.0, 1.0, 1.0)
            .unwrap();
    }
    let obj: Vec<_> = used.iter().copied().zip(cost.iter().copied()).collect();
    m.objective.terms.push("colors", obj, 0.0).unwrap();
    m.objective.levels.push(ObjectiveLevel {
        weights: vec![(TermId(0), 1.0)],
    });
    m
}

/// 奇数の閉路 C7 と、各頂点に 2 つずつ外側の頂点をつないだグラフ(最適 3 色。色を入れ替えた解が多い)。
fn graph() -> (usize, Vec<(usize, usize)>) {
    let mut edges: Vec<(usize, usize)> = (0..7).map(|v| (v, (v + 1) % 7)).collect();
    for v in 0..7 {
        edges.push((v, 7 + v));
        edges.push((v, 7 + (v + 1) % 7));
    }
    (14, edges)
}

/// 重み `weights` の品目を `bins` 個の箱に分け、最も重い箱の積載量 L(連続変数)を最小にする。
fn max_load(weights: &[f64], bins: usize) -> Model {
    let mut m = Model::default();
    let g = m.groups.push("g").unwrap();
    let assign: Vec<Vec<VarId>> = weights
        .iter()
        .map(|_| {
            (0..bins)
                .map(|_| m.vars.push(VarKind::Binary, 0.0, 1.0).unwrap())
                .collect()
        })
        .collect();
    let load = m
        .vars
        .push(VarKind::Continuous, 0.0, f64::INFINITY)
        .unwrap();
    for row in &assign {
        let once: Vec<_> = row.iter().map(|&v| (v, 1.0)).collect();
        m.linear.push(g, once, 0.0, 1.0, 1.0).unwrap();
    }
    for b in 0..bins {
        let mut row: Vec<_> = assign
            .iter()
            .zip(weights)
            .map(|(r, &w)| (r[b], w))
            .collect();
        row.push((load, -1.0));
        m.linear.push(g, row, 0.0, f64::NEG_INFINITY, 0.0).unwrap();
    }
    m.objective
        .terms
        .push("load", vec![(load, 1.0)], 0.0)
        .unwrap();
    m.objective.levels.push(ObjectiveLevel {
        weights: vec![(TermId(0), 1.0)],
    });
    m
}

/// `mip.symmetry` を `on` にして(分枝は添字最小、ヒューリスティックなし)解き、(最適値, ノード数) を返す。
fn solve(m: &Model, on: bool) -> (f64, u64) {
    solve_with(m, on, true)
}

/// `mip.symmetry` を `on`、`mip.symmetry_rows` を `rows` にして解く。
fn solve_with(m: &Model, on: bool, rows: bool) -> (f64, u64) {
    let raw: BTreeMap<String, ParamValue> = [
        ("mip.symmetry", ParamValue::Feature(on)),
        ("mip.symmetry_rows", ParamValue::Feature(rows)),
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
    assert_eq!(out.status, Status::Optimal, "symmetry={on}");
    (out.levels[0].value.unwrap(), out.stats.nodes.unwrap())
}

#[test]
fn symmetry_fixing_reduces_nodes_without_changing_the_optimum() {
    let (n, edges) = graph();
    for ordered in [false, true] {
        let m = coloring(n, &edges, &[1.0; 5], ordered);
        let off = solve(&m, false);
        let on = solve(&m, true);
        assert!(
            (off.0 - 3.0).abs() < 1e-9 && (on.0 - 3.0).abs() < 1e-9,
            "ordered={ordered} {off:?} {on:?}"
        );
        assert!(on.1 < off.1, "ordered={ordered} {off:?} {on:?}");
    }
}

#[test]
fn asymmetric_colors_are_left_alone() {
    // 色ごとに費用が違えば列の入れ替えは対称性ではないので、何も固定しない(探索は off と同じ)
    let (n, edges) = graph();
    let m = coloring(n, &edges, &[1.0, 2.0, 3.0, 4.0, 5.0], false);
    let off = solve(&m, false);
    let on = solve(&m, true);
    assert_eq!(off, on);
}

#[test]
fn random_colorings_keep_the_optimum() {
    // 無作為な 9 頂点のグラフ 20 個(色の順の行あり・なし)で、固定しても最適値が変わらない
    let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    for case in 0..20 {
        let n = 9;
        let edges: Vec<(usize, usize)> = (0..n)
            .flat_map(|u| (u + 1..n).map(move |v| (u, v)))
            .filter(|_| next() % 100 < 45)
            .collect();
        let m = coloring(n, &edges, &[1.0; 6], case % 2 == 0);
        let (off, on) = (solve(&m, false), solve(&m, true));
        assert!((off.0 - on.0).abs() < 1e-9, "case {case}: {off:?} {on:?}");
    }
}

#[test]
fn order_rows_reduce_nodes_on_max_load_packings() {
    // 重み 5〜30 の 10〜13 品目を 4・5 箱へ分ける 12 問で、列の並びの行を足すと、箱を入れ替えた同じ割り当てを
    // 調べなくなり、最適値を変えずにノードの合計が減る(1 問ずつでは増えるものもある:1,599 → 1,002 ノード)
    let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
    let (mut fixed_total, mut rows_total) = (0, 0);
    for case in 0..12 {
        let mut weights = Vec::new();
        for _ in 0..(10 + case % 4) {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            weights.push(f64::from(u32::try_from(5 + state % 26).unwrap()));
        }
        let m = max_load(&weights, 4 + case % 2);
        let fixed = solve_with(&m, true, false);
        let rows = solve_with(&m, true, true);
        assert!(
            (fixed.0 - rows.0).abs() < 1e-6,
            "case {case}: {fixed:?} {rows:?}"
        );
        fixed_total += fixed.1;
        rows_total += rows.1;
    }
    assert!(
        10 * rows_total < 8 * fixed_total,
        "{fixed_total} {rows_total}"
    );
}
