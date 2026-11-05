//! 被覆の行を使う費用の上限の伝播子([`Budget`]、`cp.cost_bound` の cardinality・shared):`Σ c_j x_j ≤ upper`(目的の
//! 上限、または係数が 0 以上の制約の行)の左辺の下限を、0-1 変数の「k 個以上を 1 にする」行(シフト計画の必要人数など)
//! ごとに、安い組から k 個の費用を足して求め、上限との差で 0-1 変数を固定する。各変数の費用は行に分けて持たせる(組と
//! 費用の分け方は `../cover.rs`)。説明は `docs/book/src/techniques/cp/cost-bound.md`。関連:`linear.rs`、`../engine.rs`。

use std::collections::HashMap;

use crate::domain::{Conflict, Domains};
use crate::num::{to_f64, to_i64};
use crate::tolerance::LINEAR_SLACK;

/// `Σ c_j x_j ≤ upper` の、被覆の行を使った伝播子。
pub(crate) struct Budget {
    /// どの被覆の行にも入らない項 `(変数, 係数)`。
    loose: Vec<(usize, f64)>,
    /// 被覆の行。変数の費用は行に分けて持たせ、1 つの変数の行ごとの費用の和は、その変数の係数に等しい(同じ費用を
    /// 2 つの行で数えない)。
    rows: Vec<Cover>,
    /// 被覆の行に入る変数(番号 = [`Share::slot`])。
    vars: Vec<usize>,
    /// 変数 → 番号。
    slot: HashMap<usize, usize>,
    /// 左辺の定数(割当の等式で費用をずらした分。`cp.shift_costs`)。
    constant: f64,
    /// 番号 → その変数が入る行と組の位置。
    place: Vec<Vec<(usize, usize)>>,
    /// 作業用:番号 → 増え幅(伝播のたびに使い回す)。
    raise: Vec<Raise>,
    pub(crate) upper: f64,
}

/// 被覆の行の組(組ごとの項 `(変数, 持たせた費用)`)。
pub(crate) type Groups = Vec<Vec<(usize, f64)>>;

/// 0-1 変数の組のうち `need` 個以上で 1 になる変数がある行。各組は高々 1 つの変数が 1 で、組の項は持たせた費用の昇順。
pub(crate) struct Cover {
    groups: Vec<Vec<Share>>,
    need: usize,
}

/// 組の項:変数と、この行に持たせた費用(0 以上)と、伝播子の中での変数の番号。
#[derive(Clone, Copy)]
struct Share {
    var: usize,
    cost: f64,
    slot: usize,
}

/// 0-1 変数を 1 にしたとき・0 にしたときの、左辺の下限の増え幅(行ごとの増え幅の和)。
#[derive(Clone, Copy, Default)]
struct Raise {
    one: f64,
    zero: f64,
}

/// 1 つの組の、今の取りうる値での安さ。
#[derive(Clone, Copy)]
struct Open {
    group: usize,
    /// 未定の変数の最小の費用と、2 番目の費用(無ければ +∞)。
    first: f64,
    second: f64,
}

/// 1 つの被覆の行の、今の取りうる値での最小の費用と、固定の判定に使う境目の費用。
struct RowBound {
    cost: f64,
    /// まだ 1 の変数を持たない組を、最小の費用の昇順に並べたもの。前から `needed` 個を選ぶ。
    open: Vec<Open>,
    /// まだ 1 にする必要がある組の数(0 なら、1 に決まった変数で足りている)。
    needed: usize,
}

impl RowBound {
    /// 選んだ組のうち最も高い費用(選ぶ組が無ければ 0)。
    fn last(&self) -> f64 {
        self.needed
            .checked_sub(1)
            .map_or(0.0, |k| self.open[k].first)
    }

    /// 選ばなかった最初の組の費用(無ければ +∞)。
    fn next(&self) -> f64 {
        self.open
            .get(self.needed)
            .map_or(f64::INFINITY, |o| o.first)
    }
}

impl Budget {
    /// 行の外の項 `loose`、被覆の行 `rows`(組の項 `(変数, 持たせた費用)` と k の組)、左辺の定数と上限から作る。
    pub(crate) fn new(
        loose: Vec<(usize, f64)>,
        rows: Vec<(Groups, usize)>,
        constant: f64,
        upper: f64,
    ) -> Self {
        let (mut vars, mut slot, mut place) = (Vec::new(), HashMap::new(), Vec::new());
        let rows = rows
            .into_iter()
            .enumerate()
            .map(|(r, (groups, need))| {
                let groups = groups
                    .into_iter()
                    .enumerate()
                    .map(|(g, group)| {
                        group
                            .into_iter()
                            .map(|(var, cost)| {
                                let s = *slot.entry(var).or_insert_with(|| {
                                    vars.push(var);
                                    place.push(Vec::new());
                                    vars.len() - 1
                                });
                                place[s].push((r, g));
                                Share { var, cost, slot: s }
                            })
                            .collect()
                    })
                    .collect();
                Cover { groups, need }
            })
            .collect();
        Self {
            loose,
            constant,
            raise: vec![Raise::default(); vars.len()],
            rows,
            vars,
            slot,
            place,
            upper,
        }
    }

    /// 左辺の下限。行が満たせないと分かれば `Conflict`。
    pub(crate) fn bound(&self, d: &Domains) -> Result<f64, Conflict> {
        let mut total = self.constant + loose_min(&self.loose, d);
        for row in &self.rows {
            total += row.bound(d)?.cost;
        }
        Ok(total)
    }

    pub(crate) fn propagate(&mut self, d: &mut Domains) -> Result<(), Conflict> {
        if self.upper == f64::INFINITY {
            // 目的の上限が無い(暫定解が無い)間は固定できない(行が満たせないことは、行そのものの伝播子が見つける)
            return Ok(());
        }
        let mut bounds = Vec::with_capacity(self.rows.len());
        let mut total = self.constant + loose_min(&self.loose, d);
        for row in &self.rows {
            let b = row.bound(d)?;
            total += b.cost;
            bounds.push(b);
        }
        let gap = self.upper - total;
        if gap < -slack(self.upper) {
            return Err(Conflict);
        }
        let gap = gap + slack(self.upper);
        // 行の外の項:線形の行と同じく、c x_v の増え幅が gap を超えない範囲に詰める
        for &(v, c) in &self.loose {
            let (lo, hi) = (d.lower(v), d.upper(v));
            let room = (gap / c.abs()).floor();
            if to_f64(hi - lo) > room {
                if c > 0.0 {
                    d.set_upper(v, lo + to_i64(room))?;
                } else {
                    d.set_lower(v, hi - to_i64(room))?;
                }
            }
        }
        // 行ごとの増え幅は互いに独立に足せる(下限は行ごとの下限の和)
        self.raise.fill(Raise::default());
        for (row, b) in self.rows.iter().zip(&bounds) {
            row.raise(d, b, &mut self.raise);
        }
        for (&v, r) in self.vars.iter().zip(&self.raise) {
            if d.is_fixed(v) {
                continue;
            }
            if r.one > gap {
                d.set_upper(v, 0)?;
            }
            if r.zero > gap {
                d.set_lower(v, 1)?;
            }
        }
        Ok(())
    }

    /// 変数 `v` が、今の取りうる値での下限でどれかの行に選ばれる(その組が安い方から選ばれ、組で最も安い未定の変数
    /// である)か。
    pub(crate) fn chosen(&self, var: usize, d: &Domains) -> bool {
        let Some(&s) = self.slot.get(&var) else {
            return false;
        };
        self.place[s].iter().any(|&(row, group)| {
            let cover = &self.rows[row];
            let Ok(bound) = cover.bound(d) else {
                return false;
            };
            let cheapest = cover.groups[group].iter().find(|t| !d.is_fixed(t.var));
            cheapest.is_some_and(|t| t.var == var)
                && bound.open[..bound.needed].iter().any(|o| o.group == group)
        })
    }

    /// 見張る変数。
    pub(crate) fn vars(&self) -> Vec<usize> {
        let mut vars: Vec<usize> = self.loose.iter().map(|&(v, _)| v).collect();
        vars.extend_from_slice(&self.vars);
        vars
    }
}

impl Cover {
    fn bound(&self, d: &Domains) -> Result<RowBound, Conflict> {
        let (mut cost, mut ones) = (0.0, 0usize);
        let mut open = Vec::with_capacity(self.groups.len());
        for (g, group) in self.groups.iter().enumerate() {
            if let Some(t) = group.iter().find(|t| d.lower(t.var) == 1) {
                // 1 に決まった変数のある組:その費用で 1 つと数える
                cost += t.cost;
                ones += 1;
                continue;
            }
            let mut free = group.iter().filter(|t| !d.is_fixed(t.var)).map(|t| t.cost);
            if let Some(first) = free.next() {
                let second = free.next().unwrap_or(f64::INFINITY);
                open.push(Open {
                    group: g,
                    first,
                    second,
                });
            }
        }
        let needed = self.need.saturating_sub(ones);
        if open.len() < needed {
            // 1 にできる組が足りない(この行は満たせない)
            return Err(Conflict);
        }
        open.sort_by(|a, b| a.first.total_cmp(&b.first).then(a.group.cmp(&b.group)));
        cost += open[..needed].iter().map(|o| o.first).sum::<f64>();
        Ok(RowBound { cost, open, needed })
    }

    /// 未定の変数ごとの増え幅を `raise` に足す。選んだ組の最も安い変数を 0 にすると、組の 2 番目か選ばなかった最初の
    /// 組と入れ替わる。選んだ組の他の変数を 1 にすると、組の費用がその変数の費用になる。選ばなかった組の変数を 1 に
    /// すると、選んだ組の最も高いものと入れ替わる(足りていれば、その費用がそのまま増える)。
    fn raise(&self, d: &Domains, b: &RowBound, raise: &mut [Raise]) {
        let (last, next) = (b.last(), b.next());
        for (rank, open) in b.open.iter().enumerate() {
            let mut first = true;
            for t in &self.groups[open.group] {
                if d.is_fixed(t.var) {
                    continue;
                }
                let r = &mut raise[t.slot];
                if rank < b.needed {
                    if first {
                        r.zero += open.second.min(next) - t.cost;
                    } else {
                        r.one += t.cost - open.first;
                    }
                } else {
                    r.one += if b.needed > 0 { t.cost - last } else { t.cost };
                }
                first = false;
            }
        }
    }
}

/// 行の外の項の最小(係数の符号で下限か上限を使う)。
fn loose_min(loose: &[(usize, f64)], d: &Domains) -> f64 {
    loose
        .iter()
        .map(|&(v, c)| {
            let (lo, hi) = (c * to_f64(d.lower(v)), c * to_f64(d.upper(v)));
            lo.min(hi)
        })
        .sum()
}

fn slack(v: f64) -> f64 {
    LINEAR_SLACK * (1.0 + v.abs())
}
