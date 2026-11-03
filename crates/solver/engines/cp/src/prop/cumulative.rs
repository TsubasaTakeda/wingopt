//! cumulative の伝播子([`Cumulative`]):各時刻の需要の和が容量以下。必ず使う部分の山(time-table)で開始を詰める。
//!
//! 存在する区間の、開始がどこでも必ず覆う時刻 `[lst, est + ℓ)` の需要を積み上げた山を作る。山が容量を超えれば
//! 解は無い。各区間は、自分を足すと容量を超える山の部分と重ならない位置まで開始を動かす。関連:`no_overlap.rs`(`Task`)。

use super::Task;
use super::no_overlap::Presence;
use crate::domain::{Conflict, Domains};

/// 各時刻で、存在する区間の需要の和が `capacity` 以下。
pub(crate) struct Cumulative {
    pub(crate) tasks: Vec<Task>,
    pub(crate) demand: Vec<i64>,
    pub(crate) capacity: i64,
}

/// 山の 1 段:時刻 `[start, end)` の需要の和。
struct Segment {
    start: i64,
    end: i64,
    load: i64,
}

impl Cumulative {
    pub(crate) fn propagate(&self, d: &mut Domains) -> Result<(), Conflict> {
        let profile = self.profile(d)?;
        for (task, &demand) in self.tasks.iter().zip(&self.demand) {
            if demand == 0 || task.size == 0 || task.presence(d) == Presence::Absent {
                continue;
            }
            let own = compulsory(task, d);
            // 自分の必ず使う部分を除いて、自分を足すと容量を超える段
            let over = |seg: &Segment| {
                let mine = own.is_some_and(|(s, e)| seg.start >= s && seg.end <= e);
                seg.load - if mine { demand } else { 0 } + demand > self.capacity
            };
            let mut est = d.lower(task.start);
            for seg in &profile {
                if seg.end <= est {
                    continue;
                }
                if seg.start >= est + task.size {
                    break;
                }
                if over(seg) {
                    est = seg.end;
                }
            }
            let mut lst = d.upper(task.start);
            for seg in profile.iter().rev() {
                if seg.start >= lst + task.size {
                    continue;
                }
                if seg.end <= lst {
                    break;
                }
                if over(seg) {
                    lst = seg.start - task.size;
                }
            }
            if est > lst {
                task.set_absent(d)?;
            } else if task.presence(d) == Presence::Present {
                d.set_lower(task.start, est)?;
                d.set_upper(task.start, lst)?;
            }
        }
        Ok(())
    }

    /// 存在する区間の必ず使う部分を積み上げた山(時刻の順)。容量を超えれば `Conflict`。
    fn profile(&self, d: &Domains) -> Result<Vec<Segment>, Conflict> {
        let mut events: Vec<(i64, i64)> = Vec::new();
        for (task, &demand) in self.tasks.iter().zip(&self.demand) {
            if demand > 0
                && task.presence(d) == Presence::Present
                && let Some((s, e)) = compulsory(task, d)
            {
                events.push((s, demand));
                events.push((e, -demand));
            }
        }
        events.sort_unstable();
        let mut profile = Vec::new();
        let mut load = 0;
        for (k, &(time, delta)) in events.iter().enumerate() {
            load += delta;
            if load > self.capacity {
                return Err(Conflict);
            }
            if let Some(&(next, _)) = events.get(k + 1)
                && next > time
                && load > 0
            {
                profile.push(Segment {
                    start: time,
                    end: next,
                    load,
                });
            }
        }
        Ok(profile)
    }
}

/// 開始がどこでも必ず覆う時刻 `[lst, est + ℓ)`(空なら `None`)。
fn compulsory(task: &Task, d: &Domains) -> Option<(i64, i64)> {
    let (lst, earliest_end) = (d.upper(task.start), d.lower(task.start) + task.size);
    (lst < earliest_end).then_some((lst, earliest_end))
}
