//! 順序に意味がある要素の並びの並び([`Lists`]、CSR)。大域制約の変数・リテラル・区間の並びに使う。
//!
//! `SparseRows` と違い、要素を並べ替えず、重複も許す(element の配列や table の列は順序が意味を持つ)。
//! 関連:`discrete.rs`、`logic.rs`、`scheduling.rs`。

/// 並びの並び(CSR)。並び `i` は `items[start[i]..start[i + 1]]`。
///
/// ```
/// use wingopt_ir::{Lists, VarId};
/// let mut lists = Lists::default();
/// lists.push([VarId(2), VarId(0), VarId(2)]);
/// assert_eq!(lists.get(0), &[VarId(2), VarId(0), VarId(2)]);
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Lists<T> {
    /// 各並びの開始位置。長さは並びの数 + 1 で、先頭は 0、末尾は要素の総数。
    pub start: Vec<usize>,
    /// 要素。
    pub items: Vec<T>,
}

impl<T> Default for Lists<T> {
    fn default() -> Self {
        Self {
            start: vec![0],
            items: Vec::new(),
        }
    }
}

impl<T> Lists<T> {
    /// 並びの数。
    #[must_use]
    pub fn len(&self) -> usize {
        self.start.len().saturating_sub(1)
    }

    /// 並びが無ければ `true`。
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// 並び `i`。
    ///
    /// # Panics
    ///
    /// `i` が並びの数以上の場合。
    #[must_use]
    pub fn get(&self, i: usize) -> &[T] {
        &self.items[self.start[i]..self.start[i + 1]]
    }

    /// 並びを 1 つ追加する。
    pub fn push(&mut self, items: impl IntoIterator<Item = T>) {
        self.items.extend(items);
        self.start.push(self.items.len());
    }

    /// CSR の形(先頭 0・単調増加・末尾が要素の数)が正しいか。
    pub(crate) fn well_formed(&self) -> bool {
        self.start.first() == Some(&0)
            && self.start.last() == Some(&self.items.len())
            && self.start.windows(2).all(|w| w[0] <= w[1])
    }
}
