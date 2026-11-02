//! 疎なベクトルの作業領域([`SparseVector`]):長さ n の密な値と、非ゼロになりうる位置の一覧を一緒に持つ。
//!
//! 行の多い疎な問題では、単体法の FTRAN・BTRAN の結果は数十の非ゼロしか持たない。一覧を回せば手間が非ゼロの数に
//! 比例し、0 に戻すのも一覧の位置だけで済む(長さ n を毎回 0 で埋めない)。関連:`lu_solve.rs`、`../simplex/dual.rs`。

/// 疎なベクトル。一覧(`index`)に無い位置の値は必ず 0(一覧の位置の値は 0 のこともある)。
pub(crate) struct SparseVector {
    values: Vec<f64>,
    index: Vec<usize>,
    marked: Vec<bool>,
}

impl SparseVector {
    /// 長さ `n` の 0 ベクトル。
    pub(crate) fn new(n: usize) -> Self {
        Self {
            values: vec![0.0; n],
            index: Vec::new(),
            marked: vec![false; n],
        }
    }

    /// 密なベクトルから作る。
    pub(crate) fn from_dense(values: Vec<f64>) -> Self {
        let index: Vec<usize> = (0..values.len()).filter(|&i| values[i] != 0.0).collect();
        let mut marked = vec![false; values.len()];
        for &i in &index {
            marked[i] = true;
        }
        Self {
            values,
            index,
            marked,
        }
    }

    /// 密なベクトルにする。
    pub(crate) fn into_dense(self) -> Vec<f64> {
        self.values
    }

    /// 0 ベクトルに戻す(一覧の位置だけを 0 にする)。
    pub(crate) fn clear(&mut self) {
        for &i in &self.index {
            self.values[i] = 0.0;
            self.marked[i] = false;
        }
        self.index.clear();
    }

    /// 長さ。
    pub(crate) fn len(&self) -> usize {
        self.values.len()
    }

    /// 値(長さ n。一覧に無い位置は 0)。
    pub(crate) fn values(&self) -> &[f64] {
        &self.values
    }

    /// 非ゼロになりうる位置(順不同)。
    pub(crate) fn index(&self) -> &[usize] {
        &self.index
    }

    /// 0 でない `(位置, 値)`。
    pub(crate) fn nonzeros(&self) -> impl Iterator<Item = (usize, f64)> + '_ {
        self.index
            .iter()
            .map(|&i| (i, self.values[i]))
            .filter(|&(_, v)| v != 0.0)
    }

    /// 位置 `i` に `v` を足す。
    pub(crate) fn add(&mut self, i: usize, v: f64) {
        self.mark(i);
        self.values[i] += v;
    }

    /// 位置 `i` を `v` にする。
    pub(crate) fn set(&mut self, i: usize, v: f64) {
        self.mark(i);
        self.values[i] = v;
    }

    /// 位置 `i` を一覧に入れる(値は変えない)。新しく入れたら true。
    pub(super) fn mark(&mut self, i: usize) -> bool {
        if self.marked[i] {
            return false;
        }
        self.marked[i] = true;
        self.index.push(i);
        true
    }

    /// 一覧を位置の昇順(`ascending`)か降順に並べる。
    pub(super) fn sort_index(&mut self, ascending: bool) {
        if ascending {
            self.index.sort_unstable();
        } else {
            self.index.sort_unstable_by(|a, b| b.cmp(a));
        }
    }

    /// 位置を付け替える:位置 `i` の値を位置 `map(i)` に移す(`map` は 1 対 1)。0 の値は一覧から外す。
    pub(super) fn relabel(&mut self, map: impl Fn(usize) -> usize) {
        let moved: Vec<(usize, f64)> = self.nonzeros().map(|(i, v)| (map(i), v)).collect();
        self.clear();
        for (j, v) in moved {
            self.set(j, v);
        }
    }
}
