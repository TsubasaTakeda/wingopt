//! 再出発の間隔([`Restarts`]、`cp.restart_interval`):次の再出発までに許す失敗の数を、Luby 列 × `RESTART_BASE`
//! か、`RESTART_BASE` から `RESTART_GROWTH` 倍ずつ伸ばす等比の列で返す。説明は `docs/book/src/techniques/cp/restarts.md`。
//! 関連:`search.rs`(使う側)、`tolerance.rs`。

use crate::params::RestartInterval;
use crate::tolerance::{RESTART_BASE, RESTART_GROWTH};

/// 再出発の間隔の列。
pub(crate) struct Restarts {
    interval: RestartInterval,
    /// Luby 列の何番目まで使ったか(1 始まりの位置の 1 つ前)。
    index: u64,
    /// 等比の列の次の値。
    geometric: u64,
}

impl Restarts {
    pub(crate) fn new(interval: RestartInterval) -> Self {
        Self {
            interval,
            index: 0,
            geometric: RESTART_BASE,
        }
    }

    /// 次の区間で許す失敗の数。
    pub(crate) fn next(&mut self) -> u64 {
        match self.interval {
            RestartInterval::Luby => {
                self.index += 1;
                luby(self.index) * RESTART_BASE
            }
            RestartInterval::Geometric => {
                let now = self.geometric;
                let (num, den) = RESTART_GROWTH;
                self.geometric = (now.saturating_mul(num) / den).max(now + 1);
                now
            }
        }
    }
}

/// Luby 列 1, 1, 2, 1, 1, 2, 4, 1, … の `i` 番目(1 始まり)。
fn luby(mut i: u64) -> u64 {
    loop {
        // i = 2^k − 1 なら 2^(k−1)、そうでなければ 2^(k−1) − 1 を引いた位置の値
        let k = 64 - i.leading_zeros();
        if i == (1u64 << k) - 1 {
            return 1u64 << (k - 1);
        }
        i -= (1u64 << (k - 1)) - 1;
    }
}

#[cfg(test)]
mod tests {
    use super::{Restarts, luby};
    use crate::params::RestartInterval;

    #[test]
    fn luby_sequence_starts_as_expected() {
        let seq: Vec<u64> = (1..=15).map(luby).collect();
        assert_eq!(seq, [1, 1, 2, 1, 1, 2, 4, 1, 1, 2, 1, 1, 2, 4, 8]);
    }

    #[test]
    fn geometric_intervals_grow_by_half() {
        let mut r = Restarts::new(RestartInterval::Geometric);
        let seq: Vec<u64> = (0..5).map(|_| r.next()).collect();
        assert_eq!(seq, [100, 150, 225, 337, 505]);
    }
}
