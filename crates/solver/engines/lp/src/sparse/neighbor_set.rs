//! 最小次数の並べ替え(`ordering.rs`)で、消去のグラフの節点 1 つの隣の集合 [`NeighborSet`]。
//!
//! 隣が少ないうちは昇順の一覧で持ち、隣の数 × 64 が節点の数を超えたらビットの集合(節点の数 / 64 語)に切り替える。
//! 隣どうしをつなぐ併合が、大きな隣では語ごとの OR で済む(輸送問題のように、消すたびに数千の隣が数千の隣を
//! 受け取るグラフで速い)。ビットの集合は一覧より小さいときだけ使うので、メモリは一覧より増えない。

/// 節点 1 つの隣(自分を含まない)。
pub(super) enum NeighborSet {
    /// 昇順で重複なしの一覧。
    List(Vec<usize>),
    /// ビットの集合(節点 i は語 i / 64 のビット i % 64)と要素の数。
    Bits { words: Vec<u64>, len: usize },
}

impl NeighborSet {
    /// 隣の数。
    pub(super) fn len(&self) -> usize {
        match self {
            Self::List(list) => list.len(),
            Self::Bits { len, .. } => *len,
        }
    }

    /// 隣を昇順の一覧で返し、自分は空になる。
    pub(super) fn take_sorted(&mut self) -> Vec<usize> {
        match std::mem::replace(self, Self::List(Vec::new())) {
            Self::List(list) => list,
            Self::Bits { words, len } => {
                let mut out = Vec::with_capacity(len);
                for (w, &word) in words.iter().enumerate() {
                    let mut rest = word;
                    while rest != 0 {
                        out.push(w * 64 + rest.trailing_zeros() as usize);
                        rest &= rest - 1;
                    }
                }
                out
            }
        }
    }

    /// 消した節点 `removed` の隣 `added`(昇順。`added_bits` はそのビットの集合)を足し、自分 `node` と `removed`
    /// を除く。節点の数は `n`。足したあと大きくなったらビットの集合に切り替える。
    pub(super) fn absorb(
        &mut self,
        (added, added_bits): (&[usize], &[u64]),
        (node, removed): (usize, usize),
        n: usize,
    ) {
        match self {
            Self::List(own) => {
                let merged = merge_without(own, added, node, removed);
                *self = if merged.len() * 64 > n {
                    Self::Bits {
                        words: to_bits(&merged, n),
                        len: merged.len(),
                    }
                } else {
                    Self::List(merged)
                };
            }
            Self::Bits { words, len } => {
                for (w, &a) in words.iter_mut().zip(added_bits) {
                    *w |= a;
                }
                for i in [node, removed] {
                    words[i / 64] &= !(1u64 << (i % 64));
                }
                *len = words.iter().map(|w| w.count_ones() as usize).sum();
            }
        }
    }
}

/// 昇順の `list` を、節点の数 `n` のビットの集合にする。
pub(super) fn to_bits(list: &[usize], n: usize) -> Vec<u64> {
    let mut words = vec![0u64; n.div_ceil(64)];
    for &i in list {
        words[i / 64] |= 1u64 << (i % 64);
    }
    words
}

/// 昇順の `own ∪ added` から `node`(自分)と `removed`(消した節点)を除いた昇順の並び。
fn merge_without(own: &[usize], added: &[usize], node: usize, removed: usize) -> Vec<usize> {
    let mut out = Vec::with_capacity(own.len() + added.len());
    let (mut at_own, mut at_added) = (0, 0);
    loop {
        let next = match (own.get(at_own), added.get(at_added)) {
            (None, None) => break,
            (Some(&mine), Some(&theirs)) if mine == theirs => {
                (at_own, at_added) = (at_own + 1, at_added + 1);
                mine
            }
            (Some(&mine), Some(&theirs)) if mine < theirs => {
                at_own += 1;
                mine
            }
            (Some(&mine), None) => {
                at_own += 1;
                mine
            }
            (_, Some(&theirs)) => {
                at_added += 1;
                theirs
            }
        };
        if next != node && next != removed {
            out.push(next);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{NeighborSet, to_bits};

    /// 一覧とビットの集合で、同じ併合の結果になる(ビットの集合に切り替わる場合を含む)。
    #[test]
    fn list_and_bits_absorb_alike() {
        let n = 70;
        let own = vec![1, 5, 64, 69];
        let added = vec![0, 2, 5, 3, 66];
        let mut added_sorted = added.clone();
        added_sorted.sort_unstable();
        let bits = to_bits(&added_sorted, n);
        let mut list = NeighborSet::List(own.clone());
        let mut set = NeighborSet::Bits {
            words: to_bits(&own, n),
            len: own.len(),
        };
        for s in [&mut list, &mut set] {
            s.absorb((&added_sorted, &bits), (2, 69), n);
        }
        assert_eq!(list.len(), 6);
        assert_eq!(set.len(), 6);
        assert_eq!(list.take_sorted(), vec![0, 1, 3, 5, 64, 66]);
        assert_eq!(set.take_sorted(), vec![0, 1, 3, 5, 64, 66]);
    }
}
