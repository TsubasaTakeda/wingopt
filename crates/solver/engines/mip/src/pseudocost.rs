//! 擬似費用([`PseudoCosts`]):変数 j で分枝したとき、子の LP 緩和の値が 1 単位あたりどれだけ上がったかの平均を、
//! 下向き(`x_j ≤ ⌊v⌋`)と上向き(`x_j ≥ ⌈v⌉`)で別々に持つ。分枝変数の点数は、下向きと上向きの増え幅の見込みの積。
//! 説明は `docs/book/src/techniques/mip/branching-and-rounding.md`。関連:`select.rs`(使う側)。

use crate::tolerance::SCORE_EPSILON;

/// 下向き(0)と上向き(1)の、増え幅の和と記録の数。
pub(crate) struct PseudoCosts {
    sum: [Vec<f64>; 2],
    count: [Vec<u32>; 2],
}

impl PseudoCosts {
    pub(crate) fn new(n: usize) -> Self {
        Self {
            sum: [vec![0.0; n], vec![0.0; n]],
            count: [vec![0; n], vec![0; n]],
        }
    }

    /// 変数 `j` を向き `up` に距離 `distance` だけ動かした子で、緩和の値が `gain` 上がったことを記録する。
    pub(crate) fn record(&mut self, j: usize, up: bool, distance: f64, gain: f64) {
        if distance > 0.0 && gain.is_finite() {
            let d = usize::from(up);
            self.sum[d][j] += gain.max(0.0) / distance;
            self.count[d][j] += 1;
        }
    }

    /// 両方の向きに `threshold` 回以上の記録があるか(信頼できる)。
    pub(crate) fn reliable(&self, j: usize, threshold: u32) -> bool {
        self.count[0][j] >= threshold && self.count[1][j] >= threshold
    }

    /// 1 単位あたりの増え幅の見込み。記録が無ければ、その向きで記録のある変数の平均(全く無ければ 1)。
    fn per_unit(&self, j: usize, up: bool) -> f64 {
        let d = usize::from(up);
        if self.count[d][j] > 0 {
            return self.sum[d][j] / f64::from(self.count[d][j]);
        }
        let (mut total, mut vars) = (0.0, 0u32);
        for (s, &c) in self.sum[d].iter().zip(&self.count[d]) {
            if c > 0 {
                total += s / f64::from(c);
                vars += 1;
            }
        }
        if vars > 0 {
            total / f64::from(vars)
        } else {
            1.0
        }
    }

    /// 分数の値 `v` の変数 `j` の点数(下向きと上向きの増え幅の見込みの積)。
    pub(crate) fn score(&self, j: usize, v: f64) -> f64 {
        let down = self.per_unit(j, false) * (v - v.floor());
        let up = self.per_unit(j, true) * (v.ceil() - v);
        product(down, up)
    }
}

/// 2 つの子の増え幅から点数を作る(積。片方が 0 でも比べられるよう、小さな値で下から抑える)。
pub(crate) fn product(down: f64, up: f64) -> f64 {
    down.max(SCORE_EPSILON) * up.max(SCORE_EPSILON)
}
