//! 双対単体法の主実行不能な行の集まり([`InfeasibleRows`]):行ごとの実行不能量と、点数が最大の行を取り出せる
//! 優先度つきの集まり(添字つきの 2 分ヒープ)。
//!
//! 1 反復で実行不能量や重みが変わるのは数行だけなので、変わった行だけを入れ直す(全ての行を走査しない)。
//! 同じ点数なら行の番号の小さい方を選び、全ての行を走査したときと同じ行を返す。関連:`dual.rs`(使う側)。

/// 行ごとの実行不能量と点数、点数の大きい順のヒープ。
pub(super) struct InfeasibleRows {
    amount: Vec<f64>,
    score: Vec<f64>,
    /// 実行不能な行(ヒープの順。先頭が点数の最大)。
    heap: Vec<usize>,
    /// 行 → ヒープの中の場所(入っていなければ `usize::MAX`)。
    at: Vec<usize>,
}

impl InfeasibleRows {
    /// 行が `m` 個で、全て実行可能な状態。
    pub(super) fn new(m: usize) -> Self {
        Self {
            amount: vec![0.0; m],
            score: vec![0.0; m],
            heap: Vec::new(),
            at: vec![usize::MAX; m],
        }
    }

    /// 行 `row` の実行不能量を `amount`(0 なら実行可能)、点数を `score` にする。
    pub(super) fn set(&mut self, row: usize, amount: f64, score: f64) {
        self.amount[row] = amount;
        self.score[row] = score;
        let at = self.at[row];
        match (at == usize::MAX, amount == 0.0) {
            (true, true) => {}
            (true, false) => {
                self.at[row] = self.heap.len();
                self.heap.push(row);
                self.sift_up(self.heap.len() - 1);
            }
            (false, true) => self.remove(at),
            (false, false) => {
                self.sift_up(at);
                self.sift_down(self.at[row]);
            }
        }
    }

    /// 行 `row` の実行不能量。
    pub(super) fn amount(&self, row: usize) -> f64 {
        self.amount[row]
    }

    /// 点数が最大の行(同点は番号の小さい方)。全て実行可能なら `None`。
    pub(super) fn best(&self) -> Option<usize> {
        self.heap.first().copied()
    }

    /// 実行不能な行(順不同)。
    pub(super) fn rows(&self) -> &[usize] {
        &self.heap
    }

    /// 行 `a` が行 `b` より先に選ばれるか。
    fn before(&self, a: usize, b: usize) -> bool {
        self.score[a]
            .total_cmp(&self.score[b])
            .then_with(|| b.cmp(&a))
            .is_gt()
    }

    fn remove(&mut self, at: usize) {
        let row = self.heap[at];
        let last = self.heap.pop().expect("ヒープに入っている行がある");
        self.at[row] = usize::MAX;
        if at < self.heap.len() {
            self.heap[at] = last;
            self.at[last] = at;
            self.sift_up(at);
            self.sift_down(self.at[last]);
        }
    }

    fn swap(&mut self, i: usize, j: usize) {
        self.heap.swap(i, j);
        self.at[self.heap[i]] = i;
        self.at[self.heap[j]] = j;
    }

    fn sift_up(&mut self, mut i: usize) {
        while i > 0 {
            let parent = (i - 1) / 2;
            if !self.before(self.heap[i], self.heap[parent]) {
                break;
            }
            self.swap(i, parent);
            i = parent;
        }
    }

    fn sift_down(&mut self, mut i: usize) {
        loop {
            let (left, right) = (2 * i + 1, 2 * i + 2);
            let mut top = i;
            for child in [left, right] {
                if child < self.heap.len() && self.before(self.heap[child], self.heap[top]) {
                    top = child;
                }
            }
            if top == i {
                break;
            }
            self.swap(i, top);
            i = top;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::InfeasibleRows;

    /// 点数の更新・削除のあとも、全ての行を走査したときと同じ行(最大の点数、同点は番号の小さい方)を返す。
    #[test]
    fn best_matches_a_full_scan() {
        let m = 40;
        let mut rows = InfeasibleRows::new(m);
        let mut amount = vec![0.0; m];
        let mut score = vec![0.0; m];
        // 決まった擬似乱数で、入れる・点数を変える・外すを混ぜる
        let mut state = 12_345u64;
        for _ in 0..2_000 {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            let row = (state >> 33) as usize % m;
            let pick = (state >> 20) % 4;
            let (a, s) = if pick == 0 {
                (0.0, 0.0)
            } else {
                (1.0, f64::from(((state >> 40) % 5) as u32))
            };
            rows.set(row, a, s);
            (amount[row], score[row]) = (a, s);
            let expected = (0..m).filter(|&r| amount[r] != 0.0).fold(
                None,
                |best: Option<usize>, r| match best {
                    Some(b) if score[b] >= score[r] => Some(b),
                    _ => Some(r),
                },
            );
            assert_eq!(rows.best(), expected);
            assert_eq!(
                rows.rows().len(),
                amount.iter().filter(|a| **a != 0.0).count()
            );
        }
    }
}
