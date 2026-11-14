//! 時刻添字型のスケジューリングの効果テスト:組の伝播(`mip.exactly_one`)と根の探り(`mip.clique_probing`)で最適値が
//! 変わらず探索が小さくなること、固定と伝播(`mip.fix_propagate`)が根で暫定解を見つけることを確かめる(戻る飛び込みは
//! `src/dive.rs` の単体テスト)。関連:`src/exactly_one.rs`、`src/probing.rs`、`src/fix_propagate.rs`、
//! `rins.rs`(同じ作りの効果テスト)。

use std::collections::BTreeMap;
use std::time::Duration;

use wingopt_ir::{Event, EventKind, Model, ObjectiveLevel, Status, TermId, VarId, VarKind};
use wingopt_solver_api::{
    Observer, ParamRegistry, ParamValue, SolveOptions, SolverFactory, StopToken,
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
    fn int(&mut self, lo: u32, hi: u32) -> u32 {
        lo + u32::try_from(self.next() % u64::from(hi - lo + 1)).unwrap()
    }
}

fn f(v: u32) -> f64 {
    f64::from(v)
}

/// 仕事 `jobs` 個(処理時間 1〜4、資源の使用量 1〜3、容量 4)の時刻添字型のスケジューリング。`x[j][t]` は仕事 j を
/// 時刻 t に始めるなら 1。各仕事はちょうど 1 回始まり、先行の仕事が終わってから始まり、各時刻の使用量は容量以下。
/// 目的は全ての仕事が終わる時刻(メイクスパン)の最小化。
fn schedule(jobs: usize, seed: u64) -> Model {
    let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let duration: Vec<u32> = (0..jobs).map(|_| rng.int(1, 4)).collect();
    let usage: Vec<u32> = (0..jobs).map(|_| rng.int(1, 3)).collect();
    let horizon: u32 = duration.iter().sum();
    let mut m = Model::default();
    let g = m.groups.push("g").unwrap();
    let x: Vec<Vec<VarId>> = (0..jobs)
        .map(|_| {
            (0..horizon)
                .map(|_| m.vars.push(VarKind::Binary, 0.0, 1.0).unwrap())
                .collect()
        })
        .collect();
    let makespan = m.vars.push(VarKind::Integer, 0.0, f(horizon)).unwrap();
    for row in &x {
        let once: Vec<_> = row.iter().map(|&v| (v, 1.0)).collect();
        m.linear.push(g, once, 0.0, 1.0, 1.0).unwrap();
    }
    // 先行:仕事 j(< k)の一部が仕事 k に先行する。Σ t x_k − Σ t x_j ≥ d_j(係数 0 の t = 0 は行に現れない)
    for k in 1..jobs {
        let j = usize::try_from(rng.next() % u64::try_from(k).unwrap()).unwrap();
        if rng.next().is_multiple_of(2) {
            let mut row: Vec<_> = (1..horizon).map(|t| (x[k][t as usize], f(t))).collect();
            row.extend((1..horizon).map(|t| (x[j][t as usize], -f(t))));
            m.linear
                .push(g, row, 0.0, f(duration[j]), f64::INFINITY)
                .unwrap();
        }
    }
    // 資源:時刻 τ に動いている仕事の使用量の和 ≤ 4
    for tau in 0..horizon {
        let mut row = Vec::new();
        for (j, starts) in x.iter().enumerate() {
            for t in tau.saturating_sub(duration[j] - 1)..=tau {
                row.push((starts[t as usize], f(usage[j])));
            }
        }
        m.linear.push(g, row, 0.0, f64::NEG_INFINITY, 4.0).unwrap();
    }
    // メイクスパン:C − Σ t x_j ≥ d_j
    for (j, starts) in x.iter().enumerate() {
        let mut row = vec![(makespan, 1.0)];
        row.extend((1..horizon).map(|t| (starts[t as usize], -f(t))));
        m.linear
            .push(g, row, 0.0, f(duration[j]), f64::INFINITY)
            .unwrap();
    }
    m.objective
        .terms
        .push("makespan", vec![(makespan, 1.0)], 0.0)
        .unwrap();
    m.objective.levels.push(ObjectiveLevel {
        weights: vec![(TermId(0), 1.0)],
    });
    m
}

/// 最初の暫定解のノードを記録し、`stop_first` なら見つけたところで止める。
struct FirstIncumbent {
    stop: StopToken,
    halt: bool,
    node: Option<u64>,
}

impl Observer for FirstIncumbent {
    fn on_event(&mut self, event: &Event) {
        if self.node.is_none() && matches!(event.kind, EventKind::Incumbent { .. }) {
            self.node = event.nodes;
            if self.halt {
                self.stop.stop();
            }
        }
    }
}

/// `params` で解き、(状態, 値, ノード数, 最初の暫定解のノード。無ければ `u64::MAX`)を返す。`stop_first` なら最初の
/// 暫定解で止める(時間に依らず、最初の暫定解までのノードを比べる)。
fn solve(m: &Model, params: &[(&str, bool)], stop_first: bool) -> (Status, Option<f64>, u64, u64) {
    // 信頼度分枝は強い分枝の反復回数で信頼できる回数を変える(探索ごとに手間が違うと分枝も変わる)ので、
    // 伝播とヒューリスティックだけを比べるために擬似費用で分ける
    let branching = (
        "mip.branching".to_owned(),
        ParamValue::Enum("pseudocost".into()),
    );
    let raw: BTreeMap<String, ParamValue> = params
        .iter()
        .map(|&(k, v)| {
            // `mip.clique_cuts` は auto・off・on の選択
            let value = if k == "mip.clique_cuts" {
                ParamValue::Enum(if v { "on" } else { "off" }.into())
            } else {
                ParamValue::Feature(v)
            };
            (k.to_owned(), value)
        })
        .chain([branching])
        .collect();
    let params = ParamRegistry::new(MipFactory.params())
        .unwrap()
        .validate(&raw)
        .unwrap();
    let options = SolveOptions {
        params,
        time_limit: Some(Duration::from_secs(600)),
        ..SolveOptions::default()
    };
    let mut first = FirstIncumbent {
        stop: StopToken::default(),
        halt: stop_first,
        node: None,
    };
    let stop = first.stop.clone();
    let out = MipFactory
        .create(options)
        .unwrap()
        .solve(m, &mut first, &stop);
    (
        out.status,
        out.levels.first().and_then(|l| l.value),
        out.stats.nodes.unwrap_or(0),
        first.node.unwrap_or(u64::MAX),
    )
}

#[test]
fn exactly_one_groups_keep_the_optimum_with_fewer_nodes() {
    // 仕事 8・10・12 の seed 2:ノードは off 87・379・538、on 10・94・172(問題によっては増えるので、差の出る問題で
    // 確かめる。時刻添字型ではクリークの切除平面が auto で on になるので、伝播だけを比べるために切る)
    let (mut off_total, mut on_total) = (0, 0);
    for jobs in [8, 10, 12] {
        {
            let seed = 2;
            let m = schedule(jobs, seed);
            // 固定と伝播(既定 on)も組の伝播を使い、暫定解の時期が変わるので、組の伝播だけを比べるために切る
            let off = solve(
                &m,
                &[
                    ("mip.exactly_one", false),
                    ("mip.fix_propagate", false),
                    ("mip.clique_cuts", false),
                ],
                false,
            );
            let on = solve(
                &m,
                &[
                    ("mip.exactly_one", true),
                    ("mip.fix_propagate", false),
                    ("mip.clique_cuts", false),
                ],
                false,
            );
            let label = format!("jobs {jobs} seed {seed}: {off:?} {on:?}");
            assert_eq!(off.0, Status::Optimal, "{label}");
            assert_eq!(on.0, Status::Optimal, "{label}");
            assert!((off.1.unwrap() - on.1.unwrap()).abs() < 1e-6, "{label}");
            off_total += off.2;
            on_total += on.2;
        }
    }
    assert!(10 * on_total < 9 * off_total, "{off_total} {on_total}");
}

#[test]
fn fix_propagate_finds_a_schedule_at_the_root() {
    // ほかのヒューリスティックを切ると、固定と伝播(`mip.fix_propagate`)は根で暫定解を見つけるが、切ると分枝で
    // 整数の LP の解に届くまで見つからない
    let quiet = [
        ("mip.rounding", false),
        ("mip.lock_rounding", false),
        ("mip.fix_and_resolve", false),
        ("mip.diving", false),
        ("mip.rins", false),
    ];
    for jobs in [10, 12] {
        let m = schedule(jobs, 2);
        let with = |on: bool| {
            let mut params = quiet.to_vec();
            params.push(("mip.fix_propagate", on));
            solve(&m, &params, true)
        };
        let (off, on) = (with(false), with(true));
        assert_eq!(on.3, 1, "jobs {jobs}: {off:?} {on:?}");
        assert!(off.3 > 1, "jobs {jobs}: {off:?} {on:?}");
    }
}

#[test]
fn clique_probing_keeps_the_optimum_with_fewer_nodes() {
    // クリークの切除平面を足すとき、根の探り(`mip.clique_probing`)で推移的な先行と資源の衝突も結ぶと、
    // 最適値が変わらずノードが減る(仕事 12 の seed 0〜3:off 1,378・423・502・96、on 278・58・304・3。仕事 8・10 は
    // どちらも数ノードで差がほとんど無い)
    let (mut off_total, mut on_total) = (0, 0);
    let jobs = 12;
    for seed in 0..4 {
        let m = schedule(jobs, seed);
        let with = |probing: bool| {
            let params = [("mip.clique_cuts", true), ("mip.clique_probing", probing)];
            solve(&m, &params, false)
        };
        let (off, on) = (with(false), with(true));
        let label = format!("jobs {jobs} seed {seed}: {off:?} {on:?}");
        assert_eq!(off.0, Status::Optimal, "{label}");
        assert_eq!(on.0, Status::Optimal, "{label}");
        assert!((off.1.unwrap() - on.1.unwrap()).abs() < 1e-6, "{label}");
        off_total += off.2;
        on_total += on.2;
    }
    assert!(on_total < off_total, "{off_total} {on_total}");
}
