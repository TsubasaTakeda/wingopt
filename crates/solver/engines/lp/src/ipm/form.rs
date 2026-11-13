//! 内点法の形 `min cᵀz  s.t. M z = b, z ≥ 0` と、単体法の標準形からの変換・逆変換。
//!
//! 標準形の各変数 v(上下限 [l, u])を非負の z に置き換える:固定は定数、下限だけは v = l + z、上限だけは
//! v = u − z、両側は v = l + z と上限 z ≤ u − l、自由は v = z⁺ − z⁻。両側の上限は [`UpperBounds`] で、行
//! z + w = u − l を足すか、行を足さずに列の上限として持つ(主双対法が対角の項で扱う)。関連:`mod.rs`、`normal.rs`。

use crate::standard_form::StandardForm;

/// 内点法の形での、両側に上下限のある変数の上限の扱い。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpperBounds {
    /// 上限の行 z + w = u − l を足す(w は上限までの余裕。行の数が増える)。
    Rows,
    /// 行を足さず、列の上限 z ≤ u − l として持つ(主双対法が正規方程式の対角の項で扱う)。
    Implicit,
}

/// 標準形の変数 1 つが、内点法の変数でどう表されるか。
#[derive(Debug, Clone, Copy)]
enum VarMap {
    /// 下限 = 上限の定数。
    Fixed(f64),
    /// v = l + z(下限だけ、または両側。両側なら上限の行を別に持つ)。
    Shift { l: f64, z: usize },
    /// v = u − z(上限だけ)。
    Negated { u: f64, z: usize },
    /// v = z⁺ − z⁻(自由変数)。
    Split { plus: usize, minus: usize },
}

/// 内点法の形。列(CSC)・右辺 b・費用 c・列の上限と、標準形への戻し方を持つ。
pub(crate) struct IpmForm {
    /// 行の数(標準形の行。上限を行で足すなら、両側の上下限を持つ変数の数を加える)。
    pub(crate) rows: usize,
    /// 列 j の非ゼロの `(行, 値)` は `entries[start[j]..start[j + 1]]`(1 本の配列に詰めて、積をキャッシュに沿わせる)。
    start: Vec<usize>,
    entries: Vec<(usize, f64)>,
    /// 右辺。
    pub(crate) b: Vec<f64>,
    /// 費用(最小化)。
    pub(crate) c: Vec<f64>,
    /// 上限 `z_j ≤ u_j` を持つ列 j(上限を行で足すなら空)。
    pub(crate) bounded: Vec<usize>,
    /// `bounded` の順の上限 `u_j`。
    pub(crate) upper: Vec<f64>,
    map: Vec<VarMap>,
}

impl IpmForm {
    /// 単体法の標準形から作る。両側の上限は `upper_bounds` に従って表す。
    pub(crate) fn from_standard(sf: &StandardForm, upper_bounds: UpperBounds) -> Self {
        let mut form = Self {
            rows: sf.rows,
            start: vec![0],
            entries: Vec::new(),
            b: vec![0.0; sf.rows],
            c: Vec::new(),
            bounded: Vec::new(),
            upper: Vec::new(),
            map: Vec::with_capacity(sf.vars()),
        };
        for j in 0..sf.vars() {
            let (l, u, cost) = (sf.lower[j], sf.upper[j], sf.cost[j]);
            let mut entries = Vec::new();
            sf.for_each_in_column(j, |i, a| entries.push((i, a)));
            let negated: Vec<_> = entries.iter().map(|&(i, a)| (i, -a)).collect();
            let map = if u <= l {
                form.shift_rhs(&entries, l);
                VarMap::Fixed(l)
            } else if l.is_finite() {
                form.shift_rhs(&entries, l);
                let z = form.push_col(entries, cost);
                if u.is_finite() && upper_bounds == UpperBounds::Implicit {
                    form.bounded.push(z);
                    form.upper.push(u - l);
                } else if u.is_finite() {
                    // 上限の行 z + w = u − l(w は上限までの余裕)
                    let row = form.rows;
                    form.rows += 1;
                    form.b.push(u - l);
                    // z は最後に足した列なので、その末尾に足せる
                    debug_assert_eq!(z + 1, form.cols());
                    form.entries.push((row, 1.0));
                    *form.start.last_mut().expect("列の始まりは常にある") += 1;
                    form.push_col(vec![(row, 1.0)], 0.0);
                }
                VarMap::Shift { l, z }
            } else if u.is_finite() {
                form.shift_rhs(&entries, u);
                VarMap::Negated {
                    u,
                    z: form.push_col(negated, -cost),
                }
            } else {
                let plus = form.push_col(entries, cost);
                let minus = form.push_col(negated, -cost);
                VarMap::Split { plus, minus }
            };
            form.map.push(map);
        }
        form
    }

    /// 定数 `value` だけ動かした変数の寄与を右辺に移す:`b ← b − a·value`。
    fn shift_rhs(&mut self, entries: &[(usize, f64)], value: f64) {
        for &(i, a) in entries {
            self.b[i] -= a * value;
        }
    }

    fn push_col(&mut self, entries: Vec<(usize, f64)>, cost: f64) -> usize {
        self.entries.extend(entries);
        self.start.push(self.entries.len());
        self.c.push(cost);
        self.cols() - 1
    }

    /// 列 `j` の非ゼロの `(行, 値)`。
    fn column(&self, j: usize) -> &[(usize, f64)] {
        &self.entries[self.start[j]..self.start[j + 1]]
    }

    /// 列ごとの非ゼロの `(行, 値)`。
    pub(crate) fn columns(&self) -> Vec<&[(usize, f64)]> {
        (0..self.cols()).map(|j| self.column(j)).collect()
    }

    /// 列の数。
    pub(crate) fn cols(&self) -> usize {
        self.start.len() - 1
    }

    /// 列 `col`(密なベクトル)を末尾に足した形を作る(アフィンスケーリング法の人工変数に使う)。費用は 0。
    pub(crate) fn with_column(&self, col: &[f64]) -> Self {
        let entries = col.iter().enumerate().filter(|(_, v)| **v != 0.0);
        let mut all = self.entries.clone();
        all.extend(entries.map(|(i, &v)| (i, v)));
        let mut start = self.start.clone();
        start.push(all.len());
        let mut c = self.c.clone();
        c.push(0.0);
        Self {
            rows: self.rows,
            start,
            entries: all,
            b: self.b.clone(),
            c,
            bounded: self.bounded.clone(),
            upper: self.upper.clone(),
            map: self.map.clone(),
        }
    }

    /// `M z`。
    pub(crate) fn mul(&self, z: &[f64]) -> Vec<f64> {
        let mut out = vec![0.0; self.rows];
        for (j, &zj) in z.iter().enumerate().take(self.cols()) {
            for &(i, a) in self.column(j) {
                out[i] += a * zj;
            }
        }
        out
    }

    /// `Mᵀ y`。
    pub(crate) fn mul_t(&self, y: &[f64]) -> Vec<f64> {
        (0..self.cols())
            .map(|j| self.column(j).iter().map(|&(i, a)| a * y[i]).sum())
            .collect()
    }

    /// 正規方程式の行列 `M diag(d) Mᵀ` の下三角(密、行優先。上三角は 0 のまま。`../sparse/dense_cholesky.rs` は下三角だけを読む)。
    pub(crate) fn normal_matrix(&self, d: &[f64]) -> Vec<f64> {
        let m = self.rows;
        let mut out = vec![0.0; m * m];
        for (j, &dj) in d.iter().enumerate().take(self.cols()) {
            let col = self.column(j);
            for &(p, ap) in col {
                for &(q, aq) in col.iter().filter(|&&(q, _)| q <= p) {
                    out[p * m + q] += ap * aq * dj;
                }
            }
        }
        out
    }

    /// 内点法の変数 `z` から、標準形の全変数の値を戻す。
    pub(crate) fn recover(&self, z: &[f64]) -> Vec<f64> {
        self.map
            .iter()
            .map(|m| match *m {
                VarMap::Fixed(v) => v,
                VarMap::Shift { l, z: k } => l + z[k],
                VarMap::Negated { u, z: k } => u - z[k],
                VarMap::Split { plus, minus } => z[plus] - z[minus],
            })
            .collect()
    }
}
