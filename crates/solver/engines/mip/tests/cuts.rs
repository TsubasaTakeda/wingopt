//! 根の切除平面(`mip.cover_cuts`)の効果テスト:ナップサックで最適値が変わらず、分枝のノードが減ることを確かめる。
//! 関連:`src/cuts.rs`、`src/cover_cut.rs`(被覆の選び方の単体テスト)。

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

/// `mip.cover_cuts` を `cuts` にして(分枝変数は添字最小、ヒューリスティックなしで分枝だけを比べる)解き、
/// (最適値, ノード数) を返す。
fn solve(m: &Model, cuts: bool) -> (f64, u64) {
    let raw: BTreeMap<String, ParamValue> = [
        ("mip.cover_cuts", ParamValue::Feature(cuts)),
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
        let (off, on) = (solve(&m, false), solve(&m, true));
        assert!((off.0 - on.0).abs() < 1e-9, "{off:?} {on:?}");
        assert_eq!(on.1, 1, "{off:?} {on:?}");
        assert!(off.1 > 1, "{off:?} {on:?}");
    }
}
