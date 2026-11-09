//! 変数の取りうる値の集合([`Domains`]):下限・上限と、幅が狭い変数だけ値ごとの印(ビット列)を持つ。
//!
//! 変更は戻し用の記録(trail)に積み、[`Domains::backtrack`] で探索の段まで戻す。変わった変数は
//! [`Domains::take_changed`] で伝播の側が受け取る。今の段の印([`Stamp`])で、ある時点の変更がまだ戻されていないかを
//! 伝播子が確かめられる。関連:`engine.rs`(伝播の待ち行列)、`search.rs`(段の出し入れ)。

use crate::tolerance::BITSET_WIDTH;

/// 取りうる値が空になった(探索のこの枝に解が無い)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Conflict;

/// 伝播の結果。`Ok(true)` なら取りうる値が狭まった。
pub(crate) type Narrowed = Result<bool, Conflict>;

/// 戻し用の記録 1 件。
#[derive(Debug, Clone, Copy)]
enum Undo {
    Lower(u32, i64),
    Upper(u32, i64),
    Bit(u32, i64),
    Count(u32, u64),
}

/// ある時点の段の印。その時点のあとの変更は、[`Domains::alive`] が true の間は戻されていない。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Stamp {
    /// その時点の段の数。
    depth: usize,
    /// その時点の最も深い段の通し番号(段が無ければ 0)。
    id: u64,
}

/// 変数ごとの取りうる値の集合。
pub(crate) struct Domains {
    lower: Vec<i64>,
    upper: Vec<i64>,
    /// 値ごとの印(`base` からの位置)。幅が `BITSET_WIDTH` を超える変数は `None`。
    bits: Vec<Option<Vec<u64>>>,
    base: Vec<i64>,
    /// `[lower, upper]` の中で印が立っている値の数(印の無い変数では使わない)。
    count: Vec<u64>,
    trail: Vec<Undo>,
    /// 各段の始まりの trail の長さ。
    levels: Vec<usize>,
    /// 各段の通し番号(段を始めるたびに 1 増やす。同じ深さの段を見分ける)。
    level_ids: Vec<u64>,
    next_id: u64,
    changed: Vec<usize>,
    is_changed: Vec<bool>,
}

impl Domains {
    /// 変数ごとの `[lower, upper]` から作る。
    pub(crate) fn new(bounds: &[(i64, i64)]) -> Self {
        let n = bounds.len();
        let mut bits = Vec::with_capacity(n);
        let mut count = Vec::with_capacity(n);
        for &(lo, hi) in bounds {
            let width = width(lo, hi);
            if width <= BITSET_WIDTH {
                let words = usize::try_from(width.div_ceil(64)).unwrap_or(0);
                let mut words = vec![u64::MAX; words];
                if let Some(last) = words.last_mut()
                    && !width.is_multiple_of(64)
                {
                    *last = (1u64 << (width % 64)) - 1;
                }
                bits.push(Some(words));
            } else {
                bits.push(None);
            }
            count.push(width);
        }
        Self {
            lower: bounds.iter().map(|b| b.0).collect(),
            upper: bounds.iter().map(|b| b.1).collect(),
            bits,
            base: bounds.iter().map(|b| b.0).collect(),
            count,
            trail: Vec::new(),
            levels: Vec::new(),
            level_ids: Vec::new(),
            next_id: 1,
            changed: Vec::new(),
            is_changed: vec![false; n],
        }
    }

    /// 変数の数。
    pub(crate) fn len(&self) -> usize {
        self.lower.len()
    }

    pub(crate) fn lower(&self, v: usize) -> i64 {
        self.lower[v]
    }

    pub(crate) fn upper(&self, v: usize) -> i64 {
        self.upper[v]
    }

    /// 値が 1 つに決まっているか。
    pub(crate) fn is_fixed(&self, v: usize) -> bool {
        self.lower[v] == self.upper[v]
    }

    /// 取りうる値の数。
    pub(crate) fn size(&self, v: usize) -> u64 {
        if self.bits[v].is_some() {
            self.count[v]
        } else {
            width(self.lower[v], self.upper[v])
        }
    }

    /// 値 `x` を取りうるか。
    pub(crate) fn contains(&self, v: usize, x: i64) -> bool {
        if x < self.lower[v] || x > self.upper[v] {
            return false;
        }
        self.bit(v, x)
    }

    /// 値ごとの印を持つか(持てば、端でない値も外せる)。
    pub(crate) fn has_holes(&self, v: usize) -> bool {
        self.bits[v].is_some()
    }

    /// 取りうる値(小さい順)。
    pub(crate) fn values(&self, v: usize) -> impl Iterator<Item = i64> + '_ {
        (self.lower[v]..=self.upper[v]).filter(move |&x| self.bit(v, x))
    }

    /// 下限を `x` 以上にする。
    pub(crate) fn set_lower(&mut self, v: usize, x: i64) -> Narrowed {
        if x <= self.lower[v] {
            return Ok(false);
        }
        if x > self.upper[v] {
            return Err(Conflict);
        }
        let old = self.lower[v];
        self.save(Undo::Lower(id(v), old));
        if self.bits[v].is_some() {
            self.save(Undo::Count(id(v), self.count[v]));
            let removed = (old..x).filter(|&y| self.bit(v, y)).count();
            self.count[v] -= removed as u64;
            // 印の消えた値を飛ばし、下限を取りうる値に揃える
            let next = (x..=self.upper[v]).find(|&y| self.bit(v, y));
            self.lower[v] = next.ok_or(Conflict)?;
        } else {
            self.lower[v] = x;
        }
        self.mark(v);
        Ok(true)
    }

    /// 上限を `x` 以下にする。
    pub(crate) fn set_upper(&mut self, v: usize, x: i64) -> Narrowed {
        if x >= self.upper[v] {
            return Ok(false);
        }
        if x < self.lower[v] {
            return Err(Conflict);
        }
        let old = self.upper[v];
        self.save(Undo::Upper(id(v), old));
        if self.bits[v].is_some() {
            self.save(Undo::Count(id(v), self.count[v]));
            let removed = (x + 1..=old).filter(|&y| self.bit(v, y)).count();
            self.count[v] -= removed as u64;
            let next = (self.lower[v]..=x).rev().find(|&y| self.bit(v, y));
            self.upper[v] = next.ok_or(Conflict)?;
        } else {
            self.upper[v] = x;
        }
        self.mark(v);
        Ok(true)
    }

    /// 値を `x` に決める。
    pub(crate) fn fix(&mut self, v: usize, x: i64) -> Narrowed {
        if !self.contains(v, x) {
            return Err(Conflict);
        }
        Ok(self.set_lower(v, x)? | self.set_upper(v, x)?)
    }

    /// 値 `x` を取りうる値から外す(印の無い変数では、端の値のときだけ外せる)。
    pub(crate) fn remove(&mut self, v: usize, x: i64) -> Narrowed {
        if !self.contains(v, x) {
            return Ok(false);
        }
        if x == self.lower[v] {
            return self.set_lower(v, x + 1);
        }
        if x == self.upper[v] {
            return self.set_upper(v, x - 1);
        }
        let base = self.base[v];
        let Some(words) = self.bits[v].as_mut() else {
            return Ok(false);
        };
        let (word, bit) = position(x - base);
        words[word] &= !(1u64 << bit);
        self.count[v] -= 1;
        self.save(Undo::Bit(id(v), x));
        self.mark(v);
        Ok(true)
    }

    /// 探索の段を 1 つ始める。
    pub(crate) fn push_level(&mut self) {
        self.levels.push(self.trail.len());
        self.level_ids.push(self.next_id);
        self.next_id += 1;
    }

    /// 今の段の印。
    pub(crate) fn stamp(&self) -> Stamp {
        Stamp {
            depth: self.levels.len(),
            id: self.level_ids.last().copied().unwrap_or(0),
        }
    }

    /// 印 `stamp` の時点のあとの変更が、まだ戻されていないか(その時点の段が残っているか)。
    pub(crate) fn alive(&self, stamp: Stamp) -> bool {
        stamp.depth == 0
            || (self.levels.len() >= stamp.depth && self.level_ids[stamp.depth - 1] == stamp.id)
    }

    /// 段 `level` の始まりの状態に戻す(`level` 以降の段を捨てる)。
    pub(crate) fn backtrack(&mut self, level: usize) {
        let Some(&mark) = self.levels.get(level) else {
            return;
        };
        while self.trail.len() > mark {
            match self.trail.pop() {
                Some(Undo::Lower(v, x)) => self.lower[v as usize] = x,
                Some(Undo::Upper(v, x)) => self.upper[v as usize] = x,
                Some(Undo::Count(v, c)) => self.count[v as usize] = c,
                Some(Undo::Bit(v, x)) => {
                    let v = v as usize;
                    let (word, bit) = position(x - self.base[v]);
                    if let Some(words) = self.bits[v].as_mut() {
                        words[word] |= 1u64 << bit;
                        self.count[v] += 1;
                    }
                }
                None => break,
            }
        }
        self.levels.truncate(level);
        self.level_ids.truncate(level);
        self.take_changed();
    }

    /// 前に受け取ってから取りうる値が変わった変数を受け取る。
    pub(crate) fn take_changed(&mut self) -> Vec<usize> {
        for &v in &self.changed {
            self.is_changed[v] = false;
        }
        std::mem::take(&mut self.changed)
    }

    fn bit(&self, v: usize, x: i64) -> bool {
        self.bits[v].as_ref().is_none_or(|words| {
            let (word, bit) = position(x - self.base[v]);
            words[word] >> bit & 1 == 1
        })
    }

    fn save(&mut self, undo: Undo) {
        // 根(段が無い状態)での変更は戻さないので記録しない
        if !self.levels.is_empty() {
            self.trail.push(undo);
        }
    }

    fn mark(&mut self, v: usize) {
        if !self.is_changed[v] {
            self.is_changed[v] = true;
            self.changed.push(v);
        }
    }
}

/// `[lo, hi]` の値の数。
fn width(lo: i64, hi: i64) -> u64 {
    u64::try_from(hi - lo + 1).unwrap_or(0)
}

/// 値の位置(`base` からの差)から、ビット列の語と語の中の位置。
fn position(offset: i64) -> (usize, u32) {
    let offset = u64::try_from(offset).unwrap_or(0);
    (
        usize::try_from(offset / 64).unwrap_or(0),
        u32::try_from(offset % 64).unwrap_or(0),
    )
}

/// 変数の番号を戻し用の記録の形にする(変数の数は IR の `VarId` と同じく `u32` に収まる)。
fn id(v: usize) -> u32 {
    u32::try_from(v).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::Domains;

    #[test]
    fn removal_and_bounds_are_undone_by_backtrack() {
        let mut d = Domains::new(&[(0, 9)]);
        d.push_level();
        assert_eq!((d.remove(0, 4), d.set_lower(0, 3)), (Ok(true), Ok(true)));
        assert_eq!(d.size(0), 6);
        assert_eq!(d.set_lower(0, 4), Ok(true));
        // 4 は外れているので下限は 5 になる
        assert_eq!(d.lower(0), 5);
        assert_eq!(d.values(0).collect::<Vec<_>>(), [5, 6, 7, 8, 9]);
        d.backtrack(0);
        assert_eq!((d.lower(0), d.upper(0), d.size(0)), (0, 9, 10));
        assert!(d.contains(0, 4));
        assert!(d.fix(0, 10).is_err());
    }

    #[test]
    fn wide_domains_keep_bounds_only() {
        let mut d = Domains::new(&[(0, 1_000_000)]);
        assert_eq!((d.remove(0, 5), d.remove(0, 0)), (Ok(false), Ok(true)));
        assert_eq!(d.size(0), 1_000_000);
        assert_eq!(d.take_changed(), [0]);
        assert_eq!(d.take_changed(), Vec::<usize>::new());
    }
}
