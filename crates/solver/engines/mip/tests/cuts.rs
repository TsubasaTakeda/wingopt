//! 根の切除平面の効果テスト:被覆の切除平面(`mip.cover_cuts`、持ち上げ `mip.cover_lifting`)でナップサックが、
//! クリークの切除平面(`mip.clique_cuts`)でグラフ彩色が、混合整数丸め(`mip.mir_cuts`)と在庫の経路(`mip.path_cuts`)の
//! 切除平面でロットサイジングが、
//! 最適値を変えずに少ないノードで解けることを確かめる。関連:`src/cuts.rs`、`src/cover_cut.rs`・`src/clique_cut.rs`・
//! `src/mir_round.rs`(選び方・丸めの単体テスト)。

use std::collections::BTreeMap;

use wingopt_ir::{Model, ObjectiveLevel, Sense, Status, TermId, VarId, VarKind};
use wingopt_solver_api::{
    NullObserver, ParamKind, ParamRegistry, ParamValue, SolveOptions, SolverFactory, StopToken,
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

/// 単品目のロットサイジング:期 t の需要 `demand[t]`、段取りの費用 `setup`、在庫の費用 `hold`(1 期 1 個あたり)。
/// 生産量 `x_t ≤ M y_t`(M は t 以降の需要の和)、在庫 `s_{t−1} + x_t − s_t = d_t`。費用の和を最小にする。
fn lot_sizing(demand: &[f64], setup: f64, hold: f64) -> Model {
    let mut m = Model::default();
    let rows = m.groups.push("g").unwrap();
    let total: f64 = demand.iter().sum();
    let make: Vec<VarId> = demand
        .iter()
        .map(|_| m.vars.push(VarKind::Continuous, 0.0, total).unwrap())
        .collect();
    let stock: Vec<VarId> = demand
        .iter()
        .map(|_| m.vars.push(VarKind::Continuous, 0.0, total).unwrap())
        .collect();
    let on: Vec<VarId> = demand
        .iter()
        .map(|_| m.vars.push(VarKind::Binary, 0.0, 1.0).unwrap())
        .collect();
    for (t, &d) in demand.iter().enumerate() {
        let mut balance = vec![(make[t], 1.0), (stock[t], -1.0)];
        if t > 0 {
            balance.push((stock[t - 1], 1.0));
        }
        m.linear.push(rows, balance, 0.0, d, d).unwrap();
        let rest: f64 = demand[t..].iter().sum();
        m.linear
            .push(
                rows,
                [(make[t], 1.0), (on[t], -rest)],
                0.0,
                f64::NEG_INFINITY,
                0.0,
            )
            .unwrap();
    }
    let obj: Vec<_> = on
        .iter()
        .map(|&v| (v, setup))
        .chain(stock.iter().map(|&v| (v, hold)))
        .collect();
    m.objective.terms.push("cost", obj, 0.0).unwrap();
    m.objective.levels.push(ObjectiveLevel {
        weights: vec![(TermId(0), 1.0)],
    });
    m
}

/// 施設配置:開く費用のある 2 つの施設 `y_i` から、需要 12 を `x_i ≤ 10 y_i` で満たす(在庫の経路は無い)。
fn facility() -> Model {
    let mut m = Model::default();
    let rows = m.groups.push("g").unwrap();
    let open: Vec<VarId> = (0..2)
        .map(|_| m.vars.push(VarKind::Binary, 0.0, 1.0).unwrap())
        .collect();
    let ship: Vec<VarId> = (0..2)
        .map(|_| m.vars.push(VarKind::Continuous, 0.0, 10.0).unwrap())
        .collect();
    for (&x, &y) in ship.iter().zip(&open) {
        m.linear
            .push(rows, [(x, 1.0), (y, -10.0)], 0.0, f64::NEG_INFINITY, 0.0)
            .unwrap();
    }
    m.linear
        .push(
            rows,
            [(ship[0], 1.0), (ship[1], 1.0)],
            0.0,
            12.0,
            f64::INFINITY,
        )
        .unwrap();
    let obj = [
        (open[0], 30.0),
        (open[1], 40.0),
        (ship[0], 2.0),
        (ship[1], 1.0),
    ];
    m.objective.terms.push("cost", obj, 0.0).unwrap();
    m.objective.levels.push(ObjectiveLevel {
        weights: vec![(TermId(0), 1.0)],
    });
    m
}

/// 切除平面の設定 `cuts`(`(パラメータ, on/off)` の組)で(分枝変数は添字最小、ヒューリスティックなしで分枝だけを
/// 比べる)解き、(最適値, ノード数) を返す。
fn solve_with(m: &Model, cuts: &[(&str, bool)]) -> (f64, u64) {
    // 指定の無い切除平面は切る(混合整数丸めの auto は根で試して限界が上がれば残すので、比べる種類だけにする)
    let raw: BTreeMap<String, ParamValue> = [("mip.mir_cuts", switch("mip.mir_cuts", false))]
        .into_iter()
        .chain(cuts.iter().map(|&(k, on)| (k, switch(k, on))))
        .chain([
            ("mip.branching", ParamValue::Enum("first".to_owned().into())),
            ("mip.rounding", ParamValue::Feature(false)),
            ("mip.lock_rounding", ParamValue::Feature(false)),
            ("mip.fix_and_resolve", ParamValue::Feature(false)),
            ("mip.diving", ParamValue::Feature(false)),
            ("mip.rins", ParamValue::Feature(false)),
            // 割り当て型の対称性の固定はグラフ彩色を根で閉じるので、切除平面だけを比べるために切る
            ("mip.symmetry", ParamValue::Feature(false)),
        ])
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
    assert_eq!(out.status, Status::Optimal, "{cuts:?}");
    (out.levels[0].value.unwrap(), out.stats.nodes.unwrap())
}

/// on・off のパラメータ `id` の値:選択のパラメータ(`mip.mir_cuts` など)なら `"on"`・`"off"`。
fn switch(id: &str, on: bool) -> ParamValue {
    let spec = MipFactory.params().iter().find(|p| p.id == id).unwrap();
    match spec.kind {
        ParamKind::Feature => ParamValue::Feature(on),
        _ => ParamValue::Enum(if on { "on" } else { "off" }.to_owned().into()),
    }
}

/// 切除平面の種類 `kind` を `cuts` にして解く。
fn solve(m: &Model, kind: &str, cuts: bool) -> (f64, u64) {
    solve_with(m, &[(kind, cuts)])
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

#[test]
fn mir_cuts_close_lot_sizing_at_the_root() {
    // 需要がばらつく 8 期:段取りの行 x_t ≤ M y_t の LP 緩和は弱い(y_t = x_t / M)。在庫の行を足し合わせた
    // 混合整数丸め((l, S) 不等式)で、根の限界が上がりノードが減る
    let demand = [40.0, 10.0, 70.0, 20.0, 5.0, 60.0, 30.0, 15.0];
    let m = lot_sizing(&demand, 100.0, 1.0);
    // 在庫の経路の切除平面(既定 on)も同じ問題を締めるので、混合整数丸めだけを比べるために切る
    let off = solve_with(&m, &[("mip.mir_cuts", false), ("mip.path_cuts", false)]);
    let on = solve_with(&m, &[("mip.mir_cuts", true), ("mip.path_cuts", false)]);
    assert!((off.0 - on.0).abs() < 1e-6, "{off:?} {on:?}");
    assert!(on.1 < off.1, "{off:?} {on:?}");
}

#[test]
fn path_cuts_close_lot_sizing_at_the_root() {
    // 在庫の経路の (l, S) 不等式は単品目のロットサイジングの凸包を与えるので、根の 1 ノードで終わる
    let demand = [40.0, 10.0, 70.0, 20.0, 5.0, 60.0, 30.0, 15.0];
    let m = lot_sizing(&demand, 100.0, 1.0);
    let off = solve_with(&m, &[("mip.path_cuts", false), ("mip.mir_cuts", false)]);
    let on = solve_with(&m, &[("mip.path_cuts", true), ("mip.mir_cuts", false)]);
    assert!((off.0 - on.0).abs() < 1e-6, "{off:?} {on:?}");
    assert_eq!(on.1, 1, "{off:?} {on:?}");
    assert!(off.1 > 1, "{off:?} {on:?}");
}

#[test]
fn cover_lifting_reduces_nodes_on_a_knapsack() {
    // 重みの違う品物:持ち上げた被覆は重い品物に大きな係数を付けるので、広げた被覆よりノードが減る(11 → 7。
    // 最適値は同じ)。無作為な 300 問のうち差が出たのは 2 問で、小さな問題ではほとんど同じになる
    let weights = [12.0, 16.0, 6.0, 16.0, 5.0, 2.0, 3.0, 9.0, 7.0, 4.0];
    let values = [16.0, 17.0, 9.0, 19.0, 7.0, 5.0, 7.0, 11.0, 11.0, 7.0];
    let m = knapsack(&weights, &values, 32.0);
    let extended = solve_with(
        &m,
        &[("mip.cover_cuts", true), ("mip.cover_lifting", false)],
    );
    let lifted = solve_with(&m, &[("mip.cover_cuts", true), ("mip.cover_lifting", true)]);
    assert!(
        (extended.0 - lifted.0).abs() < 1e-9,
        "{extended:?} {lifted:?}"
    );
    assert!(lifted.1 < extended.1, "{extended:?} {lifted:?}");
}

#[test]
fn mir_cuts_auto_keeps_cuts_that_raise_the_root_bound() {
    // 既定の auto:根で試して限界の上がる施設配置(大きな M)では on、在庫の経路があるロットサイジング
    // ((l, S) 不等式の方が強いので試さない)と、根の限界が上がらないナップサックでは off
    let resolved = |m: &Model| {
        let out = MipFactory.create(SolveOptions::default()).unwrap().solve(
            m,
            &mut NullObserver,
            &StopToken::default(),
        );
        out.resolved
            .iter()
            .find(|(k, _)| *k == "mip.mir_cuts")
            .map(|(_, v)| v.to_string())
    };
    let lots = lot_sizing(&[40.0, 10.0, 70.0], 100.0, 1.0);
    assert_eq!(resolved(&lots).as_deref(), Some("off"));
    assert_eq!(resolved(&facility()).as_deref(), Some("on"));
    // LP 緩和の解が整数のナップサック(重みが全て 1)では根の限界が上がらない
    let items = knapsack(&[1.0, 1.0, 1.0], &[3.0, 5.0, 4.0], 2.0);
    assert_eq!(resolved(&items).as_deref(), Some("off"));
}
