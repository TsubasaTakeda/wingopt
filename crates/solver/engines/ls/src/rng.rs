//! 再現できる擬似乱数([`Rng`]、xorshift64)。種は `SolveOptions::seed` から作る。
//!
//! 依存を増やさないよう自作する。関連:`search.rs`(使う側)。

/// xorshift64。
pub(crate) struct Rng(u64);

impl Rng {
    /// 種から作る(0 にならないよう混ぜる)。
    pub(crate) fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// `[0, n)` の整数(`n` は 1 以上)。
    pub(crate) fn below(&mut self, n: usize) -> usize {
        let n = u64::try_from(n).unwrap_or(u64::MAX).max(1);
        usize::try_from(self.next() % n).unwrap_or(0)
    }

    /// `[lo, hi]` の整数。
    pub(crate) fn between(&mut self, lo: i64, hi: i64) -> i64 {
        let span = u64::try_from(hi - lo).unwrap_or(0).saturating_add(1);
        lo + i64::try_from(self.next() % span).unwrap_or(0)
    }
}
