//! `no_overlap` の edge finding([`edge_finding`]、`cp.no_overlap = edge_finding`):区間の集まり Ω が、その中の最も遅い
//! 終了 `lct(Ω)` までに区間 i と一緒には収まらないなら、i は Ω の全ての後に置くしかなく、`s_i ≥ ECT(Ω)`。
//!
//! `ECT(Ω) = max_{k ∈ Ω} (est_k + Σ_{l ∈ Ω, est_l ≥ est_k} p_l)` は Ω を最も早く終えられる時刻の下界。Ω は
//! `{k : lct_k ≤ lct_j}`(j ごと)だけを調べ、開始の下限の順に並べた包絡の前後の最大で、1 回 O(n²)。上限は時間を反転
//! して同じ計算で詰める。Ω だけで収まらなければ(`ECT(Ω) > lct(Ω)`)解は無い。説明は
//! `docs/book/src/techniques/cp/scheduling.md`。関連:`no_overlap.rs`(使う側)。

use crate::domain::{Conflict, Domains};

use super::no_overlap::{Presence, Task};

/// 区間の時間窓:開始の下限 `est`・終了の上限 `lct`・長さ `p`。
#[derive(Debug, Clone, Copy)]
struct Window {
    est: i64,
    lct: i64,
    p: i64,
}

/// `no_overlap` 1 本の edge finding の伝播子。安い伝播子が不動点に達してから呼ぶ(`../engine.rs` の後回しの待ち行列)。
pub(crate) struct EdgeFinding {
    pub(crate) tasks: Vec<Task>,
}

impl EdgeFinding {
    pub(crate) fn propagate(&self, d: &mut Domains) -> Result<(), Conflict> {
        edge_finding(&self.tasks, d)
    }
}

/// 存在が確定した区間で edge finding を行い、開始の下限と上限を詰める。
fn edge_finding(tasks: &[Task], d: &mut Domains) -> Result<(), Conflict> {
    let present: Vec<&Task> = tasks
        .iter()
        .filter(|t| t.size > 0 && t.presence(d) == Presence::Present)
        .collect();
    if present.len() < 2 {
        return Ok(());
    }
    let forward: Vec<Window> = present
        .iter()
        .map(|t| Window {
            est: d.lower(t.start),
            lct: d.upper(t.start) + t.size,
            p: t.size,
        })
        .collect();
    for (t, est) in present.iter().zip(raised_starts(&forward)?) {
        d.set_lower(t.start, est)?;
    }
    // 時間を反転すると(est' = −lct、lct' = −est)、終了の上限を詰める計算が開始の下限を詰める計算になる
    let backward: Vec<Window> = present
        .iter()
        .map(|t| Window {
            est: -(d.upper(t.start) + t.size),
            lct: -d.lower(t.start),
            p: t.size,
        })
        .collect();
    for (t, est) in present.iter().zip(raised_starts(&backward)?) {
        // 反転した開始 −(s + p) ≥ est から s ≤ −est − p
        d.set_upper(t.start, -est - t.size)?;
    }
    Ok(())
}

/// 区間ごとの、edge finding で詰めた開始の下限(詰まらなければ元の `est`)。
fn raised_starts(w: &[Window]) -> Result<Vec<i64>, Conflict> {
    let n = w.len();
    let mut by_est: Vec<usize> = (0..n).collect();
    by_est.sort_by_key(|&k| (w[k].est, k));
    let mut deadlines: Vec<i64> = w.iter().map(|t| t.lct).collect();
    deadlines.sort_unstable();
    deadlines.dedup();
    let mut raised: Vec<i64> = w.iter().map(|t| t.est).collect();
    // 作業用の列(1 回の呼び出しで 1 度だけ確保し、締め切りごとに使い回す)
    let mut omega = Vec::with_capacity(n);
    let (mut suffix, mut prefix_max, mut suffix_max) =
        (vec![0; n + 1], vec![i64::MIN; n + 1], vec![i64::MIN; n + 1]);
    // 同じ締め切りの Ω は同じなので、締め切りの値ごとに 1 回だけ調べる
    for deadline in deadlines {
        // Ω = {k : lct_k ≤ deadline} を開始の下限の順に
        omega.clear();
        omega.extend(by_est.iter().copied().filter(|&k| w[k].lct <= deadline));
        let m = omega.len();
        // suffix[q] = Σ_{r ≥ q} p、包絡 envelope(q) = est + suffix[q] の前後の最大
        suffix[m] = 0;
        suffix_max[m] = i64::MIN;
        for q in (0..m).rev() {
            suffix[q] = suffix[q + 1] + w[omega[q]].p;
            suffix_max[q] = suffix_max[q + 1].max(w[omega[q]].est + suffix[q]);
        }
        let ect = suffix_max[0];
        if ect > deadline {
            return Err(Conflict);
        }
        prefix_max[0] = i64::MIN;
        for q in 0..m {
            prefix_max[q + 1] = prefix_max[q].max(w[omega[q]].est + suffix[q]);
        }
        for i in (0..n).filter(|&i| w[i].lct > deadline) {
            // Ω ∪ {i} の ECT:i より前に始まりうる k の包絡に p_i が足され、i から始まる包絡も加わる
            let split = omega.partition_point(|&k| w[k].est <= w[i].est);
            let before = prefix_max[split].saturating_add(w[i].p);
            let from_i = w[i].est + w[i].p + suffix[split];
            let after = suffix_max[split];
            if before.max(from_i).max(after) > deadline {
                raised[i] = raised[i].max(ect);
            }
        }
    }
    Ok(raised)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(est: i64, lct: i64, p: i64) -> Window {
        Window { est, lct, p }
    }

    #[test]
    fn a_task_that_cannot_fit_before_the_set_goes_after_it() {
        // Ω = {a, b} は [0, 6) に長さ 2 + 3 = 5。i(長さ 3、[0, 20))が Ω と一緒に 6 までに収まらないので、
        // i は Ω の後:s_i ≥ ECT(Ω) = 5
        let w = [window(0, 6, 2), window(1, 6, 3), window(0, 20, 3)];
        let raised = raised_starts(&w).unwrap();
        assert_eq!(raised, vec![0, 1, 5]);
    }

    #[test]
    fn an_overloaded_set_has_no_solution() {
        let w = [window(0, 4, 3), window(0, 4, 2)];
        assert!(raised_starts(&w).is_err());
    }
}
