//! 被覆の行を使う費用の上限の伝播子([`Budget`]、`cp.cost_bound = cardinality`):`Σ c_j x_j ≤ upper`(目的の上限、
//! または係数が 0 以上の制約の行)の左辺の下限を、0-1 変数の「k 個以上を 1 にする」行(シフト計画の必要人数など)ごとに、
//! 安い組から k 個の費用を足して求め、上限との差で 0-1 変数を固定する。組は「高々 1 つが 1」の変数の集まり(作り方は
//! `../cover.rs`)。説明は `docs/book/src/techniques/cp/cost-bound.md`。関連:`linear.rs`、`../engine.rs`(目的の上限を変える)。

use std::collections::HashMap;

use crate::domain::{Conflict, Domains};
use crate::num::{to_f64, to_i64};
use crate::tolerance::LINEAR_SLACK;

/// `Σ c_j x_j ≤ upper` の、被覆の行を使った伝播子。
pub(crate) struct Budget {
    /// どの被覆の行にも入らない項 `(変数, 係数)`。
    pub(crate) loose: Vec<(usize, f64)>,
    /// 互いに素な被覆の行(変数を共有しない。同じ変数を 2 つの行で数えると、費用を 2 度足しうる)。
    pub(crate) rows: Vec<Cover>,
    /// 被覆の行に入る変数 → その行と組の位置。
    pub(crate) place: HashMap<usize, (usize, usize)>,
    pub(crate) upper: f64,
}

/// 0-1 変数の組のうち `need` 個以上で 1 になる変数がある行。各組は高々 1 つの変数が 1 で、組の項 `(変数, 費用)` は
/// 費用(0 以上)の昇順。
pub(crate) struct Cover {
    pub(crate) groups: Vec<Vec<(usize, f64)>>,
    pub(crate) need: usize,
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
    /// 左辺の下限。行が満たせないと分かれば `Conflict`。
    pub(crate) fn bound(&self, d: &Domains) -> Result<f64, Conflict> {
        let mut total = loose_min(&self.loose, d);
        for row in &self.rows {
            total += row.bound(d)?.cost;
        }
        Ok(total)
    }

    pub(crate) fn propagate(&self, d: &mut Domains) -> Result<(), Conflict> {
        if self.upper == f64::INFINITY {
            // 目的の上限が無い(暫定解が無い)間は固定できない(行が満たせないことは、行そのものの伝播子が見つける)
            return Ok(());
        }
        let mut bounds = Vec::with_capacity(self.rows.len());
        let mut total = loose_min(&self.loose, d);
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
        for (row, b) in self.rows.iter().zip(&bounds) {
            row.filter(d, b, gap)?;
        }
        Ok(())
    }

    /// 変数 `v` が、今の取りうる値での下限で選ばれる(その組が安い方から選ばれ、組で最も安い未定の変数である)か。
    pub(crate) fn chosen(&self, var: usize, d: &Domains) -> bool {
        let Some(&(row, group)) = self.place.get(&var) else {
            return false;
        };
        let cover = &self.rows[row];
        let Ok(bound) = cover.bound(d) else {
            return false;
        };
        let cheapest = cover.groups[group].iter().find(|&&(u, _)| !d.is_fixed(u));
        cheapest.is_some_and(|&(u, _)| u == var)
            && bound.open[..bound.needed].iter().any(|o| o.group == group)
    }

    /// 見張る変数。
    pub(crate) fn vars(&self) -> Vec<usize> {
        let mut vars: Vec<usize> = self.loose.iter().map(|&(v, _)| v).collect();
        for row in &self.rows {
            vars.extend(row.groups.iter().flatten().map(|&(v, _)| v));
        }
        vars
    }
}

impl Cover {
    fn bound(&self, d: &Domains) -> Result<RowBound, Conflict> {
        let (mut cost, mut ones) = (0.0, 0usize);
        let mut open = Vec::with_capacity(self.groups.len());
        for (g, group) in self.groups.iter().enumerate() {
            if let Some(&(_, c)) = group.iter().find(|&&(v, _)| d.lower(v) == 1) {
                // 1 に決まった変数のある組:その費用で 1 つと数える
                cost += c;
                ones += 1;
                continue;
            }
            let mut free = group.iter().filter(|&&(v, _)| !d.is_fixed(v)).map(|t| t.1);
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

    /// 増え幅が `gap` を超える向きを外す。選んだ組の最も安い変数を 0 にすると、組の 2 番目か選ばなかった最初の組と
    /// 入れ替わる。選んだ組の他の変数を 1 にすると、組の費用がその変数の費用になる。選ばなかった組の変数を 1 に
    /// すると、選んだ組の最も高いものと入れ替わる(足りていれば、その費用がそのまま増える)。
    fn filter(&self, d: &mut Domains, b: &RowBound, gap: f64) -> Result<(), Conflict> {
        let (last, next) = (b.last(), b.next());
        for (rank, open) in b.open.iter().enumerate() {
            let mut first = true;
            for &(v, c) in &self.groups[open.group] {
                if d.is_fixed(v) {
                    continue;
                }
                if rank < b.needed {
                    if first && open.second.min(next) - c > gap {
                        d.set_lower(v, 1)?;
                    } else if !first && c - open.first > gap {
                        d.set_upper(v, 0)?;
                    }
                } else {
                    let raise = if b.needed > 0 { c - last } else { c };
                    if raise > gap {
                        d.set_upper(v, 0)?;
                    }
                }
                first = false;
            }
        }
        Ok(())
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
