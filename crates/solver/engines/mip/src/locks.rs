//! 変数のロック([`Locks`]):変数を下げる(上げる)と破れうる行の数。ロックの無い向きに丸めても、どの行も新たに
//! 破れない(`mip.lock_rounding`)。集合被覆の `Σ x ≥ 1` の行では、どの変数も上げる向きのロックが無い。
//! 説明は `docs/book/src/techniques/mip/heuristics.md`。関連:`heuristic.rs`、`fix_resolve.rs`。

use wingopt_solver_lp::LpData;

/// 変数ごとの下げる向き・上げる向きのロックの数。
pub(crate) struct Locks {
    down: Vec<u32>,
    up: Vec<u32>,
}

impl Locks {
    /// 行 `l ≤ a x ≤ u` で、`a_j > 0` なら下限があれば下げる向き・上限があれば上げる向きにロックする(`a_j < 0` は逆)。
    pub(crate) fn new(data: &LpData) -> Self {
        let n = data.lower.len();
        let (mut down, mut up) = (vec![0; n], vec![0; n]);
        for i in 0..data.rows.len() {
            let (has_lower, has_upper) =
                (data.row_lower[i].is_finite(), data.row_upper[i].is_finite());
            let (vars, coefs) = data.rows.row(i);
            for (v, &a) in vars.iter().zip(coefs) {
                let j = v.index();
                let (locks_down, locks_up) = if a > 0.0 {
                    (has_lower, has_upper)
                } else {
                    (has_upper, has_lower)
                };
                down[j] += u32::from(locks_down);
                up[j] += u32::from(locks_up);
            }
        }
        Self { down, up }
    }

    /// 変数 `j` の分数の値 `v` を丸める:ロックの無い向き(両方無ければ最も近い方)、両方にあれば最も近い整数。
    pub(crate) fn round(&self, j: usize, v: f64) -> f64 {
        match (self.down[j] == 0, self.up[j] == 0) {
            (true, false) => v.floor(),
            (false, true) => v.ceil(),
            _ => v.round(),
        }
    }
}
