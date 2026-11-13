//! 疎な Cholesky 分解(`cholesky.rs`)の密な塊から、`Σ_p w_p x_p x_pᵀ` の下三角をまとめて引く [`OuterBatch`]。
//!
//! 塊を 1 本ずつの階数 1 の更新で引くと、更新のたびに塊の全体(t × t)を読み書きする。密なベクトル `x_p` を
//! 数十本溜めてから、塊の行ごとに溜めた全てを(4 本ずつ)引けば、塊の行はキャッシュに載ったまま、ベクトルは小さな束から読める。
//! 関連:`dense_cholesky.rs`(`subtract_outer`。疎なベクトルの更新)、`../tolerance.rs`(`OUTER_BATCH_BYTES`)。

use crate::tolerance::OUTER_BATCH_BYTES;

/// 溜めた密なベクトル(塊の行の番号で広げたもの)と重み。
pub(super) struct OuterBatch {
    /// 塊の大きさ t。
    t: usize,
    /// 溜められる本数。
    capacity: usize,
    /// ベクトル p は `data[p * t..(p + 1) * t]`。
    data: Vec<f64>,
    weights: Vec<f64>,
    /// 溜めたベクトルの非ゼロの最も小さい行(下三角の行 i は、この列から i までを引けばよい)。
    first: usize,
}

impl OuterBatch {
    /// 大きさ t の塊のための束を作る。
    pub(super) fn new(t: usize) -> Self {
        let capacity = (OUTER_BATCH_BYTES / 8 / t.max(1)).clamp(4, 64);
        Self {
            t,
            capacity,
            data: vec![0.0; capacity * t],
            weights: Vec::with_capacity(capacity),
            first: t,
        }
    }

    /// 非ゼロ `(rows, values)`(元の行の番号・値。行の昇順、塊は元の行 `dense` から)を重み `weight` で溜める。
    /// 束がいっぱいになったら `block` から引く。
    pub(super) fn push(
        &mut self,
        block: &mut [f64],
        dense: usize,
        (rows, values): (&[usize], &[f64]),
        weight: f64,
    ) {
        let Some(&lowest) = rows.first() else {
            return;
        };
        let p = self.weights.len();
        let x = &mut self.data[p * self.t..(p + 1) * self.t];
        for (&i, &v) in rows.iter().zip(values) {
            x[i - dense] = v;
        }
        self.weights.push(weight);
        self.first = self.first.min(lowest - dense);
        if self.weights.len() == self.capacity {
            self.flush(block);
        }
    }

    /// 溜めた全てのベクトルについて、`block` の下三角から `w_p x_p x_pᵀ` を引き、束を空にする。
    pub(super) fn flush(&mut self, block: &mut [f64]) {
        let (size, first) = (self.t, self.first);
        let count = self.weights.len();
        if count == 0 {
            return;
        }
        // 塊の行を 2 本ずつ、ベクトルを 4 本ずつ組にして引く(読んだベクトルの値を 2 行で使い、塊の行の読み書き
        // 1 回で 4 本分を引く)
        let mut row = first;
        while row < size {
            let pair = row + 1 < size;
            let (upper, lower) = block.split_at_mut((row + 1) * size);
            let top = &mut upper[row * size + first..=row * size + row];
            let bottom = if pair {
                &mut lower[first..=row + 1]
            } else {
                &mut []
            };
            let mut at = 0;
            while at < count {
                let group = (count - at).min(4);
                let mut lanes: [&[f64]; 4] = [&[]; 4];
                let (mut s_top, mut s_bottom) = ([0.0; 4], [0.0; 4]);
                for lane in 0..group {
                    let vector = &self.data[(at + lane) * size..(at + lane + 1) * size];
                    let weight = self.weights[at + lane];
                    lanes[lane] = &vector[first..];
                    s_top[lane] = weight * vector[row];
                    if pair {
                        s_bottom[lane] = weight * vector[row + 1];
                    }
                }
                let filler = lanes[0];
                for unused in lanes.iter_mut().skip(group) {
                    *unused = filler;
                }
                subtract_group(top, bottom, lanes, (s_top, s_bottom));
                at += group;
            }
            row += 2;
        }
        self.data[..count * size].fill(0.0);
        self.weights.clear();
        self.first = size;
    }
}

/// 行 `top`(長さ L)と `bottom`(長さ L + 1、空なら行は 1 本)から `Σ_k s_k x_k` を引く。`x_k` は長さ L + 1 以上
/// (`bottom` が空なら L 以上)。使わない組の `s_k` は 0。
fn subtract_group(
    top: &mut [f64],
    bottom: &mut [f64],
    x: [&[f64]; 4],
    (s, r): ([f64; 4], [f64; 4]),
) {
    let len = top.len();
    let [x0, x1, x2, x3] = x.map(|v| &v[..len]);
    if bottom.is_empty() {
        let lanes = x0.iter().zip(x1).zip(x2.iter().zip(x3));
        for (b, ((a0, a1), (a2, a3))) in top.iter_mut().zip(lanes) {
            *b -= s[0] * a0 + s[1] * a1 + s[2] * a2 + s[3] * a3;
        }
        return;
    }
    let (head, last) = bottom.split_at_mut(len);
    let lanes = x0.iter().zip(x1).zip(x2.iter().zip(x3));
    for ((b, c), ((a0, a1), (a2, a3))) in top.iter_mut().zip(head.iter_mut()).zip(lanes) {
        *b -= s[0] * a0 + s[1] * a1 + s[2] * a2 + s[3] * a3;
        *c -= r[0] * a0 + r[1] * a1 + r[2] * a2 + r[3] * a3;
    }
    last[0] -= r[0] * x[0][len] + r[1] * x[1][len] + r[2] * x[2][len] + r[3] * x[3][len];
}

#[cfg(test)]
mod tests {
    use super::OuterBatch;

    /// 束でまとめて引いた結果が、1 本ずつ引いた結果と一致する(束がいっぱいになって途中で引く場合を含む)。
    #[test]
    fn batch_matches_rank_one_updates() {
        let (t, dense) = (5, 2);
        let vectors: Vec<(Vec<usize>, Vec<f64>, f64)> = (0..9)
            .map(|k| {
                let rows: Vec<usize> = (dense + k % 3..dense + t).collect();
                let values = rows
                    .iter()
                    .map(|&i| 1.0 + f64::from(u32::try_from(i * 7 + k).unwrap()) * 0.1)
                    .collect();
                (rows, values, if k % 2 == 0 { 1.0 } else { -0.5 })
            })
            .collect();
        let mut expected = vec![0.0; t * t];
        for (rows, values, w) in &vectors {
            for (a, &i) in rows.iter().enumerate() {
                for &j in &rows[..=a] {
                    let (vi, vj) = (
                        values[a],
                        values[rows.iter().position(|&r| r == j).unwrap()],
                    );
                    expected[(i - dense) * t + (j - dense)] -= w * vi * vj;
                }
            }
        }
        let mut block = vec![0.0; t * t];
        let mut batch = OuterBatch::new(t);
        batch.capacity = 4;
        batch.data = vec![0.0; 4 * t];
        for (rows, values, w) in &vectors {
            batch.push(&mut block, dense, (rows, values), *w);
        }
        batch.flush(&mut block);
        for (a, b) in block.iter().zip(&expected) {
            assert!((a - b).abs() < 1e-12, "{block:?} != {expected:?}");
        }
    }
}
