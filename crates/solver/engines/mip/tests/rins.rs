//! RINS(`mip.rins`)の効果テスト。容量のあるロットサイジング(段取りの 0-1 変数と生産量・在庫の連続変数)で、
//! 最適値が変わらず、最適値の暫定解に届くまでのノード数が減ることを確かめる。関連:`src/rins.rs`、`random.rs`
//! (全列挙との突き合わせに RINS の組を含む)。

use std::collections::BTreeMap;
use std::time::Duration;

use wingopt_ir::{EventKind, Model, ObjectiveLevel, Status, TermId, VarId, VarKind};
use wingopt_solver_api::{
    ParamRegistry, ParamValue, RecordingObserver, SolveOptions, SolverFactory, StopToken,
};
use wingopt_solver_mip::MipFactory;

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
    fn int(&mut self, lo: u32, hi: u32) -> f64 {
        f64::from(lo + u32::try_from(self.next() % u64::from(hi - lo + 1)).unwrap())
    }
}

/// 品目 `items` × 期 `periods` の容量のあるロットサイジング。期ごとの需要を在庫と生産で満たし、生産する期には段取り
/// (0-1)が要る。期ごとの生産量の合計は容量以下。目的は段取りの費用 + 在庫の費用。
fn lot_sizing(items: usize, periods: usize, seed: u64) -> Model {
    let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut m = Model::default();
    let g = m.groups.push("g").unwrap();
    let demand: Vec<Vec<f64>> = (0..items)
        .map(|_| (0..periods).map(|_| rng.int(0, 20)).collect())
        .collect();
    let total: f64 = demand.iter().flatten().sum();
    let capacity = (1.5 * total / f64::from(u32::try_from(periods).unwrap())).ceil();
    let mut cost = Vec::new();
    let mut produce: Vec<Vec<VarId>> = Vec::new();
    for row in &demand {
        let big: f64 = row.iter().sum::<f64>().max(1.0);
        let setup = rng.int(30, 90);
        let hold = rng.int(1, 3);
        let mut stock_before: Option<VarId> = None;
        let mut line = Vec::new();
        for &need in row {
            let amount = m.vars.push(VarKind::Continuous, 0.0, big).unwrap();
            let stock = m.vars.push(VarKind::Continuous, 0.0, big).unwrap();
            let on = m.vars.push(VarKind::Binary, 0.0, 1.0).unwrap();
            // 在庫の釣り合い:s[t−1] + x[t] − s[t] = d[t]
            let mut balance = vec![(amount, 1.0), (stock, -1.0)];
            if let Some(prev) = stock_before {
                balance.push((prev, 1.0));
            }
            m.linear.push(g, balance, 0.0, need, need).unwrap();
            // 段取りしないと作れない:x[t] ≤ big · y[t]
            m.linear
                .push(
                    g,
                    vec![(amount, 1.0), (on, -big)],
                    0.0,
                    f64::NEG_INFINITY,
                    0.0,
                )
                .unwrap();
            cost.push((on, setup));
            cost.push((stock, hold));
            stock_before = Some(stock);
            line.push(amount);
        }
        produce.push(line);
    }
    for t in 0..periods {
        let row: Vec<_> = produce.iter().map(|line| (line[t], 1.0)).collect();
        m.linear
            .push(g, row, 0.0, f64::NEG_INFINITY, capacity)
            .unwrap();
    }
    m.objective.terms.push("cost", cost, 0.0).unwrap();
    m.objective.levels.push(ObjectiveLevel {
        weights: vec![(TermId(0), 1.0)],
    });
    m
}

/// `mip.rins` を `rins` にして解き、(状態, 値, 限界, ノード数, 最終の値の暫定解が見つかったノード)を返す。
/// 混合整数丸め(`mip.mir_cuts` の auto はこの問題で on)と在庫の経路(`mip.path_cuts`)の切除平面は根で限界を
/// ほぼ閉じるので、RINS だけを比べるために切る。
fn solve(m: &Model, rins: bool, limit: Duration) -> (Status, f64, Option<f64>, u64, u64) {
    let raw = BTreeMap::from([
        ("mip.rins".to_owned(), ParamValue::Feature(rins)),
        (
            "mip.mir_cuts".to_owned(),
            ParamValue::Enum("off".to_owned().into()),
        ),
        ("mip.path_cuts".to_owned(), ParamValue::Feature(false)),
    ]);
    let params = ParamRegistry::new(MipFactory.params())
        .unwrap()
        .validate(&raw)
        .unwrap();
    let options = SolveOptions {
        params,
        time_limit: Some(limit),
        ..SolveOptions::default()
    };
    let mut observer = RecordingObserver::default();
    let out = MipFactory
        .create(options)
        .unwrap()
        .solve(m, &mut observer, &StopToken::default());
    let value = out.levels[0].value.unwrap();
    let found = observer
        .events
        .iter()
        .filter(|e| matches!(&e.kind, EventKind::Incumbent { levels, .. } if levels[0].value == Some(value)))
        .find_map(|e| e.nodes)
        .unwrap_or(0);
    (
        out.status,
        value,
        out.levels[0].bound,
        out.stats.nodes.unwrap_or(0),
        found,
    )
}

#[test]
fn rins_finds_the_optimum_in_fewer_nodes_on_lot_sizing() {
    // 3 品目 × 8 期:最適値の暫定解に届くノードは、seed 0 で off 3,278・on 1,783、seed 1 で 866・359
    let (mut off_total, mut on_total) = (0, 0);
    for seed in 0..2 {
        let m = lot_sizing(3, 8, seed);
        let off = solve(&m, false, Duration::from_secs(120));
        let on = solve(&m, true, Duration::from_secs(120));
        assert_eq!(off.0, Status::Optimal, "seed {seed}");
        assert_eq!(on.0, Status::Optimal, "seed {seed}");
        assert_eq!(off.1, on.1, "seed {seed}");
        assert!(on.4 < off.4, "seed {seed}: {off:?} {on:?}");
        off_total += off.4;
        on_total += on.4;
    }
    assert!(3 * on_total < 2 * off_total, "{off_total} {on_total}");
}
