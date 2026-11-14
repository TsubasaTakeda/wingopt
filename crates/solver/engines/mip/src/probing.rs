//! 根の探り([`Prober`]、`mip.clique_probing`):0-1 変数 `x_k` を 1 に固定して根の上下限を伝播し、0 に決まった
//! 0-1 変数 `x_j` を「両方を 1 にできない組」としてクリークの衝突グラフ(`clique_cut.rs`)に足す。
//! 「ちょうど 1 つが 1」の組・推移的な先行(時刻添字型)・資源の行の衝突が、行の形によらず出る。全ての変数を前もって
//! 探ると大きな問題で重いので、LP 緩和の解で値が正になった変数だけを、要るときに探って覚えておく。衝突は添字の
//! 連続した区間の並びで持つ(組の変数は添字が連続するので、時刻の区間が 1 つの区間になる)。
//! 説明は `docs/book/src/techniques/mip/cuts.md`。関連:`propagate.rs`(伝播)、`clique_cut.rs`(使う側)。

use wingopt_solver_lp::LpData;

use crate::propagate::Propagator;

/// 添字の区間 `[start, end)` の並び(昇順)。
pub(crate) type Runs = Vec<(usize, usize)>;

/// 探りの状態:伝播の部品・根の上下限と、探った変数の衝突。
pub(crate) struct Prober {
    data: LpData,
    propagator: Propagator,
    lower: Vec<f64>,
    upper: Vec<f64>,
    /// 根で値の決まっていない 0-1 変数か。
    free: Vec<bool>,
    /// 変数 k → `x_k = 1` で 0 に決まる 0-1 変数(まだ探っていなければ `None`)。
    implied: Vec<Option<Runs>>,
}

impl Prober {
    /// 行 `data`・根の上下限 `lower`・`upper` で探る準備をする。`binary(j)` は j が 0-1 変数か。
    pub(crate) fn new(
        data: &LpData,
        integer: &[bool],
        binary: impl Fn(usize) -> bool,
        (lower, upper): (&[f64], &[f64]),
    ) -> Self {
        let n = data.vars();
        Self {
            data: data.clone(),
            propagator: Propagator::new(data, integer, true),
            lower: lower.to_vec(),
            upper: upper.to_vec(),
            free: (0..n)
                .map(|j| binary(j) && lower[j] < 0.5 && upper[j] > 0.5)
                .collect(),
            implied: vec![None; n],
        }
    }

    /// 変数 `k` をまだ探っていなければ探る。
    pub(crate) fn probe(&mut self, k: usize) {
        if !self.free[k] || self.implied[k].is_some() {
            return;
        }
        let (mut lo, mut up) = (self.lower.clone(), self.upper.clone());
        lo[k] = 1.0;
        let mut runs: Runs = Vec::new();
        // 範囲が空なら x_k は 1 にできない(衝突は数えない。根の上下限は探索の伝播が詰める)
        if self
            .propagator
            .propagate(&self.data, &mut lo, &mut up, Some(&[k]), None)
        {
            for j in (0..up.len()).filter(|&j| j != k && self.free[j] && up[j] < 0.5) {
                match runs.last_mut() {
                    Some(last) if last.1 == j => last.1 = j + 1,
                    _ => runs.push((j, j + 1)),
                }
            }
        }
        self.implied[k] = Some(runs);
    }

    /// 探った変数 `k` の衝突(探っていなければ `None`)。
    pub(crate) fn runs(&self, k: usize) -> Option<&[(usize, usize)]> {
        self.implied.get(k)?.as_deref()
    }
}

/// 区間の並び `runs` が `j` を含むか。
pub(crate) fn contains(runs: &[(usize, usize)], j: usize) -> bool {
    let at = runs.partition_point(|&(_, end)| end <= j);
    runs.get(at).is_some_and(|&(start, _)| start <= j)
}

#[cfg(test)]
mod tests {
    use super::contains;

    #[test]
    fn runs_contain_their_members_only() {
        let runs = [(2, 5), (7, 8)];
        let inside: Vec<usize> = (0..10).filter(|&j| contains(&runs, j)).collect();
        assert_eq!(inside, [2, 3, 4, 7]);
    }
}
